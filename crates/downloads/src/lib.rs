//! The downloads domain: searching release feeds, narrowing a result set,
//! subscribing and downloading through anirss, and watching what the
//! torrent client is doing. anirss is the tool that owns every rule about
//! feeds and qBittorrent; this crate is its client, and the torrent
//! client's for what anirss leaves out (live transfer, stop, start,
//! delete). The search, a refine step, subscribing and adding torrents may
//! run on the core's own port of anirss instead, as the settings' `engine`
//! picks (`backend`), which writes rules and torrents to qBittorrent itself
//! (`native`).
//!
//! The core runs anirss as a sidecar by default (`anirss --serve` on a
//! port and token it picked), started on first use rather than at launch,
//! and stopped with the core. A sidecar that dies is started again on the
//! next call. The state here is the connection's: the sidecar, the last
//! status read, the endpoints, the torrent client's session. Nothing about
//! a search: anirss keeps no search state and neither does the core; the
//! shell holds `{endpoint, query, items}` and its own history.
//!
//! The downloads team (#854) is this crate, with the phone's own sources and
//! torrent engine in `phone`, behind the `phone` feature. It sits above the
//! trackers and the releases and names no team above it. The core hands it on
//! as `anibeam_core::downloads` and `anibeam_core::phone`.

pub mod anirss;
pub mod backend;
pub mod contents;
pub mod feed;
pub mod home;
pub mod jackett;
pub mod kept;
pub mod link;
pub mod managed;
pub mod native;
pub mod origins;
pub mod paths;
pub mod phone;
pub mod prune;
pub mod qbt;
pub mod query;
pub mod replace;
pub mod rewire;
pub mod rolling;
pub mod seed;
pub mod settings;
#[cfg(test)]
pub(crate) mod testing;
pub mod watch;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_library::trash;
use anibeam_net::{Http, HttpRequest};
use anibeam_releases::{AnirssView, EndpointSync, facts};
use anibeam_trackers::accounts::with_secrets;
use anirss::{AnirssClient, Sidecar, SpawnFailure};
use backend::{DownloadsBackend, Reader};
use home::AnirssHome;
use qbt::QbtClient;

/// The downloads team (#854): the anirss sidecar, the torrent client's
/// session and the last status read, the phone's own engine, and the rules
/// that follow a show. Nothing starts until a downloads call asks.
pub struct Downloads {
    pub(crate) services: Arc<Services>,
    pub(crate) net: Arc<anibeam_net::Net>,
    /// The phone's own sources and torrent engine (`Phone*` calls).
    #[cfg_attr(not(feature = "phone"), allow(dead_code))]
    pub(crate) phone: crate::phone::Phone,
    state: Mutex<State>,
    /// One sidecar start at a time: two jobs that both find it down must
    /// not each spawn one.
    connecting: tokio::sync::Mutex<()>,
    /// The same for settling the torrent client and starting Anibeam's own.
    torrent_setup: tokio::sync::Mutex<()>,
    /// One rule written or removed at a time on the core's own engine:
    /// picking a free rule name is check-then-act.
    rules: tokio::sync::Mutex<()>,
    /// One subscription made at a time, from naming its rule to retiring the rules it
    /// replaces, so two follows of one show never remove each other's new rule (#1486).
    follows: tokio::sync::Mutex<()>,
    /// Set by a shell that runs against a copy of the library but the
    /// owner's real anirss (a drive script, a screenshot, a sandbox root):
    /// finished feeds are never pruned there.
    unattended_off: AtomicBool,
    /// Set only by a test: a sandboxed core settles on a qBittorrent it finds
    /// answering, as an installed one does.
    sandbox_finds_clients: AtomicBool,
    /// Set only by a test: `Some` pins where the qbittorrent-nox Anibeam's own
    /// client runs comes from, in place of what `managed::own` finds. Anibeam's
    /// own outlives the app by design, so a test that found the real one on the
    /// PATH left it running for good (#1489); one that fetched it would download it.
    own_binary: Mutex<Option<managed::Own>>,
    /// The jobs a person watches while Anibeam's own client is set up, the connect and the
    /// test: a fetch of its qbittorrent-nox reports its progress through them (#1726).
    setup_watchers: Mutex<Vec<Arc<JobCtx>>>,
}

#[derive(Default)]
struct State {
    sidecar: Option<Sidecar>,
    anirss: AnirssStatus,
    /// The features the running anirss lists in `/health`, read with its version.
    anirss_features: Vec<String>,
    /// Whether the endpoints installed from repos go into that anirss, read with it.
    endpoint_sync: EndpointSync,
    torrent: TorrentClientStatus,
    endpoints: Vec<SearchEndpoint>,
    /// A sidecar started and marked Ready whose endpoints no read has kept yet: the next
    /// call through `ensure_client` reads them, and keeps trying until one read is kept
    /// (#1433).
    endpoints_unread: bool,
    /// The torrent client with its session, built from the settings on
    /// first use and dropped when they change or a test is asked for.
    qbt: Option<Arc<QbtClient>>,
    /// Bumped by every settings change. A sidecar or a session built from
    /// settings read before the bump belongs to the old client and is
    /// thrown away rather than kept.
    generation: u64,
    /// The episodes an unfinished torrent is still writing, by series, with
    /// how far each is (0 to 1), as of the last torrent read: on disk is not
    /// in the library until the torrent is done with them (`overlay`).
    downloading: HashMap<u64, Downloading>,
    /// The films among the series of `downloading`: a film's download is its one entry,
    /// whatever number its file reads as (#1500).
    films: std::collections::HashSet<u64>,
    /// The files an unfinished torrent is still writing, by `path_key`: what
    /// Play refuses. An episode can be downloading while an older, whole
    /// file of it (one being replaced) stays playable.
    writing: std::collections::HashSet<std::path::PathBuf>,
    /// The files the client said were whole outside a torrent read (`written`), and
    /// when: a read that began before that still lists them as writing, and must not
    /// put them back in `writing` (#1640).
    written: HashMap<std::path::PathBuf, std::time::Instant>,
    /// What each series' downloads looked like when its last `SeriesChanged`
    /// went out, and when: a progress tick only goes out again after
    /// `PROGRESS_EVERY`, a change of which episodes are downloading at once.
    announced: HashMap<u64, (std::time::Instant, BTreeMap<u32, u8>)>,
    /// A re-read of the torrents is already waiting its turn: while anything
    /// downloads the core looks again every `REREAD_EVERY` by itself, so
    /// the pages that show progress need no poll of their own.
    rereading: bool,
    /// When the torrents were last read, so a library read can ask for a
    /// fresh look without asking on every read.
    torrents_at: Option<std::time::Instant>,
}

impl Downloads {
    pub fn new(services: Arc<Services>, net: Arc<anibeam_net::Net>) -> Self {
        Downloads {
            services,
            net,
            phone: crate::phone::Phone::default(),
            state: Mutex::new(State::default()),
            connecting: tokio::sync::Mutex::new(()),
            torrent_setup: tokio::sync::Mutex::new(()),
            rules: tokio::sync::Mutex::new(()),
            follows: tokio::sync::Mutex::new(()),
            unattended_off: AtomicBool::new(false),
            sandbox_finds_clients: AtomicBool::new(false),
            own_binary: Mutex::new(None),
            setup_watchers: Mutex::new(Vec::new()),
        }
    }
}

impl Downloads {
    fn state(&self) -> MutexGuard<'_, State> {
        recover(&self.state)
    }

    pub fn disable_unattended(&self) {
        self.unattended_off.store(true, Ordering::Relaxed);
    }

    pub fn let_sandbox_find_clients(&self) {
        self.sandbox_finds_clients.store(true, Ordering::Relaxed);
    }

    /// Pins the qbittorrent-nox Anibeam's own client runs to `binary`, or to
    /// none, in place of the one on the PATH or the one it would fetch. Tests only.
    pub fn use_own_qbittorrent(&self, binary: Option<std::path::PathBuf>) {
        *recover(&self.own_binary) = Some(match binary {
            Some(path) => managed::Own::At(path),
            None => managed::Own::Missing,
        });
    }

    /// Has Anibeam's own client fetch `pin` when it is first needed, whatever this
    /// system has. Tests only, with a pin on a fake server.
    #[cfg(all(test, unix))]
    pub(crate) fn fetch_own_qbittorrent(&self, pin: managed::fetch::Pin) {
        *recover(&self.own_binary) = Some(managed::Own::Fetch(pin));
    }

    /// Where the qbittorrent-nox to run as Anibeam's own comes from: what a test
    /// pinned, else what `managed::own` finds.
    fn own_qbittorrent(&self) -> managed::Own {
        match recover(&self.own_binary).clone() {
            Some(pinned) => pinned,
            None => managed::own(std::path::Path::new(&self.services.paths.data_dir)),
        }
    }

    /// Whether Anibeam can run a client of its own: one on disk, or one to fetch.
    fn can_run_own(&self) -> bool {
        self.own_qbittorrent() != managed::Own::Missing
    }

    /// Has `job` hear the progress of a fetch of Anibeam's own qbittorrent-nox while the
    /// guard lives.
    fn watch_setup(&self, job: &Arc<JobCtx>) -> SetupWatch<'_> {
        recover(&self.setup_watchers).push(job.clone());
        SetupWatch {
            downloads: self,
            job: job.id,
        }
    }

    /// Tells every job watching the setup how far the fetch is.
    fn setup_progress(&self, done: u64, total: u64) {
        let mb = |bytes: u64| (bytes / 1_000_000).to_string();
        let label = anibeam_contract::i18n::tr(
            "core-downloads-own-client-fetching",
            &[("done", mb(done).into()), ("total", mb(total).into())],
        );
        let watching = recover(&self.setup_watchers).clone();
        for job in watching {
            job.progress(done, Some(total), &label);
        }
    }

    pub(crate) fn unattended_allowed(&self) -> bool {
        !self.unattended_off.load(Ordering::Relaxed)
    }

    /// Kills the sidecar. `Core::shutdown` calls it; `kill_on_drop` is the
    /// backstop for a core dropped without one.
    pub fn stop(&self) {
        if let Some(mut sc) = self.state().sidecar.take() {
            sc.stop();
        }
    }
}

/// A job's hold on the progress of a setup (`Downloads::watch_setup`), let go when the job
/// body ends, however it ends.
struct SetupWatch<'a> {
    downloads: &'a Downloads,
    job: u64,
}

impl Drop for SetupWatch<'_> {
    fn drop(&mut self) {
        recover(&self.downloads.setup_watchers).retain(|j| j.id != self.job);
    }
}

// The reads ------------------------------------------------------------------

/// The status off the state as it stands: settings from the store, the
/// rest from the last connect. No network.
pub fn status(downloads: &Downloads) -> Result<DownloadsStatus, CoreError> {
    let secrets = downloads.services.secrets().clone();
    let home = AnirssHome::of(&downloads.services.paths);
    let settings = downloads
        .services
        .store
        .read(move |c| settings::load(c, &secrets, &home))?;
    Ok(assemble(downloads, settings))
}

/// `status` for a job: the keyring look goes to a blocking thread.
async fn status_async(downloads: &Downloads) -> Result<DownloadsStatus, CoreError> {
    let settings = load_settings(&downloads.services).await?;
    Ok(assemble(downloads, settings))
}

fn assemble(downloads: &Downloads, settings: DownloadSettings) -> DownloadsStatus {
    let save_folder = save_folder(&downloads.services, &settings);
    let st = downloads.state();
    let mut anirss = st.anirss.clone();
    anirss.config_path = settings::anirss_config_path(&downloads.services)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    DownloadsStatus {
        settings,
        anirss,
        torrent: st.torrent.clone(),
        endpoints: st.endpoints.clone(),
        save_folder,
    }
}

/// Where a new show goes, as the settings tab shows it. A store that cannot be read shows
/// the client's own folder rather than failing the whole status.
fn save_folder(services: &Services, s: &DownloadSettings) -> SaveFolder {
    let here = settings::files_here(s);
    match paths::planned(services, s, here) {
        Ok(p) => SaveFolder {
            path: p.save_base.unwrap_or_default(),
            from: p.from,
            here,
        },
        Err(e) => {
            tracing::warn!("save folder not read: {e}");
            SaveFolder {
                here,
                ..SaveFolder::default()
            }
        }
    }
}

async fn load_settings(services: &Services) -> Result<DownloadSettings, CoreError> {
    let mut s = settings::read(services)?;
    let mut keys = vec![settings::ANIRSS_TOKEN.to_string()];
    keys.extend(settings::active_password_key(&s));
    keys.extend(
        s.saved_clients
            .iter()
            .map(|c| settings::password_key(&c.id)),
    );
    let held = with_secrets(services, move |sec| {
        Ok(keys.into_iter().filter(|k| sec.has(k)).collect::<Vec<_>>())
    })
    .await?;
    settings::fill_secret_flags(&mut s, |key| held.iter().any(|h| h == key));
    Ok(s)
}

// The clients ----------------------------------------------------------------

/// An anirss client with what it was built from: the settings generation, and
/// whether it is Anibeam's own sidecar rather than a server the person runs. A
/// read writes into the state only while that generation is current (#523).
struct Reached {
    client: AnirssClient,
    generation: u64,
    own: bool,
}

/// The anirss client when one is already there: the remote server, or a
/// sidecar that is alive. Starts nothing.
async fn running_client(downloads: &Downloads) -> Result<Option<AnirssClient>, CoreError> {
    Ok(running(downloads).await?.map(|r| r.client))
}

/// [`running_client`], with what the client was built from.
async fn running(downloads: &Downloads) -> Result<Option<Reached>, CoreError> {
    let s = load_settings(&downloads.services).await?;
    if s.anirss_mode == AnirssMode::Remote {
        return reach(downloads).await.map(Some);
    }
    // The sidecar and the generation are read under one lock, and a save
    // drops the one and bumps the other under it too.
    let mut st = downloads.state();
    let generation = st.generation;
    let Some(sc) = st.sidecar.as_mut() else {
        return Ok(None);
    };
    Ok(sc.alive().then(|| Reached {
        client: AnirssClient::new(&sc.server(), &sc.token, downloads.services.http.clone()),
        generation,
        own: true,
    }))
}

/// The anirss client, starting the sidecar when that is the mode and it is
/// not up. The status in the state follows every step, so a shell that
/// reads `GetDownloads` after a failure sees why.
async fn ensure_client(downloads: &Downloads) -> Result<AnirssClient, CoreError> {
    let reached = reach(downloads).await?;
    if reached.own && downloads.state().endpoints_unread {
        read_unread(downloads, &reached).await;
    }
    Ok(reached.client)
}

/// A sidecar a search or another call started, not a connect: `reach` marked it Ready, so
/// its endpoints are read now and the shells told. Without this the status said Ready with
/// the list a failure had cleared, and the settings dotted Downloads for a search helper
/// whose own config has sources (#1433). Under the connect lock, so a start queued behind
/// it waits for the read; a read that fails is logged, leaves the call to go on, and the
/// next call tries again.
async fn read_unread(downloads: &Downloads, reached: &Reached) {
    let _one_at_a_time = downloads.connecting.lock().await;
    if !downloads.state().endpoints_unread {
        return;
    }
    match read_anirss(downloads, reached).await {
        Ok(Read::Kept) => {}
        Ok(Read::Dropped) => return,
        Err(e) => {
            tracing::warn!("could not read the endpoints of the anirss just started: {e}");
            return;
        }
    }
    if let Ok(status) = status_async(downloads).await {
        downloads.services.bus.debug(
            Stage::Downloads,
            "Search endpoints read from the anirss just started",
            EventBody::DownloadsStatusChanged { status },
        );
    }
}

/// [`ensure_client`], with what the client was built from.
async fn reach(downloads: &Downloads) -> Result<Reached, CoreError> {
    // Taken before the settings are read: a save writes them before it bumps
    // the generation, so settings read after this are never newer than it
    // says without the bump showing. The worst a race does is drop a read.
    let generation = downloads.state().generation;
    let s = load_settings(&downloads.services).await?;
    if s.anirss_mode == AnirssMode::Remote {
        let token = with_secrets(&downloads.services, |sec| {
            Ok(sec
                .get(settings::ANIRSS_TOKEN, None)?
                .map(|(v, _)| v)
                .unwrap_or_default())
        })
        .await?;
        {
            let mut st = downloads.state();
            if st.generation == generation {
                st.anirss.url = s.anirss_url.clone();
            }
        }
        return Ok(Reached {
            client: AnirssClient::new(&s.anirss_url, &token, downloads.services.http.clone()),
            generation,
            own: false,
        });
    }
    let one_at_a_time = downloads.connecting.lock().await;
    let generation = {
        let mut st = downloads.state();
        let generation = st.generation;
        if let Some(sc) = st.sidecar.as_mut() {
            if sc.alive() {
                return Ok(Reached {
                    client: AnirssClient::new(
                        &sc.server(),
                        &sc.token,
                        downloads.services.http.clone(),
                    ),
                    generation,
                    own: true,
                });
            }
            st.sidecar = None;
            st.anirss.state = AnirssState::Failed;
            st.anirss.message = anibeam_contract::i18n::tr("core-downloads-anirss-stopped", &[]);
        }
        st.anirss.state = AnirssState::Starting;
        st.anirss.message.clear();
        st.anirss.url.clear();
        st.generation
    };
    // anirss is pointed at the client the core uses, so that has to be
    // settled first. It still starts without one: the page then says why
    // the torrent half is down.
    let s = match ensure_torrent(downloads).await {
        Ok(settled) => settled,
        Err(_) => load_settings(&downloads.services).await?,
    };
    let (password, _) = resolve_password(&downloads.services, &s).await?;
    let command = anirss::sidecar_command(&s.anirss_command);
    let login = anirss::QbtLogin {
        url: &s.torrent_url,
        username: &s.torrent_username,
        password: password.as_deref(),
    };
    let home = AnirssHome::of(&downloads.services.paths);
    let mut sidecar = match Sidecar::spawn(&command, &login, &home) {
        Ok(sc) => sc,
        Err(SpawnFailure::Missing) => {
            let hint = anirss::install_hint();
            // The shell already says anirss is not installed; a command
            // the user typed in is worth naming, the default is not.
            let message = if s.anirss_command == "anirss" {
                anibeam_contract::i18n::tr(
                    "core-downloads-anirss-missing",
                    &[("install", hint.into())],
                )
            } else {
                anibeam_contract::i18n::tr(
                    "core-downloads-anirss-command-missing",
                    &[
                        ("command", s.anirss_command.as_str().into()),
                        ("install", hint.into()),
                    ],
                )
            };
            set_anirss_failure_at(downloads, generation, AnirssState::Missing, &message);
            return Err(CoreError::service(anirss::SERVICE, "missing", message));
        }
        Err(SpawnFailure::Io(e)) => {
            let message = anibeam_contract::i18n::tr(
                "core-downloads-anirss-start-failed",
                &[
                    ("command", s.anirss_command.as_str().into()),
                    ("error", e.into()),
                ],
            );
            set_anirss_failure_at(downloads, generation, AnirssState::Failed, &message);
            return Err(CoreError::service(anirss::SERVICE, "failed", message));
        }
    };
    let client = AnirssClient::new(
        &sidecar.server(),
        &sidecar.token,
        downloads.services.http.clone(),
    );
    match sidecar.wait_ready(&client).await {
        // One that serves but does not say it keeps each client's login apart
        // is not used: it would carry one client's login to another. Its
        // version is not the question; a fork or a checkout can say anything.
        Ok(health) if !health.has(anirss::SIDECAR_FEATURE) => {
            sidecar.stop();
            let message = anirss::lacks_feature_message(&health.version);
            set_anirss_failure_at(downloads, generation, AnirssState::Failed, &message);
            Err(CoreError::service(anirss::SERVICE, "failed", message))
        }
        Ok(health) => {
            let unattended = downloads.unattended_allowed();
            let kept = {
                let mut st = downloads.state();
                let current = st.generation == generation;
                if current {
                    st.anirss.state = AnirssState::Ready;
                    st.anirss.version = health.version;
                    st.anirss_features = health.features;
                    st.endpoint_sync = sync_of(true, unattended, current);
                    st.anirss.url = sidecar.server();
                    st.anirss.message.clear();
                    st.endpoints_unread = true;
                    st.sidecar = Some(sidecar);
                } else {
                    // The client was switched while this one started: it
                    // points at the old one.
                    sidecar.stop();
                }
                current
            };
            if !kept {
                // Start again for the one now in use
                drop(one_at_a_time);
                return Box::pin(reach(downloads)).await;
            }
            Ok(Reached {
                client,
                generation,
                own: true,
            })
        }
        Err(message) => {
            // An anirss from before the server mode exits on `--serve`
            // with a usage line that says nothing about versions, so an old
            // one leads with that. What it said stays after: one that can
            // serve, but is older than MIN_VERSION, failed for its own reason.
            let message = match anirss::installed_version(&command)
                .await
                .and_then(|text| anirss::too_old(&text))
            {
                Some(version) => anibeam_contract::i18n::tr(
                    "core-downloads-anirss-too-old-said",
                    &[
                        ("tooOld", anirss::too_old_message(&version).into()),
                        ("message", message.into()),
                    ],
                ),
                None => message,
            };
            set_anirss_failure_at(downloads, generation, AnirssState::Failed, &message);
            Err(CoreError::service(anirss::SERVICE, "failed", message))
        }
    }
}

/// Records why anirss is not available, for a client built under the settings of
/// `generation`: written only while those are still the ones in use, since a failure
/// of an anirss a save has dropped says nothing about the new one. True when it was
/// written.
fn set_anirss_failure_at(
    downloads: &Downloads,
    generation: u64,
    state: AnirssState,
    message: &str,
) -> bool {
    let mut st = downloads.state();
    let current = st.generation == generation;
    if current {
        write_anirss_failure(&mut st, state, message);
    }
    current
}

fn write_anirss_failure(st: &mut State, state: AnirssState, message: &str) {
    st.anirss.state = state;
    st.anirss.message = message.to_string();
    st.anirss.version.clear();
    st.anirss_features.clear();
    st.endpoint_sync = EndpointSync::default();
    st.anirss.url.clear();
    st.endpoints.clear();
    st.endpoints_unread = false;
}

/// The password of the client in use and where it came from: the one saved
/// here for it, else the one anirss's CLI saved, else none. anirss's is only
/// borrowed for the client at the address anirss's own config names: it is
/// that server's password, and no other client's business.
async fn resolve_password(
    services: &Services,
    s: &DownloadSettings,
) -> Result<(Option<String>, &'static str), CoreError> {
    let Some(key) = settings::active_password_key(s) else {
        return Ok((None, "none"));
    };
    let saved = with_secrets(services, move |sec| {
        Ok(sec.get(&key, None)?.map(|(v, _)| v))
    })
    .await?;
    if let Some(pw) = saved {
        return Ok((Some(pw), "anibeam"));
    }
    let home = AnirssHome::of(&services.paths);
    let anirss_url = home
        .config_path()
        .and_then(|p| settings::anirss_config_qbt(&p));
    let borrowed = anirss_url
        .filter(|(url, _)| settings::same_address(url, &s.torrent_url))
        .and_then(|_| settings::anirss_saved_password(&home));
    match borrowed {
        Some(pw) => Ok((Some(pw), "anirss")),
        None => Ok((None, "none")),
    }
}

