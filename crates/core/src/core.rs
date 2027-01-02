use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::act;
use crate::agent;
use crate::airing_now;
use crate::app;
use crate::cast;
use crate::contract::*;
use crate::downloads::{self, Downloads};
use crate::events::Subscription;
use crate::feed;
use crate::foundation::secrets::{KEYRING_UNAVAILABLE, Secrets};
use crate::foundation::services::Services;
use crate::franchise;
use crate::host::{self, Host};
use crate::images;
use crate::jobs::{started, started_or_ok};
use crate::launch;
use crate::library::scan;
use crate::library::watcher::Watcher;
use crate::library::{Library, delete, fixes, frames, reads, report, schedule};
use crate::metadata::{Metadata, airing, apply, automatch, logos};
use crate::net::{Http, Net, ReqwestHttp};
use crate::paths::CorePaths;
use crate::phone;
use crate::playback::languages;
use crate::playback::session;
use crate::playback::{Playback, skip};
use crate::presence;
use crate::recommended;
use crate::releases::Releases;
use crate::repos;
use crate::room;
use crate::stats;
use crate::store::Store;
use crate::sync::recover;
use crate::trackers::{Trackers, accounts, cache, move_up, oauth, plan_to_watch, watching, writes};
use crate::transfer;
use crate::update;
use crate::usage;

/// See [`Core::set_cast_elsewhere`].
pub type Elsewhere = Arc<dyn Fn(&Call) -> Option<Result<Reply, CoreError>> + Send + Sync>;

/// The core is one object. A shell opens it once, starts it once, subscribes
/// once, and from then on sends calls and receives events.
///
/// It holds the shared plumbing and one struct per team (#854). Each team
/// holds the teams below it, and `call` hands every call to the team that
/// owns it.
#[derive(uniffi::Object)]
pub struct Core {
    /// The store, the bus, the jobs registry, the paths, the runtime
    /// handle, the transport and the secrets: what every team shares.
    pub(crate) services: Arc<Services>,
    pub(crate) net: Arc<Net>,
    pub(crate) library: Arc<Library>,
    pub(crate) metadata: Arc<Metadata>,
    pub(crate) trackers: Arc<Trackers>,
    pub(crate) releases: Arc<Releases>,
    pub(crate) downloads: Arc<Downloads>,
    pub(crate) playback: Arc<Playback>,
    /// The watch together room this core is in, if any (`Room*` calls),
    /// above the playback team whose session it drives.
    pub(crate) rooms: Arc<room::Rooms>,
    /// The tailnet host: the read-only API the phone app reads, served on
    /// this machine's Tailscale addresses while the preference is on.
    pub(crate) host: Arc<Host>,
    /// Answers a cast's calls for the episodes a shell reaches in its own way.
    elsewhere: std::sync::OnceLock<Elsewhere>,
    /// The usage log (#1532): every routed call and every page the shell opened, counted
    /// per day on this machine.
    pub(crate) usage: Arc<usage::Log>,
    /// The launch's one-shot listener, held here so it lives as long as it
    /// is waiting and no longer: it takes itself out the moment the
    /// catch-up scan finishes, and `shutdown` takes it out if it never
    /// does. Dropping the handle unsubscribes.
    launch: Arc<launch::Slot>,
    /// Taken out and shut down exactly once, in `shutdown`. `None` after
    /// that: a plain `tokio::runtime::Runtime` panics if dropped from
    /// inside its own worker threads, so ownership lives behind a mutex
    /// rather than as a bare field, and `Drop` below hands it to
    /// `shutdown_background` if `shutdown` was never called.
    pub(crate) runtime: Mutex<Option<tokio::runtime::Runtime>>,
    started: AtomicBool,
    /// Shared with the library, whose watcher stops taking triggers the
    /// moment the core starts shutting down.
    closed: Arc<AtomicBool>,
}

/// One client, one timeout, every provider. This is the ceiling on a
/// single request; a tracker call caps itself tighter than an image fetch
/// through the limiter's own per-attempt timeout.
const HTTP_TIMEOUT: Duration = Duration::from_secs(30);

/// The line every start logs, around the version: "Anibeam core 2.1.0
/// ready". `earlier_starts` reads the version back out of it.
const READY_BEFORE: &str = "Anibeam core ";
const READY_AFTER: &str = " ready";

/// The version in a start's line. Builds before 2.5 logged the name with a capital B
/// (#1047), so the name matches in any case.
fn ready_version(message: &str) -> Option<&str> {
    let name = message.get(..READY_BEFORE.len())?;
    name.eq_ignore_ascii_case(READY_BEFORE)
        .then(|| message[READY_BEFORE.len()..].strip_suffix(READY_AFTER))
        .flatten()
}

impl Core {
    /// `open` with the transport handed in, so a test drives every provider
    /// off canned replies. Not part of the contract and not exported.
    #[doc(hidden)]
    pub fn open_with_http(paths: CorePaths, http: Arc<dyn Http>) -> Result<Arc<Core>, CoreError> {
        let secrets = Secrets::init(paths.secrets_path());
        Core::open_with_http_and_secrets(paths, http, secrets)
    }

    /// `open` with the secrets facade handed in, so a caller that must not
    /// reach the machine's keyring, a test or a run rooted somewhere of its
    /// own, gets the file store alone. Not part of the contract and not
    /// exported.
    #[doc(hidden)]
    pub fn open_with_secrets(
        paths: CorePaths,
        secrets: Arc<Secrets>,
    ) -> Result<Arc<Core>, CoreError> {
        let http = Arc::new(ReqwestHttp::new(HTTP_TIMEOUT)?);
        Core::open_with_http_and_secrets(paths, http, secrets)
    }

    /// Both of the above at once, and where the core is actually built.
    /// Not part of the contract and not exported.
    #[doc(hidden)]
    pub fn open_with_http_and_secrets(
        paths: CorePaths,
        http: Arc<dyn Http>,
        secrets: Arc<Secrets>,
    ) -> Result<Arc<Core>, CoreError> {
        let (services, runtime) = Services::open(paths, http, secrets)?;
        // Each team over the ones below it, bottom up.
        let closed = Arc::new(AtomicBool::new(false));
        let net = Arc::new(Net::new(services.clone(), crate::library::cards::cards_for));
        let library = Arc::new(Library::new(services.clone(), net.clone(), closed.clone()));
        let metadata = Arc::new(Metadata::new(
            services.clone(),
            net.clone(),
            library.clone(),
        ));
        let trackers = Arc::new(Trackers::new(services.clone(), net.clone()));
        let releases = Arc::new(Releases::new(services.clone()));
        let downloads = Arc::new(Downloads::new(services.clone(), net.clone()));
        let playback = Arc::new(Playback::new(
            services.clone(),
            net.clone(),
            trackers.clone(),
            downloads.clone(),
        ));
        let rooms = Arc::new(room::Rooms::new(
            services.clone(),
            playback.clone(),
            downloads.clone(),
            library.clone(),
            metadata.clone(),
        ));
        let host = Arc::new(Host::new(
            services.clone(),
            net.clone(),
            library.clone(),
            downloads.clone(),
        ));
        // Nothing below names a team above it (#854). What a team asks of
        // the one above goes through a trait of its own, linked here; what it
        // only tells it is a signal on the bus, heard here.
        library
            .incoming
            .set(Arc::downgrade(&downloads) as Weak<dyn crate::library::Incoming>);
        library
            .hosts
            .set(Arc::downgrade(&host) as Weak<dyn crate::library::Hosts>);
        releases
            .searcher
            .set(Arc::downgrade(&downloads) as Weak<dyn crate::releases::Searcher>);
        playback
            .follower
            .set(Arc::downgrade(&rooms) as Weak<dyn crate::playback::Follower>);
        playback
            .presence
            .rooms
            .set(Arc::downgrade(&rooms) as Weak<dyn crate::presence::JoinRooms>);
        metadata.listen();
        crate::downloads::watch::listen(&downloads);
        // Every SeriesChanged, from whichever job or scan, carries what is
        // still downloading, the same as a list read does
        // and where each lives when a host library is read (#1778). With this
        // computer's library not shown (#2353), a card no shown host holds is
        // left out as a read leaves it out, and goes out as removed instead.
        let weak = Arc::downgrade(&downloads);
        let hosts = Arc::downgrade(&host);
        services
            .bus
            .set_cards_hook(Arc::new(move |cards: &mut Vec<SeriesCard>| {
                if let Some(downloads) = weak.upgrade() {
                    crate::downloads::overlay(&downloads, cards);
                }
                let Some(host) = hosts.upgrade() else {
                    return Vec::new();
                };
                let shown = host::libraries::shown(&host);
                // A host's own card already says where it lives
                let local = cards
                    .iter()
                    .all(|c| crate::library::overlay::split(c.id).is_none());
                if local {
                    crate::library::overlay::overlay_places(cards, &shown.hosts);
                }
                if shown.here {
                    return Vec::new();
                }
                let before: Vec<u64> = cards.iter().map(|c| c.id).collect();
                crate::library::overlay::without_here(cards);
                let kept: std::collections::HashSet<u64> = cards.iter().map(|c| c.id).collect();
                before.into_iter().filter(|id| !kept.contains(id)).collect()
            }));
        let usage_on = services
            .store
            .read(crate::prefs::load_preferences)
            .map_or(true, |p| p.usage_log);
        let usage = Arc::new(usage::Log::open(
            std::path::Path::new(&services.paths.data_dir),
            crate::VERSION,
            usage_on,
        ));
        let core = Arc::new(Core {
            services,
            net,
            library,
            metadata,
            trackers,
            releases,
            downloads,
            playback,
            rooms,
            host,
            elsewhere: std::sync::OnceLock::new(),
            usage,
            launch: Arc::new(launch::Slot::default()),
            runtime: Mutex::new(Some(runtime)),
            started: AtomicBool::new(false),
            closed,
        });
        core.host
            .front
            .set(Arc::downgrade(&core) as Weak<dyn host::Front>);
        core.playback
            .front
            .set(Arc::downgrade(&core) as Weak<dyn crate::playback::Front>);
        // Here rather than in `launch`: a job that moves the schedule can
        // finish in a core that was never started, as the CLI's are.
        crate::calendar::listen(&core.metadata);
        // Before anything reads an installed endpoint: a kind saved under a site's name gets
        // its shape name (#602), in the installed endpoints and in the phone's saved sources.
        let renamed = crate::repos::rename_old_kinds(&core.services)
            .and_then(|n| Ok(n + crate::phone::rename_old_kinds(&core.services)?));
        match renamed {
            Ok(0) => {}
            Ok(renamed) => {
                core.services.bus.info(
                    Stage::Downloads,
                    format!("Gave {renamed} download sources the new name of their kind"),
                    EventBody::Notice,
                );
            }
            Err(e) => {
                core.services.bus.warn(
                    Stage::Downloads,
                    format!("could not give a download source the new name of its kind: {e}"),
                    EventBody::Notice,
                );
            }
        }
        Ok(core)
    }

