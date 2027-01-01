//! The library team (#854): the sources, the scans and the watcher over
//! them, and the reads that turn the tables into cards.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::frames::Frames;
use crate::mounts;
use crate::reads::KeptLoad;
use crate::scan::{self, LibraryState, ScanScope};
use crate::watcher::{self, Trigger, Watcher};
use anibeam_contract::{CoreError, EventBody, SeriesCard, SeriesDetail, Stage};
use anibeam_foundation::above::Above;
use anibeam_foundation::events::Signal;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_net::Net;

/// What the library asks of the team that brings files into it, the
/// downloads above it (#854). The downloads implement it and `Core::open`
/// links them to `Library::incoming`, so the library names no team above it.
pub trait Incoming: Send + Sync {
    /// Lays what a torrent is still writing over these cards.
    fn overlay(self: Arc<Self>, cards: &mut [SeriesCard]);
    /// The same over one series' detail, its episodes marked as well.
    fn overlay_detail(self: Arc<Self>, detail: &mut SeriesDetail);
    /// Whether a torrent is still writing this file.
    fn is_writing(&self, path: &str) -> bool;
    /// These files went to the trash: a torrent that held one leaves the
    /// client too (#266).
    fn files_gone(self: Arc<Self>, gone: Vec<std::path::PathBuf>);
    /// Delete all took this series' files (#1483): every subscription that fills its
    /// folder goes, so the next episode is not downloaded again.
    fn stop_following(self: Arc<Self>, series: u64, title: String);
    /// Delete all named these episodes of the series as still downloading (#1495): the
    /// torrents writing them go, with their unfinished files.
    fn stop_downloading(self: Arc<Self>, series: u64, episodes: Vec<u32>, title: String);
    /// A scan brought files in: where each came from is recorded (#241).
    fn files_arrived(self: Arc<Self>);
}

/// What the library asks of the team that reads other Anibeams' libraries (#1778): the
/// host libraries to lay over its own (`library::overlay`). The host team implements it
/// and `Core::open` links it to `Library::hosts`.
pub trait Hosts: Send + Sync {
    /// The host libraries as last read; empty while none is.
    fn libraries(&self) -> Arc<Vec<crate::overlay::HostLibrary>>;
}

pub struct Library {
    pub(crate) services: Arc<Services>,
    pub(crate) net: Arc<Net>,
    /// The library's in-memory state: the movie folders each source's walk
    /// found, the watcher's queue of paths, and the settle timers.
    pub state: LibraryState,
    /// Built by `Core::start` and dropped first by `Core::shutdown`. `None`
    /// before `start` and after `shutdown`, so a call that arrives on either
    /// side of the core's life finds nothing to watch with rather than
    /// failing.
    watcher: Mutex<Option<Arc<Watcher>>>,
    /// The core's own shut-down flag, so a watcher trigger that lands while
    /// the core is going away starts nothing.
    closed: Arc<AtomicBool>,
    /// Held while a trigger starts its scan, so that shutting down can wait for
    /// one that had already looked at `closed`.
    dispatch: Mutex<()>,
    /// Off unless a shell turns it on: the whole-library load is kept for
    /// the rest of its state generation (`library::reads`). Off by default
    /// because a test that writes rows behind the core's back emits no
    /// event and would read its own stale load.
    pub snapshot_cache: AtomicBool,
    pub kept_load: Mutex<Option<KeptLoad>>,
    /// What is still downloading, for the cards, and the torrents a delete
    /// takes with it: the downloads, through the library's own trait.
    pub incoming: Above<dyn Incoming>,
    /// Other Anibeams' libraries, laid over this one (#1778): the host team, through the
    /// library's own trait.
    pub hosts: Above<dyn Hosts>,
    /// The episode frames Continue shows where an episode has no still
    /// (#1469), taken one at a time off the reads that find them missing.
    pub frames: Arc<Frames>,
}

impl Library {
    pub fn new(services: Arc<Services>, net: Arc<Net>, closed: Arc<AtomicBool>) -> Library {
        Library {
            frames: Frames::new(services.clone(), closed.clone()),
            services,
            net,
            state: LibraryState::default(),
            watcher: Mutex::new(None),
            closed,
            dispatch: Mutex::default(),
            snapshot_cache: AtomicBool::new(false),
            kept_load: Mutex::new(None),
            incoming: Above::default(),
            hosts: Above::default(),
        }
    }