/// The torrent client, built on first use and kept with its session.
/// The torrent client already reached, if any: never starts or logs into one.
pub fn running_qbt(downloads: &Downloads) -> Option<Arc<QbtClient>> {
    downloads.state().qbt.clone()
}

pub async fn qbt_client(downloads: &Downloads) -> Result<Arc<QbtClient>, CoreError> {
    let generation = {
        let st = downloads.state();
        if let Some(c) = st.qbt.clone() {
            return Ok(c);
        }
        st.generation
    };
    let s = ensure_torrent(downloads).await?;
    let (password, source) = resolve_password(&downloads.services, &s).await?;
    let client = Arc::new(QbtClient::new(
        &s.torrent_url,
        &s.torrent_username,
        password.as_deref().unwrap_or(""),
        downloads.services.http.clone(),
    ));
    let kept = {
        let mut st = downloads.state();
        // One built from settings a switch has since replaced is not kept
        let current = st.generation == generation;
        if current {
            st.torrent.password_source = source.to_string();
            st.qbt = Some(client.clone());
        }
        current
    };
    if !kept {
        return Box::pin(qbt_client(downloads)).await;
    }
    Ok(client)
}

/// How long a client gets to answer when the core is only asking whether
/// one is there.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// Settles whose torrent client the downloads use and, when it is Anibeam's
/// own, has it running. A fresh install decides here, once: a qBittorrent
/// that answers at the address wins, else Anibeam sets up its own, and the
/// choice is saved.
async fn ensure_torrent(downloads: &Downloads) -> Result<DownloadSettings, CoreError> {
    let _one_at_a_time = downloads.torrent_setup.lock().await;
    let mut s = load_settings(&downloads.services).await?;
    if s.torrent_mode == TorrentMode::Auto {
        s = decide_torrent(downloads, s).await?;
    }
    if s.torrent_mode == TorrentMode::Managed {
        start_managed(downloads, &s).await?;
    }
    Ok(s)
}

async fn decide_torrent(
    downloads: &Downloads,
    mut s: DownloadSettings,
) -> Result<DownloadSettings, CoreError> {
    // Anibeam's own, set up on an earlier day, is still Anibeam's: asked to
    // pick again, it must not mistake its own Web UI for the user's client.
    let own_port =
        managed::configured_port(&managed::profile_dir(&downloads.services.paths.data_dir));
    if let Some(port) = own_port {
        let own = format!("http://127.0.0.1:{port}");
        let probe = QbtClient::new(&own, managed::USERNAME, "", downloads.services.http.clone());
        let running = matches!(
            tokio::time::timeout(PROBE_TIMEOUT, probe.version()).await,
            Ok(Ok(_))
        );
        if running || s.torrent_url == own {
            s.torrent_url = own;
        }
    }
    let is_own = own_port.is_some_and(|port| s.torrent_url == format!("http://127.0.0.1:{port}"));
    // A sandboxed run never takes this machine's qBittorrent for its own on its
    // own: only a client someone picks in Settings is used there (#637).
    let sandboxed = AnirssHome::of(&downloads.services.paths)
        .sandbox()
        .is_some()
        && !downloads.sandbox_finds_clients.load(Ordering::Relaxed);
    let answered = if sandboxed && !is_own {
        false
    } else {
        let (password, _) = resolve_password(&downloads.services, &s).await?;
        let probe = QbtClient::new(
            &s.torrent_url,
            &s.torrent_username,
            password.as_deref().unwrap_or(""),
            downloads.services.http.clone(),
        );
        match tokio::time::timeout(PROBE_TIMEOUT, probe.version()).await {
            Ok(Ok(_)) => true,
            // A login it refused still came from qBittorrent
            Ok(Err(CoreError::Service { code, .. })) => code == "unauthorized" || code == "banned",
            _ => false,
        }
    };
    let message = if is_own && (answered || downloads.can_run_own()) {
        s.torrent_mode = TorrentMode::Managed;
        s.torrent_username = managed::USERNAME.to_string();
        "Downloads use Anibeam's own qBittorrent".to_string()
    } else if answered {
        s.torrent_mode = TorrentMode::Existing;
        // The client it found becomes a saved one, the first on the list
        settings::settle_clients(&mut s, &[])?;
        format!("Downloads use the qBittorrent at {}", s.torrent_url)
    } else if downloads.can_run_own() {
        // The port an earlier setup chose, so the profile and the address agree
        let port = match own_port {
            Some(port) => port,
            None => anirss::free_port()
                .map_err(|e| CoreError::service(qbt::SERVICE, "failed", no_free_port(&e)))?,
        };
        s.torrent_mode = TorrentMode::Managed;
        s.torrent_url = format!("http://127.0.0.1:{port}");
        s.torrent_username = managed::USERNAME.to_string();
        "qBittorrent is a dependency of Downloads and none was running, so Anibeam set up its own"
            .to_string()
    } else {
        return Err(CoreError::service(
            qbt::SERVICE,
            "missing",
            anibeam_contract::i18n::tr(
                "core-downloads-no-torrent-client",
                &[("address", s.torrent_url.as_str().into())],
            ),
        ));
    };
    let stored = s.clone();
    downloads
        .services
        .store
        .write(move |c| settings::save(c, &stored))?;
    let status = assemble(downloads, s.clone());
    downloads.services.bus.info(
        Stage::Downloads,
        message,
        EventBody::DownloadsStatusChanged { status },
    );
    Ok(s)
}

/// Where Anibeam's own qBittorrent listens: the port an earlier setup chose,
/// else a free one.
fn own_address(services: &Services) -> Result<String, CoreError> {
    let port = match managed::configured_port(&managed::profile_dir(&services.paths.data_dir)) {
        Some(port) => port,
        None => anirss::free_port()
            .map_err(|e| CoreError::service(qbt::SERVICE, "failed", no_free_port(&e)))?,
    };
    Ok(format!("http://127.0.0.1:{port}"))
}

/// Anibeam's own qBittorrent, started when its Web UI does not answer.
async fn start_managed(downloads: &Downloads, s: &DownloadSettings) -> Result<(), CoreError> {
    let services = &downloads.services;
    let client = QbtClient::new(&s.torrent_url, managed::USERNAME, "", services.http.clone());
    let answers = || async {
        matches!(
            tokio::time::timeout(PROBE_TIMEOUT, client.version()).await,
            Ok(Ok(_))
        )
    };
    if answers().await {
        return Ok(());
    }
    let failed = |message: String| CoreError::service(qbt::SERVICE, "failed", message);
    let port = s
        .torrent_url
        .rsplit(':')
        .next()
        .and_then(|p| p.trim_end_matches('/').parse::<u16>().ok())
        .ok_or_else(|| {
            failed(anibeam_contract::i18n::tr(
                "core-downloads-no-port",
                &[("address", s.torrent_url.as_str().into())],
            ))
        })?;
    let data_dir = std::path::Path::new(&services.paths.data_dir);
    let binary = match downloads.own_qbittorrent() {
        managed::Own::At(path) => path,
        managed::Own::Fetch(pin) => fetch_own(downloads, data_dir, &pin).await.map_err(|e| {
            failed(anibeam_contract::i18n::tr(
                "core-downloads-own-client-fetch-failed",
                &[("error", e.into())],
            ))
        })?,
        managed::Own::Missing => {
            return Err(CoreError::service(
                qbt::SERVICE,
                "missing",
                anibeam_contract::i18n::tr("core-downloads-own-client-gone", &[]),
            ));
        }
    };
    let fetched = managed::fetch::is_fetched(&binary, data_dir);
    let profile = managed::profile_dir(&services.paths.data_dir);
    // qBittorrent's own default, for a profile that has none yet: the folder Anibeam saves
    // into, the library's first (#1005), else a folder in Downloads. Every add and rule
    // names its folder anyway; this is for a torrent added in qBittorrent itself.
    let save = paths::planned(services, s, true)
        .ok()
        .filter(|p| matches!(p.from, SaveFolderFrom::Chosen | SaveFolderFrom::Library) && !p.away)
        .and_then(|p| p.save_base)
        .map(std::path::PathBuf::from)
        .or_else(|| AnirssHome::of(&services.paths).save_dir());
    managed::write_config(&profile, port, save.as_deref()).map_err(|e| {
        failed(anibeam_contract::i18n::tr(
            "core-downloads-own-client-settings",
            &[("error", e.to_string().into())],
        ))
    })?;
    managed::spawn(&binary, &profile, port, fetched).map_err(|e| {
        failed(anibeam_contract::i18n::tr(
            "core-downloads-own-client-start-failed",
            &[
                ("command", binary.display().to_string().into()),
                ("error", e.to_string().into()),
            ],
        ))
    })?;
    let started = tokio::time::Instant::now();
    loop {
        tokio::time::sleep(managed::READY_POLL).await;
        if answers().await {
            tracing::info!("started Anibeam's qBittorrent on port {port}");
            return Ok(());
        }
        if started.elapsed() > managed::READY_TIMEOUT {
            return Err(failed(match managed::log_tail(&profile) {
                Some(said) => anibeam_contract::i18n::tr(
                    "core-downloads-own-client-slow-start-said",
                    &[("said", said.into())],
                ),
                None => anibeam_contract::i18n::tr("core-downloads-own-client-slow-start", &[]),
            }));
        }
    }
}

/// Fetches the pinned qbittorrent-nox into `data_dir` (#1726), telling the jobs that watch
/// the setup how far it is, and says so in the log once it is in place.
async fn fetch_own(
    downloads: &Downloads,
    data_dir: &std::path::Path,
    pin: &managed::fetch::Pin,
) -> Result<std::path::PathBuf, String> {
    let client = anibeam_net::download_client(
        managed::fetch::CONNECT_TIMEOUT,
        managed::fetch::READ_TIMEOUT,
    )
    .map_err(|e| plain(&e))?;
    tracing::info!(
        "fetching qbittorrent-nox {} for Anibeam's own client",
        pin.tag
    );
    let path = managed::fetch::fetch(&client, data_dir, pin, |done, total| {
        downloads.setup_progress(done, total)
    })
    .await?;
    downloads.services.bus.info(
        Stage::Downloads,
        format!(
            "Fetched qbittorrent-nox {} for Anibeam's own client",
            pin.tag
        ),
        EventBody::Notice,
    );
    Ok(path)
}

/// Tries the torrent client afresh and writes what it said into the state.
async fn probe_torrent(downloads: &Downloads) {
    downloads.state().qbt = None;
    let outcome = match qbt_client(downloads).await {
        Ok(c) => c.version().await,
        Err(e) => Err(e),
    };
    let mut st = downloads.state();
    match outcome {
        Ok(version) => {
            st.torrent.connected = true;
            st.torrent.version = version;
            st.torrent.message.clear();
        }
        Err(e) => {
            st.torrent.connected = false;
            st.torrent.version.clear();
            st.torrent.message = plain(&e);
        }
    }
}

/// What a port that could not be had says.
fn no_free_port(e: &std::io::Error) -> String {
    anibeam_contract::i18n::tr(
        "core-downloads-no-free-port",
        &[("error", e.to_string().into())],
    )
}

/// A service error's own words, without the service's name in front.
fn plain(e: &CoreError) -> String {
    match e {
        CoreError::Service { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

// The calls ------------------------------------------------------------------

pub fn connect(downloads: &Arc<Downloads>) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::ConnectDownloads, move |ctx| async move {
            run_connect(owner, ctx).await
        }))
}

async fn run_connect(downloads: Arc<Downloads>, ctx: Arc<JobCtx>) -> Result<Finished, CoreError> {
    // A first connect may fetch Anibeam's own qbittorrent-nox: the page shows how far
    let _watch = downloads.watch_setup(&ctx);
    let before = {
        let st = downloads.state();
        (st.anirss.state, st.torrent.connected)
    };
    // The native engine needs no anirss: its connect is the torrent client alone, and
    // nothing here starts the sidecar (#549).
    let native = backend::engine(&downloads.services)? == DownloadsEngine::Native;
    // A save that lands while anirss is read drops the read (#523): the client
    // is built again from the settings now in use, and that one is read.
    if native {
        read_native_endpoints(&downloads).await?;
        say_helper_sources(&downloads);
    }
    let anirss_failure = loop {
        if native {
            break None;
        }
        let reached = match reach(&downloads).await {
            Ok(r) => r,
            Err(e) => break Some(plain(&e)),
        };
        match read_anirss(&downloads, &reached).await {
            Ok(Read::Kept) => break None,
            Ok(Read::Dropped) => {}
            Err(e) => {
                let message = plain(&e);
                if set_anirss_failure_at(
                    &downloads,
                    reached.generation,
                    AnirssState::Failed,
                    &message,
                ) {
                    break Some(message);
                }
            }
        }
    };
    probe_torrent(&downloads).await;
    // Any other call may have started anirss again while the torrent half
    // was probed. Its outcome is the one to report: a status read in the
    // middle says Starting, and nothing would follow it to the shell.
    let status = {
        let _settled = downloads.connecting.lock().await;
        status_async(&downloads).await?
    };
    let anirss_failure = match status.anirss.state {
        _ if native => None,
        AnirssState::Ready => None,
        _ => anirss_failure.or_else(|| Some(status.anirss.message.clone())),
    };
    let after = (status.anirss.state, status.torrent.connected);
    let level = if after == before {
        Level::Debug
    } else if anirss_failure.is_some() || !status.torrent.connected {
        Level::Warn
    } else {
        Level::Info
    };
    let said = match level {
        Level::Debug => None,
        Level::Warn => Some(anibeam_contract::words!("core-downloads-not-ready")),
        _ => Some(anibeam_contract::words!("core-downloads-ready")),
    };
    Ok(Finished {
        plain: said,
        level,
        message: describe(&status, native, anirss_failure.as_deref()),
        body: EventBody::DownloadsStatusChanged { status },
    })
}

/// The [`AnirssView`] of the anirss last read. None until one has been read, and always
/// on the phone, which has none.
pub(crate) fn anirss_view(downloads: &Downloads) -> Option<AnirssView> {
    let st = downloads.state();
    (st.anirss.state == AnirssState::Ready).then(|| AnirssView {
        version: st.anirss.version.clone(),
        endpoint_writes: anirss::lists(&st.anirss_features, anirss::ENDPOINT_WRITES),
        endpoints: st.endpoints.iter().map(|e| e.name.clone()).collect(),
        sync: st.endpoint_sync,
        min_version: anirss::MIN_VERSION,
    })
}

/// Whether the endpoints installed from repos go into this anirss: Anibeam's own sidecar,
/// in a run that may change the owner's setup, while the settings it was built from are
/// still the ones in use. A server the person runs themselves keeps its own config, and a
/// sandbox root or a drive never writes into the real one. Decided from how the client was
/// built, never from the settings read again: a save writes those before it bumps the
/// generation, so they can already name another anirss than the one this client reaches.
fn syncs_into(downloads: &Downloads, reached: &Reached) -> bool {
    endpoint_sync(downloads, reached) == EndpointSync::Syncs
}

/// Whether the endpoints installed from repos go into the anirss `reached` reaches, and why
/// not when they do not (#499), from how its client was built (#523): a server the person
/// runs is theirs, and Anibeam's own syncs only in a run that may change the owner's setup
/// and while the settings it came from are still the ones in use.
fn endpoint_sync(downloads: &Downloads, reached: &Reached) -> EndpointSync {
    sync_of(
        reached.own,
        downloads.unattended_allowed(),
        is_current(downloads, reached.generation),
    )
}

/// [`endpoint_sync`] from its parts, for a caller that already holds the state's lock.
/// A client the settings have moved past syncs nothing; its read is dropped anyway.
fn sync_of(own: bool, unattended: bool, current: bool) -> EndpointSync {
    match (own, unattended && current) {
        (false, _) => EndpointSync::Theirs,
        (true, true) => EndpointSync::Syncs,
        (true, false) => EndpointSync::Sandbox,
    }
}

/// Whether the settings are still the ones of `generation`.
fn is_current(downloads: &Downloads, generation: u64) -> bool {
    downloads.state().generation == generation
}

/// What came of [`read_anirss`].
#[derive(Debug, PartialEq)]
enum Read {
    /// Written into the state.
    Kept,
    /// Thrown away: a save replaced the settings the client was built from.
    Dropped,
}

/// What the releases below ask of the downloads (#854).
impl anibeam_releases::Searcher for Downloads {
    fn engine(&self) -> Result<DownloadsEngine, CoreError> {
        backend::engine(&self.services)
    }

    fn anirss_view(&self) -> Option<AnirssView> {
        anirss_view(self)
    }

    fn endpoints_changed(self: Arc<Self>) {
        repo_endpoints_changed(&self);
    }
}

/// What is installed from repos changed (#143): a running anirss gets it, and the page
/// reads the endpoint list again. Nothing is started for this; the next connect syncs.
pub(crate) fn repo_endpoints_changed(downloads: &Arc<Downloads>) {
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        // On the native engine the list is the core's own sources: read them again (#549).
        if backend::engine(&owner.services).is_ok_and(|e| e == DownloadsEngine::Native) {
            if read_native_endpoints(&owner).await.is_ok()
                && let Ok(status) = status_async(&owner).await
            {
                owner.services.bus.debug(
                    Stage::Downloads,
                    "Search endpoints read again",
                    EventBody::DownloadsStatusChanged { status },
                );
            }
            return;
        }
        let Ok(Some(reached)) = running(&owner).await else {
            return;
        };
        if !syncs_into(&owner, &reached) {
            return;
        }
        if read_anirss(&owner, &reached).await == Ok(Read::Kept)
            && let Ok(status) = status_async(&owner).await
        {
            owner.services.bus.debug(
                Stage::Downloads,
                "Search endpoints synced with anirss",
                EventBody::DownloadsStatusChanged { status },
            );
        }
    });
}

/// The core's own sources as the downloads page lists them, keys masked, into the state:
/// the native engine's endpoint list, as `read_anirss` puts anirss's there (#549). Filling
/// in each source's address reads the secret store, so it runs on a blocking thread, and
/// only on a connect or a change to the sources, never on every status.
/// Whether the line below has been said in this run.
static HELPER_SOURCES_SAID: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// On Anibeam itself with no sources of its own while the search helper's
/// own config names some (#552): someone moved off anirss by the new
/// default is told once, in plain words, where their sources went.
fn say_helper_sources(downloads: &Downloads) {
    if !downloads.state().endpoints.is_empty() {
        return;
    }
    let Some(path) = settings::anirss_config_path(&downloads.services) else {
        return;
    };
    let n = settings::anirss_config_endpoints(&path);
    if n == 0 || HELPER_SOURCES_SAID.swap(true, Ordering::Relaxed) {
        return;
    }
    downloads.services.bus.say(
        Level::Warn,
        Stage::Downloads,
        anibeam_contract::words!("core-downloads-helper-sources", count = n),
        format!("native engine with no endpoints while anirss's config names {n}"),
        EventBody::Notice,
    );
}

async fn read_native_endpoints(downloads: &Arc<Downloads>) -> Result<(), CoreError> {
    let owner = downloads.clone();
    let endpoints = tokio::task::spawn_blocking(move || {
        anibeam_releases::native::Native::for_core(&owner.services, Vec::new(), None).list()
    })
    .await
    .map_err(|e| CoreError::internal(e.to_string()))?;
    downloads.state().endpoints = endpoints;
    Ok(())
}

/// `repos::endpoint_http` for an async task: building the paced client may read
/// endpoint credentials from the secret store, so it runs on a blocking thread.
pub(crate) async fn endpoint_http(
    services: &Arc<Services>,
) -> Result<anibeam_releases::repos::Paced, CoreError> {
    let services = services.clone();
    tokio::task::spawn_blocking(move || anibeam_releases::repos::endpoint_http(&services))
        .await
        .map_err(|e| CoreError::internal(e.to_string()))
}

/// Health, endpoints and anirss's view of qBittorrent, into the state, while the
/// settings the client was built from are still the ones in use. A save that lands
/// while anirss answers has dropped that anirss: what it said is thrown away rather
/// than written under the new settings (#523), and nothing more is asked of it.
async fn read_anirss(downloads: &Downloads, reached: &Reached) -> Result<Read, CoreError> {
    let client = &reached.client;
    // No feature is asked of a server the user runs: Anibeam never points it
    // at a client, so it reads its own config and keeps its own logins.
    let health = client.health().await?;
    let mut endpoints = client.endpoints().await?;
    let sync = endpoint_sync(downloads, reached);
    if sync == EndpointSync::Syncs
        && anibeam_releases::repos::sync_anirss(
            &downloads.services,
            client,
            health.has(anirss::ENDPOINT_WRITES),
            &endpoints,
        )
        .await
    {
        endpoints = client.endpoints().await?;
    }
    if !is_current(downloads, reached.generation) {
        return Ok(Read::Dropped);
    }
    if let Some(path) = settings::anirss_config_path(&downloads.services) {
        for e in &mut endpoints {
            e.on_demand = settings::anirss_ondemand(&path, &e.name).map(|o| o.timeout);
        }
    }
    probe_endpoints(&downloads.services, &mut endpoints).await;
    let view = client.qbt_status().await?;
    let mut st = downloads.state();
    // Asked again under the lock that writes, so no save lands between the two.
    if st.generation != reached.generation {
        return Ok(Read::Dropped);
    }
    st.anirss.state = AnirssState::Ready;
    st.anirss.version = health.version;
    st.anirss_features = health.features;
    st.endpoint_sync = sync;
    st.anirss.url = client.server();
    st.anirss.message.clear();
    st.anirss.qbt_url = view.url;
    st.anirss.qbt_reachable = view.reachable;
    st.anirss.qbt_authenticated = view.authenticated;
    st.anirss.qbt_login_failed = view.login_failed;
    st.endpoints = endpoints;
    st.endpoints_unread = false;
    Ok(Read::Kept)
}

/// One line for the log: both halves, as they are.
/// The connect's log line. `native` is the engine the connect ran on, decided at its
/// start, not the one a save may have picked since.
fn describe(status: &DownloadsStatus, native: bool, anirss_failure: Option<&str>) -> String {
    let anirss = match anirss_failure {
        _ if native => "searches run in Anibeam itself".to_string(),
        Some(m) => format!("anirss is not available: {m}"),
        None => format!("anirss {} ready", status.anirss.version),
    };
    let client = status.settings.torrent_client.as_str();
    let torrent = if status.torrent.connected {
        format!("{client} {} connected", status.torrent.version)
    } else {
        format!("{client} not connected: {}", status.torrent.message)
    };
    format!("{anirss}; {torrent}")
}

pub fn test_torrent_client(downloads: &Arc<Downloads>) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::TestTorrentClient, move |ctx| async move {
            let _watch = owner.watch_setup(&ctx);
            let before = owner.state().torrent.connected;
            probe_torrent(&owner).await;
            let status = status_async(&owner).await?;
            let client = status.settings.torrent_client.as_str();
            let (level, message) = if status.torrent.connected {
                (
                    if before { Level::Debug } else { Level::Info },
                    format!("{client} {} connected", status.torrent.version),
                )
            } else {
                (
                    Level::Warn,
                    format!("{client} not connected: {}", status.torrent.message),
                )
            };
            let said = match (status.torrent.connected, before) {
                (true, true) => None,
                (true, false) => Some(anibeam_contract::words!("core-downloads-client-connected")),
                (false, _) => Some(anibeam_contract::words!(
                    "core-downloads-client-not-connected"
                )),
            };
            Ok(Finished {
                plain: said,
                level,
                message,
                body: EventBody::DownloadsStatusChanged { status },
            })
        }))
}