    /// Where the tailnet host listens for this core alone, in place of the
    /// `ANIBEAM_HOST_BIND` env var, which every core in a test process would
    /// share. Takes effect the next time the host is switched on. Not part of
    /// the contract and not exported to any shell.
    #[doc(hidden)]
    pub fn set_host_bind(&self, bind: Option<String>) {
        self.host.set_bind(bind);
    }

    /// Reads these computers beside what the tailnet finds (#1919): a phone, which cannot
    /// list its tailnet, names the ones its person saved. Read at once when reading is on.
    pub fn set_host_computers(&self, computers: Vec<host::reach::Computer>) {
        // What each held at its last read shows now, before any of them answers, and this
        // device's own finishes go to the computers holding the show (#1919). Read now only
        // after the start, whose own read has them.
        let read = self.started.load(Ordering::SeqCst);
        crate::host::libraries::name_computers(&self.host, computers, read);
    }

    /// Reads the computers saved in `file` (#1919), reached through the host client and
    /// signed with the device key in `key_dir`. The first time there is no file, `seed` is
    /// the list: a shell that kept one computer of its own hands it over, so nobody pairs
    /// again. Before the start, so its first read has them. An error says the device key did
    /// not read; the computers are read all the same, unsigned.
    pub fn use_computers(
        &self,
        file: std::path::PathBuf,
        key_dir: &std::path::Path,
        seed: Option<host::reach::Computer>,
    ) -> Result<(), CoreError> {
        let opened = self.host.computers.open(file, key_dir, seed);
        self.set_host_reach(opened.reach);
        self.set_host_computers(opened.list);
        opened
            .key
            .map_err(|why| CoreError::internal(format!("the device key: {why}")))
    }

    /// Saves a computer to read. One already saved stays as it is, paired or not.
    pub fn add_computer(&self, address: &str) -> Result<(), CoreError> {
        self.host
            .computers
            .add(address, |list| self.set_host_computers(list))
    }

    /// [`Core::use_computers`] with the list and key in this core's config folder
    /// ([`CorePaths::computers_path`]), as every desktop shell keeps them: the window, the
    /// host service and the CLI read the same computers for the same root (#2353). No sweep
    /// of the tailnet: only the window starts a list from one.
    pub fn use_saved_computers(&self) -> Result<(), CoreError> {
        let paths = &self.services.paths;
        self.use_computers(paths.computers_path(), &paths.computers_key_dir(), None)
    }

    /// Stops reading a saved computer, and forgets its key. Its cards go with the next read,
    /// and it goes from the libraries picked to show (#2353).
    pub fn forget_computer(&self, address: &str) -> Result<(), CoreError> {
        self.host
            .computers
            .forget(address, |list| self.set_host_computers(list))?;
        host::computers::forgotten(&self.host, address);
        Ok(())
    }

    /// Starts the saved list of a desktop that read the tailnet's Anibeams before they were
    /// added by hand (#2353): when [`Core::use_computers`] found no file, one sweep of the
    /// tailnet adds each that answers. The file is written only when one does, so a start
    /// whose sweep found none (Tailscale not up yet) leaves it missing to sweep again next
    /// start. Off the caller's thread, ending in `LibrariesChanged`. Never under a sandbox.
    pub fn seed_computers_from_tailnet(&self) {
        host::computers::seed_from_tailnet(&self.host);
    }

    /// Saves the computer at `address` and asks it to pair, as `name`. The code comes back
    /// once the computer shows it too. A pairing under way before this one is dropped.
    pub fn pair_computer(
        &self,
        address: &str,
        name: &str,
    ) -> Result<host::reach::PairOffer, CoreError> {
        self.host
            .computers
            .pair(address, name, |list| self.set_host_computers(list))
    }

    /// This device's answer to the pairing on screen, which blocks until the person at the
    /// computer answers too. The computer with the key it is held to from then on, once both
    /// trusted; `None` when either did not.
    pub fn trust_computer(&self, trust: bool) -> Result<Option<host::reach::Computer>, CoreError> {
        self.host
            .computers
            .trust(trust, |list| self.set_host_computers(list))
    }

    /// Reaches the computers named with [`Core::set_host_computers`] through the shell's
    /// own client, which signs where a computer asks for it.
    pub fn set_host_reach(&self, reach: Arc<dyn host::reach::Reach>) {
        self.host.computers.set_reach(reach.clone());
        self.host.libraries.set_reach(reach);
    }

    /// Follows the named computers while the shell is in the foreground, so a change on
    /// one shows here within a second or two; off, nothing is asked of them.
    pub fn set_host_following(&self, on: bool) {
        crate::host::libraries::set_following(&self.host, on);
    }

    /// Asks the hosts for posters this many pixels wide, as the shell draws them.
    pub fn set_host_poster_width(&self, width: u32) {
        self.host.libraries.set_poster_width(width);
    }

    /// `ListComputers`' reply: this computer first, then each added computer (#2353).
    fn computers(&self) -> Reply {
        Reply::Computers {
            computers: host::computers::list(&self.host),
        }
    }

    /// How the last read of each named computer went, in the order they were named.
    pub fn host_computers(&self) -> Vec<host::reach::Seen> {
        self.host.libraries.seen()
    }

    /// Reads every host again now, however recent the last read: a person asked.
    pub fn read_hosts_now(&self) {
        crate::host::libraries::read(&self.host, true);
    }

    /// Reads these other Anibeams' libraries now, in place of the tailnet's, and waits for
    /// the read (#1778). For a test; not part of the contract.
    #[doc(hidden)]
    pub fn read_host_libraries(&self, bases: Vec<String>) {
        self.host.libraries.set_bases(Some(bases));
        crate::host::libraries::read_now(&self.host);
    }

