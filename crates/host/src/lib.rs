//! The tailnet host: with "Share over Tailscale" on, the core answers a
//! read-only JSON API (`anibeam-host-api`) on this machine's Tailscale
//! addresses and nowhere else, for the phone app. Every device on the tailnet
//! is trusted unless the person switched it off (`trust`), and the host asks
//! who is calling before every request.
//!
//! A supervisor task owns the listening. It looks at the interfaces, binds
//! the Tailscale addresses it finds, and looks again every minute, so a
//! tailnet that comes up after the core (or an address that changes) is
//! picked up without a restart. Turning the preference off, or shutting the
//! core down, ends the task and the servers with it. With "Share on home
//! network" on it binds this machine's private LAN addresses too (#558), and
//! switching that changes the listeners at once. `ANIBEAM_HOST_BIND`
//! (`ip:port`) replaces the address search, for development and tests.
//!
//! The host team (#854) is this crate: the tailnet host here and the library
//! transfer, export and import, in `transfer`. It sits above the downloads,
//! reaches the core only through [`Front`], and names nothing of the app. The
//! core hands it on as `anibeam_core::host` and `anibeam_core::transfer`.

pub mod addr;
pub mod build;
mod cast;
pub mod changes;
pub mod convert;
pub mod edits;
pub mod history;
pub mod kept;
pub mod keys;
pub mod libraries;
#[doc(hidden)]
pub mod made_up;
mod once;
mod pair_routes;
pub mod pairing;
pub mod peers;
pub mod pictures;
mod place;
pub mod reach;
pub mod send;
pub mod server;
pub mod sized;
pub mod stream;
pub mod targets;
pub mod tickets;
pub mod transfer;
pub mod trust;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use anibeam_contract::*;
use anibeam_foundation::above::Above;
use anibeam_foundation::events::EventBus;
use anibeam_foundation::prefs;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::trust::{Asker, TailnetUser};

/// How often the supervisor looks again: for Tailscale when it was not
/// there, for a changed address when it was.
const RECHECK: Duration = Duration::from_secs(60);
/// How long a stopping server gets to finish its answers before it is cut.
const GRACE: Duration = Duration::from_secs(2);
/// A port the stopped servers still hold is tried this often, this far
/// apart: a little past `GRACE` in all.
const BIND_TRIES: u32 = 6;
const BIND_PAUSE: Duration = Duration::from_millis(500);
/// How long `tailscale status` gets to name this machine.
const NAME_LIMIT: Duration = Duration::from_secs(2);
/// A MagicDNS name Tailscale did not give is read this often in all, one
/// `RECHECK` apart, and then taken to be off.
const NAME_TRIES: u32 = 5;

/// The env var that names the one address to listen on.
pub const BIND_ENV: &str = "ANIBEAM_HOST_BIND";
/// The env var that names a file read in place of `tailscale status --json`,
/// for development and captures.
pub const STATUS_ENV: &str = "ANIBEAM_TAILSCALE_STATUS";
/// How long a read of the tailnet answers every request.
const TAILNET_FOR: Duration = Duration::from_secs(30);
/// An address the last read could not place reads the tailnet again, but not
/// more often than this.
const TAILNET_AGAIN: Duration = Duration::from_secs(5);

/// What the host asks of the core above it (#854): a call answered as the
/// profile a client speaks for, through the same router a shell calls, and
/// the skip windows of a session open there. `Core` implements it and
/// `Core::open` links it to `Host::front`, so the host names no team above
/// it.
pub trait Front: Send + Sync {
    /// `Core::call_as`.
    fn answer(&self, profile: u64, call: Call) -> Result<Reply, CoreError>;
    /// The skip windows found so far for an open session
    /// (`playback::session::windows_of`).
    fn skip_windows(&self, session: u64) -> Result<Vec<SkipWindow>, CoreError>;
    /// Whether `profile` has a session open on `file`, playing or paused
    /// (`playback::session::Sessions::has_open`).
    fn is_open(&self, profile: u64, file: u64) -> bool;
}

/// The host team (#854): the tailnet host the phone reads, its keys and
/// trust, and the history pulled from other computers.
pub struct Host {
    pub(crate) services: Arc<Services>,
    pub(crate) net: Arc<anibeam_net::Net>,
    pub(crate) library: Arc<anibeam_library::Library>,
    pub(crate) downloads: Arc<anibeam_downloads::Downloads>,
    /// The front door the phone's requests go through: the server answers
    /// them with `Core::call_as`, the same router a shell calls, through the
    /// host's own trait.
    pub front: Above<dyn Front>,
    status: Arc<Status>,
    run: Mutex<Option<Run>>,
    /// A bind override a test sets on one core, where the env var would be
    /// shared by every test in the process.
    bind: Mutex<Option<String>>,
    /// Set by a shell that serves other devices whatever the preference
    /// says: the headless host service, and the desktop app while that
    /// service has stepped aside for it.
    held: AtomicBool,
    /// Whether the episodes themselves are served, from the preference.
    streaming: AtomicBool,
    /// Whether the host also listens on the home network, from the
    /// preference (#558). Shared with the supervisor, which reads it each time
    /// it looks at the interfaces.
    home_network: Arc<AtomicBool>,
    /// Wakes the supervisor when `home_network` changes, so the listeners
    /// follow at once rather than at the next check.
    rebind: Arc<tokio::sync::Notify>,
    /// The ids of the tailnet devices the person switched off.
    off: Mutex<Vec<String>>,
    /// On a tagged machine, the Tailscale user id the person named as theirs (#663),
    /// from the preference; empty for none.
    owner_pick: Mutex<String>,
    /// The Tailscale user this machine belonged to when the tailnet last said, for
    /// while it does not. [`NOBODY_SEEN`] for a tagged machine nobody was picked for, and
    /// empty while the tailnet never said.
    owner_seen: Mutex<String>,
    /// When the tailnet was last read, and the last read that worked: a
    /// failed read keeps the one before it, so one hiccup of `tailscale`
    /// does not make every device unplaceable.
    tailnet: Mutex<(Option<Instant>, Option<Arc<trust::Tailnet>>)>,
    /// Held across a read, so a burst of requests runs `tailscale` once.
    reading: Mutex<()>,
    /// A status document a test sets on one core, read in place of the CLI.
    fixed_status: Mutex<Option<Vec<u8>>>,
    /// The tailnet name Tailscale gave this machine, once read, which a
    /// request may name it by (`server::host_allowed_as`).
    dns_name: Mutex<Option<String>>,
    /// When each other computer's history was last pulled, by its base URL.
    pub(crate) pulled: Mutex<std::collections::HashMap<String, Instant>>,
    /// The tailnet did not say whose this computer is when the owner's other computers
    /// were to be pulled from, so the supervisor tries again at its next look.
    pub(crate) history_owed: AtomicBool,
    /// Where a test has other computers answer, by the base URL each has on the tailnet.
    #[cfg(test)]
    stand_ins: Mutex<std::collections::HashMap<String, String>>,
    /// This machine's key and the keys it is paired with (#555).
    pub keys: keys::Keys,
    /// The device pairing with this one right now, if any (#557).
    pub pairing: pairing::Pairing,
    /// The tickets paired devices off the tailnet play the files with (#558).
    pub tickets: tickets::Tickets,
    /// Other Anibeams' libraries, read beside this one (#1778).
    pub libraries: libraries::Libraries,
    /// The calls devices sent to count once that it took (#1919).
    pub(crate) onces: once::Onces,
}

/// What is kept of whose this machine is once the tailnet said it is tagged and nobody was
/// picked. No Tailscale id reads like it.
const NOBODY_SEEN: &str = "nobody";

/// How a paired device is answered off the tailnet ([`Host::paired_as`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairedAs {
    /// The person switched it off in Settings.
    SwitchedOff,
    /// As this asker, on a machine that belongs to that Tailscale user.
    Asker(Asker, Option<TailnetUser>),
}

struct Run {
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

/// The status and the bus that hears it change.
struct Status {
    now: Mutex<HostStatus>,
    bus: Arc<EventBus>,
}

impl Status {
    /// Records `next` and says so, unless it is what already stands or the
    /// run that wants to say it has been cancelled. The check is made under
    /// the lock `Host::set_enabled` takes to switch it off, so a task that
    /// is being stopped cannot write over "Off".
    fn put(&self, cancel: Option<&CancellationToken>, next: HostStatus) {
        let mut now = recover(&self.now);
        if cancel.is_some_and(CancellationToken::is_cancelled) || *now == next {
            return;
        }
        *now = next.clone();
        drop(now);
        // A host with no window prints its warnings alone.
        let level = if next.unread {
            Level::Warn
        } else {
            Level::Info
        };
        self.bus.emit_said(
            level,
            Stage::System,
            None,
            format!("Tailnet host: {}", next.message),
            None,
            EventBody::HostChanged { status: next },
        );
    }
}

fn off() -> HostStatus {
    HostStatus {
        message: anibeam_contract::i18n::tr("core-host-off", &[]),
        ..HostStatus::default()
    }
}

impl Host {
    pub fn new(
        services: Arc<Services>,
        net: Arc<anibeam_net::Net>,
        library: Arc<anibeam_library::Library>,
        downloads: Arc<anibeam_downloads::Downloads>,
    ) -> Host {
        let bus = services.bus.clone();
        let onces = once::Onces::new(&services.paths.data_dir);
        Host {
            services,
            net,
            library,
            downloads,
            front: Above::default(),
            status: Arc::new(Status {
                now: Mutex::new(off()),
                bus,
            }),
            run: Mutex::new(None),
            bind: Mutex::new(None),
            held: AtomicBool::new(false),
            streaming: AtomicBool::new(true),
            home_network: Arc::new(AtomicBool::new(false)),
            rebind: Arc::new(tokio::sync::Notify::new()),
            off: Mutex::new(Vec::new()),
            owner_pick: Mutex::new(String::new()),
            owner_seen: Mutex::new(String::new()),
            dns_name: Mutex::new(None),
            tailnet: Mutex::new((None, None)),
            reading: Mutex::new(()),
            fixed_status: Mutex::new(None),
            pulled: Mutex::new(std::collections::HashMap::new()),
            history_owed: AtomicBool::new(false),
            #[cfg(test)]
            stand_ins: Mutex::new(std::collections::HashMap::new()),
            keys: keys::Keys::new(),
            pairing: pairing::Pairing::default(),
            tickets: tickets::Tickets::default(),
            libraries: libraries::Libraries::default(),
            onces,
        }
    }