/// Whether each on-demand endpoint is up, from its ready URL. A GET and
/// nothing more: only `start_endpoint`, after a confirm, starts a service
/// (anirss does too when a search reaches one, which is why `search` checks first).
async fn probe_endpoints(services: &Services, endpoints: &mut [SearchEndpoint]) {
    let http = services.http.as_ref();
    let path = settings::anirss_config_path(services);
    for e in endpoints.iter_mut() {
        let ready = path
            .as_deref()
            .and_then(|p| settings::anirss_ondemand(p, &e.name))
            .map(|o| o.ready)
            .filter(|r| !r.is_empty());
        e.running = match ready {
            Some(url) if e.on_demand.is_some() => Some(probe(http, &url).await),
            _ => None,
        };
    }
}

/// One ready probe, short: a local service either answers at once or is
/// not there.
async fn probe(http: &dyn Http, url: &str) -> bool {
    http.send(HttpRequest::get(url).timeout(std::time::Duration::from_millis(1500)))
        .await
        .map(|r| r.is_success())
        .unwrap_or(false)
}

/// Re-probes the on-demand endpoints the status already lists. Starts
/// nothing, anirss included: with no endpoint list there is nothing to ask.
pub fn check_endpoints(downloads: &Arc<Downloads>) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    // None of the core's own sources starts on demand, so on the native engine there is
    // nothing to probe and nothing kept to forget (#549).
    let native = backend::engine(&downloads.services)? == DownloadsEngine::Native;
    if !native {
        forget_probes();
    }
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::CheckEndpoints, move |_| async move {
            if native {
                let status = status_async(&owner).await?;
                return Ok(Finished {
                    plain: None,
                    level: Level::Debug,
                    message: "Nothing to check: no source here starts on demand".to_string(),
                    body: EventBody::DownloadsStatusChanged { status },
                });
            }
            let mut endpoints = owner.state().endpoints.clone();
            probe_endpoints(&owner.services, &mut endpoints).await;
            let up: Vec<String> = endpoints
                .iter()
                .filter(|e| e.running == Some(true))
                .map(|e| e.name.clone())
                .collect();
            owner.state().endpoints = endpoints;
            let status = status_async(&owner).await?;
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message: if up.is_empty() {
                    "No on-demand endpoint is running".to_string()
                } else {
                    format!("Running: {}", up.join(", "))
                },
                body: EventBody::DownloadsStatusChanged { status },
            })
        }))
}

/// Starts the service behind an on-demand endpoint (Jackett for a site behind a search proxy) and
/// probes the endpoints again. The shell calls this only after the user
/// confirmed; nothing else in the core starts one. The command is the
/// `jackett_command` setting, else anirss's `start` for the endpoint, else
/// `jackett`, and it is detached (see `jackett`).
pub fn start_endpoint(downloads: &Arc<Downloads>, name: String) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    forget_probes();
    let config = settings::anirss_config_path(&downloads.services);
    let ondemand = config
        .as_deref()
        .and_then(|p| settings::anirss_ondemand(p, &name))
        .ok_or_else(|| {
            CoreError::invalid(
                "name",
                anibeam_contract::i18n::tr(
                    "core-downloads-not-on-demand",
                    &[("name", name.as_str().into())],
                ),
            )
        })?;
    let log = std::path::Path::new(&downloads.services.paths.state_dir).join("jackett-start.log");
    let home = AnirssHome::of(&downloads.services.paths);
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::StartEndpoint, move |ctx| async move {
            let s = load_settings(&owner.services).await?;
            let command = jackett::resolve_command(&s.jackett_command, config.as_deref(), &name);
            ctx.progress(
                0,
                None,
                &anibeam_contract::i18n::tr(
                    "core-downloads-search-starting-endpoint",
                    &[("endpoint", name.as_str().into())],
                ),
            );
            jackett::start(
                owner.services.http.as_ref(),
                &command,
                &ondemand.ready,
                std::time::Duration::from_secs(ondemand.timeout),
                std::time::Duration::from_millis(500),
                &log,
                &home,
            )
            .await
            .map_err(|failure| {
                let (code, message) = jackett::explain(&name, &failure);
                CoreError::service(&name, code, message)
            })?;
            forget_probes();
            let mut endpoints = owner.state().endpoints.clone();
            probe_endpoints(&owner.services, &mut endpoints).await;
            owner.state().endpoints = endpoints;
            let status = status_async(&owner).await?;
            Ok(Finished {
                plain: Some(anibeam_contract::words!("core-downloads-source-running")),
                level: Level::Info,
                message: format!("{name} is running"),
                body: EventBody::DownloadsStatusChanged { status },
            })
        }))
}

/// A probe's answer kept for half a minute, so a burst of searches (one per
/// source, then the show view's) asks each on-demand endpoint once.
static KEPT: LazyLock<Mutex<HashMap<String, (std::time::Instant, bool)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Drops every kept probe, for a check or a start that must see the
/// endpoint as it is now.
fn forget_probes() {
    recover(&KEPT).clear();
}

async fn probe_kept(http: &dyn Http, url: &str) -> bool {
    if let Some((at, up)) = recover(&KEPT).get(url).copied()
        && at.elapsed() < std::time::Duration::from_secs(30)
    {
        return up;
    }
    let up = probe(http, url).await;
    recover(&KEPT).insert(url.to_string(), (std::time::Instant::now(), up));
    up
}

/// The endpoint a search asked for, else the first anirss lists that is not
/// started on demand: a default search never lands on a stopped proxied endpoint.
fn default_target(endpoint: Option<String>, listed: &[SearchEndpoint]) -> Option<String> {
    endpoint.or_else(|| {
        listed
            .iter()
            .find(|e| e.on_demand.is_none())
            .or_else(|| listed.first())
            .map(|e| e.name.clone())
    })
}

/// The search guard. anirss boots an on-demand endpoint whenever a search
/// reaches it, so the core makes sure none does unless it already runs:
/// a search aimed at a stopped one is refused, and anirss's fallback is
/// switched off while any on-demand endpoint is down. Returns whether the
/// fallback may stay on.
async fn guard_search(
    services: &Services,
    endpoints: &[SearchEndpoint],
    target: Option<&str>,
) -> Result<bool, CoreError> {
    let path = settings::anirss_config_path(services);
    let mut all_up = true;
    for e in endpoints.iter().filter(|e| e.on_demand.is_some()) {
        let ready = path
            .as_deref()
            .and_then(|p| settings::anirss_ondemand(p, &e.name))
            .map(|o| o.ready)
            .unwrap_or_default();
        let up = !ready.is_empty() && probe_kept(services.http.as_ref(), &ready).await;
        if !up && target == Some(e.name.as_str()) {
            return Err(CoreError::service(
                e.name.clone(),
                "not_running",
                anibeam_contract::i18n::tr(
                    "core-downloads-source-not-running",
                    &[("name", e.name.as_str().into())],
                ),
            ));
        }
        all_up &= up;
    }
    Ok(all_up)
}

pub fn search(
    downloads: &Arc<Downloads>,
    query: String,
    endpoint: Option<String>,
) -> Result<u64, CoreError> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Err(CoreError::invalid(
            "query",
            anibeam_contract::i18n::tr("core-downloads-empty-query", &[]),
        ));
    }
    note_search_query(&query);
    // Counted here, before a newer search can be: the job may start after one
    let asked = endpoint
        .as_deref()
        .map(|e| note_asked(&downloads.services, e));
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::SearchReleases, move |ctx| async move {
            let search = match backend::engine(&owner.services)? {
                DownloadsEngine::Native => {
                    search_native(&owner, &ctx, &query, endpoint.clone(), asked).await?
                }
                DownloadsEngine::Anirss => {
                    search_anirss(&owner, &ctx, &query, endpoint.clone(), asked).await?
                }
            };
            let message = if search.fell_back {
                let asked = endpoint
                    .clone()
                    .or_else(|| search.tried.first().map(|t| t.endpoint.clone()))
                    .unwrap_or_default();
                format!(
                    "{asked}: no results, switched to {} ({})",
                    search.endpoint,
                    search.items.len()
                )
            } else {
                format!(
                    "{} releases for \"{}\" on {}",
                    search.items.len(),
                    search.query,
                    search.endpoint
                )
            };
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message,
                body: EventBody::ReleasesFound { search },
            })
        }))
}

/// The search through anirss. The endpoint it lands on is worked out once
/// the backend is open, never before: opening it may start anirss again and
/// read its list, so the list from before is stale, or empty after a crash
/// cleared it (#1436). Until then the progress line says the search is
/// starting, which names no endpoint.
async fn search_anirss(
    owner: &Arc<Downloads>,
    ctx: &Arc<JobCtx>,
    query: &str,
    endpoint: Option<String>,
    asked: Option<u64>,
) -> Result<ReleaseSearch, CoreError> {
    let phase = Arc::new(AtomicU8::new(PHASE_CONNECTING));
    let on = Arc::new(OnceLock::new());
    let watch = watch_search(
        ctx.clone(),
        owner.services.http.clone(),
        phase.clone(),
        on.clone(),
    );
    let work = async {
        let backend = DownloadsBackend::with(owner, DownloadsEngine::Anirss).await?;
        let listed = owner.state().endpoints.clone();
        let reader = Reader::Page {
            named: endpoint.is_some(),
        };
        let target = default_target(endpoint, &listed);
        let fallback = guard_search(&owner.services, &listed, target.as_deref()).await?;
        let _ = on.set(SearchOn::of(&owner.services, target.as_deref()));
        phase.store(PHASE_FETCHING, Ordering::Relaxed);
        let raw = backend
            .search_all(owner, query, target.as_deref(), fallback, reader)
            .await?;
        phase.store(PHASE_READING, Ordering::Relaxed);
        read_search(&owner.services, backend, raw, asked).await
    };
    tokio::select! {
        r = work => r,
        _ = watch => unreachable!("the watch never ends"),
    }
}

/// The endpoint a search through anirss is on, for its progress line: its
/// name, else the generic first-endpoint wording when anirss lists none,
/// and its on-demand settings when anirss starts it on demand.
struct SearchOn {
    name: String,
    ondemand: Option<settings::OnDemand>,
}

impl SearchOn {
    fn of(services: &Services, target: Option<&str>) -> SearchOn {
        SearchOn {
            name: target.map(str::to_string).unwrap_or_else(|| {
                anibeam_contract::i18n::tr("core-downloads-first-endpoint", &[])
            }),
            ondemand: target.and_then(|name| {
                settings::anirss_config_path(services)
                    .and_then(|p| settings::anirss_ondemand(&p, name))
            }),
        }
    }
}

/// The search on the core's own engine. There is no sidecar to start and
/// nothing behind Jackett or started on demand, so neither the guard nor
/// the anirss watch runs: the progress line names each step as it starts.
async fn search_native(
    downloads: &Arc<Downloads>,
    ctx: &Arc<JobCtx>,
    query: &str,
    endpoint: Option<String>,
    asked: Option<u64>,
) -> Result<ReleaseSearch, CoreError> {
    let backend = DownloadsBackend::with(downloads, DownloadsEngine::Native).await?;
    let started = std::time::Instant::now();
    let on = endpoint
        .clone()
        .or_else(|| backend.first_endpoint())
        .unwrap_or_else(|| anibeam_contract::i18n::tr("core-downloads-first-endpoint", &[]));
    ctx.checkpoint()?;
    ctx.progress(
        0,
        None,
        &anibeam_contract::i18n::tr(
            "core-downloads-search-searching-endpoint",
            &[("endpoint", on.into())],
        ),
    );
    let reader = Reader::Page {
        named: endpoint.is_some(),
    };
    let raw = backend
        .search_all(downloads, query, endpoint.as_deref(), true, reader)
        .await?;
    ctx.checkpoint()?;
    ctx.progress(
        started.elapsed().as_secs(),
        None,
        &anibeam_contract::i18n::tr("core-downloads-search-reading", &[]),
    );
    read_search(&downloads.services, backend, raw, asked).await
}

/// How many searches each endpoint has had, so the dating of an older one can
/// tell that the source is wanted for a newer.
static ASKED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Default::default);

/// Counts a search of `endpoint` and returns its number.
fn note_asked(services: &Services, endpoint: &str) -> u64 {
    let mut asked = recover(&ASKED);
    let count = asked.entry(counted_as(services, endpoint)).or_default();
    *count += 1;
    *count
}

fn times_asked(services: &Services, endpoint: &str) -> u64 {
    recover(&ASKED)
        .get(&counted_as(services, endpoint))
        .copied()
        .unwrap_or_default()
}

/// An endpoint as the counts know it: one core's, since a process may run several (tests).
fn counted_as(services: &Services, endpoint: &str) -> String {
    format!("{:p} {endpoint}", services)
}

/// The refines running on each endpoint.
static REFINING: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);

/// A refine running on an endpoint, for as long as it is held.
struct Refining(String);

impl Refining {
    fn on(services: &Services, endpoint: &str) -> Refining {
        let key = counted_as(services, endpoint);
        *recover(&REFINING).entry(key.clone()).or_default() += 1;
        Refining(key)
    }
}

impl Drop for Refining {
    fn drop(&mut self) {
        let mut running = recover(&REFINING);
        if let Some(n) = running.get_mut(&self.0) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                running.remove(&self.0);
            }
        }
    }
}

fn refining(services: &Services, endpoint: &str) -> bool {
    recover(&REFINING).contains_key(&counted_as(services, endpoint))
}

/// Ends when `endpoint` has been asked since its count was `asked`.
async fn asked_again(services: &Services, endpoint: &str, asked: u64) {
    while times_asked(services, endpoint) == asked {
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// A search's answer as the page reads it: the analysis when there is
/// anything to analyze, each release's facts and the library series, and
/// the dating read started beside it.
async fn read_search(
    services: &Arc<Services>,
    backend: DownloadsBackend,
    raw: anirss::SearchRaw,
    asked: Option<u64>,
) -> Result<ReleaseSearch, CoreError> {
    // The count is of the endpoint the search named, not of one it fell back to
    let asked = asked.filter(|_| !raw.fell_back);
    let fetched = raw.query.clone();
    let deeper = anibeam_releases::deepen::Deeper {
        searches: raw.searches.clone(),
        booked: raw.booked,
        ..Default::default()
    };
    let mut search = if raw.items.is_empty() {
        ReleaseSearch {
            query: raw.query,
            endpoint: raw.endpoint,
            items: Vec::new(),
            groups: Vec::new(),
            best_fit: BestFit {
                available: false,
                query: String::new(),
                item: None,
                profile: Vec::new(),
            },
            tried: raw.tried,
            fell_back: raw.fell_back,
            client_side: false,
            auto_resolution: None,
            facts: Vec::new(),
            show: None,
            fetched_query: String::new(),
        }
    } else {
        let a = backend
            .analyze(&raw.query, &raw.endpoint, &raw.items)
            .await?;
        ReleaseSearch {
            query: a.query,
            endpoint: raw.endpoint,
            items: a.items,
            groups: a.groups,
            best_fit: a.best_fit,
            tried: raw.tried,
            fell_back: raw.fell_back,
            client_side: a.client_side,
            auto_resolution: a.auto_resolution,
            facts: Vec::new(),
            show: None,
            fetched_query: String::new(),
        }
    };
    let (facts, show) = annotate(services, &search.query, &search.items);
    search.facts = facts;
    search.show = show;
    search.fetched_query = fetched;
    if !search.items.is_empty() {
        enrich(
            services,
            backend,
            &search.query,
            &search.endpoint,
            &search.items,
            deeper,
            asked,
        );
    }
    Ok(search)
}

const PHASE_CONNECTING: u8 = 0;
const PHASE_FETCHING: u8 = 1;
const PHASE_READING: u8 = 2;

/// The search's progress line, once a second until the search answers:
/// what it is waiting on, and for how long. An on-demand endpoint (one
/// anirss starts, a podman pod behind Jackett) is "Starting" until its
/// ready URL answers, then "Searching"; `done` counts seconds. A bounded
/// poll that lives only as long as the search does.
async fn watch_search(
    ctx: Arc<JobCtx>,
    http: Arc<dyn Http>,
    phase: Arc<AtomicU8>,
    on: Arc<OnceLock<SearchOn>>,
) {
    let started = std::time::Instant::now();
    loop {
        let label = match (phase.load(Ordering::Relaxed), on.get()) {
            (PHASE_READING, _) => anibeam_contract::i18n::tr("core-downloads-search-reading", &[]),
            (PHASE_CONNECTING, _) | (_, None) => {
                anibeam_contract::i18n::tr("core-downloads-search-starting", &[])
            }
            (_, Some(on)) => {
                let key = match &on.ondemand {
                    Some(od)
                        if !od.ready.is_empty() && !answers(http.as_ref(), &od.ready).await =>
                    {
                        "core-downloads-search-starting-endpoint"
                    }
                    _ => "core-downloads-search-searching-endpoint",
                };
                anibeam_contract::i18n::tr(key, &[("endpoint", on.name.as_str().into())])
            }
        };
        // No total: the seconds are not a count of anything, and the page
        // knows an on-demand endpoint's ceiling from the endpoint list
        ctx.progress(started.elapsed().as_secs(), None, &label);
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}

async fn answers(http: &dyn Http, url: &str) -> bool {
    http.send(HttpRequest::get(url).timeout(std::time::Duration::from_secs(2)))
        .await
        .map(|r| r.is_success())
        .unwrap_or(false)
}

/// The facts read off each release, and the library series the query
/// names with each release's episode checked against its files. A library
/// that cannot be read leaves the show out and every `on_disk` false.
pub(crate) fn annotate(
    services: &Services,
    query: &str,
    items: &[Release],
) -> (Vec<ReleaseFacts>, Option<ShowLink>) {
    let mut facts: Vec<ReleaseFacts> = items.iter().map(facts::read).collect();
    if items.is_empty() {
        return (facts, None);
    }
    let images = services.paths.images_dir();
    let found = services
        .store
        .read(|c| match link::series_for_query(c, query)? {
            Some(id) => link::show_with_numbers(c, &images, anibeam_foundation::time::now(), id),
            None => Ok(None),
        });
    match found {
        Ok(Some((show, files))) => {
            // Which torrent each of the show's files came from, where the
            // core saw it (#241); a read that fails leaves the names to decide
            let paths: Vec<&str> = files.iter().map(|(_, _, p)| p.as_str()).collect();
            let known = services
                .store
                .read(|c| origins::of(c, &paths))
                .unwrap_or_default();
            // On disk means this very release is the file (#237); the episode
            // from another release is only other_on_disk. A file whose torrent
            // is known is that torrent's and no other's; one with none is read
            // by its name.
            for (f, item) in facts.iter_mut().zip(items) {
                if let Some(n) = f.episode {
                    let mut paths = link::episode_files(&files, f.season, n).peekable();
                    let any = paths.peek().is_some();
                    f.on_disk = paths.any(|p| match known.get(p) {
                        Some(origin) => origins::is_release(origin, &item.title, &item.link, f),
                        None => facts::same_release(&item.title, f, p),
                    });
                    f.other_on_disk = any && !f.on_disk;
                }
            }
            (facts, Some(show))
        }
        Ok(None) => (facts, None),
        Err(e) => {
            tracing::warn!("search not matched to the library: {e}");
            (facts, None)
        }
    }
}

/// After a search answers: the feed it read, read again by the core for
/// what anirss drops (when each release was posted, a torznab feed's
/// counts). The address is the subscription preview's (anirss's
/// `/subscriptions/preview`, or the core's own, gives the feed a search on
/// this query reads), and the read is cheap: a plain RSS endpoint answers
/// at once and Jackett serves a repeat query from its cache. anirss's search
/// counts as a request to the feed's host, so the read waits its pace after
/// it rather than going back to back. On the native engine an endpoint
/// whose search answers JSON is not read again: there is no feed to parse.
/// Not a job; a failure is a debug line and the page shows no dates.
/// `searches` are the narrower ones that added to `items`: each has a feed of its
/// own, read after the first, and their dates are sent together.
/// `asked` is the endpoint's count when the search began, None for the count now.
fn enrich(
    services: &Arc<Services>,
    backend: DownloadsBackend,
    query: &str,
    endpoint: &str,
    items: &[Release],
    deeper: anibeam_releases::deepen::Deeper,
    asked: Option<u64>,
) {
    let anibeam_releases::deepen::Deeper {
        searches, booked, ..
    } = deeper;
    // An endpoint whose kind answers JSON there (`endpoints::answers_rss`) could never be
    // parsed by this read, so the native engine skips it rather than spend a request.
    if let DownloadsBackend::Native(native, _) = &backend
        && !native.feed_is_rss(endpoint)
    {
        return;
    }
    let owner = services.clone();
    let (query, endpoint, items) = (query.to_string(), endpoint.to_string(), items.to_vec());
    let asked = asked.unwrap_or_else(|| times_asked(services, &endpoint));
    // The native engine's search booked its host through the paced client already.
    let searched_elsewhere = matches!(backend, DownloadsBackend::Anirss(_));
    services.handle.spawn(async move {
        let read = async |search: &str, first: bool| {
            let spec = backend.preview(search, &endpoint, &items).await?;
            if spec.feed_url.is_empty() {
                return Err(CoreError::internal("no feed named for this search"));
            }
            let http = endpoint_http(&owner).await?;
            // A deepened search booked its first page already
            if searched_elsewhere && first && !booked {
                http.passed(&spec.feed_url);
            }
            feed::read(&http, &spec.feed_url).await
        };
        let dated = |entries: Vec<FeedEntry>| {
            owner.bus.debug(
                Stage::Downloads,
                format!(
                    "{} dated on {endpoint}",
                    plural(entries.len() as u64, "release", "releases")
                ),
                EventBody::ReleasesEnriched {
                    query: query.clone(),
                    endpoint: endpoint.clone(),
                    entries,
                },
            );
        };
        let first = tokio::select! {
            first = read(&query, true) => first,
            _ = asked_again(&owner, &endpoint, asked) => return,
        };
        let first = match first {
            Ok(entries) if times_asked(&owner, &endpoint) != asked => {
                tracing::debug!("{} dates dropped: a newer search began", entries.len());
                return;
            }
            Ok(entries) => {
                dated(entries.clone());
                entries
            }
            Err(error) => {
                owner.bus.debug(
                    Stage::Downloads,
                    format!("releases not dated: {}", plain(&error)),
                    EventBody::DownloadsUnavailable {
                        what: "dates".to_string(),
                        error,
                    },
                );
                return;
            }
        };
        // The rest goes out together, so a list sorted by date moves once more, not per feed
        let mut rest = Vec::new();
        for search in searches.iter().filter(|s| **s != query) {
            // A refine on the source goes first, whether or not it asks the source again
            while refining(&owner, &endpoint) && times_asked(&owner, &endpoint) == asked {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            // A newer search needs the source's pace for itself
            if times_asked(&owner, &endpoint) != asked {
                break;
            }
            // A read still waiting for its turn gives it up to the newer search
            let answer = tokio::select! {
                answer = read(search, false) => answer,
                _ = asked_again(&owner, &endpoint, asked) => break,
            };
            match answer {
                // A source with one feed per show answers every search with it
                Ok(entries) if entries == first => break,
                Ok(entries) => rest.extend(entries),
                // A source that turns one away is left alone.
                Err(error) => {
                    tracing::debug!("some older releases were not dated: {}", plain(&error));
                    break;
                }
            }
        }
        // Dates for a list a newer search replaced would pass for the newer one's
        if !rest.is_empty() && times_asked(&owner, &endpoint) == asked {
            dated(rest);
        }
    });
}

pub fn refine(
    downloads: &Arc<Downloads>,
    query: String,
    endpoint: String,
    items: Vec<Release>,
    op: RefineOp,
) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::RefineReleases, move |ctx| async move {
            // The dating an older search left running waits for this, and goes on after
            let _refining = Refining::on(&owner.services, &endpoint);
            let backend = DownloadsBackend::open(&owner).await?;
            ctx.checkpoint()?;
            let (mut refinement, deeper) = backend
                .apply(&owner, &query, &endpoint, &items, &op)
                .await?;
            if refinement.applied {
                let (facts, show) = annotate(&owner.services, &refinement.query, &refinement.items);
                refinement.facts = facts;
                refinement.show = show;
                // A refetch read a new feed; a client-side step kept releases already dated
                if refinement.mode == "refetch" && !refinement.items.is_empty() {
                    enrich(
                        &owner.services,
                        backend,
                        &refinement.query,
                        &refinement.endpoint,
                        &refinement.items,
                        deeper,
                        None,
                    );
                }
            }
            let message = if refinement.applied {
                format!(
                    "Narrowed to {} releases ({:+})",
                    refinement.items.len(),
                    refinement.delta
                )
            } else {
                format!(
                    "Nothing changed: {}",
                    refinement.reason.as_deref().unwrap_or("no reason given")
                )
            };
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message,
                body: EventBody::ReleasesRefined { refinement },
            })
        }))
}