    /// A shell that reaches some episodes in its own way answers the calls a cast makes for
    /// them: an open, the ticks, the close, the chapters and the tracks chosen. It answers None
    /// for what is this core's. The first one given stays.
    pub fn set_cast_elsewhere(&self, answer: Elsewhere) {
        let _ = self.elsewhere.set(answer);
    }

    /// The tailnet host's router over this core's host team, for a test that
    /// drives it without a socket. Not part of the contract and not exported
    /// to any shell.
    #[doc(hidden)]
    pub fn host_router(&self) -> axum::Router {
        host::server::router(Arc::downgrade(&self.host))
    }

    /// The `tailscale status --json` document this core's host reads in place
    /// of asking the CLI, for a test. Not part of the contract.
    #[doc(hidden)]
    pub fn set_tailscale_status(&self, json: Option<Vec<u8>>) {
        self.host.set_status(json);
    }

    /// Says a window is open that shows a device asking to pair (#557). A core
    /// with none, as the headless service's, refuses it at once. Works before
    /// `start` too. Not part of the contract.
    pub fn show_pairings(&self, shown: bool) {
        self.host.pairing.set_shown(shown);
    }

    /// Keeps the tailnet host serving whatever "Share over Tailscale" says,
    /// for a shell that exists to serve other devices, or hands it back to
    /// the preference. Works before `start` too: the host then comes up with
    /// it. Not part of the contract.
    pub fn hold_host(&self, held: bool) {
        self.host.hold(held);
        if self.started.load(Ordering::SeqCst) {
            crate::host::sync(&self.host);
        }
    }

    /// Speaks Discord presence to `transport` instead of a Discord client,
    /// which also makes presence available in a build with no application
    /// id. Takes effect when the switch is first turned on. Not part of the
    /// contract and not exported to any shell.
    #[doc(hidden)]
    pub fn set_presence_transport(&self, transport: Box<dyn crate::presence::Transport>) {
        self.playback.presence.set_transport(transport);
    }

    /// Feeds Discord presence one tick of `session` directly, as a tick
    /// that lost the race with its session's close would arrive. Not part
    /// of the contract.
    #[doc(hidden)]
    pub fn presence_tick(
        &self,
        session: u64,
        activity: &crate::presence::Activity,
        position: f64,
        paused: bool,
    ) {
        crate::presence::tick(&self.playback, session, activity, position, paused);
    }

    /// Corrects a watch together player at most once per `gap` instead of once a
    /// second. Not part of the contract.
    #[doc(hidden)]
    pub fn set_room_correction_gap(&self, gap: std::time::Duration) {
        self.rooms.set_correction_gap(gap);
    }

    /// Returns once every Discord presence send asked for so far has been
    /// handled. Not part of the contract.
    #[doc(hidden)]
    pub fn presence_flush(&self) {
        self.playback.presence.flush();
    }

    /// Moves the OAuth listener off the registered port, so two tests
    /// driving a flow at once do not fight over one socket. 0 lets the
    /// system pick a free port, and the redirect url names the one it got.
    /// Not part of the contract and not exported to any shell.
    #[doc(hidden)]
    pub fn set_oauth_port(&self, port: u16) {
        self.trackers.oauth_port.store(port, Ordering::SeqCst);
    }

    /// Names the MyAnimeList app id `start` retires (#1416) by its SHA-256, so
    /// a test can use one of its own: the real one is not in the source. Not
    /// part of the contract either.
    #[doc(hidden)]
    pub fn set_retired_mal_sha256(&self, id_sha256: &str) {
        let _ = self.trackers.retired_mal_sha256.set(id_sha256.into());
    }

    /// Moves the first wait before marks kept from a tracker's outage are
    /// tried again (#2082), so a test need not wait a minute. Not part of the
    /// contract either.
    #[doc(hidden)]
    pub fn set_owed_retry_ms(&self, ms: u64) {
        self.trackers.owed_retry_ms.store(ms, Ordering::SeqCst);
    }

    /// Shortens how long one Jikan episode read may spend asking for pages,
    /// so a test can reach a read cut short without thirty seconds of
    /// pages. Not part of the contract either.
    #[doc(hidden)]
    pub fn set_jikan_budget(&self, budget: std::time::Duration) {
        self.metadata.net.jikan.set_budget(budget);
    }

    /// The version each earlier start logged, newest first, while the
    /// activity log still holds its line: `2.1.0`, `2.1.0.r6.gf1d3824`.
    /// Read it before `start`, which logs this run's. An empty list is a
    /// core that never started here, or a log that was cleared. What's new
    /// takes the version an install ran before it kept a record of its own
    /// from here (`changelog::version_of`).
    pub fn earlier_starts(&self) -> Vec<String> {
        self.services
            .store
            .write(|c| {
                let mut stmt = c.prepare(
                    "SELECT message FROM events WHERE body = '\"Ready\"' ORDER BY seq DESC",
                )?;
                let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                Ok(rows
                    .filter_map(Result::ok)
                    .filter_map(|m| ready_version(&m).map(str::to_string))
                    .collect())
            })
            .unwrap_or_default()
    }

    /// Turns off, for this core's life, every change the downloads code
    /// makes on its own: pruning finished feeds, and the replace followups
    /// that trash old files and cancel or tidy torrents. A shell calls it
    /// when it runs a library copy against the owner's real
    /// qBittorrent, such as a drive script or a sandbox root.
    pub fn disable_unattended_changes(&self) {
        self.downloads.disable_unattended();
    }

    /// Lets a core under a root settle a fresh install on a qBittorrent it finds
    /// answering, which only the person's own install does (#637): the tests of that
    /// choice run under a root. Not part of the contract and not exported to any shell.
    #[doc(hidden)]
    pub fn let_sandbox_find_torrent_clients(&self) {
        self.downloads.let_sandbox_find_clients();
    }

    /// Pins the qbittorrent-nox Anibeam's own torrent client runs to `binary`, or to none,
    /// in place of the one on the PATH or the one it would fetch (#1726). Anibeam's own
    /// keeps running after the app quits, so a test must never start the real one (#1489):
    /// the tests' cores pin `None`, and a test of the start pins a fake. Not part of the
    /// contract and not exported to any shell.
    #[doc(hidden)]
    pub fn use_own_qbittorrent(&self, binary: Option<std::path::PathBuf>) {
        self.downloads.use_own_qbittorrent(binary);
    }

    /// The store itself, for the integration tests' fixtures: they build
    /// library state with plain SQL rather than driving a scan. Not part of
    /// the contract and not exported to any shell.
    #[doc(hidden)]
    pub fn store(&self) -> &Arc<Store> {
        &self.services.store
    }

    /// The shared plumbing, for the integration tests that start a job
    /// straight from the module that owns it. Not part of the contract and
    /// not exported to any shell.
    #[doc(hidden)]
    pub fn services(&self) -> &Arc<Services> {
        &self.services
    }

    /// The metadata team, for the tests that start its jobs directly.
    #[doc(hidden)]
    pub fn metadata(&self) -> &Arc<Metadata> {
        &self.metadata
    }

    /// The host team, for the tests that drive its router and its keys.
    #[doc(hidden)]
    pub fn host(&self) -> &Arc<Host> {
        &self.host
    }

    /// The playback team, for the tests that report to a session directly.
    #[doc(hidden)]
    pub fn playback(&self) -> &Arc<Playback> {
        &self.playback
    }

    /// The downloads team, for the tests that open its backend directly.
    #[doc(hidden)]
    pub fn downloads(&self) -> &Arc<Downloads> {
        &self.downloads
    }

    /// The library team, for the tests that start its scans directly.
    #[doc(hidden)]
    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    /// Rescans where the phone's downloads deleted files, so their episodes leave the
    /// library now rather than at the next launch: the watcher is not told of a deletion
    /// everywhere (iOS). Run after the removal whether it went through or stopped partway,
    /// since what it did delete is gone either way. A `Paths` scan reconciles the whole show
    /// each path is in against the disk, so a gone file loses its row and a gone folder's
    /// series goes missing.
    pub(crate) fn rescan_removed(&self, paths: Vec<String>) {
        if !paths.is_empty() {
            scan::start(&self.library, scan::ScanScope::Paths(paths));
        }
    }
}

#[uniffi::export]
impl Core {
    /// Opens and migrates the database, builds the runtime, the bus, the
    /// jobs registry and the provider clients. Nothing else, and nothing
    /// that touches the network.
    #[uniffi::constructor]
    pub fn open(paths: CorePaths) -> Result<Arc<Core>, CoreError> {
        // Building the client opens no socket, so this stays inside the
        // "nothing else" `open` promises.
        let http = Arc::new(ReqwestHttp::new(HTTP_TIMEOUT)?);
        Core::open_with_http(paths, http)
    }