    /// The tailnet name Tailscale gave this machine, once the host read it.
    pub fn dns_name(&self) -> Option<String> {
        recover(&self.dns_name).clone()
    }

    /// Whether the host also listens on the home network (#558).
    pub fn home_network(&self) -> bool {
        self.home_network.load(Ordering::SeqCst)
    }

    /// Switches the home network on or off. A running supervisor changes its
    /// listeners at once; one started later reads it when it starts.
    pub fn set_home_network(&self, on: bool) {
        if self.home_network.swap(on, Ordering::SeqCst) != on {
            self.rebind.notify_one();
        }
    }

    /// Whether the host serves the episodes, as "Stream episodes" says.
    pub fn streaming(&self) -> bool {
        self.streaming.load(Ordering::SeqCst)
    }

    pub fn set_streaming(&self, on: bool) {
        self.streaming.store(on, Ordering::SeqCst);
    }

    /// The tailnet devices the person switched off, by Tailscale id.
    pub fn set_switched_off(&self, ids: Vec<String>) {
        *recover(&self.off) = ids;
    }

    /// Whose computer this is when it is tagged (#663), by Tailscale user id: the
    /// tailnet as last read takes it at once, and every read after.
    pub fn set_owner_pick(&self, user: String) {
        // The pick first: a read under way takes it as it is stored.
        recover(&self.owner_pick).clone_from(&user);
        {
            let mut slot = recover(&self.tailnet);
            if let Some(t) = slot.1.take() {
                slot.1 = Some(Arc::new(trust::Tailnet::clone(&t).owned_by(&user)));
            }
        }
        self.see_owner();
    }

    /// Keeps whose this machine is by the tailnet as last read, when that is news.
    fn see_owner(&self) {
        // Held first, so of two at once the later one keeps what stands.
        let mut seen = recover(&self.owner_seen);
        let Some(t) = self.tailnet_now().filter(|t| t.says_whose()) else {
            return;
        };
        let owner = t.me_user.clone().unwrap_or_else(|| NOBODY_SEEN.into());
        if *seen == owner {
            return;
        }
        seen.clone_from(&owner);
        if let Err(e) = self.services.store.write(move |c| {
            anibeam_foundation::store::settings::set(
                c,
                anibeam_foundation::store::settings::TAILNET_OWNER_SEEN,
                &owner,
            )
        }) {
            tracing::warn!("host: whose machine this is was not kept: {e}");
        }
    }

    /// For a test: read this status document instead of asking `tailscale`.
    pub fn set_status(&self, json: Option<Vec<u8>>) {
        *recover(&self.fixed_status) = json;
        *recover(&self.tailnet) = (None, None);
    }

    /// Where the computer at `base` is asked: there, or at the stand-in a test gave it.
    pub(crate) fn reach(&self, base: &str) -> String {
        #[cfg(test)]
        if let Some(stand_in) = recover(&self.stand_ins).get(base) {
            return stand_in.clone();
        }
        base.to_string()
    }

    /// The tailnet as last read, read again when the read is older than
    /// `TAILNET_FOR`, or than `TAILNET_AGAIN` when `again` is set. Blocks
    /// while it runs `tailscale`, at most `NAME_LIMIT` per program.
    pub fn tailnet(&self, again: bool) -> Option<Arc<trust::Tailnet>> {
        let fresh_for = if again { TAILNET_AGAIN } else { TAILNET_FOR };
        let fresh = |slot: &(Option<Instant>, Option<Arc<trust::Tailnet>>)| {
            slot.0.is_some_and(|at| at.elapsed() < fresh_for)
        };
        {
            let slot = recover(&self.tailnet);
            if fresh(&slot) {
                return slot.1.clone();
            }
        }
        let reading = recover(&self.reading);
        // Another request may have read it while this one waited.
        {
            let slot = recover(&self.tailnet);
            if fresh(&slot) {
                return slot.1.clone();
            }
        }
        let json = recover(&self.fixed_status).clone().or_else(status_json);
        let read = json.as_deref().and_then(trust::read_status);
        let (was, now) = {
            let mut slot = recover(&self.tailnet);
            let was = slot.1.clone();
            slot.0 = Some(Instant::now());
            if let Some(t) = read {
                // Asked for here, so a pick made while this was read counts.
                let picked = recover(&self.owner_pick).clone();
                slot.1 = Some(Arc::new(t.owned_by(&picked)));
            }
            (was, slot.1.clone())
        };
        self.see_owner();
        drop(reading);
        let says = |t: &Option<Arc<trust::Tailnet>>| t.as_ref().is_some_and(|t| t.says_whose());
        if says(&now) != says(&was) {
            // The supervisor says whether the status can be read.
            self.rebind.notify_one();
        }
        say_ownerless(self, was.as_deref(), now.as_deref());
        now
    }

    /// The tailnet as last read, without reading it: for a caller that must
    /// not wait, such as the Settings list.
    pub fn tailnet_now(&self) -> Option<Arc<trust::Tailnet>> {
        recover(&self.tailnet).1.clone()
    }

    /// The switched-off ids, for the peer list.
    pub fn switched_off(&self) -> Vec<String> {
        recover(&self.off).clone()
    }

    /// Whether to answer a request from `from` (`trust::decide`). An address
    /// the last read cannot place, while some device is switched off, reads
    /// the tailnet again first: it may have just joined.
    /// While the tailnet does not say whose machine this is, that read is left to a worker.
    pub fn verdict(self: &Arc<Self>, from: std::net::IpAddr) -> trust::Verdict {
        let off = self.switched_off();
        // This machine and anything off the tailnet are decided by the
        // address alone, so they never wait on `tailscale`.
        if !trust::needs_tailnet(from, &off) {
            return trust::decide(from, &off, None);
        }
        // Before `tailscale` has ever answered, this machine still knows its own
        // tailnet addresses from its interfaces.
        let known = |t: Option<Arc<trust::Tailnet>>| {
            t.unwrap_or_else(|| {
                Arc::new(trust::local_tailnet(
                    &anibeam_foundation::machine::local_addresses(),
                ))
            })
        };
        let first = trust::decide(from, &off, Some(&known(self.tailnet_asked())));
        if first != trust::Verdict::Unknown {
            return first;
        }
        // A status need not list this machine's own addresses, as while Tailscale starts.
        if self.is_here(from) {
            return trust::Verdict::Serve;
        }
        if self.unsaid() {
            return first;
        }
        trust::decide(from, &off, Some(&known(self.tailnet(true))))
    }

    /// The tailnet for a request that came in. Once a read was tried and it does not say
    /// whose this machine is, a worker reads it again for the next request and this one goes
    /// by what there is: `tailscale` may be hanging.
    fn tailnet_asked(self: &Arc<Self>) -> Option<Arc<trust::Tailnet>> {
        let tried = recover(&self.tailnet).0;
        if tried.is_none() || !self.unsaid() {
            return self.tailnet(false);
        }
        self.read_aside();
        self.tailnet_now()
    }

    /// Reads the tailnet again on a worker. One at a time, since the rest would only wait
    /// too, and none while the last read is as new as [`Host::tailnet`] would take.
    fn read_aside(self: &Arc<Self>) {
        let old = recover(&self.tailnet)
            .0
            .is_none_or(|at| at.elapsed() >= TAILNET_AGAIN);
        if old && self.reading.try_lock().is_ok() {
            let host = self.clone();
            self.services.handle.spawn_blocking(move || {
                host.tailnet(true);
            });
        }
    }

    /// Whether `from` is this machine: loopback, or an address of its own, which is where
    /// a connection it makes to that address comes from.
    pub fn is_here(&self, from: std::net::IpAddr) -> bool {
        let from = trust::canonical(from);
        from.is_loopback()
            || self.tailnet_now().is_some_and(|t| t.me.contains(&from))
            || anibeam_foundation::machine::local_addresses().contains(&from)
    }

    /// Whose request it is (`trust::asker`), and this machine's own Tailscale user when
    /// the tailnet names one. A device the last read cannot place reads the tailnet
    /// again first: it may have just joined. While the tailnet does not say whose machine
    /// this is, a worker reads it again for the next request and nobody waits: `tailscale`
    /// may be hanging. This machine is the owner without a read.
    pub fn asker(self: &Arc<Self>, from: std::net::IpAddr) -> (Asker, Option<TailnetUser>) {
        let me = |t: &Option<Arc<trust::Tailnet>>| t.as_ref().and_then(|t| t.owner().cloned());
        if from.is_loopback() {
            return (Asker::Owner, me(&self.tailnet_now()));
        }
        let ask = |t: &Option<Arc<trust::Tailnet>>| match t {
            Some(t) => trust::asker(from, Some(t)),
            // Never read: this machine still knows its own addresses from its interfaces.
            None => {
                let mine = anibeam_foundation::machine::local_addresses();
                trust::asker(from, Some(&trust::local_tailnet(&mine)))
            }
        };
        let first = self.tailnet_asked();
        let asked = ask(&first);
        // A status need not list this machine's own addresses, as while Tailscale starts.
        if matches!(asked, Asker::Undecided | Asker::Unknown) && self.is_here(from) {
            return (Asker::Owner, me(&first));
        }
        if asked != Asker::Unknown {
            return (asked, me(&first));
        }
        let again = self.tailnet(true);
        (ask(&again), me(&again))
    }