pub fn preview(
    downloads: &Arc<Downloads>,
    query: String,
    endpoint: String,
    items: Vec<Release>,
) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::Subscribe, move |ctx| async move {
            // On either engine: `Subscribe` sends the search again rather than
            // this spec, so anirss makes its own from the same query and items
            let backend = DownloadsBackend::open(&owner).await?;
            ctx.checkpoint()?;
            let spec = backend.preview(&query, &endpoint, &items).await?;
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message: format!("Subscription preview for \"{query}\""),
                body: EventBody::SubscriptionPreviewed { spec },
            })
        }))
}

pub fn subscribe(
    downloads: &Arc<Downloads>,
    query: String,
    endpoint: String,
    items: Vec<Release>,
    name: Option<String>,
    wire_query: Option<String>,
    series: Option<u64>,
) -> Result<u64, CoreError> {
    let owner = downloads.clone();
    let home = show_folder(&owner.services, series)?;
    Ok(owner
        .services.jobs
        .clone()
        .start(JobKind::Subscribe, move |ctx| async move {
            let backend = DownloadsBackend::open(&owner).await?;
            let _one = owner.follows.lock().await;
            let mut result = backend
                .subscribe(&query, &endpoint, &items, name.as_deref(), home.as_deref())
                .await?;
            // A current anirss wrote the rule into `home` already, and the move is a no-op. An
            // older one ignored it: the rule exists by now, a failed move leaves it saving
            // where anirss put it, and the job says so rather than failing over a
            // subscription that was made.
            let mut unmoved = String::new();
            if let Some(home) = home.as_deref()
                && let Err(e) = rehome_rule(&owner, &mut result, home).await
            {
                tracing::warn!("subscription {} not moved to {home}: {e}", result.name);
                unmoved = format!(" (it could not be moved to {home}: {e})");
            }
            let terms = match wire_query.as_deref() {
                Some(wire) if backend.narrows_locally(&owner, &endpoint) => {
                    rewire::local_terms(&query, wire)
                }
                _ => rewire::LocalTerms::default(),
            };
            let message = if terms.is_empty() {
                format!(
                    "Subscribed to {}; new episodes save to {}{unmoved}",
                    result.name, result.save_path
                )
            } else {
                let wire = wire_query.clone().unwrap_or_default();
                let wide = backend.preview(&wire, &endpoint, &items).await?.feed_url;
                rewire_subscription(&owner, &ctx, &mut result, &wide, &items, &terms).await?;
                let searched = rewire::search_param(&result.feed_url).map_or(wire, |(_, v)| v);
                format!(
                    "Subscribed to {}; {endpoint} is searched for \"{searched}\" and the rule keeps {}{unmoved}",
                    result.name,
                    describe_terms(&terms)
                )
            };
            // Following a show again replaces what followed it before, on either engine:
            // the engine names the new rule `Show @endpoint` beside the old one, and two
            // rules filling one show drew it twice on Following (#1486). The subscription
            // is made by now, so a failure here leaves both rules and says so.
            let asked = paths::name_for(name.as_deref(), &items, &query).ok();
            let before = result.save_path.clone();
            let retired = retire_twins(
                &owner,
                &backend,
                &mut result,
                asked.as_deref(),
                series,
                home.is_none(),
            )
            .await;
            // Said once, where the rule saves now
            let message = message.replace(&before, &result.save_path);
            let message = match retired {
                Ok(gone) if gone.is_empty() => message,
                Ok(gone) => format!("{message}; it replaces {}", gone.join(", ")),
                Err(e) => {
                    tracing::warn!("the rules {} replaces were kept: {e}", result.name);
                    format!("{message} (a subscription it replaces could not be removed: {e})")
                }
            };
            // An Info event goes into the stored log, and a feed's address can hold a login
            // and a key: the event names the rule, and the shell reads the feed from it (#478).
            result.feed_url.clear();
            Ok(Finished {
                plain: Some(anibeam_contract::words!("core-downloads-subscribed", name = &result.name)),
                level: Level::Info,
                message,
                body: EventBody::Subscribed { result },
            })
        }))
}

fn describe_terms(terms: &rewire::LocalTerms) -> String {
    let mut parts = Vec::new();
    if !terms.must.is_empty() {
        parts.push(format!("releases with \"{}\"", terms.must.join(" ")));
    }
    if !terms.not.is_empty() {
        parts.push(format!("none with \"{}\"", terms.not.join("\", \"")));
    }
    parts.join(" and ")
}

/// Saves the new rule's episodes into `home`, the library show's folder,
/// when the rule was written to save elsewhere: an anirss older than the
/// `subscription_save_path` feature takes no save path for a subscription
/// and puts it under its own root plus the name (#267, #465).
async fn rehome_rule(
    downloads: &Downloads,
    result: &mut Subscribed,
    home: &str,
) -> Result<(), CoreError> {
    if paths::norm(&result.save_path) == paths::norm(home) {
        return Ok(());
    }
    let qbt = qbt_client(downloads).await?;
    // Read, then written back whole: one rule change at a time.
    let _one = downloads.rules.lock().await;
    let rules = qbt.rules().await?;
    let Some(def) = rules.get(&result.name) else {
        return Err(CoreError::service(
            "anirss",
            "rule_missing",
            anibeam_contract::i18n::tr(
                "core-downloads-client-no-rule",
                &[("name", result.name.as_str().into())],
            ),
        ));
    };
    qbt.set_rule(&result.name, &rewire::rehomed(def, home))
        .await?;
    result.save_path = home.to_string();
    Ok(())
}

/// Removes the rules that followed this show before `result` did, and with `move_in` saves
/// `result` into the folder the plain-named one filled when the engine named it beside that
/// one and saved it elsewhere (a show's own folder, when the library gave one, stays where
/// it is): a show followed again from another endpoint or group keeps one rule and one
/// folder (#1486). The old rules' torrents and files stay. On the core's engine a feed goes
/// with its rule unless another still reads it; anirss removes its own as it always does.
/// `asked` is the name the subscription asked for, the one the engine suffixed. Returns the
/// rules removed. A read that fails replaces nothing and says nothing: the subscription is
/// made, and the rules stay as they were.
async fn retire_twins(
    downloads: &Downloads,
    backend: &DownloadsBackend,
    result: &mut Subscribed,
    asked: Option<&str>,
    series: Option<u64>,
    move_in: bool,
) -> Result<Vec<String>, CoreError> {
    let read = async {
        let qbt = qbt_client(downloads).await?;
        let rules = qbt.rules().await?;
        let linker = match series {
            Some(_) => Some(downloads.services.store.read(link::Linker::load)?),
            None => None,
        };
        Ok::<_, CoreError>((qbt, rules, linker))
    };
    let one = downloads.rules.lock().await;
    let (qbt, rules, linker) = match read.await {
        Ok(read) => read,
        Err(e) => {
            tracing::debug!("no rules read to find what {} replaces: {e}", result.name);
            return Ok(Vec::new());
        }
    };
    // Which series a folder fills, when the subscription named one
    let fills = |path: &str| {
        linker
            .as_ref()
            .and_then(|l| l.find(path))
            .map(|id| Some(id) == series)
    };
    let twins = rewire::twins(&rules, &result.name, asked, &result.save_path, fills);
    if twins.is_empty() {
        return Ok(twins);
    }
    // The engine suffixed the new rule beside the plain-named one: the show's episodes are
    // in that one's folder. A rule that kept the asked name kept its own folder too.
    let plain = asked
        .filter(|a| !result.name.eq_ignore_ascii_case(a))
        .and_then(|a| twins.iter().find(|t| t.eq_ignore_ascii_case(a)));
    if move_in
        && let Some(plain) = plain
        && let Some(folder) = native::rule_save_path(&rules[plain.as_str()]).map(str::to_string)
        && paths::norm(&folder) != paths::norm(&result.save_path)
        && let Some(def) = rules.get(&result.name)
    {
        qbt.set_rule(&result.name, &rewire::rehomed(def, &folder))
            .await?;
        result.save_path = folder;
    }
    remove_rules(&qbt, backend, rules, &twins, one).await?;
    Ok(twins)
}

/// Removes the rules `names` from `rules` (all of qBittorrent's, as just read under
/// `one`, the rules lock) and only them: their torrents and files stay, and a feed goes
/// with its rule unless a rule not in `names` still reads it. anirss removes its own
/// subscriptions, feed and all, as its Unsubscribe does, so a rule whose feed a kept rule
/// reads loses only the rule there.
async fn remove_rules(
    qbt: &QbtClient,
    backend: &DownloadsBackend,
    mut rules: serde_json::Value,
    names: &[String],
    one: tokio::sync::MutexGuard<'_, ()>,
) -> Result<(), CoreError> {
    if names.is_empty() {
        return Ok(());
    }
    let reads = |def: &serde_json::Value| -> Vec<String> {
        def["affectedFeeds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .filter(|u| !u.is_empty())
            .map(str::to_string)
            .collect()
    };
    if let DownloadsBackend::Anirss(_) = backend {
        let kept: serde_json::Value = rules
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(n, _)| !names.contains(n))
                    .map(|(n, d)| (n.clone(), d.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let (shared, own): (Vec<String>, Vec<String>) = names.iter().cloned().partition(|t| {
            reads(&rules[t.as_str()])
                .iter()
                .any(|u| rewire::feed_shared(&kept, "", u))
        });
        for name in &shared {
            qbt.remove_rule(name).await?;
        }
        drop(one);
        if !own.is_empty() {
            backend.remove(&own, false, false, false).await?;
        }
        return Ok(());
    }
    let feeds = qbt.feeds().await?;
    for name in names {
        let def = rules
            .as_object_mut()
            .and_then(|m| m.remove(name))
            .unwrap_or_default();
        qbt.remove_rule(name).await?;
        for url in reads(&def) {
            if rewire::feed_shared(&rules, "", &url) {
                continue;
            }
            for (path, _) in feeds.iter().filter(|(_, u)| *u == url) {
                qbt.remove_item(path).await?;
            }
        }
    }
    drop(one);
    Ok(())
}

/// `Call::KeepSubscription`: of the rules that follow one show, `keep` stays and the
/// rules in `others` go, rules only (#1496). Their torrents and files stay, and a feed
/// `keep` still reads stays with it. A rule of `others` already gone is passed over;
/// `keep` itself must be there, or nothing is removed.
pub fn keep_subscription(
    downloads: &Arc<Downloads>,
    title: String,
    keep: String,
    others: Vec<String>,
) -> Result<u64, CoreError> {
    let keep = keep.trim().to_string();
    if keep.is_empty() {
        return Err(CoreError::invalid(
            "keep",
            anibeam_contract::i18n::tr("core-downloads-rule-needs-name", &[]),
        ));
    }
    let mut drop_these: Vec<String> = Vec::new();
    for name in others {
        let name = name.trim().to_string();
        if !name.is_empty() && name != keep && !drop_these.contains(&name) {
            drop_these.push(name);
        }
    }
    if drop_these.is_empty() {
        return Err(CoreError::invalid(
            "others",
            anibeam_contract::i18n::tr("core-downloads-nothing-to-remove", &[]),
        ));
    }
    let title = match title.trim() {
        "" => keep.clone(),
        t => t.to_string(),
    };
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::KeepSubscription, move |_| async move {
            let backend = DownloadsBackend::open(&owner).await?;
            // Not beside a follow of the same show, which retires rules too
            let _follow = owner.follows.lock().await;
            let qbt = qbt_client(&owner).await?;
            let one = owner.rules.lock().await;
            let rules = qbt.rules().await?;
            if !rules.get(&keep).is_some_and(serde_json::Value::is_object) {
                return Err(CoreError::service(
                    qbt::SERVICE,
                    "rule_missing",
                    anibeam_contract::i18n::tr(
                        "core-downloads-no-rule",
                        &[("name", keep.as_str().into())],
                    ),
                ));
            }
            let removed: Vec<String> = drop_these
                .into_iter()
                .filter(|n| rules.get(n).is_some_and(serde_json::Value::is_object))
                .collect();
            remove_rules(&qbt, &backend, rules, &removed, one).await?;
            Ok(Finished {
                plain: Some(anibeam_contract::words!(
                    "core-downloads-kept-subscription",
                    title = &title
                )),
                level: Level::Info,
                message: if removed.is_empty() {
                    format!("{title} keeps {keep}; the others were gone already")
                } else {
                    format!("{title} keeps {keep}; removed {}", removed.join(", "))
                },
                body: EventBody::SubscriptionKept {
                    title,
                    kept: keep,
                    removed,
                },
            })
        }))
}

/// Points anirss's new rule at the feed the search read, narrowed by the
/// words the endpoint can answer, and puts every narrowing word in the
/// rule.
/// `searched` is the feed anirss would make for the query the endpoint was
/// asked.
async fn rewire_subscription(
    downloads: &Downloads,
    ctx: &Arc<JobCtx>,
    result: &mut Subscribed,
    searched: &str,
    items: &[Release],
    terms: &rewire::LocalTerms,
) -> Result<(), CoreError> {
    if searched.is_empty() || searched == result.feed_url {
        return Ok(());
    }
    let feed_url = tightest_feed(&downloads.services, ctx, searched, &terms.must, items).await;
    if feed_url == result.feed_url {
        return Ok(());
    }
    let qbt = qbt_client(downloads).await?;
    let rules = qbt.rules().await?;
    let Some(def) = rules.get(&result.name) else {
        return Err(CoreError::service(
            "anirss",
            "rule_missing",
            anibeam_contract::i18n::tr(
                "core-downloads-client-no-rule",
                &[("name", result.name.as_str().into())],
            ),
        ));
    };
    let def = rewire::narrowed(def, terms, &feed_url);
    swap_feed(
        &qbt,
        &rules,
        &result.name,
        &def,
        &result.feed_url,
        &feed_url,
    )
    .await?;
    result.feed_url = feed_url;
    result.must_contain = def["mustContain"].as_str().unwrap_or("").to_string();
    result.must_not_contain = def["mustNotContain"].as_str().unwrap_or("").to_string();
    Ok(())
}

/// Moves rule `name` from `old_url` to `new_url`, `def` being the rule as
/// it should read. In this order, so qBittorrent never holds the rule
/// unnarrowed beside a feed with articles: the rule first, then the old
/// feed out (unless another rule reads it), then the new feed in, in the
/// old one's place.
async fn swap_feed(
    qbt: &QbtClient,
    rules: &serde_json::Value,
    name: &str,
    def: &serde_json::Value,
    old_url: &str,
    new_url: &str,
) -> Result<(), CoreError> {
    qbt.set_rule(name, def).await?;
    let feeds = qbt.feeds().await?;
    let old = feeds
        .iter()
        .find(|(_, url)| *url == old_url)
        .map(|(path, _)| path.clone());
    if let Some(path) = &old
        && !rewire::feed_shared(rules, name, old_url)
    {
        qbt.remove_item(path).await?;
    }
    qbt.add_feed(new_url, old.as_deref().unwrap_or(name))
        .await?;
    Ok(())
}

/// The narrowest feed the endpoint itself can answer. Starting from the
/// search the feed carries, each narrowing word is tried in it, and a word
/// stays when the feed still holds every picked release and holds fewer
/// than before ("Helluva Boss TBK" works behind the proxy where "Helluva Boss S03
/// TBK" finds nothing). Only what the feed returns decides, so it works the
/// same for any endpoint whose feed carries a search. A feed that cannot be
/// read rejects that word; the rule keeps every word either way.
async fn tightest_feed(
    services: &Arc<Services>,
    ctx: &Arc<JobCtx>,
    feed_url: &str,
    words: &[String],
    items: &[Release],
) -> String {
    const MAX_PROBES: usize = 4;
    let Some((key, base)) = rewire::search_param(feed_url) else {
        return feed_url.to_string();
    };
    if words.is_empty() || items.is_empty() {
        return feed_url.to_string();
    }
    let Ok(http) = endpoint_http(services).await else {
        return feed_url.to_string();
    };
    let http = &http;
    let Ok(now) = feed::read(http, feed_url).await else {
        return feed_url.to_string();
    };
    let words: Vec<&String> = words.iter().take(MAX_PROBES).collect();
    let mut best = (feed_url.to_string(), now.len());
    let mut search = base.trim().to_string();
    for (n, word) in words.iter().enumerate() {
        let field = if word.contains(' ') {
            format!("\"{word}\"")
        } else {
            word.to_string()
        };
        let candidate = format!("{search} {field}");
        ctx.progress(
            n as u64,
            Some(words.len() as u64),
            &anibeam_contract::i18n::tr(
                "core-downloads-trying-search",
                &[("search", candidate.as_str().into())],
            ),
        );
        let url = rewire::with_search(feed_url, &key, &candidate);
        let Ok(entries) = feed::read(http, &url).await else {
            continue;
        };
        if entries.len() < best.1 && rewire::holds_all(&entries, items) {
            best = (url, entries.len());
            search = candidate;
        }
    }
    best.0
}

pub fn download(
    downloads: &Arc<Downloads>,
    items: Vec<Release>,
    name: Option<String>,
) -> Result<u64, CoreError> {
    download_with(downloads, items, name, DownloadOptions::default())
}

/// `download` with what anirss cannot be asked for: the new torrents read in
/// order, and episodes they replace (`downloads::replace`). The engine adds
/// the torrents; the rest is applied once qBittorrent lists them. The add
/// itself is the same call, so a failure there changes nothing: nothing is
/// cancelled and nothing is recorded.
pub fn download_with(
    downloads: &Arc<Downloads>,
    items: Vec<Release>,
    name: Option<String>,
    options: DownloadOptions,
) -> Result<u64, CoreError> {
    download_telling(downloads, items, name, options, None)
}

/// `download_with`, and `tell` hears what the client was handed once it was:
/// the info hashes a caller follows the torrents by (a room member's Get
/// media, #889). A failed add drops `tell` unanswered.
pub fn download_telling(
    downloads: &Arc<Downloads>,
    items: Vec<Release>,
    name: Option<String>,
    options: DownloadOptions,
    tell: Option<tokio::sync::oneshot::Sender<AddedTorrents>>,
) -> Result<u64, CoreError> {
    if items.is_empty() {
        return Err(CoreError::invalid(
            "items",
            anibeam_contract::i18n::tr("core-downloads-nothing-selected", &[]),
        ));
    }
    // A magnet's scheme in any case reaches the client as `magnet:?`
    let items: Vec<Release> = items
        .into_iter()
        .map(|mut r| {
            r.link = anibeam_foundation::magnet::normalize(&r.link);
            r
        })
        .collect();
    let owner = downloads.clone();
    // What rolls is held back before anything else is asked of it, so a
    // held episode gets no followup that would wait days for its torrent
    let roll_settings = settings::read(&owner.services)?.rolling;
    let plan = rolling::plan(
        &items,
        &options,
        &roll_settings,
        name.as_deref(),
        anibeam_foundation::time::now_secs(),
    );
    let followups = replace::prepare(&owner.services.store, &plan.now, &options)?;
    let home = show_folder(&owner.services, options.series)?;
    let mut plan = plan;
    for roll in &mut plan.rolls {
        roll.home = home.clone();
    }
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::Download, move |_| async move {
            let backend = DownloadsBackend::open(&owner).await?;
            let result = backend
                .download(&plan.now, name.as_deref(), home.as_deref())
                .await?;
            // An anirss older than save_path put them under its own root
            move_home(&owner, &plan.now, &result, home.as_deref());
            let mut extra = replace::describe(&options, &followups);
            extra.push_str(&rolling::describe(&plan));
            rolling::after_add(&owner, plan.rolls, &plan.now, &result.hashes).await;
            if let Some(tell) = tell {
                let _ = tell.send(result.clone());
            }
            if options != DownloadOptions::default() || !followups.is_empty() {
                match qbt_client(&owner).await {
                    Ok(qbt) => replace::after_add(&owner, &qbt, &items, &options, followups).await,
                    Err(e) => tracing::warn!("download not followed: {e}"),
                }
            }
            Ok(Finished {
                plain: Some(anibeam_contract::words!(
                    "core-downloads-added",
                    count = result.count
                )),
                level: Level::Info,
                message: format!(
                    "Added {} to {} under {}{extra}",
                    plural(result.count, "torrent", "torrents"),
                    owner.torrent_name(),
                    result.save_path
                ),
                body: EventBody::TorrentsAdded { result },
            })
        }))
}

/// The folder of the library show a download is for, which the torrents
/// are saved straight into: the show is already on disk, so its episodes go
/// where it is, never under anirss's root as a second folder. None when the
/// download is for no library show, the folder is gone, or the client keeps
/// its files on another machine, whose paths are its own.
fn show_folder(services: &Services, series: Option<u64>) -> Result<Option<String>, CoreError> {
    let Some(id) = series else { return Ok(None) };
    let home = AnirssHome::of(&services.paths);
    let (path, s) = services.store.read(move |c| {
        let path = c
            .query_row(
                "SELECT path FROM series WHERE id = ?1 AND kind = 'show' AND missing_since IS NULL",
                [id as i64],
                |r| r.get::<_, String>(0),
            )
            .ok();
        Ok((path, settings::load_stored(c, &home)?))
    })?;
    Ok(path.filter(|p| settings::files_here(&s) && still_there(Some(p)).is_some()))
}

/// A show folder anirss will take as save_path: still on disk, and a name
/// with no control characters, which anirss refuses.
pub(crate) fn still_there(path: Option<&str>) -> Option<&str> {
    path.filter(|p| !p.chars().any(char::is_control) && std::path::Path::new(p).is_dir())
}