    /// Watcher up, launch jobs queued. A second call is `Ok` and does
    /// nothing: the launch happens once per run of the core.
    pub fn start(&self) -> Result<(), CoreError> {
        if self.started.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.services.bus.info(
            Stage::System,
            format!("{READY_BEFORE}{}{READY_AFTER}", crate::VERSION),
            EventBody::Ready,
        );
        // Asking the Secret Service whether it exists is a D-Bus round
        // trip that can put a prompt on the screen, so it happens here
        // rather than in `open`, and off this thread: by the time a shell
        // asks which trackers are connected, the answer is waiting.
        let secrets = self.services.secrets.clone();
        let bus = self.services.bus.clone();
        self.services.handle.spawn_blocking(move || {
            if secrets.warm() {
                bus.info(Stage::System, KEYRING_UNAVAILABLE, EventBody::Notice);
            }
        });
        // Retiring 2.5.0's MyAnimeList app id (#1416) goes first, while nothing
        // can be signing in; the keyring's half can wait on a prompt, so it
        // goes off this thread.
        let retired = accounts::retire_mal_app(&self.trackers).unwrap_or_else(|e| {
            self.services.bus.warn(
                Stage::Trackers,
                format!("could not sign out the retired MyAnimeList app: {e}"),
                EventBody::Notice,
            );
            false
        });
        let services = self.services.clone();
        self.services.handle.spawn_blocking(move || {
            let said = if retired {
                accounts::say_mal_retired(&services)
            } else {
                Ok(())
            };
            if let Err(e) = said.and(accounts::forget_retired_secrets(&services)) {
                services.bus.warn(
                    Stage::Trackers,
                    format!("could not clear the retired MyAnimeList app: {e}"),
                    EventBody::Notice,
                );
            }
        });
        self.library.frames.wake();
        // A machine at its inotify limit still has a working library, just
        // one that only changes when a scan is asked for, so a watcher that
        // cannot be built is a warning rather than a failure to start.
        //
        // It goes into the field empty. Installing a watch means walking
        // every directory under a root, which is disk work at library
        // scale, so it belongs to the scan below and to every scan after
        // it rather than to this thread.
        match Watcher::new(Arc::downgrade(&self.library)) {
            Ok(watcher) => self.library.set_watcher(watcher),
            Err(e) => {
                self.services.bus.warn(
                    Stage::Library,
                    format!("the watcher could not start: {e}"),
                    EventBody::Notice,
                );
            }
        }
        // The host follows the stored preference from the first moment, so
        // a phone can reach a machine that was left sharing.
        crate::host::sync(&self.host);
        // Other Anibeams' libraries, once a shell turned reading them on (#1778)
        crate::host::libraries::read(&self.host, true);
        crate::presence::sync(&self.playback);
        // Off this thread: storing a secret can be a keyring round trip.
        let lifting = self.releases.clone();
        self.services.handle.spawn_blocking(move || {
            let lift = crate::repos::lift_stored_secrets(&lifting);
            #[cfg(feature = "phone")]
            let lifted = lift.is_ok();
            if let Err(e) = lift {
                lifting.services.bus.warn(
                    Stage::Downloads,
                    format!("could not move a source's secret to the secret store: {e}"),
                    EventBody::Notice,
                );
            }
            // After the lift: a subscription's secret is found among the stored ones.
            #[cfg(feature = "phone")]
            crate::phone::rekeep_rules(&lifting.services, lifted);
        });
        // A started core says when a followed episode airs (#212); the CLI's,
        // never started, leaves that to the window.
        crate::aired::listen(&self.metadata);
        launch::start(self, &self.launch)
    }

    /// A call from a device on the tailnet, answered as `profile` (#631): the
    /// owner's is [`Core::call`] itself. Anyone else's player writes their own
    /// history and resume points and touches only the sessions it opened. Its
    /// marks and list writes go to that person's own tracker accounts (#632),
    /// which their device hands over, and changes nothing everyone shares: a
    /// track choice is kept as it is and Not interested is refused.
    pub fn call_as(&self, profile: u64, call: Call) -> Result<Reply, CoreError> {
        // A call from another device never reaches through this one to a host it reads
        // (#1778): those ids are this device's own names for the host's things.
        if crate::host::libraries::names_a_host(&call) {
            return Err(CoreError::NotFound {
                what: Entity::Session,
                id: 0,
            });
        }
        // Nor does it make this device read the hosts it reads.
        if matches!(call, Call::LookAtHosts) {
            return Ok(Reply::Ok);
        }
        // Nor change which computers this device reads or which libraries it shows (#2353).
        if matches!(
            call,
            Call::ListComputers
                | Call::AddComputer { .. }
                | Call::ForgetComputer { .. }
                | Call::TestComputer { .. }
                | Call::PairComputer { .. }
                | Call::TrustComputer { .. }
                | Call::RetryComputers
                | Call::SetShownLibraries { .. }
        ) {
            return Err(CoreError::invalid(
                "computers",
                crate::i18n::tr("core-computers-this-device-only", &[]),
            ));
        }
        // Nor send a download or an episode on to one of them (#1779).
        if crate::host::targets::aims_at_a_host(&call) {
            return Err(CoreError::service(
                "host",
                "not-forwarded",
                crate::i18n::tr("core-target-not-forwarded", &[]),
            ));
        }
        // Nor is it lent what this device reads from them (#2008): `answer` leaves that out.
        if profile == crate::profiles::OWNER {
            return self.answer(call, false);
        }
        if self.closed.load(Ordering::SeqCst) {
            return Err(CoreError::Internal {
                message: "core is shut down".to_string(),
            });
        }
        match &call {
            Call::OpenPlayback { file } => {
                return Ok(Reply::Playback {
                    session: Box::new(session::open_for(&self.playback, *file, profile)?),
                });
            }
            Call::Tick { session, .. }
            | Call::ClosePlayback { session, .. }
            | Call::ReportChapters { session, .. } => {
                // A session already gone goes on as it would for the owner: a
                // second close is quiet. Only another person's is not found.
                if self
                    .playback
                    .sessions
                    .profile_of(*session)
                    .is_some_and(|owner| owner != profile)
                {
                    return Err(CoreError::NotFound {
                        what: Entity::Session,
                        id: *session,
                    });
                }
            }
            Call::MarkEpisode { series, episode } => {
                return writes::mark_as(&self.trackers, profile, *series, *episode).map(started);
            }
            Call::SetProgress {
                series,
                progress,
                season,
            } => {
                return writes::set_progress_as(
                    &self.trackers,
                    profile,
                    *series,
                    *progress,
                    *season,
                )
                .map(started_or_ok);
            }
            Call::SetScore { series, score } => {
                return writes::set_score_as(&self.trackers, profile, *series, *score)
                    .map(started_or_ok);
            }
            Call::SetListStatus { series, status } => {
                return writes::set_list_status_as(&self.trackers, profile, *series, *status)
                    .map(started_or_ok);
            }
            Call::StartRewatch {
                series,
                episode,
                season,
            } => {
                return writes::start_rewatch_as(
                    &self.trackers,
                    profile,
                    *series,
                    *episode,
                    *season,
                )
                .map(started_or_ok);
            }
            Call::StopRewatch { series } => {
                return writes::stop_rewatch_as(&self.trackers, profile, *series)
                    .map(started_or_ok);
            }
            Call::GetTrackers => {
                return accounts::state_for(&self.services, profile)
                    .map(|state| Reply::Trackers { state });
            }
            Call::DisconnectTracker { tracker } => {
                return accounts::disconnect_for(&self.services, *tracker, profile);
            }
            Call::HandOverTracker { .. } => return self.hand_over(profile, call),
            // This computer's sign-in listens on its own loopback, and the app's
            // credentials and main tracker are its owner's.
            Call::ConnectTracker { .. }
            | Call::SetTrackerCredentials { .. }
            | Call::SetMainTracker { .. }
            | Call::SetSeriesNotes { .. } => {
                return Err(CoreError::invalid(
                    "tracker",
                    crate::i18n::tr("core-core-guest-trackers", &[]),
                ));
            }
            // The notice is about this computer's own account.
            Call::GetTrackerNotice => return Ok(Reply::TrackerNotice { message: None }),
            Call::SetTrackChoice { .. } | Call::DismissTrackerNotice => return Ok(Reply::Ok),
            Call::SetNotInterested { .. } | Call::PruneNotInterested => {
                return Err(CoreError::invalid(
                    "not_interested",
                    crate::i18n::tr("core-core-guest-not-interested", &[]),
                ));
            }
            Call::SetShowListStatus { .. } | Call::SetShowScore { .. } => {
                return Err(CoreError::invalid(
                    "tracker",
                    crate::i18n::tr("core-core-guest-trackers", &[]),
                ));
            }
            Call::ListRecommended { .. } | Call::RefreshRecommended { .. } => {
                return Err(CoreError::invalid(
                    "recommended",
                    crate::i18n::tr("core-core-guest-recommended", &[]),
                ));
            }
            _ => {}
        }
        self.answer(call, false)
    }