    fn watcher(&self) -> MutexGuard<'_, Option<Arc<Watcher>>> {
        recover(&self.watcher)
    }

    /// Puts the watcher in its slot, empty. Installing a watch means walking
    /// every directory under a root, which is disk work at library scale, so
    /// it belongs to the scans rather than to the caller.
    pub fn set_watcher(&self, watcher: Watcher) {
        *self.watcher() = Some(Arc::new(watcher));
    }

    /// Takes the watcher out of its slot and stops it, once `closed` is set.
    /// Taken out of the mutex before it is stopped: its threads dispatch into
    /// this team, and not all of them are waited for. Whatever they still say
    /// after this starts nothing.
    pub fn stop_watcher(&self) {
        drop(recover(&self.dispatch));
        let watcher = self.watcher().take();
        if let Some(watcher) = watcher {
            watcher.stop();
        }
    }

    /// Installs the recursive watch on a source. Called by the Scan job,
    /// off the runtime's blocking pool, because notify installs one by
    /// walking every directory under the root. Nothing to do before `start`
    /// has built the watcher: the launch's catch-up scan is what puts the
    /// first watch on every source.
    pub(crate) fn install_watch(&self, path: &str) -> Result<(), CoreError> {
        // Cloned out of the slot and the guard dropped before the walk:
        // the watcher keeps its own lock around the notify call, so this
        // one is held for a clone and nothing more.
        let Some(watcher) = self.watcher().clone() else {
            return Ok(());
        };
        // Placed first: a drive mounted during the walk is then an event.
        let placed = watcher.place(path, false);
        let watched = watcher.watch(path);
        self.unwatch_removed(&watcher, path);
        // The source itself is watched all the same, so not a thing to act on.
        if let Err(e) = placed {
            self.services.bus.debug(
                Stage::Library,
                format!("cannot watch the folders above {path}: {e}"),
                EventBody::Notice,
            );
        }
        watched
    }

    /// A source's folder is not there: watch for its return. Called by the
    /// Scan job like `install_watch`.
    pub(crate) fn await_source(self: &Arc<Self>, path: &str) -> Result<(), CoreError> {
        let Some(watcher) = self.watcher().clone() else {
            return Ok(());
        };
        // Whatever comes back, it is not the folder that was watched.
        watcher.distrust(path);
        let back = watcher.place(path, true);
        self.unwatch_removed(&watcher, path);
        if back? {
            self.on_watch_triggers(vec![Trigger::Source(path.to_string())]);
        }
        Ok(())
    }

    /// A source's folder is there and cannot be read. On a network share that
    /// may be the server, and nothing says when that answers again.
    pub(crate) fn await_share(&self, path: &str) {
        if let Some(watcher) = self.watcher().clone() {
            let source = std::path::PathBuf::from(path);
            watcher.await_share(path, true, move || mounts::readable(&source));
        }
    }

    /// A source's folder can be read and its shows are not in it: on a network
    /// share, wait until they are.
    pub(crate) fn await_shows(self: &Arc<Self>, path: &str, source: u64) {
        if let Some(watcher) = self.watcher().clone() {
            let library = Arc::downgrade(self);
            let root = path.to_string();
            let back = move || scan::shows_are_back(&library, source, &root);
            watcher.await_share(path, true, back);
        }
    }

    /// The same for a source where some of it failed to read and nothing else
    /// is there.
    pub(crate) fn await_a_video(self: &Arc<Self>, path: &str) {
        if let Some(watcher) = self.watcher().clone() {
            let library = Arc::downgrade(self);
            let root = path.to_string();
            let back = move || scan::gives_a_video(&library, &root);
            watcher.await_share(path, true, back);
        }
    }

    /// The same for the folders `inside` a source that it was read without.
    pub(crate) fn await_inside(self: &Arc<Self>, path: &str, source: u64, inside: Vec<String>) {
        if let Some(watcher) = self.watcher().clone() {
            let library = Arc::downgrade(self);
            let looked = inside.clone();
            let back = move || {
                let mut inside = looked.iter();
                inside.any(|at| scan::shows_are_back(&library, source, at))
            };
            watcher.await_inside(path, &inside, back);
        }
    }

    /// Whether a source is looked for now and then, on a network share.
    pub(crate) fn awaits(&self, path: &str) -> bool {
        self.watcher().as_ref().is_some_and(|w| w.awaits(path))
    }

    /// Whether the folder at a source's path came or went since a scan last
    /// read it: see `Watcher::doubt`.
    pub(crate) fn doubt(&self, path: &str) -> Option<u64> {
        self.watcher().as_ref()?.doubt(path)
    }

    /// The folders inside a source where a drive came or went since a scan last
    /// read them, each with its doubt.
    pub(crate) fn doubts_inside(&self, source: &str) -> Vec<(String, u64)> {
        let watcher = self.watcher();
        watcher
            .as_ref()
            .map_or_else(Vec::new, |w| w.doubts_inside(source))
    }

    /// Whether a doubt is only about what a container or the system mounted.
    pub(crate) fn is_scratch(&self, path: &str) -> bool {
        self.watcher().as_ref().is_some_and(|w| w.is_scratch(path))
    }

    pub(crate) fn settle_doubt(&self, path: &str, doubt: u64) {
        if let Some(watcher) = self.watcher().as_ref() {
            watcher.settle_doubt(path, doubt);
        }
    }

    pub(crate) fn distrust(&self, path: &str) {
        if let Some(watcher) = self.watcher().as_ref() {
            watcher.distrust(path);
        }
    }

    /// Doubts every source: a drive may have come or gone while Anibeam was closed,
    /// and what was known of that went with the last run. Called as the app starts.
    /// Not on a phone, whose one source is a folder of the app's own.
    pub fn doubt_sources(&self) -> Result<(), CoreError> {
        if cfg!(phone_os) {
            return Ok(());
        }
        let paths = self.services.store.read(|c| {
            let mut stmt = c.prepare("SELECT path FROM sources")?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<Result<Vec<String>, _>>()?)
        })?;
        if let Some(watcher) = self.watcher().as_ref() {
            for path in &paths {
                watcher.raise_unseen(path);
            }
        }
        Ok(())
    }

    /// Whether nobody saw what happened in a source before now: no scan has read it
    /// since the app started, or nothing watches.
    pub(crate) fn is_unseen(&self, path: &str) -> bool {
        self.watcher().as_ref().is_none_or(|w| w.is_unseen(path))
    }

    pub(crate) fn has_watcher(&self) -> bool {
        self.watcher().is_some()
    }

    /// A `RemoveSource` can land while a scan is watching its path. It
    /// deletes the row before it drops the watches, so either that drop came
    /// after the scan's watches or the row is gone by now.
    fn unwatch_removed(&self, watcher: &Watcher, path: &str) {
        let row = path.to_string();
        let kept = self.services.store.read(move |c| {
            Ok(c.prepare("SELECT 1 FROM sources WHERE path = ?1")?
                .exists([row])?)
        });
        if matches!(kept, Ok(false)) {
            watcher.unwatch(path);
        }
    }

    pub(crate) fn unwatch_source(&self, path: &str) {
        let watcher = self.watcher().clone();
        if let Some(watcher) = watcher {
            watcher.unwatch(path);
        }
    }

    /// The watcher's whole reach into the core, called on notify's own
    /// thread: it queues the paths and asks for a scan, both of which are
    /// a lock and a spawn. Everything that touches the disk happens in the
    /// job that comes out of it.
    pub(crate) fn on_watch_triggers(self: &Arc<Self>, triggers: Vec<Trigger>) {
        let _dispatch = recover(&self.dispatch);
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let mut paths: Vec<String> = Vec::new();
        for trigger in triggers {
            match trigger {
                // Each source by its path rather than a full scan, which is
                // what a person asks for and takes whatever folder is there.
                Trigger::Rescan => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        paths.extend(watcher.sources());
                    }
                }
                // A file speaks for the folder it is in: that is the series
                // the reconcile has to look at, whether the file arrived or
                // went away.
                Trigger::Ingest(p) | Trigger::Removed(p) => {
                    paths.push(watcher::parent_series_path(&p))
                }
                Trigger::NewDirectory(p) => paths.push(p),
                Trigger::Source(p) => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        watcher.distrust(&p);
                    }
                    paths.push(p);
                }
                Trigger::Mounted { source, at } => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        watcher.moved_inside(&source, &at);
                    }
                    paths.push(at);
                }
                // Nothing to read: only that what is there now is not it.
                Trigger::Unmounted { source, at } => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        watcher.moved_inside(&source, &at);
                    }
                }
                Trigger::Woken { source, at } => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        watcher.owe_inner(&source, at);
                        // Something may be saving an episode there right now.
                        let watcher = watcher.clone();
                        let watch = move || watcher.watch_owed(&source);
                        self.services.handle.spawn_blocking(watch);
                    }
                }
                Trigger::Scratch(at) => {
                    if let Some(watcher) = self.watcher().as_ref() {
                        watcher.raise_scratch(&at);
                    }
                }
                // Comes back through here as an Ingest once it is written.
                Trigger::Settling(p) => self.settle_file(p),
            }
        }
        if paths.is_empty() {
            return;
        }
        self.state.push_pending(paths);
        scan::start(self, ScanScope::Paths(Vec::new()));
    }

    /// Waits, on the runtime, for a file a backend without close-write
    /// reported to stop growing, then hands it back as an ordinary ingest.
    /// One wait per path: a file being copied reports again and again.
    fn settle_file(self: &Arc<Self>, path: String) {
        if !recover(&self.state.settling).insert(path.clone()) {
            return;
        }
        let library = Arc::downgrade(self);
        self.services.handle.spawn(async move {
            let written = watcher::size_holds(
                std::path::Path::new(&path),
                watcher::SETTLE_POLL,
                watcher::SETTLE_HOLD,
            )
            .await;
            let Some(library) = library.upgrade() else {
                return;
            };
            recover(&library.state.settling).remove(&path);
            if written {
                library.on_watch_triggers(vec![Trigger::Ingest(path)]);
            }
        });
    }

    /// A folder has stopped changing, so it is worth a match. The entry
    /// goes first: the candidate query skips whatever is still armed, so a
    /// job already running picks this series up on its next time round the
    /// loop precisely because it no longer is.
    pub(crate) fn settle_fired(&self, series_id: u64) {
        recover(&self.state.settle).remove(&series_id);
        self.services.bus.signal(Signal::FolderSettled);
    }
}