/// Moves new single-episode torrents into their show's folder when an
/// anirss that predates save_path put them under its own root. Waits for
/// qBittorrent to list them first, since a move asked for a hash it does
/// not hold yet is dropped without a word, and moves only those still where
/// anirss put them, so a torrent the client already had for another show
/// stays put. A batch stays where it landed: moved in beside loose episodes
/// it would make them read as films. Only when this machine sees both
/// folders, so a client on another host is left alone.
pub(crate) fn move_home(
    downloads: &Arc<Downloads>,
    items: &[Release],
    added: &AddedTorrents,
    home: Option<&str>,
) {
    let Some(home) = home.map(|h| h.trim_end_matches(['/', '\\']).to_string()) else {
        return;
    };
    let saved = added.save_path.trim_end_matches(['/', '\\']).to_string();
    if saved == home || added.hashes.len() != items.len() {
        return;
    }
    let local = std::path::Path::new(&saved)
        .parent()
        .is_some_and(|base| base.is_dir());
    if !local || !std::path::Path::new(&home).is_dir() {
        return;
    }
    let hashes: Vec<String> = items
        .iter()
        .zip(&added.hashes)
        .filter(|(r, _)| {
            let f = facts::read(r);
            !f.batch && f.episode.is_some()
        })
        .map(|(_, h)| h.to_lowercase())
        .collect();
    if hashes.is_empty() {
        return;
    }
    let downloads = downloads.clone();
    let handle = downloads.services.handle.clone();
    handle.spawn(async move {
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Ok(qbt) = qbt_client(&downloads).await else {
                continue;
            };
            let Ok(listed) = qbt.torrents_named(&hashes).await else {
                continue;
            };
            if listed.len() < hashes.len() {
                continue;
            }
            let here: Vec<String> = listed
                .iter()
                .filter(|t| t.save_path.trim_end_matches(['/', '\\']) == saved)
                .map(|t| t.hash.clone())
                .collect();
            if here.is_empty() {
                return;
            }
            match qbt.set_location(&here, &home).await {
                Ok(()) => tracing::info!("moved {} into {home}", here.len()),
                Err(e) => tracing::warn!("download not moved into {home}: {e}"),
            }
            return;
        }
        tracing::warn!("download not moved into {home}: the client never listed it");
    });
}

/// A link into the films' folder. With `needs_video` it is checked for a
/// video once the client knows its files, as a download with
/// `DownloadOptions::needs_video` is (`replace`).
pub fn movie(
    downloads: &Arc<Downloads>,
    link: String,
    needs_video: bool,
) -> Result<u64, CoreError> {
    let link = anibeam_foundation::magnet::normalize(&link);
    let scheme = |s: &str| {
        link.get(..s.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(s))
    };
    if !(scheme("magnet:") || scheme("http://") || scheme("https://")) {
        return Err(CoreError::invalid(
            "link",
            anibeam_contract::i18n::tr("core-downloads-movie-link", &[]),
        ));
    }
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::Download, move |_| async move {
            let backend = DownloadsBackend::open(&owner).await?;
            let result = backend.movie(&link).await?;
            if needs_video {
                match (
                    replace::video_followup(&link, &result),
                    qbt_client(&owner).await,
                ) {
                    (Some(f), Ok(qbt)) => {
                        let options = DownloadOptions {
                            needs_video: true,
                            ..Default::default()
                        };
                        replace::after_add(&owner, &qbt, &[], &options, vec![f]).await
                    }
                    (None, _) => tracing::debug!("film not checked for a video: no hash"),
                    (_, Err(e)) => tracing::warn!("film not checked for a video: {e}"),
                }
            }
            Ok(Finished {
                plain: Some(anibeam_contract::words!("core-downloads-added-movie")),
                level: Level::Info,
                message: format!("Added a movie to {}", result.save_path),
                body: EventBody::TorrentsAdded { result },
            })
        }))
}

/// What a magnet link names, for the shell to match it to a show before it is
/// downloaded (#1391): its hash, its `dn`, the show that name is a release of
/// and the episode it names. A link that is not a magnet with a hash comes
/// back with an empty hash, never an error, so the shell can say so in place.
pub fn read_magnet(link: &str) -> MagnetLink {
    let link = link.trim();
    let Some(hash) = anibeam_foundation::magnet::hash(link) else {
        return MagnetLink::default();
    };
    let name = anibeam_foundation::magnet::name(link).unwrap_or_default();
    let f = facts::read_name(&name);
    let mut show = anibeam_releases::titles::folder_name(&name);
    // A scene name spells its words with dots: Example.Show.S01E03
    if !show.contains(' ') && show.contains(['.', '_']) {
        show = show.replace(['.', '_'], " ");
    }
    MagnetLink {
        hash,
        show: show.split_whitespace().collect::<Vec<_>>().join(" "),
        episode: if f.batch { None } else { f.episode },
        batch: f.batch,
        name,
    }
}

/// Refuses `folder` for a removal with files when it is a library show's own folder: a
/// subscription made from a show's page saves there (#267), beside episodes it never
/// downloaded, so its files go only with the show, from the show's page.
pub(crate) fn not_a_library_show(services: &Services, folder: &str) -> Result<(), CoreError> {
    let want = paths::real(folder);
    let shows: Vec<(String, String)> = services.store.read(|c| {
        let mut stmt = c.prepare(
            "SELECT path, folder_name FROM series WHERE kind = 'show' AND missing_since IS NULL",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    })?;
    match shows.iter().find(|(path, _)| paths::real(path) == want) {
        Some((_, name)) => Err(CoreError::invalid(
            "files",
            anibeam_contract::i18n::tr(
                "core-downloads-library-folder",
                &[("folder", folder.into()), ("name", name.as_str().into())],
            ),
        )),
        None => Ok(()),
    }
}

pub fn control(
    downloads: &Arc<Downloads>,
    hashes: Vec<String>,
    action: TorrentAction,
) -> Result<u64, CoreError> {
    let hashes: Vec<String> = hashes
        .into_iter()
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .collect();
    if hashes.is_empty() {
        return Err(CoreError::invalid(
            "hashes",
            anibeam_contract::i18n::tr("core-downloads-no-torrents-named", &[]),
        ));
    }
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::ControlTorrents, move |_| async move {
            let client = qbt_client(&owner).await?;
            let verb = match &action {
                TorrentAction::Stop => {
                    client.stop(&hashes).await?;
                    "Stopped"
                }
                TorrentAction::Start => {
                    client.start(&hashes).await?;
                    "Started"
                }
                TorrentAction::Delete { files } => {
                    client.delete(&hashes, *files).await?;
                    if *files {
                        "Deleted, files included,"
                    } else {
                        "Removed"
                    }
                }
                TorrentAction::Sequential { on } => {
                    client.set_sequential(&hashes, *on).await?;
                    if *on {
                        "Set download in order on for"
                    } else {
                        "Set download in order off for"
                    }
                }
                TorrentAction::FirstLastPieces { on } => {
                    client.set_first_last(&hashes, *on).await?;
                    if *on {
                        "Set first and last pieces first on for"
                    } else {
                        "Set first and last pieces first off for"
                    }
                }
            };
            let n = hashes.len() as u64;
            let said = match &action {
                TorrentAction::Stop => {
                    Some(anibeam_contract::words!("core-downloads-paused", count = n))
                }
                TorrentAction::Start => Some(anibeam_contract::words!(
                    "core-downloads-resumed",
                    count = n
                )),
                TorrentAction::Delete { files: true } => Some(anibeam_contract::words!(
                    "core-downloads-deleted-with-files",
                    count = n
                )),
                TorrentAction::Delete { files: false } => Some(anibeam_contract::words!(
                    "core-downloads-removed-from-list",
                    count = n
                )),
                TorrentAction::Sequential { .. } | TorrentAction::FirstLastPieces { .. } => None,
            };
            Ok(Finished {
                plain: said,
                level: Level::Info,
                message: format!(
                    "{verb} {}",
                    plural(hashes.len() as u64, "torrent", "torrents")
                ),
                body: EventBody::TorrentsControlled { hashes, action },
            })
        }))
}

/// `Call::RemoveShow`: the subscription, the torrents, the files, as far
/// as asked, each step only once the one before it held. The file targets
/// are read and checked first, so a refusal removes nothing at all.
#[allow(clippy::too_many_arguments)]
pub fn remove_show(
    downloads: &Arc<Downloads>,
    title: String,
    rule: Option<String>,
    hashes: Vec<String>,
    torrents: bool,
    files: bool,
    series: Option<u64>,
) -> Result<u64, CoreError> {
    let rule = rule.map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
    let hashes: Vec<String> = hashes
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect();
    let torrents = torrents || files;
    let takes_torrents = torrents && !hashes.is_empty();
    let takes_files = files && (!hashes.is_empty() || series.is_some());
    if rule.is_none() && !takes_torrents && !takes_files {
        return Err(CoreError::invalid(
            "show",
            anibeam_contract::i18n::tr("core-downloads-nothing-to-remove", &[]),
        ));
    }
    // The name the plain line gives the show; with none, it says "the show" in its own words
    let named = if title.trim().is_empty() {
        rule.clone()
    } else {
        Some(title.trim().to_string())
    };
    let title = named.clone().unwrap_or_else(|| "the show".to_string());
    let owner = downloads.clone();
    Ok(owner
        .services
        .jobs
        .clone()
        .start(JobKind::RemoveShow, move |_| async move {
            // A client on another machine wrote its files there: they are out
            // of the trash's reach, and its own delete takes them instead.
            let here = settings::files_here(&load_settings(&owner.services).await?);
            let client_deletes_files = takes_files && takes_torrents && !here;
            // What the torrents wrote, read before they go, and the series' folder
            let mut candidates = Vec::new();
            if takes_files && here && !hashes.is_empty() {
                let client = qbt_client(&owner).await?;
                for t in client.torrents().await? {
                    if hashes.contains(&t.hash.to_ascii_lowercase()) {
                        candidates.push(trash::Candidate::Torrent {
                            content: t.content_path,
                            save_path: t.save_path,
                        });
                    }
                }
            }
            let mut sources = Vec::new();
            if takes_files {
                let (series_path, all_sources) = owner.services.store.read(|c| {
                    let path: Option<String> = match series {
                        Some(id) => c
                            .query_row("SELECT path FROM series WHERE id = ?1", [id as i64], |r| {
                                r.get(0)
                            })
                            .ok(),
                        None => None,
                    };
                    let mut stmt = c.prepare("SELECT path FROM sources")?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
                    let mut all = Vec::new();
                    for row in rows {
                        all.push(row?);
                    }
                    Ok((path, all))
                })?;
                if let Some(path) = series_path {
                    candidates.push(trash::Candidate::Series { path });
                }
                sources = all_sources;
            }
            let home = std::env::home_dir();
            let targets = if takes_files {
                trash::targets(&candidates, &sources, home.as_deref())?
            } else {
                Vec::new()
            };

            if let Some(name) = &rule {
                let backend = DownloadsBackend::open(&owner).await?;
                backend
                    .remove(std::slice::from_ref(name), false, false, false)
                    .await?;
            }
            if takes_torrents {
                // Never the client's own delete-with-files on this machine:
                // what goes, goes to the trash
                qbt_client(&owner)
                    .await?
                    .delete(&hashes, client_deletes_files)
                    .await?;
            }
            if !targets.is_empty() {
                let paths = targets.clone();
                tokio::task::spawn_blocking(move || trash::move_to_trash(&paths))
                    .await
                    .map_err(|e| CoreError::Internal {
                        message: format!("trash: {e}"),
                    })??;
            }

            let mut parts = Vec::new();
            if rule.is_some() {
                parts.push("the subscription".to_string());
            }
            if takes_torrents {
                parts.push(plural(hashes.len() as u64, "torrent", "torrents"));
            }
            if client_deletes_files {
                parts.push("their files on the torrent client".to_string());
            }
            if !targets.is_empty() {
                parts.push(format!(
                    "{} {}",
                    plural(targets.len() as u64, "path", "paths"),
                    trash::WHERE
                ));
            }
            let what = match parts.len() {
                0 => "nothing".to_string(),
                1 => parts[0].clone(),
                _ => format!(
                    "{} and {}",
                    parts[..parts.len() - 1].join(", "),
                    parts[parts.len() - 1]
                ),
            };
            Ok(Finished {
                plain: Some(match &named {
                    Some(name) => {
                        anibeam_contract::words!("core-downloads-removed-show", title = name)
                    }
                    None => anibeam_contract::words!("core-downloads-removed-the-show"),
                }),
                level: Level::Info,
                message: format!("Removed {title}: {what}"),
                body: EventBody::ShowRemoved {
                    title,
                    rule,
                    hashes: if takes_torrents { hashes } else { Vec::new() },
                    trashed: targets
                        .iter()
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect(),
                },
            })
        }))
}

/// Marks each rule whose feed belongs to one of the core's sources that answers JSON as
/// one that cannot fetch new episodes (#536). The rules come from qBittorrent on either
/// engine, so the core's own sources judge them both: every installed one, switched off
/// for search or not, since its subscriptions are still read.
async fn follow_rules(services: &Arc<Services>, rules: &mut [SubscriptionRule]) {
    let owner = services.clone();
    let Ok(sources) = tokio::task::spawn_blocking(move || {
        anibeam_releases::repos::fillers(&owner)
            .into_iter()
            .map(|r| r.endpoint)
            .collect::<Vec<anibeam_releases::Endpoint>>()
    })
    .await
    else {
        return;
    };
    for rule in rules.iter_mut() {
        rule.followable = anibeam_releases::endpoints::follows(&sources, &rule.feed_url, None);
    }
}

/// Not a job: the page asks on open and after every change. The list
/// arrives as `SubscriptionsRead`, a failure as `DownloadsUnavailable`,
/// both at debug level so a page polling an absent server writes nothing
/// into the log.
pub fn list_rules(downloads: &Arc<Downloads>) -> Result<Reply, CoreError> {
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        let outcome = match DownloadsBackend::open(&owner).await {
            Ok(backend) => backend.subscriptions().await.map(|rules| (backend, rules)),
            Err(e) => Err(e),
        };
        match outcome {
            Ok((backend, mut rules)) => {
                // What is followed, for the episode watch (#215); a link that
                // failed says nothing about what is followed, so it is kept
                if link_rules(&owner.services, &mut rules) {
                    watch::remember(&owner, &rules).await;
                }
                follow_rules(&owner.services, &mut rules).await;
                owner.services.bus.debug(
                    Stage::Downloads,
                    format!(
                        "{} read",
                        plural(rules.len() as u64, "subscription", "subscriptions")
                    ),
                    EventBody::SubscriptionsRead {
                        rules: rules.clone(),
                    },
                );
                prune::after_read(&owner, &backend, &rules).await;
            }
            Err(error) => {
                owner.services.bus.debug(
                    Stage::Downloads,
                    format!("subscriptions not read: {}", plain(&error)),
                    EventBody::DownloadsUnavailable {
                        what: "subscriptions".to_string(),
                        error,
                    },
                );
            }
        };
    });
    Ok(Reply::Ok)
}

/// Not a job either: the page polls this while it is open.
pub fn list_torrents(downloads: &Arc<Downloads>) -> Result<Reply, CoreError> {
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        let began = std::time::Instant::now();
        let outcome = async {
            let client = qbt_client(&owner).await?;
            let mut torrents = client.torrents().await?;
            // Which torrent each library file came from (#241); a failure
            // only leaves them for the next read
            if let Err(e) = origins::record_from(&owner.services, Some(&client), &torrents).await {
                tracing::debug!("origins not recorded: {e}");
            }
            // The files of each unfinished torrent, so a batch shows each
            // episode's progress; a single file adds nothing to the torrent's
            for t in torrents.iter_mut().filter(|t| t.progress < 1.0) {
                match client.files(&t.hash).await {
                    Ok(files) if files.len() > 1 => t.files = files,
                    Ok(_) => {}
                    Err(e) => tracing::debug!("files of {} not read: {e}", t.name),
                }
            }
            let transfer = client.transfer().await?;
            if owner.unattended_allowed() {
                replace::tick(&owner.services, &client, &torrents).await;
                rolling::tick(&owner, client.as_ref(), &torrents).await;
            }
            Ok::<_, CoreError>((torrents, transfer))
        }
        .await;
        match outcome {
            Ok((mut torrents, transfer)) => {
                let mut shows = link_torrents(&owner.services, &mut torrents);
                replace::annotate(&owner.services, &mut torrents);
                rolling::annotate(&owner.services, &mut torrents);
                let films: std::collections::HashSet<u64> = shows
                    .iter()
                    .filter(|s| s.kind == SeriesKind::Movie)
                    .map(|s| s.series_id)
                    .collect();
                let downloading = downloading_of(&torrents, &films);
                let moved: Vec<u64> = {
                    let mut st = owner.state();
                    st.torrent.connected = true;
                    st.torrent.message.clear();
                    st.torrents_at = Some(std::time::Instant::now());
                    let due = due_for_announcing(
                        &mut st.announced,
                        &downloading,
                        std::time::Instant::now(),
                    );
                    st.downloading = downloading;
                    st.films = films;
                    st.writing = writing_of(&torrents);
                    // A file said whole after this read began is whole, whatever the read
                    // found; one said whole before it is the read's to tell
                    st.written.retain(|_, at| *at > began);
                    let State {
                        writing, written, ..
                    } = &mut *st;
                    writing.retain(|f| !written.contains_key(f));
                    due
                };
                schedule_reread(&owner);
                for show in shows.iter_mut() {
                    overlay_cubes(&owner, show.series_id, &mut show.cubes, None);
                }
                // A series whose downloading episodes (or, every so often,
                // their progress) changed reads anew on every page that shows it
                if !moved.is_empty() {
                    let images = owner.services.paths.images_dir();
                    if let Ok(mut cards) = owner.services.store.read(|c| {
                        let snap = anibeam_library::snapshot::Snapshot::load(
                            c,
                            &images,
                            anibeam_foundation::time::now(),
                            Some(&moved),
                        )?;
                        Ok(moved
                            .iter()
                            .filter_map(|id| snap.card(*id))
                            .collect::<Vec<SeriesCard>>())
                    }) {
                        overlay(&owner, &mut cards);
                        owner.services.bus.debug(
                            Stage::Downloads,
                            format!(
                                "{} downloading changed",
                                plural(cards.len() as u64, "series", "series")
                            ),
                            EventBody::SeriesChanged { series: cards },
                        );
                    }
                }
                owner.services.bus.debug(
                    Stage::Downloads,
                    format!(
                        "{} read",
                        plural(torrents.len() as u64, "torrent", "torrents")
                    ),
                    EventBody::TorrentsRead {
                        torrents,
                        transfer,
                        shows,
                    },
                )
            }
            Err(error) => {
                {
                    let mut st = owner.state();
                    st.torrent.connected = false;
                    st.torrent.message = plain(&error);
                }
                owner.services.bus.debug(
                    Stage::Downloads,
                    format!("torrents not read: {}", plain(&error)),
                    EventBody::DownloadsUnavailable {
                        what: "torrents".to_string(),
                        error,
                    },
                )
            }
        };
    });
    Ok(Reply::Ok)
}

/// The episodes of one series that a torrent is still writing, by number,
/// with how far each is (0 to 1).
type Downloading = BTreeMap<u32, f64>;

/// How often the progress of an episode that keeps downloading is announced
/// as a change of its series, so a page that shows it moves without a
/// reload on every torrent read.
const PROGRESS_EVERY: std::time::Duration = std::time::Duration::from_secs(10);

/// How often the core looks at the torrents again by itself while anything
/// downloads, so an episode that just finished plays within seconds.
const REREAD_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// After a torrent read: while anything still downloads, one more read in
/// `REREAD_EVERY`, and only one at a time however many reads land meanwhile.
fn schedule_reread(downloads: &Arc<Downloads>) {
    let again = {
        let mut st = downloads.state();
        let want = !st.downloading.is_empty() && !st.rereading;
        st.rereading |= want;
        want
    };
    if again {
        let later = downloads.clone();
        downloads.services.handle.spawn(async move {
            tokio::time::sleep(REREAD_EVERY).await;
            later.state().rereading = false;
            let _ = list_torrents(&later);
        });
    }
}

/// The episodes each linked series has in an unfinished torrent, and how far
/// each is: a file of a batch that is not done (and not skipped) with the
/// file's progress, or a single-episode torrent that is not done with the
/// torrent's. An episode two torrents carry counts at the further one. A
/// torrent of one of `films` carries the film, its episode 1, at the
/// torrent's progress, whatever its name reads as (#1500).
fn downloading_of(
    torrents: &[Torrent],
    films: &std::collections::HashSet<u64>,
) -> HashMap<u64, Downloading> {
    let mut out: HashMap<u64, Downloading> = HashMap::new();
    for t in torrents.iter().filter(|t| t.progress < 1.0) {
        let Some(id) = t.series_id else { continue };
        let whole = |n: f64| (n.is_finite() && n >= 1.0 && n.fract() == 0.0).then_some(n as u32);
        let eps: Vec<(u32, f64)> = if films.contains(&id) {
            film_progress(t).map(|p| (1, p)).into_iter().collect()
        } else if t.files.is_empty() {
            t.episode
                .and_then(whole)
                .map(|n| (n, t.progress))
                .into_iter()
                .collect()
        } else {
            t.files
                .iter()
                .filter(|f| f.progress < 1.0 && f.priority != 0)
                .filter_map(|f| f.episode.and_then(whole).map(|n| (n, f.progress)))
                .collect()
        };
        for (n, progress) in eps {
            let progress = if progress.is_finite() {
                progress.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let at = out.entry(id).or_default().entry(n).or_insert(progress);
            *at = at.max(progress);
        }
    }
    out
}

/// How far a film's torrent has written the film, while it still is: the torrent's progress,
/// or for one with several files the furthest unfinished video among them, so a film whose
/// video is whole while its extras still come is not downloading (#1500).
fn film_progress(t: &Torrent) -> Option<f64> {
    if t.files.is_empty() {
        return Some(t.progress);
    }
    t.files
        .iter()
        .filter(|f| {
            f.progress < 1.0 && f.priority != 0 && anibeam_foundation::names::is_video(&f.name)
        })
        .map(|f| f.progress)
        .reduce(f64::max)
}

/// A path as one key whatever string reaches it: resolved on disk when it
/// exists (a symlinked source, a doubled slash), else tidied as text.
fn path_key(p: &str) -> std::path::PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| std::path::Path::new(p).components().collect())
}

/// Every file an unfinished torrent is still writing: each unfinished,
/// wanted file of a batch, or a single file's content path.
fn writing_of(torrents: &[Torrent]) -> std::collections::HashSet<std::path::PathBuf> {
    let mut out = std::collections::HashSet::new();
    for t in torrents.iter().filter(|t| t.progress < 1.0) {
        if t.files.is_empty() {
            if !t.content_path.is_empty() {
                out.insert(path_key(&t.content_path));
            }
            continue;
        }
        for f in t
            .files
            .iter()
            .filter(|f| f.progress < 1.0 && f.priority != 0)
        {
            out.insert(path_key(&format!(
                "{}/{}",
                t.save_path.trim_end_matches('/'),
                f.name
            )));
        }
    }
    out
}