    /// [`Call::HandOverTracker`] for `profile`: the token checked with the
    /// tracker and kept as that person's. Waits on the network.
    fn hand_over(&self, profile: u64, call: Call) -> Result<Reply, CoreError> {
        let Call::HandOverTracker {
            tracker,
            access_token,
            refresh_token,
            expires_at,
            client_id,
        } = call
        else {
            return Err(CoreError::internal("not a hand-over"));
        };
        let expires_at = expires_at
            .and_then(|s| u64::try_from(s).ok())
            .map(|s| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s));
        let trackers = self.trackers.clone();
        crate::foundation::blocking::blocking(|| {
            self.services.handle.block_on(oauth::hand_over(
                &trackers,
                profile,
                tracker,
                access_token,
                refresh_token,
                expires_at,
                client_id,
            ))
        })?;
        accounts::state_for(&self.services, profile).map(|state| Reply::Trackers { state })
    }

    /// Returns fast, except the calls that wait on the network, which a
    /// shell sends off its UI thread: among them the endpoint repo fetches,
    /// the phone's searches, `PhoneNetCheck` and `CheckPhoneUpdate` (#1369
    /// settles how each waits). Every call after `shutdown` fails the same way, without
    /// touching anything else.
    ///
    /// A router and nothing more: every arm is one call into the module that
    /// owns it, grouped by the team the call belongs to (#773, #854). The usage
    /// log counts each call by its name and, when it fails, its error's kind;
    /// a page open is counted as a page, not as a call, and a clear is not counted at
    /// all, so a cleared log stays empty.
    pub fn call(&self, call: Call) -> Result<Reply, CoreError> {
        self.answer(call, true)
    }

    /// [`Core::call`], from this device's own shell (`here`) or another device.
    fn answer(&self, call: Call, here: bool) -> Result<Reply, CoreError> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(CoreError::Internal {
                message: "core is shut down".to_string(),
            });
        }
        let name =
            (!matches!(call, Call::NoteUsage { .. } | Call::ClearUsage)).then(|| call.name());
        let reply = self.route(call, here);
        if name.is_some_and(writes) {
            self.services.bus.touch();
        }
        if let Some(name) = name
            && let Some(after) = self
                .usage
                .record_call(name, reply.as_ref().err().map(CoreError::kind))
        {
            usage::save_later(self, after);
        }
        reply
    }
}

/// Whether a call writes what a page reads, by its name, which says so for a call added
/// later too. Some writes emit nothing (`SetNotInterested`), and what a shell keeps by the
/// generation would outlive them.
fn writes(name: &str) -> bool {
    const VERBS: [&str; 12] = [
        "Set", "Add", "Remove", "Clear", "Delete", "Forget", "Mark", "Plan", "Prune", "Apply",
        "Move", "Edit",
    ];
    VERBS.iter().any(|verb| name.starts_with(verb))
}

impl Core {
    /// A series page; read `here`, with what a host knows of the episodes only it has
    /// (#2008).
    fn series(&self, series: u64, reach: frames::Reach, here: bool) -> Result<Reply, CoreError> {
        let mut reply = reads::get_series(&self.library, series, reach)?;
        if here && let Reply::SeriesDetail { detail } = &mut reply {
            crate::host::edits::lend(&self.host, detail, reach == frames::Reach::Page);
        }
        Ok(reply)
    }