    /// Whose device sent a request from the tailnet address `from`, to keep beside
    /// its key (#558). None for this machine itself, and for one the last read does
    /// not name: that says nothing of whose it is. While Tailscale does not say whose
    /// this machine is, the owner it named last goes, and None when it never named one.
    /// Its own Tailscale user is kept, the owner's too, since a tagged machine can get
    /// another owner (#663).
    pub fn whose(&self, from: std::net::IpAddr) -> Option<keys::Whose> {
        let from = trust::canonical(from);
        let mut t = trust::Tailnet::clone(&*self.tailnet_now()?);
        t.me_user = self.owner_id();
        let peer = t.peer(from)?;
        let was = match trust::whose(&t, Some(peer)) {
            Asker::Undecided if !t.me_tagged => return None,
            Asker::Undecided => keys::Was::Undecided,
            Asker::Owner => keys::Was::Owner,
            Asker::Person(_) => keys::Was::Other,
            Asker::Unknown => return None,
        };
        let user = peer.user.as_deref().filter(|_| !peer.tagged).map(|id| {
            let user = t.user(id).cloned().unwrap_or_default();
            keys::PersonKept {
                id: id.to_string(),
                login: user.login,
                name: user.name,
            }
        });
        Some(keys::Whose {
            node: Some(peer.id.clone()),
            user,
            was,
        })
    }

    /// The Tailscale user this machine belongs to: the one the tailnet names, or the
    /// one it named last while it does not say. The pick for a tagged machine is not
    /// asked, since the machine may not be tagged any more.
    pub(crate) fn owner_id(&self) -> Option<String> {
        match self.tailnet_now().filter(|t| t.says_whose()) {
            Some(t) => t.me_user.clone(),
            None => Some(recover(&self.owner_seen).clone())
                .filter(|s| !s.is_empty() && s != NOBODY_SEEN),
        }
    }

    /// Whether the tailnet never said whose this machine is, not even that it is tagged
    /// and nobody's.
    pub(crate) fn never_said(&self) -> bool {
        self.unsaid() && recover(&self.owner_seen).is_empty()
    }

    /// Whether Tailscale does not say whose this machine is: its status was never read,
    /// or it is stopped or signed out. A tagged machine is said to be nobody's.
    pub fn unsaid(&self) -> bool {
        self.tailnet_now().is_none_or(|t| !t.says_whose())
    }

    /// How the paired device with `key` is answered on the tailnet while Tailscale does not
    /// say whose this machine is (#1830): as [`Host::paired_as`] has it. A device kept
    /// without whose it is goes as one paired on the home network, the owner's, but only on
    /// a machine whose Tailscale never said, since nothing else will ever tell.
    pub fn paired_unplaced(&self, key: &str) -> Option<PairedAs> {
        self.paired_as(key).or_else(|| {
            (self.keys.is_paired(key) && self.never_said())
                .then_some(PairedAs::Asker(Asker::Owner, None))
        })
    }

    /// How the paired device with `key` is answered from a tailnet address nothing names
    /// while some device is switched off (#1830): as [`Host::paired_as`] has it, for one
    /// that was once seen on the tailnet. One that never was may be the device that is off.
    pub fn paired_placed(&self, key: &str) -> Option<PairedAs> {
        self.keys.whose(key).filter(|w| w.node.is_some())?;
        self.paired_as(key)
    }

    /// Whether the paired device with `key` is answered off the tailnet.
    pub fn lets_in(&self, key: &str) -> bool {
        matches!(self.paired_as(key), Some(PairedAs::Asker(who, _)) if who != Asker::Unknown)
    }

    /// How the paired device with `key` is answered off the tailnet, where only its
    /// key says who it is (#558): as the person it belongs to on the tailnet, and not
    /// at all while it is switched off there. The tailnet as last read goes before
    /// what was kept with the key. None when this machine never learnt whose it is.
    pub fn paired_as(&self, key: &str) -> Option<PairedAs> {
        let kept = self.keys.whose(key)?;
        let t = self.tailnet_now();
        let me = t.as_ref().and_then(|t| t.owner().cloned());
        let peer = kept
            .node
            .as_ref()
            .zip(t.as_ref())
            .and_then(|(node, t)| t.peers.iter().find(|p| p.id == *node));
        if let Some(node) = &kept.node
            && self.switched_off().contains(node)
        {
            return Some(PairedAs::SwitchedOff);
        }
        let by_key = || kept.asker(self.owner_id().as_deref());
        let asker = match (peer, &t) {
            (Some(peer), Some(t)) => match trust::whose(t, Some(peer)) {
                Asker::Unknown => by_key(),
                // Stopped or signed out, it says nothing new of whose this machine is.
                Asker::Undecided if !t.me_tagged => by_key(),
                known => known,
            },
            _ => by_key(),
        };
        Some(PairedAs::Asker(asker, me))
    }

    pub fn status(&self) -> HostStatus {
        recover(&self.status.now).clone()
    }

    /// For a test: listen where the env var would say, for this core alone.
    pub fn set_bind(&self, bind: Option<String>) {
        *recover(&self.bind) = bind;
    }

    /// Keeps the host on whatever the preference says, or hands it back to
    /// the preference. Takes effect at the next `follow`.
    pub fn hold(&self, held: bool) {
        self.held.store(held, Ordering::SeqCst);
    }

    /// Starts or stops the supervisor to match the preference, or keeps it
    /// running while the host is held.
    pub fn follow(self: &Arc<Self>, preference: bool) {
        self.set_enabled(preference || self.held.load(Ordering::SeqCst));
    }

    /// Starts or stops the supervisor. Calling it with what already holds
    /// does nothing.
    fn set_enabled(self: &Arc<Self>, on: bool) {
        let mut run = recover(&self.run);
        if on == run.is_some() {
            return;
        }
        if !on {
            if let Some(run) = run.take() {
                run.cancel.cancel();
                // The task winds its servers down by itself, and the runtime
                // reaps it; nothing here waits on it.
                drop(run.task);
            }
            self.status.put(None, off());
            return;
        }
        let cancel = CancellationToken::new();
        self.status.put(
            Some(&cancel),
            HostStatus {
                enabled: true,
                message: anibeam_contract::i18n::tr("core-host-starting", &[]),
                ..HostStatus::default()
            },
        );
        let bind = recover(&self.bind)
            .clone()
            .or_else(|| std::env::var(BIND_ENV).ok());
        let task = self.services.handle.spawn(supervise(
            Arc::downgrade(self),
            self.status.clone(),
            cancel.clone(),
            bind,
            Home {
                on: self.home_network.clone(),
                changed: self.rebind.clone(),
            },
        ));
        *run = Some(Run { cancel, task });
        drop(run);
        if self.tailnet_now().is_some_and(|t| ownerless(&t)) {
            log_ownerless(self);
        }
    }