/// Delete all on a show (#1483): every subscription whose folder is `series` goes, so the
/// next episode is not downloaded and the show does not come back. Linked the way the
/// Downloads page links a rule to its show. The series counts even once the scan after the
/// delete finds its folder empty. Rules that cannot be read are said only for a show the
/// last read found followed: otherwise downloads are most likely not set up.
pub fn stop_following(downloads: &Arc<Downloads>, series: u64, title: String) {
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        // Whether the last read of the rules found it followed: a failure then is worth
        // saying, and with none it most likely means downloads are not set up
        let read = owner.services.store.read(move |c| {
            let followed: bool = c.query_row(
                "SELECT EXISTS (SELECT 1 FROM follows WHERE series_id = ?1)",
                [series as i64],
                |r| r.get(0),
            )?;
            Ok((link::Linker::load_keeping(c, series)?, followed))
        });
        let (linker, followed) = match read {
            Ok(read) => read,
            Err(e) => {
                tracing::warn!("subscriptions of {title} not read: {e}");
                return;
            }
        };
        let fills = move |save_path: &str| linker.find(save_path) == Some(series);
        match unfollow(&owner, &fills).await {
            Ok(names) if names.is_empty() => {}
            Ok(names) => {
                let forgot = owner
                    .services
                    .store
                    .write_async(move |c| {
                        c.execute("DELETE FROM follows WHERE series_id = ?1", [series as i64])?;
                        Ok(())
                    })
                    .await;
                if let Err(e) = forgot {
                    tracing::warn!("{title} still held as followed until the next read: {e}");
                }
                owner.services.bus.say(
                    Level::Info,
                    Stage::Downloads,
                    anibeam_contract::words!("core-downloads-unfollowed", title = &title),
                    format!("Stopped following {title}"),
                    EventBody::Notice,
                );
                for name in names {
                    owner.services.bus.debug(
                        Stage::Downloads,
                        format!("subscription {name} removed"),
                        EventBody::SubscriptionRemoved { name },
                    );
                }
            }
            Err(e) if !followed => {
                tracing::debug!("subscriptions of {title} not read: {}", plain(&e));
            }
            Err(e) => {
                owner.services.bus.say(
                    Level::Warn,
                    Stage::Downloads,
                    anibeam_contract::words!("core-downloads-unfollow-failed", title = &title),
                    format!("Could not stop following {title}: {}", plain(&e)),
                    EventBody::DownloadsUnavailable {
                        what: "unsubscribe".to_string(),
                        error: e,
                    },
                );
            }
        }
    });
}

/// Delete all on a show (#1495): each torrent of the series that carries one of `episodes`,
/// the ones its sheet named as downloading, leaves the client, so it cannot finish and bring
/// the show back. One that finished since the sheet opened goes too: its file was left out of
/// the trash while it was downloading. A torrent of one episode goes with its file. A batch
/// goes without its data, and only the named episodes' files are deleted, so its extras and
/// anything else the sheet did not name stay; those are deleted only when the client's files
/// are this machine's. A torrent on an episode the sheet did not name stays. A film's
/// torrent carries the film, so it goes with its data when the sheet named the film as
/// downloading (#1500). Linked as the Downloads page links a torrent, with the series kept
/// even once its folder reads empty.
pub fn stop_downloading(
    downloads: &Arc<Downloads>,
    series: u64,
    episodes: Vec<u32>,
    title: String,
) {
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        let outcome = async {
            let here = settings::files_here(&load_settings(&owner.services).await?);
            let client = qbt_client(&owner).await?;
            let (linker, film) = owner.services.store.read(move |c| {
                use rusqlite::OptionalExtension as _;
                let row: Option<(String, String)> = c
                    .query_row(
                        "SELECT kind, path FROM series WHERE id = ?1",
                        [series as i64],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                // A film's series path is its video file
                let film = row.and_then(|(kind, path)| {
                    (SeriesKind::from_column(&kind) == Some(SeriesKind::Movie)).then_some(path)
                });
                Ok((link::Linker::load_keeping(c, series)?, film))
            })?;
            // Linked by path first, so only this series' torrents have their files read
            let mut torrents: Vec<Torrent> = client
                .torrents()
                .await?
                .into_iter()
                .filter(|t| linker.find_torrent(t) == Some(series))
                .collect();
            for t in torrents.iter_mut() {
                match client.files(&t.hash).await {
                    Ok(files) if files.len() > 1 => t.files = files,
                    Ok(_) => {}
                    Err(e) => tracing::debug!("files of {} not read: {e}", t.name),
                }
                read_episodes(t);
            }
            let named = |n: Option<f64>| {
                n.is_some_and(|n| n.fract() == 0.0 && n >= 1.0 && episodes.contains(&(n as u32)))
            };
            let (mut whole, mut batches, mut files) = (Vec::new(), Vec::new(), Vec::new());
            for t in &torrents {
                if let Some(path) = &film {
                    if episodes.is_empty() {
                        continue;
                    }
                    if t.files.is_empty() {
                        whole.push(t.hash.to_ascii_lowercase());
                        continue;
                    }
                    // A folder or a pack: the film's own video goes, its extras and any
                    // other film in it stay
                    let save = std::path::Path::new(&t.save_path);
                    let name = std::path::Path::new(path).file_name();
                    let mine: Vec<std::path::PathBuf> = t
                        .files
                        .iter()
                        .map(|f| save.join(&f.name))
                        .filter(|f| path_key(&f.to_string_lossy()) == path_key(path))
                        .collect();
                    let mine = if mine.is_empty() {
                        // The client's paths are another machine's: match by file name
                        t.files
                            .iter()
                            .map(|f| save.join(&f.name))
                            .filter(|f| name.is_some() && f.file_name() == name)
                            .collect()
                    } else {
                        mine
                    };
                    batches.push(t.hash.to_ascii_lowercase());
                    files.extend(mine);
                    continue;
                }
                if t.files.is_empty() {
                    if named(t.episode) {
                        whole.push(t.hash.to_ascii_lowercase());
                    }
                    continue;
                }
                let mine: Vec<&TorrentFile> = t
                    .files
                    .iter()
                    .filter(|f| f.priority != 0 && named(f.episode))
                    .collect();
                if mine.is_empty() {
                    continue;
                }
                batches.push(t.hash.to_ascii_lowercase());
                let save = std::path::Path::new(&t.save_path);
                files.extend(mine.iter().map(|f| save.join(&f.name)));
            }
            if !whole.is_empty() {
                client.delete(&whole, true).await?;
            }
            if !batches.is_empty() {
                client.delete(&batches, false).await?;
            }
            if here {
                for f in &files {
                    match std::fs::remove_file(f) {
                        Ok(()) => {}
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(e) => tracing::warn!("{} not deleted: {e}", f.display()),
                    }
                }
            }
            Ok::<_, CoreError>(whole.len() + batches.len())
        }
        .await;
        match outcome {
            Ok(0) => {}
            Ok(n) => {
                owner.services.bus.info(
                    Stage::Downloads,
                    format!(
                        "{} of {title} stopped and removed",
                        plural(n as u64, "download", "downloads")
                    ),
                    EventBody::Notice,
                );
                let _ = list_torrents(&owner);
            }
            Err(e) => {
                owner.services.bus.say(
                    Level::Warn,
                    Stage::Downloads,
                    anibeam_contract::words!("core-downloads-not-stopped", title = &title),
                    format!("The download of {title} was not stopped: {}", plain(&e)),
                    EventBody::DownloadsUnavailable {
                        what: "torrents".to_string(),
                        error: e,
                    },
                );
            }
        }
    });
}

/// The client's rules that `fills` takes, removed with neither torrents nor files: the
/// delete before took what was on disk. Their names.
#[cfg(not(feature = "phone"))]
async fn unfollow(
    downloads: &Arc<Downloads>,
    fills: &(dyn Fn(&str) -> bool + Send + Sync),
) -> Result<Vec<String>, CoreError> {
    let backend = DownloadsBackend::open(downloads).await?;
    let names: Vec<String> = backend
        .subscriptions()
        .await?
        .into_iter()
        .filter(|r| fills(&r.save_path))
        .map(|r| r.name)
        .collect();
    if !names.is_empty() {
        backend.remove(&names, false, false, false).await?;
    }
    Ok(names)
}

/// The phone keeps its subscriptions itself.
#[cfg(feature = "phone")]
async fn unfollow(
    downloads: &Arc<Downloads>,
    fills: &(dyn Fn(&str) -> bool + Send + Sync),
) -> Result<Vec<String>, CoreError> {
    phone::unfollow(&downloads.services, fills)
}

/// After episode files went to the trash (#266): each torrent that held one of them leaves
/// the client too, so the same release can be downloaded again (the client refuses a torrent
/// it already has) and nothing is left behind under Files missing. A season pack goes when
/// any of its episodes does; the files of it still on disk stay where they are, since a
/// torrent's data is never asked for. A torrent still downloading is left alone. Only a
/// client on this machine, whose paths are the library's own; with no client set up, or one
/// that does not answer, nothing happens and nothing is said.
pub fn drop_torrents_of(downloads: &Arc<Downloads>, gone: Vec<std::path::PathBuf>) {
    if gone.is_empty() {
        return;
    }
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        let Ok(s) = load_settings(&owner.services).await else {
            return;
        };
        if !settings::files_here(&s) {
            return;
        }
        let Ok(client) = qbt_client(&owner).await else {
            return;
        };
        let Ok(torrents) = client.torrents().await else {
            return;
        };
        let gone: Vec<std::path::PathBuf> = gone.iter().map(|p| gone_key(p)).collect();
        let mut hashes: Vec<String> = Vec::new();
        for t in torrents.iter().filter(|t| t.progress >= 1.0) {
            let held = match held(&t.content_path, &gone) {
                Held::Yes => true,
                Held::No => false,
                // A folder a deleted file sat under: the torrent's own file list says
                // whether it was one of them, so a torrent saved straight into a shared
                // folder is not taken for every file deleted there
                Held::Maybe => match client.files(&t.hash).await {
                    Ok(files) => files.iter().any(|f| {
                        gone.contains(&gone_key(&std::path::Path::new(&t.save_path).join(&f.name)))
                    }),
                    Err(_) => false,
                },
            };
            if held {
                hashes.push(t.hash.to_ascii_lowercase());
            }
        }
        if hashes.is_empty() {
            return;
        }
        match client.delete(&hashes, false).await {
            Ok(()) => {
                owner.services.bus.info(
                    Stage::Downloads,
                    format!(
                        "{} of the deleted files removed from the torrent client",
                        plural(hashes.len() as u64, "torrent", "torrents")
                    ),
                    EventBody::Notice,
                );
                let _ = list_torrents(&owner);
            }
            Err(e) => {
                owner.services.bus.say(
                    Level::Warn,
                    Stage::Downloads,
                    anibeam_contract::words!("core-downloads-deleted-still-listed"),
                    format!("The torrents of the deleted files stay in the client: {e}"),
                    EventBody::Notice,
                );
            }
        }
    });
}

/// A trashed path as one key: its folder resolved on disk (the file itself is gone), so a
/// symlinked library source still meets the client's own path.
fn gone_key(p: &std::path::Path) -> std::path::PathBuf {
    match (
        p.parent().and_then(|d| std::fs::canonicalize(d).ok()),
        p.file_name(),
    ) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => p.components().collect(),
    }
}

enum Held {
    Yes,
    No,
    Maybe,
}

/// Whether a torrent's content held one of `gone`: it is one of the paths, or a folder one
/// of them sat under, which only the torrent's file list can settle.
fn held(content: &str, gone: &[std::path::PathBuf]) -> Held {
    if content.trim().is_empty() {
        return Held::No;
    }
    // A content path that still exists resolves on disk; a deleted file resolves through
    // its folder, the same way the gone paths did
    let c = std::fs::canonicalize(content.trim())
        .unwrap_or_else(|_| gone_key(std::path::Path::new(content.trim())));
    if gone.contains(&c) {
        Held::Yes
    } else if gone.iter().any(|g| g.starts_with(&c)) {
        Held::Maybe
    } else {
        Held::No
    }
}

/// Whether a torrent is still writing this file.
pub fn is_writing(downloads: &Downloads, path: &str) -> bool {
    let st = downloads.state();
    !st.writing.is_empty() && st.writing.contains(&path_key(path))
}

/// The torrent client has just said the download at `content` is done, and
/// `path` is a file of it: Play takes that file at once instead of after the
/// next torrent read. A torrent no series links to yet, such as one saved into
/// a folder for a show the library does not have, gets no read of its own, so
/// the last read before it finished would refuse the file until something else
/// read the torrents again (#1640). A fresh read follows, so what the library
/// shows as downloading catches up too. A file outside `content` is left as
/// the last read had it, since another torrent may still be writing it.
pub fn written(downloads: &Arc<Downloads>, content: &str, path: &str) -> bool {
    // An empty path would hold every file
    if content.trim().is_empty() {
        return false;
    }
    let file = path_key(path);
    if !file.starts_with(path_key(content)) {
        return false;
    }
    let was = {
        let mut st = downloads.state();
        st.written.insert(file.clone(), std::time::Instant::now());
        st.writing.remove(&file)
    };
    if was {
        let _ = list_torrents(downloads);
    }
    true
}

/// What the library below asks of the downloads (#854).
impl anibeam_library::Incoming for Downloads {
    fn overlay(self: Arc<Self>, cards: &mut [SeriesCard]) {
        overlay(&self, cards);
    }

    fn overlay_detail(self: Arc<Self>, detail: &mut SeriesDetail) {
        overlay_detail(&self, detail);
    }

    fn is_writing(&self, path: &str) -> bool {
        is_writing(self, path)
    }

    fn files_gone(self: Arc<Self>, gone: Vec<std::path::PathBuf>) {
        drop_torrents_of(&self, gone);
    }

    fn stop_following(self: Arc<Self>, series: u64, title: String) {
        stop_following(&self, series, title);
    }

    fn stop_downloading(self: Arc<Self>, series: u64, episodes: Vec<u32>, title: String) {
        stop_downloading(&self, series, episodes, title);
    }

    fn files_arrived(self: Arc<Self>) {
        origins::after_scan(&self);
    }
}

/// The series whose downloads are worth a `SeriesChanged` now, and the
/// record of what went out updated to match: one whose set of downloading
/// episodes differs from the last announcement (or that finished), at once;
/// one whose only change is progress in whole percent, once `PROGRESS_EVERY`
/// has passed since the last.
fn due_for_announcing(
    announced: &mut HashMap<u64, (std::time::Instant, BTreeMap<u32, u8>)>,
    now_downloading: &HashMap<u64, Downloading>,
    at: std::time::Instant,
) -> Vec<u64> {
    let mut due: BTreeSet<u64> = BTreeSet::new();
    announced.retain(|id, _| {
        let kept = now_downloading.contains_key(id);
        if !kept {
            due.insert(*id);
        }
        kept
    });
    for (id, eps) in now_downloading {
        let pct: BTreeMap<u32, u8> = eps
            .iter()
            .map(|(n, p)| (*n, (p * 100.0).floor() as u8))
            .collect();
        let go = match announced.get(id) {
            None => true,
            Some((_, last)) if last.keys().ne(pct.keys()) => true,
            Some((sent, last)) => {
                *last != pct && at.saturating_duration_since(*sent) >= PROGRESS_EVERY
            }
        };
        if go {
            announced.insert(*id, (at, pct));
            due.insert(*id);
        }
    }
    due.into_iter().collect()
}

/// Lays the downloading episodes over a cube row: an episode a torrent is
/// still writing is `t`, not on disk, whatever the scan found. Watched
/// episodes keep their mark. Returns how many on-disk cubes it turned.
fn overlay_cubes(
    downloads: &Downloads,
    id: u64,
    cubes: &mut String,
    known: Option<&HashMap<u64, Downloading>>,
) -> u64 {
    let st;
    let map = match known {
        Some(m) => m,
        None => {
            st = downloads.state();
            &st.downloading
        }
    };
    match map.get(&id) {
        Some(eps) => lay(eps, cubes),
        None => 0,
    }
}

fn lay(eps: &Downloading, cubes: &mut String) -> u64 {
    let mut codes: Vec<char> = cubes.chars().collect();
    let mut turned = 0;
    for n in eps.keys() {
        if let Some(c) = codes.get_mut((*n as usize).wrapping_sub(1))
            && matches!(*c, 'd' | 'g' | 'm' | 'f')
        {
            if *c == 'd' {
                turned += 1;
            }
            *c = 't';
        }
    }
    *cubes = codes.into_iter().collect();
    turned
}

/// The library's cards with what is still downloading laid over them, and
/// a fresh torrent read asked for when the last one is stale and something
/// was downloading then. With nothing downloading it asks for nothing: the
/// Downloads page's poll is what starts the overlay.
pub fn overlay(downloads: &Arc<Downloads>, cards: &mut [SeriesCard]) {
    let stale = {
        let st = downloads.state();
        for card in cards.iter_mut() {
            let turned = overlay_cubes(downloads, card.id, &mut card.cubes, Some(&st.downloading));
            card.episodes_on_disk = card.episodes_on_disk.saturating_sub(turned);
            card.downloading = st.downloading.get(&card.id).map_or_else(Vec::new, |eps| {
                eps.iter()
                    .map(|(n, p)| EpisodeDownload {
                        number: *n,
                        progress: *p,
                    })
                    .collect()
            });
        }
        !st.downloading.is_empty()
            && st
                .torrents_at
                .is_none_or(|at| at.elapsed() > std::time::Duration::from_secs(10))
    };
    if stale {
        downloads.state().torrents_at = Some(std::time::Instant::now());
        let _ = list_torrents(downloads);
    }
}

/// How far a torrent has written an episode of a series, while one is still
/// on it; None for an episode that is whole (or that no torrent carries).
pub fn episode_progress(downloads: &Downloads, series: u64, number: f64) -> Option<f64> {
    let st = downloads.state();
    let eps = st.downloading.get(&series)?;
    if st.films.contains(&series) {
        return eps.values().next().copied();
    }
    if !(number >= 1.0 && number.fract() == 0.0) {
        return None;
    }
    eps.get(&(number as u32)).copied()
}

/// A series' detail with what is still downloading laid over it: the card as
/// `overlay` leaves it, each downloading episode marked with its progress
/// (a file being written is on disk and still not playable), and next up
/// moved past any of them to the next episode that is whole, else none.
pub fn overlay_detail(downloads: &Arc<Downloads>, detail: &mut SeriesDetail) {
    overlay(downloads, std::slice::from_mut(&mut detail.card));
    mark_downloading(detail, &|path| is_writing(downloads, path));
}

/// Marks the episodes whose file a torrent is still writing. An episode
/// whose new copy is coming but whose file here is whole (a replacement)
/// stays playable.
fn mark_downloading(detail: &mut SeriesDetail, writing: &dyn Fn(&str) -> bool) {
    if detail.card.downloading.is_empty() {
        return;
    }
    // A film's file is its download whatever number its name reads as (#1500)
    let film = detail.card.kind == SeriesKind::Movie;
    let progress_of = |n: f64| {
        detail
            .card
            .downloading
            .iter()
            .find(|d| film || f64::from(d.number) == n)
            .map(|d| d.progress)
    };
    let marks: Vec<Option<f64>> = detail
        .episodes
        .iter()
        .map(|e| progress_of(e.number).filter(|_| writing(&e.path)))
        .collect();
    for (e, m) in detail.episodes.iter_mut().zip(&marks) {
        e.downloading = *m;
        if m.is_some() {
            e.next_up = false;
        }
    }
    let Some(next) = detail.next_up else { return };
    let Some(at) = detail.episodes.iter().position(|e| e.file == next) else {
        return;
    };
    if marks[at].is_none() {
        return;
    }
    let after = detail.episodes[at + 1..]
        .iter()
        .zip(&marks[at + 1..])
        .find(|(_, m)| m.is_none())
        .map(|(e, _)| e.file);
    detail.next_up = after;
    for e in detail.episodes.iter_mut() {
        e.next_up = Some(e.file) == after;
    }
}

/// At most four `.torrent` metadata fetches run at once so opening a show with
/// dozens of batches does not burst an indexer and get half of them dropped.
static INSPECT_SLOTS: std::sync::LazyLock<tokio::sync::Semaphore> =
    std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(4));

/// Bumped whenever a search for a different query starts so stale queued
/// inspections from an earlier show drop their permit without fetching.
static INSPECT_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static LAST_SEARCH_QUERY: std::sync::LazyLock<std::sync::Mutex<String>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(String::new()));

fn note_search_query(query: &str) {
    if let Ok(mut last) = LAST_SEARCH_QUERY.lock()
        && !last.eq_ignore_ascii_case(query)
    {
        *last = query.to_string();
        INSPECT_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Not a job: the show view asks once per batch that names no range.
pub fn inspect_release(services: &Arc<Services>, link: String) -> Result<Reply, CoreError> {
    let link = link.trim().to_string();
    let owner = services.clone();
    let epoch = INSPECT_GEN.load(std::sync::atomic::Ordering::Relaxed);
    services.handle.spawn(async move {
        let _permit = INSPECT_SLOTS.acquire().await.ok();
        if INSPECT_GEN.load(std::sync::atomic::Ordering::Relaxed) != epoch {
            return;
        }
        let inspected = async {
            let http = endpoint_http(&owner).await?;
            contents::inspect(&http, &link).await
        }
        .await;
        let summary = match inspected {
            Ok(found) => found,
            Err(e) => {
                tracing::debug!("release not inspected: {}", plain(&e));
                contents::Inspection::default()
            }
        };
        owner.bus.debug(
            Stage::Downloads,
            format!(
                "{} in a release",
                plural(summary.episodes.len() as u64, "episode", "episodes")
            ),
            EventBody::ReleaseInspected {
                link,
                episodes: summary.episodes,
                files: summary.files,
                videos: summary.videos,
                folders: summary.folders,
                extras: summary.extras,
            },
        );
    });
    Ok(Reply::Ok)
}

/// Not a job: opening a show reads its feed. The core fetches the feed
/// itself rather than through anirss, which has no route for it; the URL
/// is the one anirss registered, API key and all, and never leaves this
/// machine but to its own host.
pub fn read_feed(services: &Arc<Services>, url: String, tag: String) -> Result<Reply, CoreError> {
    let url = url.trim().to_string();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(CoreError::invalid(
            "url",
            anibeam_contract::i18n::tr("core-downloads-feed-url", &[]),
        ));
    }
    let owner = services.clone();
    services.handle.spawn(async move {
        let outcome = async {
            let http = endpoint_http(&owner).await?;
            feed::read(&http, &url).await
        }
        .await;
        match outcome {
            Ok(entries) => owner.bus.debug(
                Stage::Downloads,
                format!(
                    "{} read from {}",
                    plural(entries.len() as u64, "feed entry", "feed entries"),
                    anibeam_net::host_shown(&url)
                ),
                EventBody::FeedRead { tag, entries },
            ),
            Err(error) => owner.bus.debug(
                Stage::Downloads,
                format!("feed not read: {}", plain(&error)),
                EventBody::DownloadsUnavailable {
                    what: "feed".to_string(),
                    error,
                },
            ),
        };
    });
    Ok(Reply::Ok)
}

/// `Call::RepairSubscription`: a shorter search for the rule's feed, word
/// by word from the end, until the endpoint answers with releases; the
/// dropped words go into the rule. Nothing changes when the feed already
/// finds something, or when no shorter search does.
pub fn repair_subscription(downloads: &Arc<Downloads>, name: String) -> Result<u64, CoreError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr("core-downloads-rule-needs-name", &[]),
        ));
    }
    let owner = downloads.clone();
    Ok(owner
        .services.jobs
        .clone()
        .start(JobKind::RepairSubscription, move |ctx| async move {
            let qbt = qbt_client(&owner).await?;
            let rules = qbt.rules().await?;
            let def = rules.get(&name).cloned().ok_or_else(|| {
                CoreError::service(
                    qbt::SERVICE,
                    "rule_missing",
                    anibeam_contract::i18n::tr("core-downloads-no-rule", &[("name", name.as_str().into())]),
                )
            })?;
            let url = def["affectedFeeds"][0].as_str().unwrap_or("").to_string();
            let host = anibeam_net::host_shown(&url);
            let (key, value) = rewire::search_param(&url).ok_or_else(|| {
                CoreError::service(
                    &host,
                    "no_search",
                    anibeam_contract::i18n::tr("core-downloads-feed-no-search", &[]),
                )
            })?;
            let http = endpoint_http(&owner.services).await?;
            let now = feed::read(&http, &url).await?;
            if !now.is_empty() {
                return Ok(Finished {
                    plain: Some(anibeam_contract::words!("core-downloads-no-repair", name = &name)),
                    level: Level::Info,
                    message: format!(
                        "{name} needs no repair: its feed finds {}",
                        plural(now.len() as u64, "release", "releases")
                    ),
                    body: EventBody::SubscriptionRepaired {
                        name,
                        must_contain: def["mustContain"].as_str().unwrap_or("").to_string(),
                        found: now.len() as u64,
                    },
                });
            }
            let fields = rewire::positive_fields(&value);
            let tries: Vec<usize> = (1..fields.len()).rev().take(4).collect();
            for (n, k) in tries.iter().enumerate() {
                let candidate = fields[..*k].join(" ");
                ctx.progress(
                    n as u64,
                    Some(tries.len() as u64),
                    &anibeam_contract::i18n::tr(
                        "core-downloads-trying-search",
                        &[("search", candidate.as_str().into())],
                    ),
                );
                let next = rewire::with_search(&url, &key, &candidate);
                let entries = feed::read(&http, &next).await?;
                if entries.is_empty() {
                    continue;
                }
                let terms = rewire::local_terms(&value, &candidate);
                let narrowed = rewire::narrowed(&def, &terms, &next);
                swap_feed(&qbt, &rules, &name, &narrowed, &url, &next).await?;
                let must = narrowed["mustContain"].as_str().unwrap_or("").to_string();
                return Ok(Finished {
                    plain: Some(anibeam_contract::words!("core-downloads-repaired", name = &name)),
                    level: Level::Info,
                    message: format!(
                        "Repaired {name}: {host} is searched for \"{candidate}\" ({}) and the rule keeps {}",
                        plural(entries.len() as u64, "release", "releases"),
                        describe_terms(&terms)
                    ),
                    body: EventBody::SubscriptionRepaired {
                        name,
                        must_contain: must,
                        found: entries.len() as u64,
                    },
                });
            }
            Err(CoreError::service(
                &host,
                "repair_failed",
                anibeam_contract::i18n::tr(
                    "core-downloads-repair-failed",
                    &[("search", fields.first().cloned().unwrap_or_default().into())],
                ),
            ))
        }))
}