    fn route(&self, call: Call, here: bool) -> Result<Reply, CoreError> {
        // A playback call that names what a host holds goes to that host (#1778)
        if let Some(reply) = crate::host::libraries::route(&self.host, &call) {
            return reply;
        }
        match call {
            // The front door: the core itself, its log, jobs and settings
            Call::About => app::about(&self.services),
            Call::RecentEvents { limit } => app::recent_events(&self.services, limit),
            Call::ClearEvents => app::clear_events(&self.services),
            Call::Resumed => {
                crate::aired::resumed(&self.metadata);
                Ok(Reply::Ok)
            }
            Call::ListJobs => app::list_jobs(&self.services),
            Call::CancelJob { job } => app::cancel_job(&self.services, job),
            Call::GetPreferences => app::preferences(&self.services),
            Call::SetPreferences { preferences } => app::set_preferences(self, preferences),
            Call::GetSettings => app::settings(&self.services),
            Call::SetSubtitleDefaults { defaults } => {
                app::set_subtitle_defaults(&self.services, defaults)
            }
            Call::SetAutoSkip { intro, outro } => app::set_auto_skip(&self.services, intro, outro),
            Call::ScanLanguages => Ok(started(languages::start_scan(&self.services))),
            Call::GetLanguages => languages::read(&self.services),
            Call::SetProviderOrder { order } => app::set_provider_order(&self.services, order),
            Call::GetStats {
                year,
                utc_offset,
                month_starts,
            } => stats::get_call(&self.services, year, utc_offset, &month_starts),
            Call::ScheduleAgent => agent::available_call(),
            Call::AskScheduleAgent { series } => agent::start(self, series).map(started),
            Call::CheckPhoneUpdate { current, nightly } => {
                update::phone_call(&self.services, &current, nightly)
            }
            Call::NoteUsage { page } => usage::note(self, &page),
            Call::GetUsage => usage::get(self),
            Call::ExportUsage { path, text } => usage::export(self, &path, text),
            Call::ClearUsage => usage::clear(self),
            Call::SendUsage { text } => usage::send(self, text),

            // Library: sources, scans, the library's reads and its files
            Call::ListSources => scan::list_sources_call(&self.library),
            Call::AddSource { path } => scan::add_source(&self.library, &path),
            Call::RemoveSource { source } => scan::remove_source(&self.library, source),
            Call::MoveSource { source, path } => scan::move_source(&self.library, source, &path),
            Call::ForgetSeries { series } => scan::forget_series(&self.services, series),
            Call::Scan { source } => scan::scan(&self.library, source),
            Call::RescanSeries { series } => scan::rescan_series(&self.library, series),
            Call::DeleteEpisodes {
                series,
                files,
                stop_following,
                stop_downloading,
            } => delete::delete_episodes(
                &self.library,
                series,
                files,
                stop_following,
                stop_downloading,
            ),
            Call::DeleteWatched { finished_shows } => {
                delete::delete_watched(&self.library, finished_shows)
            }
            Call::FixFiles { series, fixes } => fixes::fix_files(&self.library, series, fixes),
            Call::ReportFix { series, files, app } => {
                report::report_fix(&self.services, series, files, app)
            }
            Call::TriageAgent => report::triage_agent(),
            // `reveal_hidden` is the shell's tab visibility, not a filter:
            // the Hidden tab always lists what it holds.
            Call::ListSeries {
                tab,
                query,
                sort,
                direction,
                reveal_hidden: _,
            } => reads::list_series(&self.library, tab, &query, sort, direction),
            Call::ListAiring { offset, limit } => reads::list_airing(&self.library, offset, limit),
            Call::ListLibrary {
                tab,
                query,
                sort,
                direction,
                reveal_hidden: _,
            } => reads::list_library(&self.library, tab, &query, sort, direction),
            Call::ListFeed { sort } => feed::list_call(&self.services, sort),
            Call::GetSeries { series } => self.series(series, frames::Reach::Continue, here),
            Call::GetSeriesPage { series } => self.series(series, frames::Reach::Page, here),
            Call::SetHidden { series, hidden } => reads::set_hidden(&self.services, series, hidden),
            Call::SetSeriesLogo { series, logo } => {
                reads::set_series_logo(&self.services, series, logo)
            }
            Call::ActOnSeries { series, action } => act::act_on_series(self, series, action),
            Call::ParseSchedule { text } => Ok(schedule::parse_call(&text)),
            Call::SetScheduleNotes {
                series,
                season,
                notes,
            } => schedule::set_notes(&self.services, series, season, notes),
            Call::SetEpisodeCount { series, count } => {
                reads::set_episode_count(&self.services, series, count)
            }
            Call::ListMetadata {
                filter,
                query,
                reveal_hidden,
            } => reads::list_metadata(&self.services, filter, &query, reveal_hidden),
            Call::Lookup { path } => reads::lookup(&self.services, &path),

            // Net: the image cache
            Call::GetStorage => images::storage_call(&self.net),
            Call::GetFanartKey => logos::key_call(&self.metadata),
            Call::SetFanartKey { key } => logos::set_key_call(&self.metadata, &key),
            Call::ClearImages => Ok(started(images::start_clear(&self.net))),

            // Metadata: matching, airing, Airing now, Recommended, franchises
            Call::GetMatchProviders => Ok(Reply::MatchProviders {
                providers: apply::match_providers(&self.metadata),
            }),
            Call::SearchProvider {
                provider,
                query,
                limit,
            } => apply::search(&self.metadata, provider, &query, limit).map(started),
            Call::ResolveLink { url } => apply::resolve_link(&self.metadata, &url).map(started),
            Call::ApplyMatch { series, target } => {
                apply::apply_match(&self.metadata, series, target).map(started)
            }
            Call::RefreshSeries { series } => {
                apply::refresh_series(&self.metadata, series).map(started)
            }
            Call::RefreshAll => Ok(started(apply::refresh_all(&self.metadata))),
            Call::AutoMatch => Ok(started(automatch::start(&self.metadata))),
            Call::RefreshAiring { series } => {
                airing::start_refresh(&self.metadata, series).map(started)
            }
            Call::ClearMatch { series } => automatch::clear_match(&self.metadata, series),
            Call::ListAiringNow { season } => airing_now::list_call(&self.metadata, season),
            Call::RefreshAiringNow { season, force } => {
                airing_now::refresh_call(&self.metadata, season, force)
            }
            Call::SetNotInterested {
                anilist_id,
                not_interested,
            } => airing_now::set_not_interested(&self.services, anilist_id, not_interested),
            Call::ListNotInterested => airing_now::list_not_interested(&self.services),
            Call::PruneNotInterested => airing_now::prune_and_list(&self.services),
            Call::PlanToWatch { anilist_id } => {
                plan_to_watch::plan_to_watch(&self.trackers, anilist_id)
            }
            Call::ListRecommended { scope } => recommended::list_call(&self.services, scope),
            Call::RefreshRecommended { force } => recommended::refresh_call(&self.metadata, force),
            Call::GetShowPage { anilist_id } => {
                recommended::page::get_call(&self.metadata, anilist_id)
            }
            Call::GetFranchiseGraph { series } => franchise::graph_call(&self.metadata, series),

            // Trackers: accounts, list writes, Watching and the list moves
            Call::GetTrackers => {
                accounts::state(&self.services).map(|state| Reply::Trackers { state })
            }
            Call::SetTrackerCredentials {
                tracker,
                client_id,
                client_secret,
            } => accounts::set_credentials(
                &self.services,
                tracker,
                &client_id,
                client_secret.as_deref(),
            ),
            Call::ConnectTracker { tracker } => {
                oauth::connect(&self.trackers, tracker).map(started)
            }
            Call::DisconnectTracker { tracker } => accounts::disconnect(&self.services, tracker),
            Call::HandOverTracker { .. } => self.hand_over(crate::profiles::OWNER, call),
            Call::SetMainTracker { tracker } => accounts::set_main(&self.services, tracker),
            Call::GetTrackerNotice => accounts::notice(&self.services),
            Call::DismissTrackerNotice => accounts::dismiss_notice(&self.services),
            Call::MarkEpisode { series, episode } => {
                let marked = writes::mark(&self.trackers, series, episode);
                // With no tracker here, the owner's computers holding the show mark it on
                // theirs (#1919). One that wrote here is the same account, written once.
                if let Err(CoreError::NotConnected { .. }) = &marked
                    && crate::host::libraries::marked_here(&self.host, series, episode) > 0
                {
                    return Ok(Reply::Ok);
                }
                marked.map(started)
            }
            Call::SetProgress {
                series,
                progress,
                season,
            } => writes::set_progress(&self.trackers, series, progress, season).map(started_or_ok),
            Call::SetScore { series, score } => {
                writes::set_score(&self.trackers, series, score).map(started_or_ok)
            }
            Call::SetListStatus { series, status } => {
                writes::set_list_status(&self.trackers, series, status).map(started_or_ok)
            }
            Call::StartRewatch {
                series,
                episode,
                season,
            } => writes::start_rewatch(&self.trackers, series, episode, season).map(started_or_ok),
            Call::StopRewatch { series } => {
                writes::stop_rewatch(&self.trackers, series).map(started_or_ok)
            }
            Call::SetSeriesNotes { series, notes } => {
                writes::set_notes(&self.trackers, series, &notes).map(started)
            }
            Call::SetShowListStatus { anilist_id, status } => {
                writes::set_show_list_status(&self.trackers, anilist_id, status).map(started_or_ok)
            }
            Call::SetShowScore { anilist_id, score } => {
                writes::set_show_score(&self.trackers, anilist_id, score).map(started_or_ok)
            }
            Call::PreviewListMove { tracker } => move_up::preview_call(&self.services, tracker),
            Call::MoveLists { tracker, series } => {
                move_up::start(&self.trackers, tracker, series).map(started)
            }
            Call::RefreshProgress { tracker } => Ok(started(cache::start_refresh(
                &self.trackers,
                tracker,
                false,
            ))),
            Call::ListWatching => watching::list_call(&self.services),
            Call::ListPlanning => watching::planning_call(&self.services),
            Call::RefreshWatching { force } => watching::refresh_call(&self.trackers, force),

            // Downloads: the status is a read off the state, the rest are
            // jobs over the engine or the torrent client, except the list reads
            // the page polls, which answer through events
            Call::GetDownloads => {
                downloads::status(&self.downloads).map(|status| Reply::Downloads { status })
            }
            Call::ConnectDownloads => downloads::connect(&self.downloads).map(started),
            Call::SearchReleases { query, endpoint } => {
                downloads::search(&self.downloads, query, endpoint).map(started)
            }
            Call::RefineReleases {
                query,
                endpoint,
                items,
                op,
            } => downloads::refine(&self.downloads, query, endpoint, items, op).map(started),
            Call::PreviewSubscription {
                query,
                endpoint,
                items,
            } => downloads::preview(&self.downloads, query, endpoint, items).map(started),
            Call::Subscribe {
                query,
                endpoint,
                items,
                name,
                wire_query,
                series,
                to,
            } if host::targets::first_host(&to).is_some() => host::targets::subscribe(
                &self.host, query, endpoint, items, name, wire_query, series, to,
            )
            .map(started),
            Call::Subscribe {
                query,
                endpoint,
                items,
                name,
                wire_query,
                series,
                to: _,
            } => downloads::subscribe(
                &self.downloads,
                query,
                endpoint,
                items,
                name,
                wire_query,
                series,
            )
            .map(started),
            Call::DownloadReleases { items, name } => {
                downloads::download(&self.downloads, items, name).map(started)
            }
            Call::DownloadReleasesWith {
                items,
                name,
                options,
            } if host::targets::first_host(&options.to).is_some() => {
                host::targets::download(&self.host, items, name, options).map(started)
            }
            Call::DownloadReleasesWith {
                items,
                name,
                mut options,
            } => {
                options.to.clear();
                downloads::download_with(&self.downloads, items, name, options).map(started)
            }
            Call::DownloadMovie {
                link,
                needs_video,
                provider,
                to,
            } if host::targets::first_host(&to).is_some() => {
                host::targets::movie(&self.host, link, needs_video, provider, &to).map(started)
            }
            Call::DownloadMovie {
                link,
                needs_video,
                provider,
                ..
            } => downloads::movie(&self.downloads, link, needs_video, provider).map(started),
            Call::ReadMagnet { link } => Ok(Reply::Magnet {
                magnet: downloads::read_magnet(&link),
            }),
            Call::ListSubscriptionRules => downloads::list_rules(&self.downloads),
            Call::ListTorrents => downloads::list_torrents(&self.downloads),
            Call::ReadFeed { url, tag } => downloads::read_feed(&self.services, url, tag),
            Call::ReadRule { name } => downloads::read_rule(&self.downloads, name),
            Call::RepairSubscription { name } => {
                downloads::repair_subscription(&self.downloads, name).map(started)
            }
            Call::RemoveShow {
                title,
                rule,
                hashes,
                torrents,
                files,
                series,
            } => downloads::remove_show(
                &self.downloads,
                title,
                rule,
                hashes,
                torrents,
                files,
                series,
            )
            .map(started),
            Call::KeepSubscription {
                title,
                keep,
                others,
            } => downloads::keep_subscription(&self.downloads, title, keep, others).map(started),
            Call::ControlTorrents { hashes, action } => {
                downloads::control(&self.downloads, hashes, action).map(started)
            }
            Call::SetRoll {
                id,
                ahead,
                on,
                delete_watched,
            } => downloads::rolling::set(&self.downloads, id, ahead, on, delete_watched),
            Call::RollMore { id, count } => {
                downloads::rolling::roll_more(&self.downloads, id, count)
            }
            Call::GetRollingSettings => downloads::rolling::settings_call(&self.services),
            Call::SetRollingSettings { rolling } => {
                downloads::rolling::set_settings(&self.services, rolling)
            }
            Call::SetDownloadSettings {
                settings,
                torrent_password,
            } => downloads::set_settings(&self.downloads, settings, torrent_password.as_deref()),
            Call::UseTorrentClient { id } => downloads::use_client(&self.downloads, id),
            Call::SetSaveFolder { folder } => downloads::set_save_folder(&self.downloads, folder),
            Call::TestTorrentClient => downloads::test_torrent_client(&self.downloads).map(started),
            Call::CheckEndpoints => downloads::check_endpoints(&self.downloads).map(started),
            Call::StartEndpoint { name } => {
                downloads::start_endpoint(&self.downloads, name).map(started)
            }
            Call::InspectRelease { link } => downloads::inspect_release(&self.services, link),

            // Releases: endpoint repos and the endpoints installed from them
            Call::ListRepoEndpoints => {
                repos::catalog(&self.releases).map(|catalog| Reply::EndpointCatalog { catalog })
            }
            Call::AddEndpointRepo { url } => repos::add_repo(&self.releases, url),
            Call::TrustEndpointRepo { url, key } => repos::trust_repo(&self.releases, url, key),
            Call::AttachEndpointRepo { url } => repos::attach_repo(&self.releases, url),
            Call::RemoveEndpointRepo { url } => repos::remove_repo(&self.releases, url),
            Call::RefreshEndpointRepos => repos::refresh(&self.releases),
            Call::InstallEndpoint {
                repo,
                id,
                credentials,
            } => repos::install(&self.releases, repo, id, credentials),
            Call::UpdateEndpoint {
                install,
                credentials,
            } => repos::update(&self.releases, install, credentials),
            Call::RemoveEndpoint { install } => repos::remove(&self.releases, install),
            Call::SetEndpointCredentials {
                install,
                credentials,
            } => repos::set_credentials(&self.releases, install, credentials),
            Call::SetEndpointEnabled { install, enabled } => {
                repos::set_enabled(&self.releases, install, enabled)
            }
            Call::SetEndpointSeeds { install, seeds } => {
                let reply = repos::set_seeds(&self.releases, install, seeds)?;
                downloads::source_seeds_changed(&self.downloads);
                Ok(reply)
            }
            Call::AddCustomEndpoint {
                name,
                url,
                credentials,
            } => repos::add_custom(&self.releases, name, url, credentials),
            Call::EditCustomEndpoint { install, name, url } => {
                repos::edit_custom(&self.releases, install, name, url)
            }

            // Downloads on the phone: its own sources and torrent engine
            Call::PhoneSources => phone::sources_call(&self.services),
            Call::SetPhoneSources { sources } => phone::set_sources(&self.services, sources),
            Call::PhoneSearchSources => phone::search_sources_call(&self.services),
            Call::PhoneSearch {
                query,
                endpoint,
                fallback,
            } => phone::search(&self.services, query, endpoint, fallback),
            Call::PhoneFindShows { query, limit } => {
                phone::find_shows(&self.downloads, query, limit)
            }
            Call::PhoneRefine {
                query,
                endpoint,
                items,
                op,
            } => phone::refine(&self.services, query, endpoint, items, op),
            Call::PhoneDownload {
                items,
                name,
                limit_bytes,
                rolling,
            } => phone::download(&self.downloads, items, name, limit_bytes, rolling),
            Call::PhoneSubscribe {
                query,
                endpoint,
                items,
                name,
            } => phone::subscribe(&self.downloads, query, endpoint, items, name),
            Call::PhoneRules => phone::rules(&self.downloads),
            Call::PhoneUnsubscribe { names, files } => {
                let gone = if files {
                    phone::rule_paths(&self.downloads, &names)
                } else {
                    Vec::new()
                };
                let reply = phone::unsubscribe(&self.downloads, names, files);
                self.rescan_removed(gone);
                reply
            }
            Call::PhoneTorrents => phone::torrents(&self.downloads),
            Call::PhoneNetCheck => phone::check::run_call(&self.downloads),
            Call::PhoneControl { hashes, action } => {
                let gone = if action == PhoneAction::Remove {
                    phone::torrent_paths(&self.downloads, &hashes)
                } else {
                    Vec::new()
                };
                let reply = phone::control(&self.downloads, hashes, action);
                self.rescan_removed(gone);
                reply
            }
            Call::SetPhoneHeld { held } => phone::set_held(&self.downloads, held),

            // Host: the tailnet host, export and import
            Call::GetHost => host::status_call(&self.host),
            Call::LookAtHosts => {
                host::libraries::read(&self.host, false);
                Ok(Reply::Ok)
            }
            // The computers added by hand, and which libraries are shown (#2353)
            Call::ListComputers => Ok(self.computers()),
            Call::AddComputer { address } => {
                self.add_computer(&address)?;
                self.services.bus.debug(
                    Stage::Library,
                    "a computer was added",
                    EventBody::LibrariesChanged,
                );
                Ok(self.computers())
            }
            Call::ForgetComputer { address } => {
                self.forget_computer(&address)?;
                Ok(self.computers())
            }
            Call::TestComputer { address } => host::computers::test(&self.host, &address),
            Call::PairComputer { address, name } => {
                let name = match name.trim() {
                    "" => crate::foundation::machine::hostname(),
                    name => name.to_string(),
                };
                let offer = self.pair_computer(&address, &name)?;
                Ok(Reply::ComputerPairing {
                    offer: PairOffer {
                        code: offer.code,
                        host: offer.host,
                        lasts: offer.lasts,
                    },
                })
            }
            Call::TrustComputer { trust } => Ok(Reply::ComputerPaired {
                paired: self.trust_computer(trust)?.is_some(),
            }),
            Call::RetryComputers => {
                self.read_hosts_now();
                Ok(Reply::Ok)
            }
            Call::SetShownLibraries { here, computers } => {
                host::computers::set_shown(&self.host, here, &computers)
            }
            Call::ListTargets => Ok(Reply::Targets {
                hosts: host::targets::list(&self.host),
            }),
            Call::TargetHas {
                to,
                series,
                anilist,
                names,
            } => Ok(host::targets::holds(
                &self.host, &to, series, anilist, &names,
            )),
            Call::ListTargetTorrents { to } => Ok(host::targets::torrents(&self.host, to)),
            Call::SendToHost { file, to, copy } => {
                host::send::start(&self.host, file, to, copy).map(started)
            }
            Call::ListTailnetDevices => host::devices_call(&self.host),
            Call::SetTailnetDeviceTrust { device, trusted } => {
                host::set_device_trust(&self.host, device, trusted)
            }
            Call::SetTailnetOwner { user } => host::set_tailnet_owner(&self.host, user),
            Call::ListPairedDevices => host::paired_call(&self.host),
            Call::UnpairDevice { key } => host::unpair_call(&self.host, &key),
            Call::GetPairRequest => host::pair_request_call(&self.host),
            Call::AnswerPairRequest { id, trust } => host::answer_pair_call(&self.host, id, trust),
            Call::ListProfiles => crate::profile_list::list(self),
            Call::Export { path, private } => Ok(started(transfer::export::start(
                &self.services,
                path,
                private,
            ))),
            Call::Import { path } => transfer::import::start(&self.host, &path).map(started),

            // Playback: the player's session, Discord, casting and rooms
            Call::OpenPlayback { file } => session::open_call(&self.playback, file),
            Call::ReportChapters {
                session,
                chapters,
                duration,
            } => skip::start(&self.playback, session, chapters, duration).map(started),
            Call::Tick {
                session,
                position,
                paused,
            } => session::tick(&self.playback, session, position, paused).map(|()| Reply::Ok),
            Call::ClosePlayback {
                session,
                position,
                reason,
            } => session::close(&self.playback, session, position, reason).map(|()| Reply::Ok),
            Call::SetTrackChoice {
                series,
                audio,
                subtitle,
            } => session::set_track_choice(&self.services, series, audio, subtitle),
            Call::GetPresence => presence::status_call(&self.playback),
            Call::DiscordAnswer { user_id, allow } => {
                presence::join::answer_call(&self.playback, user_id, allow)
            }
            Call::DiscordBlocked => presence::join::blocked_call(&self.playback),
            Call::DiscordUnblock { user_id } => {
                presence::join::unblock_call(&self.playback, user_id)
            }
            Call::DiscordSetRoomOpen { open } => {
                presence::join::set_open_call(&self.playback, open)
            }
            Call::DiscordListen => presence::join::listen_call(&self.playback),
            Call::DiscordTakeJoin => presence::join::take_join_call(&self.playback),
            c @ (Call::CastDevices
            | Call::CastStart { .. }
            | Call::CastStartStream { .. }
            | Call::CastPlay
            | Call::CastPause
            | Call::CastSeek { .. }
            | Call::CastStop
            | Call::CastStatus
            | Call::CastConnect { .. }
            | Call::CastEpisode { .. }
            | Call::CastAudio { .. }
            | Call::CastSubtitles { .. }
            | Call::CastVolume { .. }
            | Call::CastMute { .. }
            | Call::GetCastLink) => cast::call(&self.playback, c),
            c @ (Call::RoomCreate { .. }
            | Call::RoomJoin { .. }
            | Call::RoomAttach { .. }
            | Call::RoomCommand { .. }
            | Call::RoomSetOffset { .. }
            | Call::RoomDetach
            | Call::RoomResync
            | Call::RoomSetControl { .. }
            | Call::RoomLeave
            | Call::RoomStatus
            | Call::RoomGetMedia { .. }
            | Call::RoomGetMore { .. }
            | Call::RoomStart { .. }
            | Call::RoomKick { .. }) => room::call(&self.rooms, c),
        }
    }
}