    /// The core is going away: end the supervisor and its servers.
    pub fn stop(&self) {
        if let Some(run) = recover(&self.run).take() {
            run.cancel.cancel();
            drop(run.task);
        }
    }
}

/// What a preferences save hands the host (`SetPreferences`): whether it
/// streams the episodes, which devices are switched off, whether it listens
/// on the home network too, and whether it shares at all.
pub fn apply_preferences(host: &Arc<Host>, p: &Preferences) {
    host.set_streaming(p.stream_over_tailscale);
    host.set_home_network(p.share_on_home_network);
    host.set_switched_off(p.tailnet_switched_off.clone());
    host.set_owner_pick(p.tailnet_owner.clone());
    host.follow(p.share_over_tailscale);
}

/// Reads the preference and starts or stops the host to match. Called when
/// the core starts, and when a shell holds the host or lets it go.
pub fn sync(host: &Arc<Host>) {
    keys::load(host);
    let seen = |c: &_| {
        anibeam_foundation::store::settings::get_or_default(
            c,
            anibeam_foundation::store::settings::TAILNET_OWNER_SEEN,
        )
    };
    match host.services.store.read(seen) {
        Ok(owner) => *recover(&host.owner_seen) = owner,
        Err(e) => tracing::warn!("host: whose machine this was could not be read: {e}"),
    }
    let on = match host.services.store.read(prefs::load_preferences) {
        Ok(p) => {
            host.set_streaming(p.stream_over_tailscale);
            host.set_home_network(p.share_on_home_network);
            host.set_switched_off(p.tailnet_switched_off);
            host.set_owner_pick(p.tailnet_owner);
            p.share_over_tailscale
        }
        Err(e) => {
            // A held host serves on through this, so streaming and the devices
            // switched off stay as they were rather than falling back to on and
            // everyone trusted.
            tracing::warn!(
                "host: the preferences could not be read, so the switches stay as they were: {e}"
            );
            false
        }
    };
    host.follow(on);
}

/// The devices on the tailnet for Settings, each with whether it is trusted and
/// whose profile it gets, and the people they belong to, as last read. It never
/// waits: a fresh read runs on a worker and arrives as `TailnetDevicesChanged` when it says
/// anything else, since a shell may answer that event by asking here again.
pub fn devices(host: &Arc<Host>) -> (Vec<TailnetDevice>, Vec<TailnetPerson>) {
    let all = |host: &Host| {
        let (devices, people) = listed(host);
        let choices = owner_choices(host, &people);
        (devices, people, choices)
    };
    let was = all(host);
    let (devices, people) = (was.0.clone(), was.1.clone());
    let arc = host.clone();
    host.services.handle.spawn_blocking(move || {
        arc.tailnet(true);
        if all(&arc) != was {
            say_devices(&arc);
        }
    });
    (devices, people)
}

/// Tells the shells the devices and people of the tailnet as last read.
fn say_devices(host: &Host) {
    let (devices, people) = listed(host);
    let (tagged, users) = owner_choices(host, &people);
    host.services.bus.debug(
        Stage::System,
        "tailnet devices",
        EventBody::TailnetDevicesChanged {
            devices,
            people,
            tagged,
            users,
        },
    );
}

/// The Tailscale users with a device on the tailnet beside this one. Tailscale has a user of
/// its own that the tagged ones are under: picked, it makes them the owner's and nobody
/// else's (`trust::whose`), for an owner whose devices are all tagged (#1830).
fn to_pick(t: &trust::Tailnet) -> impl Iterator<Item = &TailnetUser> {
    t.users.iter().filter(|u| {
        t.peers
            .iter()
            .any(|p| p.user.as_deref() == Some(u.id.as_str()))
    })
}

/// Whether this computer is tagged in the tailnet's ACLs, so its owner is picked
/// (#663), and who could be picked: every Tailscale user with another device
/// ([`to_pick`]), by name, each with the devices `people` counts for them. The owner picked
/// is among them with no device left too, since every other device is still judged by that
/// pick. As last read.
fn owner_choices(host: &Host, people: &[TailnetPerson]) -> (bool, Vec<TailnetPerson>) {
    let Some(t) = host.tailnet_now() else {
        return (false, Vec::new());
    };
    let mut could: Vec<TailnetUser> = to_pick(&t).cloned().collect();
    if let Some(me) = t.me_user.as_deref().filter(|_| t.me_tagged)
        && could.iter().all(|u| u.id != me)
    {
        could.push(t.user(me).cloned().unwrap_or(TailnetUser {
            id: me.to_string(),
            ..TailnetUser::default()
        }));
    }
    let mut users: Vec<TailnetPerson> = could
        .iter()
        .map(|u| {
            let mut p = person(u, t.me_user.as_deref() == Some(u.id.as_str()));
            p.devices = people
                .iter()
                .find(|q| q.id == u.id)
                .map_or(0, |q| q.devices);
            p
        })
        .collect();
    users.sort_by_key(|p| p.name.to_lowercase());
    (t.me_tagged, users)
}

/// `GetHost`: the host's state as last known.
pub fn status_call(host: &Host) -> Result<Reply, CoreError> {
    Ok(Reply::Host {
        status: host.status(),
    })
}

/// `ListTailnetDevices`: [`devices`] as the call's reply.
pub fn devices_call(host: &Arc<Host>) -> Result<Reply, CoreError> {
    let (devices, people) = devices(host);
    let (tagged, users) = owner_choices(host, &people);
    Ok(Reply::TailnetDevices {
        devices,
        people,
        tagged,
        users,
    })
}

/// `SetTailnetDeviceTrust`: switches one device off or back on, the only
/// write that changes which devices are off.
pub fn set_device_trust(host: &Host, device: String, trusted: bool) -> Result<Reply, CoreError> {
    let preferences = host.services.store.write(move |c| {
        let mut p = prefs::load_preferences(c)?;
        p.tailnet_switched_off.retain(|d| *d != device);
        if !trusted {
            p.tailnet_switched_off.push(device);
        }
        prefs::save_preferences(c, &p)?;
        Ok(p)
    })?;
    host.set_switched_off(preferences.tailnet_switched_off.clone());
    prefs::changed(&host.services, preferences)
}

/// `SetTailnetOwner`: names the Tailscale user a tagged computer belongs to (#663),
/// the only write that changes it. A user the status does not name is refused, so a
/// typo cannot hand the owner's profile to nobody.
pub fn set_tailnet_owner(host: &Host, user: String) -> Result<Reply, CoreError> {
    if !user.is_empty() && !host.tailnet_now().is_some_and(|t| t.user(&user).is_some()) {
        return Err(CoreError::Invalid {
            field: "user".into(),
            message: anibeam_contract::i18n::tr("core-host-owner-gone", &[]),
        });
    }
    let preferences = host.services.store.write(move |c| {
        let mut p = prefs::load_preferences(c)?;
        p.tailnet_owner = user;
        prefs::save_preferences(c, &p)?;
        Ok(p)
    })?;
    host.set_owner_pick(preferences.tailnet_owner.clone());
    prefs::changed(&host.services, preferences)
}

/// The paired devices for Settings, newest first.
pub fn paired_devices(host: &Host) -> Vec<PairedDevice> {
    let mut list: Vec<PairedDevice> = host
        .keys
        .paired()
        .into_iter()
        .map(|p| PairedDevice {
            key: p.key,
            name: p.name,
            paired_at: p.at,
        })
        .collect();
    list.reverse();
    list.sort_by_key(|d| std::cmp::Reverse(d.paired_at));
    list
}

fn paired_changed(host: &Host) {
    let devices = paired_devices(host);
    host.services.bus.info(
        Stage::System,
        "Paired devices changed",
        EventBody::PairedDevicesChanged { devices },
    );
}

/// `ListPairedDevices`.
pub fn paired_call(host: &Host) -> Result<Reply, CoreError> {
    Ok(Reply::PairedDevices {
        devices: paired_devices(host),
    })
}

/// `UnpairDevice`.
pub fn unpair_call(host: &Host, key: &str) -> Result<Reply, CoreError> {
    // Its tickets go with it: a ticket is good only while its device is paired.
    keys::unpair(host, key)?;
    host.pairing.unpaired(key);
    paired_changed(host);
    paired_call(host)
}

/// `GetPairRequest`.
pub fn pair_request_call(host: &Host) -> Result<Reply, CoreError> {
    let (request, ran_out) = host.pairing.request(Instant::now());
    if let Some(id) = ran_out {
        pair_ended(host, id, false);
    }
    Ok(Reply::PairRequest { request })
}

/// `AnswerPairRequest`: this side's Trust or refusal.
pub fn answer_pair_call(host: &Host, id: u64, trust: bool) -> Result<Reply, CoreError> {
    let step = host
        .pairing
        .answer_here(id, trust, Instant::now())
        .map_err(|r| CoreError::Invalid {
            field: "id".into(),
            message: r.message(),
        })?;
    settle(host, step)?;
    pair_request_call(host)
}

/// Keeps what an answer settled: the device's key once both trusted, and
/// tells the person either way.
pub(crate) fn settle(host: &Host, step: pairing::Step) -> Result<(), CoreError> {
    match step {
        pairing::Step::Waiting => Ok(()),
        pairing::Step::Ended { id } => {
            pair_ended(host, id, false);
            Ok(())
        }
        pairing::Step::Paired { id, key, name } => {
            let kept = keys::pair(host, &key, &name, host.keys.asked(&key));
            // The device hears it only now, so it never pins a host that
            // failed to keep its key, nor syncs before the key is there.
            host.pairing.tell(id, kept.is_ok());
            pair_ended(host, id, kept.is_ok());
            kept?;
            paired_changed(host);
            Ok(())
        }
    }
}

pub(crate) fn pair_requested(host: &Host, request: PairRequest) {
    host.services.bus.info(
        Stage::System,
        format!("{} asks to pair", request.name),
        EventBody::PairRequested { request },
    );
}

pub(crate) fn pair_ended(host: &Host, id: u64, paired: bool) {
    host.services.bus.info(
        Stage::System,
        if paired {
            "Pairing done"
        } else {
            "Pairing ended"
        },
        EventBody::PairRequestEnded { id, paired },
    );
}

/// Whether Tailscale carries the path to `from` through a relay, as the last
/// read says. Hello asks it, so it never waits on `tailscale`: a read older
/// than `TAILNET_AGAIN` is made on a worker for the next ask, and before any
/// read the answer is no, which plays the file as a host without this would.
pub fn relayed(host: &Arc<Host>, from: std::net::IpAddr) -> bool {
    let from = trust::canonical(from);
    // Only a tailnet address has a path Tailscale can relay.
    if !addr::is_tailscale(&from) {
        return false;
    }
    let arc = host.clone();
    host.services.handle.spawn_blocking(move || {
        arc.tailnet(true);
    });
    host.tailnet_now()
        .and_then(|t| t.peer(from).map(|p| p.relayed))
        .unwrap_or(false)
}

fn listed(host: &Host) -> (Vec<TailnetDevice>, Vec<TailnetPerson>) {
    let off = recover(&host.off).clone();
    host.tailnet_now()
        .map(|t| listing(&t, &off))
        .unwrap_or_default()
}

/// Every device with whose profile it gets, and every person the host answers with a
/// profile of their own (#633): the owner first, then the rest by name. A tagged device
/// is the owner's, as it is answered; one the tailnet ties to nobody is refused, and says
/// so. A person's count is of the devices the host serves, switched-off ones left out. A
/// tailnet that names no person for this machine lists no people, since the host then
/// answers nobody with a profile (#1830).
fn listing(t: &trust::Tailnet, off: &[String]) -> (Vec<TailnetDevice>, Vec<TailnetPerson>) {
    // The owner, also when the status has no entry for their user.
    let owner = t.me_user.as_deref().map(|id| {
        t.user(id).cloned().unwrap_or_else(|| TailnetUser {
            id: id.to_string(),
            ..TailnetUser::default()
        })
    });
    let mut people: Vec<TailnetPerson> = owner.iter().map(|me| person(me, true)).collect();
    let devices = t
        .peers
        .iter()
        .map(|p| {
            let asker = trust::whose(t, Some(p));
            let at = match &asker {
                Asker::Owner if owner.is_some() => Some(0),
                Asker::Person(user) => Some(match people.iter().position(|q| q.id == user.id) {
                    Some(i) => i,
                    None => {
                        people.push(person(user, false));
                        people.len() - 1
                    }
                }),
                _ => None,
            };
            let trusted = !off.contains(&p.id);
            if let Some(i) = at
                && trusted
            {
                people[i].devices += 1;
            }
            TailnetDevice {
                id: p.id.clone(),
                name: p.name.clone(),
                os: p.os.clone(),
                online: p.online,
                trusted,
                person: at.map(|i| people[i].name.clone()).unwrap_or_default(),
                nobody: asker == Asker::Unknown,
            }
        })
        .collect();
    let first = usize::from(owner.is_some());
    people[first..].sort_by_key(|p| p.name.to_lowercase());
    (devices, people)
}

fn person(user: &TailnetUser, owner: bool) -> TailnetPerson {
    TailnetPerson {
        id: user.id.clone(),
        name: user.shown().map_or_else(
            || anibeam_contract::i18n::tr("tailnet-person-no-name", &[]),
            str::to_string,
        ),
        login: user.login.clone(),
        owner,
        devices: 0,
    }
}

/// Where `tailscale` is looked for: on the PATH, then in the folders it installs to that an
/// app started from the Dock, or before Tailscale was installed, does not have there. The
/// macOS app keeps its own inside the bundle.
const TAILSCALE: &[&str] = if cfg!(target_os = "macos") {
    &[
        "tailscale",
        "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
        "/opt/homebrew/bin/tailscale",
        "/usr/local/bin/tailscale",
    ]
} else if cfg!(windows) {
    &["tailscale", r"C:\Program Files\Tailscale\tailscale.exe"]
} else {
    &["tailscale"]
};

/// `tailscale status --json`, from the file `STATUS_ENV` names when it is
/// set, else from the CLI, waiting at most `NAME_LIMIT` for each program.
fn status_json() -> Option<Vec<u8>> {
    if let Ok(path) = std::env::var(STATUS_ENV) {
        return std::fs::read(path).ok();
    }
    for program in TAILSCALE {
        let Ok(mut child) = anibeam_foundation::process::blocking(program)
            .args(["status", "--json"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
        else {
            continue;
        };
        // The document is read on its own thread, so a big tailnet cannot
        // fill the pipe and stall the CLI while this one waits for it.
        let reader = child.stdout.take().map(|mut out| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                std::io::Read::read_to_end(&mut out, &mut buf).map(|_| buf)
            })
        });
        let deadline = Instant::now() + NAME_LIMIT;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                _ => {
                    // Stuck on its daemon: ended through its own handle, which
                    // is not reaped yet, so no other process can be hit.
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let out = reader.and_then(|r| r.join().ok()).and_then(Result::ok);
        if let (Some(status), Some(out)) = (status, out)
            && status.success()
        {
            return Some(out);
        }
    }
    None
}

/// One address the host listens on. Each has its own token, a child of the
/// serving one, so an address that leaves is stopped alone.
struct Listener {
    /// The address asked for; `at` is where it took, the port filled in.
    want: SocketAddr,
    at: SocketAddr,
    token: CancellationToken,
    /// Ends the answers it still sends, which the end of `task` does not.
    cut: CancellationToken,
    task: JoinHandle<()>,
}

/// Stops every one of `listeners`: all are told at once, then each gets
/// `GRACE` to finish what it serves before it is cut off, an episode in the
/// middle of an answer included. Each one's socket is closed when this returns:
/// an aborted server is waited for until its task is gone, as an abort alone
/// only asks the runtime to drop it later.
async fn stop_all(listeners: Vec<Listener>) {
    for l in &listeners {
        l.token.cancel();
    }
    for mut l in listeners {
        if tokio::time::timeout(GRACE, &mut l.task).await.is_err() {
            l.cut.cancel();
            l.task.abort();
            let _ = l.task.await;
        }
    }
}

/// What the supervisor is serving right now: one router, and with it the
/// streams, conversions and caches it keeps, behind every listener.
struct Serving {
    listeners: Vec<Listener>,
    router: axum::Router,
    name: Option<String>,
    token: CancellationToken,
}

/// What [`Serving::follow`] changed.
struct Followed {
    /// A listener started or stopped, so the status is out of date.
    changed: bool,
    /// A tailnet address took, so the name and the other computers are
    /// worth asking again.
    tailnet_added: bool,
    /// The sentence for the last address that did not take.
    failure: Option<String>,
}

impl Serving {
    async fn stop(self) {
        self.token.cancel();
        stop_all(self.listeners).await;
    }