/// Not a job: the show view reads its rule on open and while a fresh
/// subscription settles.
pub fn read_rule(downloads: &Arc<Downloads>, name: String) -> Result<Reply, CoreError> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(CoreError::invalid(
            "name",
            anibeam_contract::i18n::tr("core-downloads-rule-needs-name", &[]),
        ));
    }
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        let outcome = async {
            let qbt = qbt_client(&owner).await?;
            let rules = qbt.rules().await?;
            let def = rules.get(&name).cloned().ok_or_else(|| {
                CoreError::service(
                    qbt::SERVICE,
                    "rule_missing",
                    anibeam_contract::i18n::tr(
                        "core-downloads-no-rule",
                        &[("name", name.as_str().into())],
                    ),
                )
            })?;
            let matching = qbt.matching_articles(&name).await?;
            let text = |k: &str| def[k].as_str().unwrap_or("").to_string();
            Ok::<_, CoreError>(RuleView {
                name: name.clone(),
                enabled: def["enabled"].as_bool().unwrap_or(true),
                must_contain: text("mustContain"),
                must_not_contain: text("mustNotContain"),
                save_path: def["savePath"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .or_else(|| def["torrentParams"]["save_path"].as_str())
                    .unwrap_or("")
                    .to_string(),
                feeds: def["affectedFeeds"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|u| u.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default(),
                last_match: text("lastMatch"),
                matching,
            })
        }
        .await;
        match outcome {
            Ok(rule) => owner.services.bus.debug(
                Stage::Downloads,
                format!(
                    "rule {} read: {} accepted",
                    rule.name,
                    plural(rule.matching.len() as u64, "article", "articles")
                ),
                EventBody::RuleRead { rule },
            ),
            Err(error) => owner.services.bus.debug(
                Stage::Downloads,
                format!("rule not read: {}", plain(&error)),
                EventBody::DownloadsUnavailable {
                    what: "rule".to_string(),
                    error,
                },
            ),
        };
    });
    Ok(Reply::Ok)
}

/// Fills each rule's `show` from the library. A library that cannot be
/// read leaves them empty: the rules still stand on their own. False then.
fn link_rules(services: &Services, rules: &mut [SubscriptionRule]) -> bool {
    let images = services.paths.images_dir();
    let linked = services.store.read(|c| {
        let linker = link::Linker::load(c)?;
        let ids: Vec<Option<u64>> = rules.iter().map(|r| linker.find(&r.save_path)).collect();
        let wanted: Vec<u64> = ids.iter().flatten().copied().collect();
        let shows = link::shows(c, &images, anibeam_foundation::time::now(), &wanted)?;
        Ok((ids, shows))
    });
    match linked {
        Ok((ids, shows)) => {
            for (rule, id) in rules.iter_mut().zip(ids) {
                rule.show = id.and_then(|id| shows.get(&id).cloned());
            }
            true
        }
        Err(e) => {
            tracing::warn!("subscriptions not linked to the library: {e}");
            false
        }
    }
}

/// Sets each torrent's `series_id` and returns those series, once each.
fn link_torrents(services: &Services, torrents: &mut [Torrent]) -> Vec<ShowLink> {
    let images = services.paths.images_dir();
    let linked = services.store.read(|c| {
        let linker = link::Linker::load(c)?;
        let ids: Vec<Option<u64>> = torrents.iter().map(|t| linker.find_torrent(t)).collect();
        let wanted: Vec<u64> = ids.iter().flatten().copied().collect();
        let shows = link::shows(c, &images, anibeam_foundation::time::now(), &wanted)?;
        Ok((ids, shows))
    });
    match linked {
        Ok((ids, shows)) => {
            for (t, id) in torrents.iter_mut().zip(ids) {
                t.series_id = id;
                read_episodes(t);
            }
            let mut out: Vec<ShowLink> = shows.into_values().collect();
            out.sort_by_key(|s| s.series_id);
            out
        }
        Err(e) => {
            tracing::warn!("torrents not linked to the library: {e}");
            Vec::new()
        }
    }
}

/// Reads from a torrent's name, and its files' names, which episodes it carries.
fn read_episodes(t: &mut Torrent) {
    let f = facts::read_name(&t.name);
    t.batch = f.batch || !t.files.is_empty();
    t.episode = if t.batch { None } else { f.episode };
    for file in t.files.iter_mut() {
        file.episode = facts::read_name(&file.name).episode;
    }
}

/// Saves the settings and the two secrets, each secret three-state as
/// `SetTrackerCredentials` has it, then drops everything built from the
/// old ones: the sidecar (its environment carried the password), the
/// torrent client's session, the last status.
pub fn set_settings(
    downloads: &Downloads,
    mut settings: DownloadSettings,
    anirss_token: Option<&str>,
    torrent_password: Option<&str>,
) -> Result<Reply, CoreError> {
    // Anibeam's own listens on this machine; an address left over from a
    // client elsewhere would have it started at somebody else's port.
    // The same for one of the user's own on this machine: its port is theirs.
    if settings.torrent_mode == TorrentMode::Managed && !settings::fits_managed(&settings) {
        settings.torrent_url = own_address(&downloads.services)?;
        settings.torrent_username = managed::USERNAME.to_string();
    }
    let before = settings::read(&downloads.services)?;
    settings::validate(&mut settings, &before.saved_clients)?;
    match anirss_token.map(str::trim) {
        Some("") => {
            downloads
                .services
                .secrets()
                .delete(settings::ANIRSS_TOKEN)?;
        }
        Some(token) => {
            downloads
                .services
                .secrets()
                .set(settings::ANIRSS_TOKEN, token)?;
        }
        None => {}
    }
    // A password is the one secret where whitespace can be the point, so
    // it is not trimmed; only an empty one is a removal. It is the password
    // of the client in use; Anibeam's own has none to set.
    if let Some(key) = settings::active_password_key(&settings) {
        match torrent_password {
            Some("") => {
                downloads.services.secrets().delete(&key)?;
            }
            Some(pw) => {
                downloads.services.secrets().set(&key, pw)?;
            }
            None => {}
        }
    }
    let gone: Vec<String> = before
        .saved_clients
        .iter()
        .filter(|old| !settings.saved_clients.iter().any(|c| c.id == old.id))
        .map(|old| settings::password_key(&old.id))
        .collect();
    let engine = (settings.engine != before.engine).then_some(settings.engine);
    restart(downloads, settings)?;
    if let Some(engine) = engine {
        let on = match engine {
            DownloadsEngine::Anirss => "anirss",
            DownloadsEngine::Native => "Anibeam's own engine",
        };
        downloads.services.bus.info(
            Stage::Downloads,
            format!("Release search now runs on {on}"),
            EventBody::Notice,
        );
    }
    // A client taken off the list takes its password with it, once the
    // list without it is saved: a failed save keeps both.
    for key in gone {
        downloads.services.secrets().delete(&key)?;
    }
    let status = status(downloads)?;
    downloads.services.bus.debug(
        Stage::Downloads,
        "downloads settings changed",
        EventBody::DownloadsStatusChanged { status },
    );
    Ok(Reply::Ok)
}

/// `SetSaveFolder`: where a new show goes on the core's own engine, then the status again.
pub fn set_save_folder(downloads: &Downloads, folder: Option<String>) -> Result<Reply, CoreError> {
    paths::set_save_folder(&downloads.services, folder.as_deref())?;
    let status = status(downloads)?;
    let message = match status.save_folder.path.as_str() {
        "" => "New downloads save to the torrent client's own folder".to_string(),
        path => format!("New downloads save to {path}"),
    };
    downloads.services.bus.info(
        Stage::Downloads,
        message,
        EventBody::DownloadsStatusChanged { status },
    );
    Ok(Reply::Ok)
}

/// Switches the downloads to the saved client `id`, or to Anibeam's own
/// when there is none. The rest of the settings stay as they are.
pub fn use_client(downloads: &Downloads, id: Option<String>) -> Result<Reply, CoreError> {
    let mut s = settings::read(&downloads.services)?;
    let in_use = match id.as_deref() {
        Some(id) => s.torrent_mode == TorrentMode::Existing && s.active_client == id,
        None => s.torrent_mode == TorrentMode::Managed,
    };
    if in_use {
        // Picking the one in use keeps its sidecar and its session
        return Ok(Reply::Ok);
    }
    let name = match id.as_deref() {
        Some(id) => {
            let c = s.saved_clients.iter().find(|c| c.id == id).ok_or_else(|| {
                CoreError::invalid(
                    "id",
                    anibeam_contract::i18n::tr(
                        "core-downloads-no-saved-client",
                        &[("id", format!("{id:?}").into())],
                    ),
                )
            })?;
            let name = c.name.clone();
            s.torrent_url = c.url.clone();
            s.torrent_username = c.username.clone();
            s.torrent_mode = TorrentMode::Existing;
            s.active_client = id.to_string();
            name
        }
        None => {
            s.torrent_url = own_address(&downloads.services)?;
            s.torrent_username = managed::USERNAME.to_string();
            s.torrent_mode = TorrentMode::Managed;
            "Anibeam's own qBittorrent".to_string()
        }
    };
    settings::validate(&mut s, &[])?;
    restart(downloads, s)?;
    let status = status(downloads)?;
    downloads.services.bus.say(
        Level::Info,
        Stage::Downloads,
        anibeam_contract::words!("core-downloads-client-switched"),
        format!("Downloads use {name}"),
        EventBody::DownloadsStatusChanged { status },
    );
    Ok(Reply::Ok)
}

/// Saves the settings and drops everything built from the old ones: the
/// sidecar (its environment names the client), both statuses, the endpoints
/// and the torrent client's session.
fn restart(downloads: &Downloads, settings: DownloadSettings) -> Result<(), CoreError> {
    downloads
        .services
        .store
        .write(move |c| settings::save(c, &settings))?;
    let mut st = downloads.state();
    if let Some(mut sc) = st.sidecar.take() {
        sc.stop();
    }
    st.anirss = AnirssStatus::default();
    st.anirss_features.clear();
    st.endpoint_sync = EndpointSync::default();
    st.torrent = TorrentClientStatus::default();
    st.endpoints.clear();
    st.qbt = None;
    st.generation += 1;
    Ok(())
}

impl Downloads {
    /// The torrent client's name for a log line, off the last status.
    fn torrent_name(&self) -> &'static str {
        TorrentClient::Qbittorrent.as_str()
    }
}