#[uniffi::export]
impl Core {
    /// Keeps the whole-library load for the rest of its state generation
    /// (at most 30 seconds), so reads in one beat share one snapshot. For a
    /// shell whose every write goes through calls; off by default.
    pub fn set_snapshot_cache(&self, on: bool) {
        self.library.snapshot_cache.store(on, Ordering::Relaxed);
        if !on {
            *recover(&self.library.kept_load) = None;
        }
    }

    /// Reads other Anibeams' libraries on the tailnet and shows them beside this one
    /// (#1778), or stops and forgets them. A shell that shows the library turns it on at
    /// start; a core nobody turns it on for never asks the tailnet.
    pub fn set_host_libraries(&self, on: bool) {
        self.host.libraries.set_on(on);
        if on && self.started.load(Ordering::SeqCst) {
            crate::host::libraries::read(&self.host, true);
        }
    }

    /// The state generation (`EventBus::generation`): a shell may keep a
    /// read for as long as this has not moved.
    pub fn generation(&self) -> u64 {
        self.services.bus.generation()
    }

    pub fn subscribe(&self, listener: Arc<dyn EventListener>) -> Arc<Subscription> {
        Subscription::new(self.services.bus.clone(), listener)
    }

    /// Stops the watcher, cancels every job, checkpoints and closes the
    /// store. Idempotent: a second call does nothing.
    pub fn shutdown(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        // First: the debouncer's thread dispatches into the library, so it
        // has to be gone before the runtime and the store are.
        self.library.stop_watcher();
        // A launch whose scan never finished has no list left to run.
        launch::take(&self.launch);
        crate::calendar::stop(&self.metadata);
        crate::aired::stop(&self.metadata);
        self.host.stop();
        // Discord drops the activity when the socket closes anyway; this
        // clears it first and ends the worker.
        crate::presence::shutdown(&self.playback);
        // The TV goes back to its own screen: nothing would feed it any more.
        cast::shutdown(&self.playback);
        // A room says goodbye, so the others see this member leave at once.
        crate::room::shutdown(&self.rooms);
        self.services.jobs.cancel_all();
        // What the usage log counted since its last save
        self.usage.flush();
        // Taken out of the mutex and dropped by this `let` before the
        // blocking shutdown call, rather than matched straight off the
        // lock expression: `if let Some(x) = recover(&mutex).take()`
        // keeps the guard alive for the whole `if let` body, which would
        // hold this lock for as long as the wait below.
        let runtime = recover(&self.runtime).take();
        self.services.close(runtime);
    }
}