    fn status(&self) -> HostStatus {
        let bound: Vec<SocketAddr> = self.listeners.iter().map(|l| l.at).collect();
        let way_out = addr::way_out();
        let shown: Vec<String> = addr::in_order(&bound, way_out)
            .iter()
            .map(addr::shown)
            .collect();
        HostStatus {
            enabled: true,
            urls: addr::urls(&bound, way_out, self.name.as_deref()),
            message: anibeam_contract::i18n::tr(
                "core-host-serving",
                &[("addresses", shown.join(", ").into())],
            ),
            unread: false,
        }
    }

    /// [`Serving::status`], or with `unread` that Tailscale's status cannot be read (#1830):
    /// the owner's devices are answered as anybody's then, and nothing else would say so.
    fn status_as(&self, unread: bool) -> HostStatus {
        let status = self.status();
        if !unread {
            return status;
        }
        HostStatus {
            unread: true,
            message: anibeam_contract::i18n::tr("core-host-status-unread", &[]),
            ..status
        }
    }

    /// Listens on `wanted` from here on: binds what is new, and what did not
    /// take before, and stops only the listeners whose address left. The
    /// router and every listener that stays carry on untouched.
    async fn follow(&mut self, wanted: &[SocketAddr]) -> Followed {
        let have: Vec<SocketAddr> = self.listeners.iter().map(|l| l.want).collect();
        let (bind, stop) = addr::changes(&have, wanted);
        let (leaving, staying): (Vec<Listener>, Vec<Listener>) =
            std::mem::take(&mut self.listeners)
                .into_iter()
                .partition(|l| stop.contains(&l.want));
        self.listeners = staying;
        stop_all(leaving).await;
        let before = self.listeners.len();
        let (took, failure) = self.bind(&bind).await;
        Followed {
            changed: took > 0 || !stop.is_empty(),
            tailnet_added: self.listeners[before..]
                .iter()
                .any(|l| addr::is_tailscale(&trust::canonical(l.at.ip()))),
            failure,
        }
    }
}

/// The home network switch as the supervisor follows it: what it says, and
/// what wakes it when that changes.
struct Home {
    on: Arc<AtomicBool>,
    changed: Arc<tokio::sync::Notify>,
}

/// Whether the status has gone unread long enough to say so: Tailscale may still be
/// starting, and the looks come as close together as they are woken.
fn lasts(unsaid: Option<Instant>) -> bool {
    unsaid.is_some_and(|since| since.elapsed() >= RECHECK)
}

/// Whether a tailnet device reaches one of `served`: a tailnet address, or every address of
/// a machine that has one.
fn on_tailnet(served: &[SocketAddr]) -> bool {
    let local = anibeam_foundation::machine::local_addresses;
    served.iter().any(|at| {
        addr::is_tailscale(&at.ip())
            || (at.ip().is_unspecified() && local().iter().any(addr::is_tailscale))
    })
}

async fn supervise(
    host: Weak<Host>,
    status: Arc<Status>,
    cancel: CancellationToken,
    bind: Option<String>,
    home: Home,
) {
    let waiting = |message: &str| HostStatus {
        enabled: true,
        message: message.to_string(),
        ..HostStatus::default()
    };
    let mut serving: Option<Serving> = None;
    // Since when it serves on a tailnet that does not say whose this machine is.
    let mut unsaid: Option<Instant> = None;
    // Reads of the MagicDNS name that found none since a tailnet address took.
    let mut nameless = 0;
    loop {
        match addr::wanted_on(
            bind.as_deref(),
            &anibeam_foundation::machine::local_interfaces(),
            home.on.load(Ordering::SeqCst),
        ) {
            Err(message) => {
                if let Some(old) = serving.take() {
                    old.stop().await;
                }
                status.put(Some(&cancel), waiting(&message));
            }
            Ok(wanted) if wanted.is_empty() => {
                if let Some(old) = serving.take() {
                    old.stop().await;
                }
                status.put(
                    Some(&cancel),
                    waiting(&anibeam_contract::i18n::tr("core-host-no-tailscale", &[])),
                );
            }
            Ok(wanted) => {
                // Whether the status changed, and whether a tailnet address
                // newly took.
                let mut news = None;
                match serving.as_mut() {
                    None => match listen(&host, &wanted).await {
                        Ok(now) => {
                            serving = Some(now);
                            news = Some(true);
                        }
                        Err(message) => status.put(Some(&cancel), waiting(&message)),
                    },
                    Some(s) => {
                        let followed = s.follow(&wanted).await;
                        if s.listeners.is_empty() {
                            // Nothing took: start over next time, as on the
                            // first listen.
                            if let Some(old) = serving.take() {
                                old.stop().await;
                            }
                            let message = followed.failure.unwrap_or_else(|| {
                                anibeam_contract::i18n::tr("core-host-cannot-listen", &[])
                            });
                            status.put(Some(&cancel), waiting(&message));
                        } else if followed.changed {
                            news = Some(followed.tailnet_added);
                        }
                    }
                }
                if let Some(tailnet_added) = news
                    && let Some(s) = serving.as_mut()
                {
                    status.put(Some(&cancel), s.status_as(lasts(unsaid)));
                    // Serving on the tailnet: learn the name and catch up
                    // with the owner's other Anibeams that are up. Not on an
                    // address a test or the env var chose, which is no
                    // tailnet.
                    if tailnet_added && bind.is_none() {
                        nameless = 0;
                        if name_it(&host, s).await {
                            status.put(Some(&cancel), s.status_as(lasts(unsaid)));
                        } else {
                            nameless = 1;
                        }
                        if let Some(host) = host.upgrade() {
                            history::pull_all(&host);
                        }
                    }
                } else if (1..NAME_TRIES).contains(&nameless)
                    && let Some(s) = serving.as_mut()
                {
                    // Tailscale may not have been ready to say. Without the name, a
                    // phone that uses one outside `.ts.net` is refused as unknown.
                    if name_it(&host, s).await {
                        nameless = 0;
                        status.put(Some(&cancel), s.status_as(lasts(unsaid)));
                    } else {
                        nameless += 1;
                    }
                }
            }
        }
        if let Some(s) = &serving
            && let Some(host) = host.upgrade()
        {
            let served: Vec<SocketAddr> = s.listeners.iter().map(|l| l.at).collect();
            pull_owed(&host, &served);
            unsaid = if host.unsaid() && on_tailnet(&served) {
                host.read_aside();
                unsaid.or_else(|| Some(Instant::now()))
            } else {
                None
            };
            status.put(Some(&cancel), s.status_as(lasts(unsaid)));
        } else {
            unsaid = None;
        }
        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = tokio::time::sleep(RECHECK) => {}
            _ = home.changed.notified() => {}
        }
    }
    if let Some(old) = serving.take() {
        old.stop().await;
    }
}

/// Tells the shells, after a read of the tailnet that had `was` before it, when this
/// machine's tag, its owner or the people to pick one from changed (#1830), so a window
/// asks whose it is as soon as nobody owns it. A host with no window has only its log to
/// say that in, so the line goes to the developer log alone.
fn say_ownerless(host: &Host, was: Option<&trust::Tailnet>, now: Option<&trust::Tailnet>) {
    let tagged = |t: Option<&trust::Tailnet>| {
        t.filter(|t| t.me_tagged)
            .map(|t| (t.me_user.clone(), to_pick(t).cloned().collect::<Vec<_>>()))
    };
    if tagged(was) == tagged(now) {
        return;
    }
    if now.is_some_and(ownerless) && !was.is_some_and(ownerless) {
        log_ownerless(host);
    }
    say_devices(host);
}