fn plural(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The two reads the tailnet host serves, each with the library's links
/// filled in and each held to `limit`, so a stopped anirss or a hung
/// torrent client costs a snapshot one half and some seconds, never the
/// whole. A timeout is a `Service` error with the code `timeout`.
pub async fn host_read(
    downloads: &Downloads,
    limit: std::time::Duration,
) -> (
    Result<Vec<SubscriptionRule>, CoreError>,
    Result<Vec<Torrent>, CoreError>,
) {
    // The host only reads: it uses a client that is already up and never
    // starts, decides or saves anything for a device that asked.
    let idle = |what: &str| {
        CoreError::service(
            what,
            "not_running",
            anibeam_contract::i18n::tr("core-downloads-host-not-running", &[]),
        )
    };
    let rules = async {
        let client = running_client(downloads)
            .await?
            .ok_or_else(|| idle("anirss"))?;
        let mut rules = client.subscriptions().await?;
        link_rules(&downloads.services, &mut rules);
        Ok(rules)
    };
    let torrents = async {
        // A client the user runs is only asked; Anibeam's own, or a mode
        // not decided yet, waits for the user to open Downloads here.
        let held = downloads.state().qbt.clone();
        let client = match held {
            Some(c) => c,
            None if load_settings(&downloads.services).await?.torrent_mode
                == TorrentMode::Existing =>
            {
                qbt_client(downloads).await?
            }
            None => return Err(idle("qBittorrent")),
        };
        let mut torrents = client.torrents().await?;
        link_torrents(&downloads.services, &mut torrents);
        Ok(torrents)
    };
    let late = |what: &str| {
        CoreError::service(
            what,
            "timeout",
            anibeam_contract::i18n::tr("core-downloads-host-late", &[]),
        )
    };
    let (rules, torrents) = tokio::join!(
        tokio::time::timeout(limit, rules),
        tokio::time::timeout(limit, torrents)
    );
    (
        rules.unwrap_or_else(|_| Err(late("anirss"))),
        torrents.unwrap_or_else(|_| Err(late("qBittorrent"))),
    )
}

#[cfg(test)]
mod tests {
    /// A film link's scheme reads in any case: an uppercase magnet starts the job, and
    /// anything that is no link is refused (#1391).
    #[test]
    fn a_film_link_takes_its_scheme_in_any_case() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let hex = "0123456789abcdef0123456789abcdef01234567";
        assert!(super::movie(&teams.downloads, format!("MAGNET:?xt=urn:btih:{hex}"), true).is_ok());
        assert!(
            super::movie(
                &teams.downloads,
                "HTTPS://example.com/a.torrent".into(),
                false
            )
            .is_ok()
        );
        assert!(super::movie(&teams.downloads, "example.com/a.torrent".into(), false).is_err());
        teams.shutdown();
    }

    /// A magnet's name reads as a release title does: the show, the episode, a batch; a link
    /// with no hash in it comes back empty (#1391).
    #[test]
    fn a_magnet_reads_as_its_show_and_episode() {
        let hex = "0123456789abcdef0123456789abcdef01234567";
        let m = super::read_magnet(&format!(
            " magnet:?xt=urn:btih:{}&dn=%5BExample%5D%20Example%20Show%20-%2003%20%5B1080p%5D.mkv&tr=udp%3A%2F%2Ftracker.example%3A1337 ",
            hex.to_uppercase()
        ));
        assert_eq!(m.hash, hex);
        assert_eq!(m.name, "[Example] Example Show - 03 [1080p].mkv");
        assert_eq!(m.show, "Example Show");
        assert_eq!(m.episode, Some(3.0));
        assert!(!m.batch);
        let scene = super::read_magnet(&format!(
            "magnet:?xt=urn:btih:{hex}&dn=Example.Show.S02E05.1080p.WEB.x264-GROUP"
        ));
        assert_eq!(scene.show, "Example Show");
        assert_eq!(scene.episode, Some(5.0));
        let batch = super::read_magnet(&format!(
            "magnet:?xt=urn:btih:{hex}&dn=%5BExample%5D%20Example%20Show%20(01-12)%20%5B1080p%5D"
        ));
        assert_eq!(batch.show, "Example Show");
        assert_eq!((batch.episode, batch.batch), (None, true));
        let film = super::read_magnet(&format!("magnet:?xt=urn:btih:{hex}&dn=Example+Film+(2001)"));
        assert_eq!(film.name, "Example Film (2001)");
        assert_eq!(film.episode, None);
        let bare = super::read_magnet(&format!("magnet:?xt=urn:btih:{hex}"));
        assert_eq!(
            (bare.hash.as_str(), bare.name.as_str(), bare.show.as_str()),
            (hex, "", "")
        );
        assert_eq!(
            super::read_magnet("magnet:?dn=Example%20Show"),
            MagnetLink::default()
        );
        assert_eq!(
            super::read_magnet("https://example.com/a.torrent"),
            MagnetLink::default()
        );
    }

    /// What `/health` lists is what the endpoint note reads, through the state: kept with
    /// the version on a read, and gone with it when anirss fails (#476).
    #[test]
    fn the_features_anirss_lists_reach_the_view_and_go_with_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let client = AnirssClient::new("http://127.0.0.1:1", "tok", http.clone());
        http.push_for(
            "/health",
            200,
            serde_json::json!({"ok": true, "version": "dev", "features": ["qbt_env_session", "endpoint_writes"]}).to_string(),
        );
        http.push_for(
            "/endpoints",
            200,
            serde_json::json!({"endpoints": []}).to_string(),
        );
        http.push_for(
            "/qbt/status",
            200,
            serde_json::json!({"url": "http://127.0.0.1:2"}).to_string(),
        );
        let reached = Reached {
            client,
            generation: teams.downloads.state().generation,
            own: true,
        };
        assert_eq!(
            teams
                .services
                .handle
                .block_on(read_anirss(&teams.downloads, &reached))
                .unwrap(),
            Read::Kept
        );
        let view = anirss_view(&teams.downloads).unwrap();
        assert_eq!((view.version.as_str(), view.endpoint_writes), ("dev", true));

        write_anirss_failure(&mut teams.downloads.state(), AnirssState::Failed, "gone");
        assert!(anirss_view(&teams.downloads).is_none());
        // Ready again by a path that reads no health: the old features are not carried.
        teams.downloads.state().anirss.state = AnirssState::Ready;
        assert!(!anirss_view(&teams.downloads).unwrap().endpoint_writes);
        teams.shutdown();
    }

    /// Reads an anirss with one endpoint installed, under settings saved with `saved` and a
    /// client built as Anibeam's own when `own`: what the view says of syncing, and whether
    /// anything was written into that anirss.
    fn read_endpoint_sync(saved: AnirssMode, own: bool) -> (EndpointSync, bool) {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        // Saved straight into the store: the settings change, the generation does not, as
        // in the gap of a save that has not bumped it yet.
        let settings = DownloadSettings {
            anirss_mode: saved,
            anirss_url: "http://anirss.test".to_string(),
            ..settings::defaults()
        };
        teams
            .services
            .store
            .write(move |c| settings::save(c, &settings))
            .unwrap();
        anibeam_releases::repos::add_custom(
            &teams.releases,
            "mine".into(),
            "https://a.example/rss?q={query}".into(),
            Vec::new(),
        )
        .unwrap();
        http.push_for(
            "/health",
            200,
            serde_json::json!({"ok": true, "version": "0.7.0", "features": ["endpoint_writes"]})
                .to_string(),
        );
        for _ in 0..3 {
            http.push_for(
                "/endpoints",
                200,
                serde_json::json!({"endpoints": []}).to_string(),
            );
        }
        http.push_for(
            "/qbt/status",
            200,
            serde_json::json!({"url": "http://127.0.0.1:2"}).to_string(),
        );
        let reached = Reached {
            client: AnirssClient::new("http://anirss.test", "tok", http.clone()),
            generation: teams.downloads.state().generation,
            own,
        };
        assert_eq!(
            teams
                .services
                .handle
                .block_on(read_anirss(&teams.downloads, &reached))
                .unwrap(),
            Read::Kept
        );
        let sync = anirss_view(&teams.downloads).unwrap().sync;
        let wrote = http
            .requests()
            .iter()
            .any(|r| r.url.contains("/endpoints") && !matches!(r.method, anibeam_net::Method::Get));
        teams.shutdown();
        (sync, wrote)
    }

    /// A server the person runs (Remote mode) is read as one the desktop never syncs
    /// endpoints into, and gets none, where Anibeam's own anirss gets the same endpoint
    /// written (#499).
    #[test]
    fn a_remote_anirss_reads_as_one_the_desktop_never_syncs_into() {
        assert_eq!(
            read_endpoint_sync(AnirssMode::Remote, false),
            (EndpointSync::Theirs, false)
        );
        // The same endpoint is written into Anibeam's own, so the check above can fail.
        assert_eq!(
            read_endpoint_sync(AnirssMode::Sidecar, true),
            (EndpointSync::Syncs, true)
        );
    }

    /// A save that has written the other mode but not bumped the generation yet does not
    /// flip the note: it follows the client the read went to, not the settings read again
    /// (#499, #523). A server the person runs stays theirs and gets nothing written, and
    /// Anibeam's own stays one the desktop syncs into.
    #[test]
    fn a_settings_save_racing_a_read_does_not_flip_the_endpoint_note() {
        assert_eq!(
            read_endpoint_sync(AnirssMode::Sidecar, false),
            (EndpointSync::Theirs, false)
        );
        assert_eq!(
            read_endpoint_sync(AnirssMode::Remote, true),
            (EndpointSync::Syncs, true)
        );
    }

    /// An [`Http`] that runs `mid` once, just before it hands over the answer for `at`:
    /// the settings change that lands while anirss is being read.
    struct SwitchMidRead {
        inner: Arc<anibeam_net::FakeHttp>,
        at: &'static str,
        mid: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    }

    impl anibeam_net::Http for SwitchMidRead {
        fn send(
            &self,
            req: HttpRequest,
        ) -> anibeam_net::BoxFuture<'_, Result<anibeam_net::HttpResponse, anibeam_net::HttpError>>
        {
            if req.url.contains(self.at)
                && let Some(mid) = recover(&self.mid).take()
            {
                mid();
            }
            self.inner.send(req)
        }
    }

    /// A save that switches anirss while the old one is read throws the read away: the
    /// state never describes the old anirss under the new settings (#523).
    #[test]
    fn a_settings_switch_while_anirss_is_read_leaves_the_old_view_out_of_the_state() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        http.push_for(
            "/health",
            200,
            serde_json::json!({"ok": true, "version": "old", "features": ["qbt_env_session"]})
                .to_string(),
        );
        http.push_for(
            "/endpoints",
            200,
            serde_json::json!({"endpoints": [{"name": "old-feed", "kind": "rss", "url": "http://127.0.0.1:4/rss"}]}).to_string(),
        );
        http.push_for(
            "/qbt/status",
            200,
            serde_json::json!({"url": "http://127.0.0.1:2", "reachable": true}).to_string(),
        );
        let switcher = teams.downloads.clone();
        let wrapped = Arc::new(SwitchMidRead {
            inner: http.clone(),
            at: "/qbt/status",
            mid: Mutex::new(Some(Box::new(move || {
                let mut s = settings::read(&switcher.services).unwrap();
                s.anirss_mode = AnirssMode::Remote;
                s.anirss_url = "http://127.0.0.1:3".to_string();
                restart(&switcher, s).unwrap();
            }))),
        });
        let client = AnirssClient::new("http://127.0.0.1:1", "tok", wrapped);
        let reached = Reached {
            client,
            generation: teams.downloads.state().generation,
            own: true,
        };
        assert_eq!(
            teams
                .services
                .handle
                .block_on(read_anirss(&teams.downloads, &reached))
                .unwrap(),
            Read::Dropped
        );

        let st = teams.downloads.state();
        assert_ne!(
            st.anirss.state,
            AnirssState::Ready,
            "the old anirss is not ready under the new settings"
        );
        assert!(st.anirss.version.is_empty());
        assert!(st.anirss.url.is_empty());
        assert!(st.anirss.qbt_url.is_empty());
        assert!(st.anirss_features.is_empty());
        assert!(
            st.endpoints.is_empty(),
            "the old anirss's endpoints stay out"
        );
        drop(st);
        assert!(anirss_view(&teams.downloads).is_none());
        teams.shutdown();
    }

    /// Repo endpoints go into an anirss by how its client was built, never by the settings
    /// read again: a save writes the new mode before it bumps the generation, and in that
    /// gap a remote server's client must not be taken for Anibeam's own (#523).
    #[test]
    fn endpoints_sync_only_into_our_own_anirss_under_the_settings_it_came_from() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let reached = |own: bool| Reached {
            client: AnirssClient::new("http://127.0.0.1:1", "tok", http.clone()),
            generation: teams.downloads.state().generation,
            own,
        };
        let own = reached(true);
        let remote = reached(false);
        assert!(syncs_into(&teams.downloads, &own));
        assert!(!syncs_into(&teams.downloads, &remote));

        // Half a save: the settings already say Anibeam's own, the bump has not landed.
        let mut s = settings::read(&teams.services).unwrap();
        s.anirss_mode = AnirssMode::Sidecar;
        teams
            .services
            .store
            .write(move |c| settings::save(c, &s))
            .unwrap();
        assert!(
            !syncs_into(&teams.downloads, &remote),
            "a remote server is never written to"
        );

        // The bump: the old sidecar's client is not synced into either.
        teams.downloads.state().generation += 1;
        assert!(!syncs_into(&teams.downloads, &own));

        teams.downloads.disable_unattended();
        assert!(
            !syncs_into(&teams.downloads, &reached(true)),
            "a sandbox never writes"
        );
        teams.shutdown();
    }

    /// A read that fails after a switch says nothing about the new anirss, so its failure
    /// is not written either; one under the settings still in use is (#523).
    #[test]
    fn a_failure_is_kept_only_under_the_settings_it_was_read_under() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let old = teams.downloads.state().generation;
        let s = settings::read(&teams.services).unwrap();
        restart(&teams.downloads, s).unwrap();
        assert!(!set_anirss_failure_at(
            &teams.downloads,
            old,
            AnirssState::Failed,
            "gone"
        ));
        assert_eq!(
            teams.downloads.state().anirss.state,
            AnirssStatus::default().state
        );
        assert!(teams.downloads.state().anirss.message.is_empty());

        let now = teams.downloads.state().generation;
        assert!(set_anirss_failure_at(
            &teams.downloads,
            now,
            AnirssState::Failed,
            "gone"
        ));
        assert_eq!(teams.downloads.state().anirss.state, AnirssState::Failed);
        teams.shutdown();
    }

    #[test]
    fn a_batch_downloads_its_unfinished_files_and_lays_them_over_the_cubes() {
        let file = |name: &str, progress: f64| TorrentFile {
            name: name.to_string(),
            size: 1,
            progress,
            priority: 1,
            episode: facts::read_name(name).episode,
        };
        let dir = "[Kumo-Subs] Kino no Tabi The Beautiful World - The Animated Series - 01~12 [1080p][Multiple Subtitle]";
        let mut t = super::qbt::tests_torrent();
        t.series_id = Some(7);
        t.progress = 0.4;
        t.files = vec![
            file(
                &format!(
                    "{dir}/[Kumo-Subs] Kino no Tabi The Beautiful World - The Animated Series - 01 [1080p][Multiple Subtitle].mkv"
                ),
                1.0,
            ),
            file(
                &format!(
                    "{dir}/[Kumo-Subs] Kino no Tabi The Beautiful World - The Animated Series - 02 [1080p][Multiple Subtitle].mkv"
                ),
                0.3,
            ),
            file(
                &format!(
                    "{dir}/[Kumo-Subs] Kino no Tabi The Beautiful World - The Animated Series - 03 [1080p][Multiple Subtitle].mkv"
                ),
                0.0,
            ),
        ];
        assert_eq!(t.files[1].episode, Some(2.0));
        let map = downloading_of(&[t], &Default::default());
        assert_eq!(map[&7], Downloading::from([(2, 0.3), (3, 0.0)]));
        let mut cubes = "dddgw".to_string();
        let eps: Downloading = [2, 3, 5, 9].into_iter().map(|n| (n, 0.5)).collect();
        assert_eq!(lay(&eps, &mut cubes), 2);
        assert_eq!(
            cubes, "dttgw",
            "a watched cube keeps its mark, one past the row is ignored"
        );
    }

    #[test]
    fn a_single_episode_torrent_downloads_at_the_torrents_progress() {
        let mut t = super::qbt::tests_torrent();
        t.series_id = Some(4);
        t.episode = Some(6.0);
        t.progress = 0.34;
        let mut twin = t.clone();
        twin.progress = 0.5;
        let mut done = t.clone();
        done.episode = Some(7.0);
        done.progress = 1.0;
        let map = downloading_of(&[t, twin, done], &Default::default());
        assert_eq!(
            map[&4],
            Downloading::from([(6, 0.5)]),
            "the further torrent counts, a finished one does not"
        );
    }

    #[test]
    fn a_films_torrent_downloads_as_its_one_film() {
        let mut t = super::qbt::tests_torrent();
        t.series_id = Some(9);
        t.episode = Some(2019.0);
        t.progress = 0.25;
        let films = std::collections::HashSet::from([9]);
        assert_eq!(
            downloading_of(std::slice::from_ref(&t), &films)[&9],
            Downloading::from([(1, 0.25)]),
            "whatever number its name reads as"
        );
        let file = |name: &str, progress: f64| TorrentFile {
            name: name.to_string(),
            size: 1,
            progress,
            priority: 1,
            episode: None,
        };
        t.files = vec![file("Film/Film.mkv", 0.6), file("Film/Booklet.pdf", 0.1)];
        assert_eq!(
            downloading_of(std::slice::from_ref(&t), &films)[&9],
            Downloading::from([(1, 0.6)]),
            "a boxed film at its video's progress"
        );
        t.files[0].progress = 1.0;
        assert!(
            downloading_of(&[t], &films).is_empty(),
            "a whole video is not downloading while the booklet still comes"
        );
    }

    #[test]
    fn announcing_follows_the_set_at_once_and_progress_every_ten_seconds() {
        let t0 = std::time::Instant::now();
        let mut sent = HashMap::new();
        let at = |eps: &[(u32, f64)]| {
            HashMap::from([(1u64, eps.iter().copied().collect::<Downloading>())])
        };
        assert_eq!(
            due_for_announcing(&mut sent, &at(&[(2, 0.10)]), t0),
            vec![1],
            "first sight"
        );
        let s = std::time::Duration::from_secs;
        assert!(
            due_for_announcing(&mut sent, &at(&[(2, 0.12)]), t0 + s(3)).is_empty(),
            "too soon"
        );
        assert!(
            due_for_announcing(&mut sent, &at(&[(2, 0.109)]), t0 + s(11)).is_empty(),
            "the same percent"
        );
        assert_eq!(
            due_for_announcing(&mut sent, &at(&[(2, 0.20)]), t0 + s(12)),
            vec![1],
            "ten seconds on"
        );
        assert!(due_for_announcing(&mut sent, &at(&[(2, 0.30)]), t0 + s(14)).is_empty());
        assert_eq!(
            due_for_announcing(&mut sent, &at(&[(2, 0.30), (3, 0.0)]), t0 + s(14)),
            vec![1],
            "a new episode is not throttled"
        );
        assert_eq!(
            due_for_announcing(&mut sent, &HashMap::new(), t0 + s(15)),
            vec![1],
            "finished"
        );
        assert!(sent.is_empty());
    }

    fn detail_of(card_downloading: &[(u32, f64)], next_up: Option<u64>) -> SeriesDetail {
        let json = serde_json::json!({
            "card": {
                "id": 1, "kind": "Show", "path": "", "title": "", "titles": {"folder": ""},
                "genres": [], "hidden": false, "missing": false, "episodes_on_disk": 0,
                "extras_on_disk": 0, "total_is_estimate": false, "watched_state": "Unknown",
                "strip": {"watched": 0.0, "aired_unwatched": 0.0, "unknown": 0.0},
                "latest_activity_at": {"secs_since_epoch": 0, "nanos_since_epoch": 0}
            },
            "genres": [], "tags": [], "synopsis": "",
            "progress": {"estimate": false, "on_disk": 0},
            "next_up": next_up,
            "episodes": (1..=4).map(|n| serde_json::json!({
                "file": 100 + n, "number": n as f64, "code": "", "path": "", "sidecars": [],
                "stopped_short": false, "watched": false, "next_up": Some(100 + n as u64) == next_up
            })).collect::<Vec<_>>(),
            "extras": [], "unmatched_files": [], "characters": [], "recommendations": [],
            "has_graph": false
        });
        let mut d: SeriesDetail = serde_json::from_value(json).expect("a detail");
        d.card.downloading = card_downloading
            .iter()
            .map(|(number, progress)| EpisodeDownload {
                number: *number,
                progress: *progress,
            })
            .collect();
        d
    }

    #[test]
    fn a_downloading_episode_is_marked_and_never_next_up() {
        let mut d = detail_of(&[(2, 0.34), (3, 0.0)], Some(102));
        mark_downloading(&mut d, &|_| true);
        let marks: Vec<Option<f64>> = d.episodes.iter().map(|e| e.downloading).collect();
        assert_eq!(marks, vec![None, Some(0.34), Some(0.0), None]);
        assert_eq!(
            d.next_up,
            Some(104),
            "next up moves past the downloading run"
        );
        assert_eq!(
            d.episodes.iter().map(|e| e.next_up).collect::<Vec<_>>(),
            vec![false, false, false, true]
        );
        let mut d = detail_of(&[(4, 0.5)], Some(104));
        mark_downloading(&mut d, &|_| true);
        assert_eq!(d.next_up, None, "nothing whole after it");
        assert!(d.episodes.iter().all(|e| !e.next_up));
        // A replacement: episode 2 has a new copy coming, but the file here is whole
        let mut d = detail_of(&[(2, 0.34)], Some(102));
        mark_downloading(&mut d, &|_| false);
        assert!(
            d.episodes.iter().all(|e| e.downloading.is_none()),
            "the old file plays"
        );
        assert_eq!(d.next_up, Some(102));
        let mut d = detail_of(&[(4, 0.5)], Some(101));
        mark_downloading(&mut d, &|_| true);
        assert_eq!(d.next_up, Some(101), "a whole next up stays");
        let mut d = detail_of(&[], Some(102));
        mark_downloading(&mut d, &|_| true);
        assert!(d.episodes.iter().all(|e| e.downloading.is_none()) && d.next_up == Some(102));
    }
    use super::testing::Teams;
    use super::*;

    #[test]
    fn describe_names_both_halves() {
        let mut status = DownloadsStatus {
            settings: settings::defaults(),
            anirss: AnirssStatus::default(),
            torrent: TorrentClientStatus::default(),
            endpoints: Vec::new(),
            save_folder: SaveFolder::default(),
        };
        status.anirss.version = "0.3.4".to_string();
        status.torrent.message = "unreachable".to_string();
        assert_eq!(
            describe(&status, false, None),
            "anirss 0.3.4 ready; qBittorrent not connected: unreachable"
        );
        status.torrent.connected = true;
        status.torrent.version = "v5.2.4".to_string();
        assert_eq!(
            describe(&status, false, Some("anirss exited")),
            "anirss is not available: anirss exited; qBittorrent v5.2.4 connected"
        );
    }

    #[test]
    fn a_torrent_held_a_deleted_file_when_it_is_the_file_or_a_folder_above_it() {
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("Show");
        std::fs::create_dir_all(&show).unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let gone = vec![root.join("Show/01.mkv")];
        let ep = show.join("01.mkv");
        assert!(matches!(held(&ep.to_string_lossy(), &gone), Held::Yes));
        assert!(matches!(held(&show.to_string_lossy(), &gone), Held::Maybe));
        assert!(matches!(
            held(&dir.path().to_string_lossy(), &gone),
            Held::Maybe
        ));
        assert!(matches!(
            held(&show.join("02.mkv").to_string_lossy(), &gone),
            Held::No
        ));
        assert!(matches!(held("", &gone), Held::No));
    }

    /// An [`Http`] that holds `/search` until the progress line has said `label`, or ten
    /// seconds have gone, so the line is read while the search is out however slow the
    /// runner is.
    struct SlowSearch {
        inner: Arc<anibeam_net::FakeHttp>,
        seen: Arc<anibeam_foundation::events::Collector>,
        label: String,
    }

    impl anibeam_net::Http for SlowSearch {
        fn send(
            &self,
            req: HttpRequest,
        ) -> anibeam_net::BoxFuture<'_, Result<anibeam_net::HttpResponse, anibeam_net::HttpError>>
        {
            Box::pin(async move {
                if req.url.contains("/search") {
                    let deadline = std::time::Instant::now() + Duration::from_secs(10);
                    while std::time::Instant::now() < deadline
                        && !self.seen.bodies().iter().any(|b| {
                            matches!(b, EventBody::JobProgress { label, .. } if *label == self.label)
                        })
                    {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
                self.inner.send(req).await
            })
        }
    }

    /// A search that starts the search helper names the endpoint it lands on from the
    /// list that start read, not from the empty one it found (#1436).
    #[cfg(unix)]
    #[test]
    fn a_search_that_starts_anirss_names_the_endpoint_from_the_list_it_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let fake = bin.path().join("anirss");
        std::fs::write(&fake, "#!/bin/sh\nexec sleep 300\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let named = anibeam_contract::i18n::tr(
            "core-downloads-search-searching-endpoint",
            &[("endpoint", "tracker".into())],
        );
        let seen = Arc::new(anibeam_foundation::events::Collector::default());
        let http = anibeam_net::FakeHttp::new();
        let slow = Arc::new(SlowSearch {
            inner: http.clone(),
            seen: seen.clone(),
            label: named.clone(),
        });
        let teams = Teams::open(dir.path(), slow);
        let mut s = settings::read(&teams.services).unwrap();
        s.anirss_mode = AnirssMode::Sidecar;
        s.anirss_command = fake.to_string_lossy().into_owned();
        s.torrent_mode = TorrentMode::Existing;
        s.torrent_url = "http://127.0.0.1:9".to_string();
        s.engine = DownloadsEngine::Anirss;
        teams
            .services
            .store
            .write(move |c| settings::save(c, &s))
            .unwrap();
        assert!(teams.downloads.state().endpoints.is_empty());
        for _ in 0..2 {
            http.push_for(
                "/health",
                200,
                serde_json::json!({"ok": true, "version": "0.5.0", "features": ["qbt_clients", "qbt_env_session"]})
                    .to_string(),
            );
        }
        http.push_for(
            "/endpoints",
            200,
            serde_json::json!({"endpoints": [{"name": "tracker", "kind": "rss", "url": "http://127.0.0.1:4/rss"}]}).to_string(),
        );
        http.push_for(
            "/qbt/status",
            200,
            serde_json::json!({"url": "http://127.0.0.1:9", "reachable": true}).to_string(),
        );
        http.push_for(
            "/search",
            200,
            serde_json::json!({"query": "Example Show", "endpoint": "tracker", "fell_back": false, "tried": [], "items": []}).to_string(),
        );
        teams.services.bus.subscribe(seen.clone());

        let job = search(&teams.downloads, "Example Show".to_string(), None).unwrap();
        let ended = |events: &[Event]| {
            events.iter().any(|e| {
                e.job.as_ref().is_some_and(|j| j.id == job)
                    && matches!(
                        e.body,
                        EventBody::ReleasesFound { .. } | EventBody::JobFailed { .. }
                    )
            })
        };
        assert!(seen.wait_for(ended, Duration::from_secs(20)));
        let events = seen.events();
        assert!(
            events
                .iter()
                .any(|e| e.job.as_ref().is_some_and(|j| j.id == job)
                    && matches!(e.body, EventBody::ReleasesFound { .. })),
            "{events:?}"
        );
        let labels: Vec<String> = events
            .into_iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == job))
            .filter_map(|e| match e.body {
                EventBody::JobProgress { label, .. } => Some(label),
                _ => None,
            })
            .collect();
        let generic = anibeam_contract::i18n::tr(
            "core-downloads-search-searching-endpoint",
            &[(
                "endpoint",
                anibeam_contract::i18n::tr("core-downloads-first-endpoint", &[]).into(),
            )],
        );
        assert!(labels.contains(&named), "{labels:?}");
        assert!(!labels.contains(&generic), "{labels:?}");
        teams.shutdown();
    }

    /// A pin of `body` on `server`, as `managed::fetch::PINNED` names the real build.
    #[cfg(unix)]
    fn test_pin(server: &managed::fetch::fake::Server, body: &[u8]) -> managed::fetch::Pin {
        use sha2::Digest;
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        let sha: String = sha2::Sha256::digest(body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        managed::fetch::Pin {
            tag: "release-test",
            url: leak(server.url("x86_64-qbittorrent-nox")),
            size: body.len() as u64,
            sha256: leak(sha),
        }
    }

    /// Runs `TestTorrentClient` on a fresh install with nothing answering, Anibeam's own
    /// client to fetch from `body` pinned as `pin`, and returns the status after it and every
    /// event of the job.
    #[cfg(unix)]
    fn test_fresh_fetch(
        teams: &Teams,
        http: &anibeam_net::FakeHttp,
        pin: managed::fetch::Pin,
        answers: bool,
    ) -> (DownloadsStatus, Vec<Event>) {
        teams.downloads.let_sandbox_find_clients();
        teams.downloads.fetch_own_qbittorrent(pin);
        // Nothing at the stock address, nothing on the new port until it starts
        http.fail_next("connection refused");
        http.fail_next("connection refused");
        if answers {
            http.push_for("app/version", 200, "v5.2.4");
            http.push_for("app/version", 200, "v5.2.4");
        }
        let seen = Arc::new(anibeam_foundation::events::Collector::default());
        teams.services.bus.subscribe(seen.clone());
        let job = test_torrent_client(&teams.downloads).unwrap();
        let ended = |events: &[Event]| {
            events.iter().any(|e| {
                e.job.as_ref().is_some_and(|j| j.id == job)
                    && matches!(
                        e.body,
                        EventBody::DownloadsStatusChanged { .. } | EventBody::JobFailed { .. }
                    )
            })
        };
        assert!(seen.wait_for(ended, Duration::from_secs(30)));
        let events = seen
            .events()
            .into_iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == job))
            .collect();
        (status(&teams.downloads).unwrap(), events)
    }

    /// A fresh install with no qbittorrent-nox fetches the pinned build (#1726), tells the
    /// job how far it is, and starts it from the data folder with no OpenSSL config.
    #[cfg(unix)]
    #[test]
    fn a_fresh_install_fetches_its_own_qbittorrent_and_starts_it() {
        let dir = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let args = out.path().join("args");
        let body = format!(
            "#!/bin/sh\necho \"$OPENSSL_CONF $*\" > '{}'\nexec sleep 5\n",
            args.display()
        )
        .into_bytes();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let server = managed::fetch::fake::serve(&teams.services.handle, Some(body.clone()));
        let pin = test_pin(&server, &body);
        let (status, events) = test_fresh_fetch(&teams, &http, pin, true);

        assert_eq!(status.settings.torrent_mode, TorrentMode::Managed);
        assert!(status.torrent.connected, "{}", status.torrent.message);
        let data = std::path::Path::new(&teams.services.paths.data_dir);
        let fetched = managed::fetch::present(data, &pin).expect("the fetched build");
        assert_eq!(std::fs::read(&fetched).unwrap(), body);
        assert_eq!(server.hits(), 1);
        let said = (0..100)
            .find_map(|_| {
                std::fs::read_to_string(&args)
                    .ok()
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        std::thread::sleep(Duration::from_millis(50));
                        None
                    })
            })
            .expect("the fetched build ran");
        assert!(said.starts_with("/dev/null --profile="), "{said}");
        let progress: Vec<(u64, Option<u64>, String)> = events
            .into_iter()
            .filter_map(|e| match e.body {
                EventBody::JobProgress { done, total, label } => Some((done, total, label)),
                _ => None,
            })
            .collect();
        let size = body.len() as u64;
        let label = anibeam_contract::i18n::tr(
            "core-downloads-own-client-fetching",
            &[("done", "0".into()), ("total", "0".into())],
        );
        assert!(
            progress.contains(&(size, Some(size), label)),
            "{progress:?}"
        );
        // Nobody watches a setup once the job is over
        assert!(recover(&teams.downloads.setup_watchers).is_empty());
        teams.shutdown();
    }

    /// A download that is not the pinned build leaves the client unconnected with the reason
    /// in its message, and nothing on disk.
    #[cfg(unix)]
    #[test]
    fn a_fetch_that_does_not_match_its_pin_says_so_and_keeps_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let teams = Teams::open(dir.path(), http.clone());
        let body = b"#!/bin/sh\nexec sleep 5\n".to_vec();
        let server = managed::fetch::fake::serve(&teams.services.handle, Some(body.clone()));
        let mut pin = test_pin(&server, &body);
        pin.sha256 = "0000000000000000000000000000000000000000000000000000000000000000";
        let (status, _) = test_fresh_fetch(&teams, &http, pin, false);

        assert!(!status.torrent.connected);
        let reason = anibeam_contract::i18n::tr(
            "core-downloads-own-client-fetch-failed",
            &[(
                "error",
                anibeam_contract::i18n::tr("core-update-checksum", &[]).into(),
            )],
        );
        assert_eq!(status.torrent.message, reason);
        let data = std::path::Path::new(&teams.services.paths.data_dir);
        let kept = managed::fetch::path(data, &pin);
        assert_eq!(
            std::fs::read_dir(kept.parent().unwrap()).unwrap().count(),
            0,
            "a file of the refused download was kept"
        );
        teams.shutdown();
    }

    #[test]
    fn plural_reads_right() {
        assert_eq!(plural(1, "torrent", "torrents"), "1 torrent");
        assert_eq!(plural(0, "torrent", "torrents"), "0 torrents");
    }
}