/// What the host below asks of the front door (#854): the phone's calls,
/// answered as the profile that sent them, and a session's skip windows.
impl host::Front for Core {
    fn answer(&self, profile: u64, call: Call) -> Result<Reply, CoreError> {
        self.call_as(profile, call)
    }

    fn skip_windows(&self, session: u64) -> Result<Vec<SkipWindow>, CoreError> {
        session::windows_of(&self.playback, session)
    }

    fn is_open(&self, profile: u64, file: u64) -> bool {
        self.playback.sessions.has_open(profile, file)
    }
}

/// What a cast asks of the front door: the player's calls for the episode it plays, which may
/// be one another computer holds.
impl crate::playback::Front for Core {
    fn call(&self, call: Call) -> Result<Reply, CoreError> {
        let elsewhere = self.elsewhere.get().and_then(|answer| answer(&call));
        elsewhere.unwrap_or_else(|| Core::call(self, call))
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // A team can outlive the core in a task that still holds it. The
        // watcher went quiet when its `Weak<Core>` stopped upgrading; now
        // that it holds the library, the core stops it on the way out.
        self.closed.store(true, Ordering::SeqCst);
        self.library.stop_watcher();
        // A plain drop of a `Runtime` from inside a runtime context panics,
        // and a shell that forgets to call `shutdown` should still exit
        // cleanly; hand any runtime still present to the background path
        // instead. Taken out of the mutex before that call, for the same
        // reason `shutdown` above does.
        let runtime = recover(&self.runtime).take();
        if let Some(runtime) = runtime {
            runtime.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{Collector, Signal};

    /// A tracker list read again refits Recommended once a fit exists: the
    /// trackers say so on the bus rather than calling here, and the refit has
    /// started by the time `signal` returns (#854). Before the first fit it
    /// waits for Home to ask.
    #[test]
    fn a_tracker_refresh_refits_a_fit_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::CorePaths::under(dir.path());
        let core = Core::open_with_http_and_secrets(
            paths.clone(),
            crate::net::FakeHttp::new(),
            crate::foundation::secrets::Secrets::file_only(paths.secrets_path()),
        )
        .unwrap();
        core.use_own_qbittorrent(None);
        let c = Arc::new(Collector::default());
        core.services.bus.subscribe(c.clone());
        let refits = |c: &Collector| {
            c.bodies()
                .iter()
                .filter(|b| {
                    matches!(
                        b,
                        EventBody::JobStarted {
                            kind: JobKind::RefreshRecommended
                        }
                    )
                })
                .count()
        };
        core.services.bus.signal(Signal::TrackersChanged);
        assert_eq!(refits(&c), 0);
        core.services
            .store
            .write(|c| {
                c.execute(
                    "INSERT INTO rec_state (id, fitted_at, state) VALUES (1, 1, 'Ready')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        core.services.bus.signal(Signal::TrackersChanged);
        assert_eq!(refits(&c), 1);
        core.shutdown();
    }

    #[test]
    fn a_start_line_from_before_the_rename_still_gives_its_version() {
        assert_eq!(ready_version("Anibeam core 2.5.0 ready"), Some("2.5.0"));
        let old = format!("Ani{}eam core 2.4.0 ready", 'B');
        assert_eq!(ready_version(&old), Some("2.4.0"));
        assert_eq!(ready_version("Anibeam core 2.5.0"), None);
        assert_eq!(ready_version("core 2.5.0 ready"), None);
    }
}