/// Whether `t` has this machine tagged with nobody picked as its owner.
fn ownerless(t: &trust::Tailnet) -> bool {
    t.me_tagged && t.me_user.is_none()
}

/// Writes [`OWNERLESS`] while the host is on: with it off no device reads anything here.
fn log_ownerless(host: &Host) {
    if host.status().enabled {
        host.services.bus.emit_said(
            Level::Warn,
            Stage::System,
            None,
            OWNERLESS,
            None,
            EventBody::Notice,
        );
    }
}

/// What the log says of a computer nobody owns.
const OWNERLESS: &str = "This computer is tagged in the tailnet and nobody is picked as its \
    owner, so other devices only read its library. Pick one in Settings, Advanced, or run \
    anibeam-cli call SetTailnetOwner --json '{\"user\":\"<id>\"}', with an id from the users \
    that anibeam-cli call ListTailnetDevices lists.";

/// Pulls from the owner's other computers again when the last try could not tell whose
/// this computer is (`Host::history_owed`), while one of the addresses `served` is a
/// tailnet one: with none there is nobody to pull from, and nothing to ask Tailscale.
fn pull_owed(host: &Arc<Host>, served: &[SocketAddr]) -> Option<JoinHandle<()>> {
    let on_tailnet = |at: &SocketAddr| addr::is_tailscale(&trust::canonical(at.ip()));
    (served.iter().any(on_tailnet) && host.history_owed.swap(false, Ordering::SeqCst))
        .then(|| history::pull_all(host))
}

/// Reads this machine's MagicDNS name into `serving` and the host. False when
/// Tailscale gave none.
async fn name_it(host: &Weak<Host>, serving: &mut Serving) -> bool {
    let Some(name) = magic_dns_name().await else {
        return false;
    };
    if let Some(host) = host.upgrade() {
        *recover(&host.dns_name) = Some(name.clone());
    }
    serving.name = Some(name);
    true
}

/// Binds every wanted address and serves on each that took. Fails with the
/// sentence for the status only when none did.
async fn listen(host: &Weak<Host>, wanted: &[SocketAddr]) -> Result<Serving, String> {
    let mut serving = Serving {
        listeners: Vec::new(),
        router: server::router(host.clone()),
        name: None,
        token: CancellationToken::new(),
    };
    let (_, failure) = serving.bind(wanted).await;
    if serving.listeners.is_empty() {
        return Err(
            failure.unwrap_or_else(|| anibeam_contract::i18n::tr("core-host-cannot-listen", &[]))
        );
    }
    Ok(serving)
}

impl Serving {
    /// Binds each of `wants` and serves on it. A port still held by the
    /// servers just stopped is tried again for a little longer than their
    /// grace, so switching sharing off and on does not wait a whole check.
    /// Returns how many took, and the sentence for the last that did not.
    async fn bind(&mut self, wants: &[SocketAddr]) -> (usize, Option<String>) {
        let mut failure = None;
        let mut took = 0;
        for want in wants {
            let mut tries = 0;
            let listener = loop {
                match TcpListener::bind(want).await {
                    Ok(l) => break Ok(l),
                    Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && tries < BIND_TRIES => {
                        tries += 1;
                        tokio::time::sleep(BIND_PAUSE).await;
                    }
                    Err(e) => break Err(e),
                }
            };
            match listener {
                Ok(listener) => {
                    let at = listener.local_addr().unwrap_or(*want);
                    let token = self.token.child_token();
                    let stop = token.clone();
                    // A home address takes packets from any source on the network, so
                    // what arrives there is judged as off the tailnet whatever address
                    // it claims (#558).
                    let home = addr::is_home(&trust::canonical(at.ip()));
                    let listening = server::Listening::new(at, home);
                    let cut = listening.cut.clone();
                    let app = self.router.clone().layer(axum::Extension(listening));
                    let task = tokio::spawn(async move {
                        let app = app.into_make_service_with_connect_info::<SocketAddr>();
                        let served = axum::serve(listener, app)
                            .with_graceful_shutdown(async move { stop.cancelled().await })
                            .await;
                        if let Err(e) = served {
                            tracing::warn!("host server on {at} ended: {e}");
                        }
                    });
                    self.listeners.push(Listener {
                        want: *want,
                        at,
                        token,
                        cut,
                        task,
                    });
                    took += 1;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                    failure = Some(anibeam_contract::i18n::tr(
                        "core-host-port-taken",
                        &[("port", want.port().to_string().into())],
                    ));
                }
                Err(e) => {
                    failure = Some(anibeam_contract::i18n::tr(
                        "core-host-cannot-listen-on",
                        &[
                            ("address", want.to_string().into()),
                            ("error", e.to_string().into()),
                        ],
                    ));
                }
            }
        }
        (took, failure)
    }
}

/// This machine's MagicDNS name from `tailscale status --json`, when the
/// CLI is there and answers quickly. Any failure is simply no name.
async fn magic_dns_name() -> Option<String> {
    for program in TAILSCALE {
        let run = anibeam_foundation::process::command(program)
            .args(["status", "--json"])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output();
        let Ok(Ok(out)) = tokio::time::timeout(NAME_LIMIT, run).await else {
            continue;
        };
        if let Some(name) = dns_name_of(&out.stdout) {
            return Some(name);
        }
    }
    None
}

/// `Self.DNSName` out of the status document, without its trailing dot.
fn dns_name_of(json: &[u8]) -> Option<String> {
    let doc: serde_json::Value = serde_json::from_slice(json).ok()?;
    let name = doc.get("Self")?.get("DNSName")?.as_str()?;
    let name = name.trim_end_matches('.');
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::testing::Running;

    /// The host over the teams below it, each built as `Core::open` builds
    /// it, and the services they run on. None of `Core::open`'s links: these
    /// tests read the preferences and the switched-off list, nothing more.
    struct Teams {
        host: Arc<Host>,
        _running: Running,
    }

    impl Teams {
        fn open(dir: &std::path::Path) -> Teams {
            let running = Running::open(dir, anibeam_net::FakeHttp::new());
            let services = running.services.clone();
            let net = Arc::new(anibeam_net::Net::new(
                services.clone(),
                anibeam_library::cards::cards_for,
            ));
            let library = Arc::new(anibeam_library::Library::new(
                services.clone(),
                net.clone(),
                Arc::new(AtomicBool::new(false)),
            ));
            let downloads = Arc::new(anibeam_downloads::Downloads::new(
                services.clone(),
                net.clone(),
            ));
            // Never the real qbittorrent-nox on the PATH: it outlives the test (#1489)
            downloads.use_own_qbittorrent(None);
            let host = Arc::new(Host::new(services, net, library, downloads));
            Teams {
                host,
                _running: running,
            }
        }
    }

    /// The owner has this machine, a phone and a tagged server's worth of trust; Sam has
    /// a tablet and a laptop, Alex a phone with no name in Tailscale, and one device
    /// names nobody.
    const STATUS: &[u8] = br#"{
        "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 1, "TailscaleIPs": ["100.64.0.1"]},
        "Peer": {
            "a": {"ID": "nPhone", "HostName": "phone", "UserID": 1, "TailscaleIPs": ["100.64.0.2"]},
            "b": {"ID": "nTab", "HostName": "tab", "UserID": 3, "TailscaleIPs": ["100.64.0.3"]},
            "c": {"ID": "nLap", "HostName": "lap", "UserID": 3, "TailscaleIPs": ["100.64.0.4"]},
            "d": {"ID": "nAlex", "HostName": "alexphone", "UserID": 2, "TailscaleIPs": ["100.64.0.5"]},
            "e": {"ID": "nNas", "HostName": "nas", "UserID": 9, "Tags": ["tag:server"], "TailscaleIPs": ["100.64.0.6"]},
            "f": {"ID": "nOdd", "HostName": "odd", "TailscaleIPs": ["100.64.0.7"]}
        },
        "User": {
            "1": {"ID": 1, "LoginName": "owner@example.com", "DisplayName": "Owner"},
            "2": {"ID": 2, "LoginName": "alex@example.com", "DisplayName": ""},
            "3": {"ID": 3, "LoginName": "sam@example.com", "DisplayName": "Sam"},
            "9": {"ID": 9, "LoginName": "tagged-devices", "DisplayName": "Tagged Devices"}
        }
    }"#;

    #[test]
    fn each_device_is_listed_under_the_person_whose_profile_it_gets() {
        let t = trust::read_status(STATUS).unwrap();
        let (devices, people) = listing(&t, &["nLap".to_string()]);
        let whose: Vec<(&str, &str, bool, bool)> = devices
            .iter()
            .map(|d| (d.name.as_str(), d.person.as_str(), d.trusted, d.nobody))
            .collect();
        assert_eq!(
            whose,
            [
                ("alexphone", "alex@example.com", true, false),
                ("lap", "Sam", false, false),
                ("nas", "Owner", true, false),
                ("odd", "", true, true),
                ("phone", "Owner", true, false),
                ("tab", "Sam", true, false),
            ]
        );
        let listed: Vec<(&str, bool, u32)> = people
            .iter()
            .map(|p| (p.name.as_str(), p.owner, p.devices))
            .collect();
        assert_eq!(
            listed,
            [
                ("Owner", true, 2),
                ("alex@example.com", false, 1),
                ("Sam", false, 1),
            ],
            "the owner first, then the rest by name, each counting the devices served"
        );
    }

    #[test]
    fn a_tailnet_that_names_nobody_for_this_machine_lists_no_people() {
        let tagged = String::from_utf8(STATUS.to_vec()).unwrap().replace(
            r#""UserID": 1, "TailscaleIPs": ["100.64.0.1"]"#,
            r#""Tags": ["tag:desk"], "TailscaleIPs": ["100.64.0.1"]"#,
        );
        let t = trust::read_status(tagged.as_bytes()).unwrap();
        assert_eq!(t.me_user, None);
        let (devices, people) = listing(&t, &[]);
        assert!(people.is_empty());
        assert!(devices.iter().all(|d| d.person.is_empty()));
    }

    /// #663: on a tagged computer the person names the Tailscale user that is theirs,
    /// and from then on the host tells people apart as on an untagged one. A pick made
    /// after the read applies to it at once; forgetting it leaves the computer nobody's.
    #[test]
    fn a_tagged_computer_belongs_to_the_user_picked_for_it() {
        let tagged = String::from_utf8(STATUS.to_vec()).unwrap().replace(
            r#""UserID": 1, "TailscaleIPs": ["100.64.0.1"]"#,
            r#""UserID": 9, "Tags": ["tag:desk"], "TailscaleIPs": ["100.64.0.1"]"#,
        );
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        host.set_status(Some(tagged.into_bytes()));
        let t = host.tailnet(false).unwrap();
        assert!(t.me_tagged);
        assert_eq!(t.me_user, None);
        let phone: std::net::IpAddr = "100.64.0.2".parse().unwrap();
        let tablet: std::net::IpAddr = "100.64.0.3".parse().unwrap();
        assert_eq!(host.asker(tablet).0, Asker::Undecided, "nobody picked yet");

        assert!(
            set_tailnet_owner(host, "42".into()).is_err(),
            "a user the tailnet does not name"
        );
        set_tailnet_owner(host, "3".into()).unwrap();
        let (asker, me) = host.asker(tablet);
        assert_eq!(asker, Asker::Owner, "Sam's tablet is the owner's now");
        assert_eq!(me.map(|u| u.name), Some("Sam".to_string()));
        assert!(
            matches!(host.asker(phone).0, Asker::Person(u) if u.id == "1"),
            "the other person's phone gets their own profile"
        );
        let (_, people) = listed(host);
        assert_eq!(
            people.first().map(|p| (p.name.as_str(), p.owner)),
            Some(("Sam", true))
        );
        let saved = host.services.store.read(prefs::load_preferences).unwrap();
        assert_eq!(saved.tailnet_owner, "3");

        // A fresh read keeps the pick.
        assert_eq!(host.tailnet(true).unwrap().me_user.as_deref(), Some("3"));
        set_tailnet_owner(host, String::new()).unwrap();
        assert_eq!(
            host.asker(phone).0,
            Asker::Undecided,
            "forgotten: nobody but this machine is the owner"
        );
    }

    /// An Anibeam at `ip` on the tailnet of `host`, answering on loopback, and the paths it
    /// was asked for.
    async fn stand_in(host: &Host, ip: &str) -> Arc<Mutex<Vec<String>>> {
        use anibeam_host_api as wire;
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
            recover(&seen).push(uri.path().to_string());
            async move {
                if uri.path() == wire::HELLO {
                    r#"{"app":"anibeam","api":1,"version":"2.8.0","host":"x","now":0,"features":["history"]}"#
                } else {
                    r#"{"format":"anibeam-export","version":2,"series":[]}"#
                }
            }
        });
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await });
        let base = format!("http://{ip}:{}", wire::DEFAULT_PORT);
        recover(&host.stand_ins).insert(base, at);
        asked
    }

    fn all_online() -> Vec<u8> {
        let status = String::from_utf8(STATUS.to_vec()).unwrap();
        status
            .replace(r#""TailscaleIPs""#, r#""Online": true, "TailscaleIPs""#)
            .into_bytes()
    }

    /// The owner's phone and Sam's tablet both answer as Anibeam and offer their history.
    /// On its start this computer asks the owner's alone, Sam's not even for a hello.
    #[test]
    fn the_pull_at_the_start_asks_only_the_owners_computers() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        host.set_status(Some(all_online()));
        host.services.handle.clone().block_on(async {
            let owners = stand_in(host, "100.64.0.2").await;
            let sams = stand_in(host, "100.64.0.3").await;
            let tagged = stand_in(host, "100.64.0.6").await;
            // The rest of the tailnet is asked nothing real.
            stand_in(host, "100.64.0.4").await;
            stand_in(host, "100.64.0.5").await;
            stand_in(host, "100.64.0.7").await;
            history::pull_all(host).await.unwrap();
            let history = anibeam_host_api::HISTORY.to_string();
            assert!(recover(&owners).contains(&history), "{owners:?}");
            assert!(recover(&sams).is_empty(), "{sams:?}");
            assert!(recover(&tagged).is_empty(), "{tagged:?}");
        });
    }

    /// Whoever asks for the history here, it is pulled back only from the owner's.
    #[test]
    fn history_is_pulled_back_only_from_the_owners_computers() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        host.set_status(Some(all_online()));
        host.tailnet(false).unwrap();
        host.services.handle.clone().block_on(async {
            for (ip, taken) in [
                ("100.64.0.2", true),
                ("100.64.0.3", false),
                ("100.64.0.6", false),
            ] {
                let asked = stand_in(host, ip).await;
                let pulled = history::pull_back(host, ip.parse().unwrap());
                pulled.expect("a tailnet address").await.unwrap();
                assert_eq!(recover(&asked).is_empty(), !taken, "{ip}: {asked:?}");
            }
        });
    }

    /// A pull that could not tell whose this computer is is made once the tailnet says,
    /// and once only. Without a tailnet address nothing is asked, and it stays owed.
    #[test]
    fn an_owed_pull_is_made_once_the_tailnet_says_whose_computer_this_is() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let home: SocketAddr = "192.168.1.5:8790".parse().unwrap();
        let tailnet: SocketAddr = "100.64.0.1:8790".parse().unwrap();
        host.set_status(Some(b"not json".to_vec()));
        host.services.handle.clone().block_on(async {
            let owners = stand_in(host, "100.64.0.2").await;
            assert!(pull_owed(host, &[tailnet]).is_none(), "nothing owed yet");
            history::pull_all(host).await.unwrap();

            assert!(pull_owed(host, &[home]).is_none(), "no tailnet address");
            assert!(pull_owed(host, &[]).is_none());
            let tried = pull_owed(host, &[home, tailnet]).expect("still owed");
            tried.await.unwrap();
            assert!(recover(&owners).is_empty(), "{owners:?}");

            host.set_status(Some(
                String::from_utf8(STATUS.to_vec())
                    .unwrap()
                    .replace(r#""ID": "nPhone","#, r#""ID": "nPhone", "Online": true,"#)
                    .into_bytes(),
            ));
            let made = pull_owed(host, &[home, tailnet]).expect("still owed");
            made.await.unwrap();
            let history = anibeam_host_api::HISTORY.to_string();
            assert!(recover(&owners).contains(&history), "{owners:?}");
            assert!(pull_owed(host, &[tailnet]).is_none(), "made once");
        });
    }

    /// #1830: a computer that turns out to be nobody's says so with the read that finds it,
    /// once and in the developer log alone, and a window hears who to ask about whenever
    /// that changes.
    #[test]
    fn a_computer_nobody_owns_says_so_when_a_read_finds_it() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let heard = Arc::new(anibeam_foundation::events::Collector::default());
        host.services.bus.subscribe(heard.clone());
        // Read again, over what was read before, as after half a minute.
        let read = |status: &str| {
            *recover(&host.fixed_status) = Some(status.as_bytes().to_vec());
            recover(&host.tailnet).0 = None;
            host.tailnet(false);
        };
        let said = || {
            let mut said = heard.events();
            said.retain(|e| e.message == OWNERLESS);
            said
        };
        let asked = || -> Vec<(bool, usize)> {
            let choices = |b: EventBody| match b {
                EventBody::TailnetDevicesChanged { tagged, users, .. } => {
                    Some((tagged, users.len()))
                }
                _ => None,
            };
            heard.bodies().into_iter().filter_map(choices).collect()
        };
        let status = std::str::from_utf8(STATUS).unwrap();
        let tagged = status.replacen(r#""UserID": 1"#, r#""Tags": ["tag:host"]"#, 1);
        let alone =
            r#"{"Self": {"ID": "nSelf", "Tags": ["tag:host"], "TailscaleIPs": ["100.64.0.1"]}}"#;

        host.status.put(
            None,
            HostStatus {
                enabled: true,
                ..off()
            },
        );
        read("not json");
        read(status);
        assert!(said().is_empty() && asked().is_empty(), "it has an owner");
        // Tagged while Anibeam runs, at first with nobody else on the tailnet.
        read(alone);
        assert_eq!(asked(), [(true, 0)]);
        read(&tagged);
        read(&tagged);
        assert_eq!(asked(), [(true, 0), (true, 4)]);
        let line = said();
        assert_eq!(line.len(), 1);
        assert!(line[0].level == Level::Warn && line[0].plain.is_none());
        // Its tag gone, the question goes too.
        read(status);
        assert_eq!(asked().last(), Some(&(false, 4)));
        // With the host off no device reads anything here, so the log has nothing to say.
        host.status.put(None, off());
        read(&tagged);
        assert_eq!((asked().last(), said().len()), (Some(&(true, 4)), 1));
    }

    /// The person picked stays in the list with no device of their own left that is not
    /// tagged, or the pick would show as nobody while every device is judged by it.
    #[test]
    fn the_picked_owner_is_listed_with_no_device_left() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let alone = r#"{"Self": {"ID": "nSelf", "Tags": ["tag:host"], "TailscaleIPs": ["100.64.0.1"]},
            "User": {"1": {"ID": 1, "DisplayName": "Alex Example"}}}"#;
        let listed = |status: &str| {
            host.set_status(Some(status.as_bytes().to_vec()));
            host.tailnet(false);
            let (tagged, users) = owner_choices(host, &[]);
            assert!(tagged);
            let one = |p: TailnetPerson| (p.id, p.owner);
            users.into_iter().map(one).collect::<Vec<_>>()
        };
        assert!(listed(alone).is_empty(), "nobody is picked");
        host.set_owner_pick("1".into());
        assert_eq!(listed(alone), [("1".to_string(), true)]);
        // Nor does a status that names them no more hide the pick.
        let unnamed = alone.replace(r#""1": {"ID": 1, "DisplayName": "Alex Example"}"#, "");
        assert_eq!(listed(&unnamed), [("1".to_string(), true)]);
    }

    /// #1830: where every device is tagged there is no person to pick, so Tailscale's user for
    /// them can be, and its devices are the owner's then.
    #[test]
    fn a_tailnet_of_tagged_devices_can_be_picked_as_the_owner() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let tagged = r#"{"Self": {"ID": "nSelf", "UserID": 9, "Tags": ["tag:host"], "TailscaleIPs": ["100.64.0.1"]},
            "Peer": {"a": {"ID": "nTv", "HostName": "tv", "UserID": 9, "Tags": ["tag:tv"], "TailscaleIPs": ["100.64.0.2"]}},
            "User": {"1": {"ID": 1, "DisplayName": "Alex Example"}, "9": {"ID": 9, "LoginName": "tagged-devices"}}}"#;
        let ids = || {
            let (_, users) = owner_choices(host, &[]);
            users.into_iter().map(|p| p.id).collect::<Vec<_>>()
        };
        let tv: std::net::IpAddr = "100.64.0.2".parse().unwrap();
        host.set_status(Some(tagged.as_bytes().to_vec()));
        host.tailnet(false);
        assert_eq!(ids(), ["9"]);
        assert_eq!(host.asker(tv).0, Asker::Undecided);
        set_tailnet_owner(host, "9".into()).unwrap();
        assert_eq!(host.asker(tv).0, Asker::Owner);

        // Somebody joins with a device of their own: they can be picked, and are not the
        // owner until then.
        let joined = tagged.replace(
            r#""Peer": {"#,
            r#""Peer": {"b": {"ID": "nPhone", "HostName": "phone", "UserID": 1, "TailscaleIPs": ["100.64.0.3"]}, "#,
        );
        host.set_status(Some(joined.into_bytes()));
        host.tailnet(false);
        assert_eq!(ids(), ["1", "9"]);
        let phone = host.asker("100.64.0.3".parse().unwrap()).0;
        assert!(matches!(phone, Asker::Person(u) if u.id == "1"));
        set_tailnet_owner(host, String::new()).unwrap();
        assert_eq!(ids(), ["1", "9"], "it can be picked again");
    }

    /// #1830: a paired device kept without whose it is goes as the owner's only where the
    /// tailnet never said a thing. That a tagged computer is nobody's was said, and is kept
    /// over a restart.
    #[test]
    fn a_tagged_computer_nobody_owns_is_remembered_as_one() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let key = anibeam_host_api::proof::DeviceKey::from_seed([7; 32]).public();
        keys::pair(host, &key, "old", None).unwrap();
        let restart = |status: &str| {
            host.set_status(Some(status.as_bytes().to_vec()));
            recover(&host.owner_seen).clear();
            sync(host);
            host.tailnet(false);
        };
        restart("not json");
        let owner = PairedAs::Asker(Asker::Owner, None);
        assert_eq!(host.paired_unplaced(&key), Some(owner));
        restart(r#"{"Self": {"ID": "nSelf", "Tags": ["tag:host"]}}"#);
        restart("not json");
        assert!(host.unsaid() && host.owner_id().is_none());
        assert_eq!(host.paired_unplaced(&key), None);
    }

    /// #1830: a computer that shares and cannot read Tailscale's status says so once that
    /// lasts, and goes on naming where it serves.
    #[test]
    fn a_status_that_stays_unread_is_said() {
        let serving = Serving {
            listeners: Vec::new(),
            router: axum::Router::new(),
            name: None,
            token: CancellationToken::new(),
        };
        let plain = serving.status();
        assert!(!plain.unread);
        assert_eq!(serving.status_as(false), plain);
        let said = serving.status_as(true);
        assert!(said.unread && said.enabled && said.message != plain.message);
        assert_eq!(said.urls, plain.urls);
        // Not at the first looks, however close together they come.
        assert!(!lasts(None) && !lasts(Some(Instant::now())));
        assert!(lasts(Instant::now().checked_sub(RECHECK)));
    }

    /// A request this machine makes to one of its own addresses is the owner's, whatever the
    /// status leaves out.
    #[test]
    fn this_computer_is_the_owner_from_an_address_the_status_does_not_list() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let mine = anibeam_foundation::machine::local_addresses();
        let Some(mine) = mine.into_iter().find(|ip| !ip.is_loopback()) else {
            return;
        };
        for status in ["{\"Self\": {}}", "not json"] {
            host.set_status(Some(status.as_bytes().to_vec()));
            assert_eq!(host.asker(mine).0, Asker::Owner, "{status}");
        }
        assert_eq!(
            host.asker("100.64.0.9".parse().unwrap()).0,
            Asker::Undecided
        );
    }

    /// #558: switching the home network wakes the supervisor once per change, so its
    /// listeners follow at once; saving the same value again wakes nothing.
    #[test]
    fn the_home_network_switch_wakes_the_supervisor_only_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let woke = || {
            rt.block_on(async {
                tokio::time::timeout(Duration::from_millis(50), host.rebind.notified())
                    .await
                    .is_ok()
            })
        };
        assert!(!host.home_network());
        let mut p = host.services.store.read(prefs::load_preferences).unwrap();
        assert!(!p.share_on_home_network, "off by default");
        p.share_on_home_network = true;
        apply_preferences(host, &p);
        assert!(host.home_network());
        assert!(woke());
        apply_preferences(host, &p);
        assert!(!woke(), "the same value again");
        host.set_home_network(false);
        assert!(woke());
        assert!(!host.home_network());
    }

    /// Asks for the hello on `stream` and reads the whole answer, so the
    /// connection can be asked again. The status line, or why none came.
    fn ask_hello(stream: &mut std::net::TcpStream) -> std::io::Result<String> {
        use std::io::{Read, Write};
        let at = stream.peer_addr()?;
        let ask = format!(
            "GET {} HTTP/1.1\r\nHost: {at}\r\n\r\n",
            anibeam_host_api::HELLO
        );
        stream.write_all(ask.as_bytes())?;
        let mut got = Vec::new();
        let mut byte = [0u8; 1];
        while !got.ends_with(b"\r\n\r\n") {
            // read_exact reads on when a signal interrupts it, as the end of an
            // ffmpeg the router tries does: a socket with a read timeout is never
            // resumed by the kernel itself (#1845).
            stream.read_exact(&mut byte)?;
            got.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&got).to_string();
        let length: usize = head
            .lines()
            .find_map(|l| {
                let (name, value) = l.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().ok())?
            })
            .expect("a sized answer");
        let mut body = vec![0u8; length];
        stream.read_exact(&mut body)?;
        Ok(head.lines().next().unwrap_or_default().to_string())
    }

    /// Whether `at` refuses connections, now or within a few seconds. A program the
    /// router starts holds a copy of every open socket until it runs, so a listener
    /// closed in that moment still takes a connection (#1845).
    fn refuses(at: SocketAddr) -> bool {
        (0..250).any(|_| {
            let refused = std::net::TcpStream::connect(at).is_err();
            if !refused {
                std::thread::sleep(Duration::from_millis(20));
            }
            refused
        })
    }

    /// #558 review: switching home sharing on and off binds and stops the home
    /// listener alone. A connection held open on the other one, as a phone mid
    /// episode holds it, is answered before, between and after, by the same router.
    #[test]
    fn the_home_switch_leaves_the_other_listeners_serving() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        // Loopback stands in for both the tailnet address and the home one.
        let tailnet: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let mut serving = rt
            .block_on(listen(&Arc::downgrade(&teams.host), &[tailnet]))
            .unwrap();
        let at = serving.listeners[0].at;
        let mut kept = std::net::TcpStream::connect(at).unwrap();
        kept.set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        assert!(ask_hello(&mut kept).unwrap().starts_with("HTTP/1.1 "));

        // Picked last, so nothing else opened here is given the port meanwhile.
        let home = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        let on = rt.block_on(serving.follow(&[tailnet, home]));
        assert!(on.changed && on.failure.is_none());
        assert!(!on.tailnet_added, "only the home address is new");
        assert_eq!(serving.listeners.len(), 2);
        assert_eq!(serving.listeners[0].at, at);
        assert!(!serving.listeners[0].token.is_cancelled());
        drop(std::net::TcpStream::connect(home).expect("the home listener took"));
        ask_hello(&mut kept).expect("the open connection still answers");

        let off = rt.block_on(serving.follow(&[tailnet]));
        assert!(off.changed);
        assert_eq!(serving.listeners.len(), 1);
        assert_eq!(serving.listeners[0].at, at);
        assert!(!serving.listeners[0].token.is_cancelled());
        assert!(refuses(home), "the home listener stopped");
        ask_hello(&mut kept).expect("and the open connection still answers");

        let same = rt.block_on(serving.follow(&[tailnet]));
        assert!(!same.changed, "nothing to do");
        rt.block_on(serving.stop());
    }

    /// An untagged computer reads its user from the status, whatever the pick says.
    #[test]
    fn an_untagged_computer_ignores_the_pick() {
        let t = trust::read_status(STATUS).unwrap();
        assert!(!t.me_tagged);
        assert_eq!(t.owned_by("3").me_user.as_deref(), Some("1"));
    }

    #[test]
    fn preferences_that_cannot_be_read_leave_streaming_and_trust_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::open(dir.path());
        let host = &teams.host;
        let mut p = host.services.store.read(prefs::load_preferences).unwrap();
        p.stream_over_tailscale = false;
        // As `SetPreferences` does: saved, then handed to the host.
        let saved = p.clone();
        host.services
            .store
            .write(move |c| prefs::save_preferences(c, &saved))
            .unwrap();
        apply_preferences(host, &p);
        assert!(!host.streaming());
        set_device_trust(host, "nPhone".into(), false).unwrap();
        host.services
            .store
            .write(|c| {
                c.execute(
                    "UPDATE settings SET value = 'not json' WHERE key = 'preferences'",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        sync(host);
        assert!(!host.streaming(), "a failed read turned streaming back on");
        // A held host keeps serving through a failed read, so the list it
        // had must still stand: never fall back to trusting everyone.
        assert_eq!(*recover(&host.off), ["nPhone"]);
    }
}
