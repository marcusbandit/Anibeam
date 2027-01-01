//! The watcher: one recursive notify watch per available source, debounced,
//! turned into scan triggers on notify's own thread.
//!
//! The handler here does no work of its own beyond classifying: it upgrades
//! its `Weak<Library>`, hands the triggers to `Library::on_watch_triggers`, and
//! returns. Everything after that is a Scan job on the runtime, so notify's
//! event thread is never the thing waiting on a disk walk.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, TryLockError, Weak};
use std::time::Duration;

use notify::event::{AccessKind, AccessMode, CreateKind, EventKind, Flag, ModifyKind, RenameMode};
use notify::{RecommendedWatcher, RecursiveMode, Watcher as NotifyWatcher};
use notify_debouncer_full::{
    DebounceEventHandler, DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache,
    new_debouncer_opt,
};

use crate::Library;
use crate::mounts::{self, ShareWait};
use crate::sidecar::is_subtitle;
use crate::walk::is_ignored_name;
use anibeam_contract::*;
use anibeam_foundation::names::is_video;
use anibeam_foundation::paths::under;
use anibeam_foundation::sync::recover;

/// How long the debouncer waits for a path to go quiet before it reports.
/// notify ticks at a quarter of this on its own.
pub const DEBOUNCE: Duration = Duration::from_millis(500);

/// What one filesystem event means to the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// A video or a subtitle finished being written and should be taken in.
    Ingest(String),
    /// A video or a subtitle went away.
    Removed(String),
    /// A directory appeared: walk it, since the files already inside it may
    /// have landed before notify had a watch on it.
    NewDirectory(String),
    /// Events were missed, or the OS ran out of watches. Every source is read.
    Rescan,
    /// One of them is being written by a backend that never says a write is
    /// finished (FSEvents on a Mac): it becomes an `Ingest` once its size
    /// holds still. Linux's inotify has close-write and never makes one.
    Settling(String),
    /// A source's own folder may have come, gone or been replaced, as when a
    /// drive is plugged in or pulled: scan it, which settles whether it is
    /// available, and watch it afresh.
    Source(String),
    /// Something was mounted on the folder `at` inside a source: watch what is
    /// there now, and walk it.
    Mounted { source: String, at: String },
    /// What was mounted on the folder `at` inside a source is gone.
    Unmounted { source: String, at: String },
    /// An automount has the drive back that it had let go idle: only the watch on it is
    /// gone. A scan wakes one too, and would never end if that asked for the next.
    Woken { source: String, at: String },
    /// Something that is no drive came or went on this folder inside a source, as when a
    /// container starts: nothing to read, and not to be trusted.
    Scratch(String),
}

/// How often a settling file's size is looked at, and how long it has to
/// hold still before it counts as written: chokidar's `awaitWriteFinish`,
/// which the Electron line ran on every platform.
pub const SETTLE_POLL: Duration = Duration::from_millis(100);
pub const SETTLE_HOLD: Duration = Duration::from_millis(500);

/// A dot entry, or the name a downloader gives an unfinished file, anywhere
/// below the watched root. The root's own components are exempt: the walk
/// treats a source under a hidden directory like any other source, and a
/// watcher that disagreed would go silent for the whole library. Roots are
/// matched longest first, so nested-looking roots cannot shorten each other.
fn ignored(p: &Path, roots: &[String]) -> bool {
    let below = roots
        .iter()
        .filter_map(|r| p.strip_prefix(r).ok().map(|rel| (r.len(), rel)))
        .max_by_key(|(len, _)| *len)
        .map_or(p, |(_, rel)| rel);
    below
        .components()
        .any(|c| is_ignored_name(&c.as_os_str().to_string_lossy()))
}

fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A file the scan reads: a video, or a subtitle, which may be put beside its
/// video long after it.
fn is_read(p: &Path) -> bool {
    let name = name(p);
    is_video(&name) || is_subtitle(&name)
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// What a path that went away means. A gone path can no longer be stat'd, so
/// a directory is told apart from a file by having no extension rather than
/// by asking the filesystem; either way the series above it wants a look. A
/// source's own folder has no series above it, only the source.
fn gone(p: &Path, roots: &[String]) -> Option<Trigger> {
    if roots.iter().any(|r| Path::new(r) == p) {
        return Some(Trigger::Source(text(p)));
    }
    (is_read(p) || p.extension().is_none()).then(|| Trigger::Removed(text(p)))
}

/// Whether an event is about the source at `path`, or a folder above it,
/// coming or going. Not merely being opened, which is what a scan does to it.
fn came_or_went(event: &notify::Event, path: &Path) -> bool {
    event.need_rescan()
        || matches!(
            event.kind,
            EventKind::Any
                | EventKind::Create(_)
                | EventKind::Remove(_)
                | EventKind::Modify(ModifyKind::Name(_))
        ) && event.paths.iter().any(|p| path.starts_with(p))
}

/// A watched source: its path as the library holds it, and where that leads
/// once every link in it is followed.
#[derive(Clone, Debug)]
struct Root {
    path: String,
    real: PathBuf,
}

/// The path an event names, as the library would write it. FSEvents reports
/// where a file really is, so for a source reached through a link (anything
/// below `/tmp` or `/var` on a Mac) nothing it says would match the source.
fn as_watched(p: PathBuf, roots: &[Root]) -> PathBuf {
    if roots.iter().any(|r| p.starts_with(&r.path)) {
        return p;
    }
    let Some((root, rest)) = roots
        .iter()
        .filter_map(|r| Some((r, p.strip_prefix(&r.real).ok()?)))
        .max_by_key(|(r, _)| r.real.as_os_str().len())
    else {
        return p;
    };
    // Joining nothing would leave a separator at the end.
    if rest.as_os_str().is_empty() {
        PathBuf::from(&root.path)
    } else {
        Path::new(&root.path).join(rest)
    }
}

/// The pure half of the watcher: one debounced event to the triggers it
/// means. `roots` are the watched source paths, used only to decide which
/// components an ignored name applies to.
pub fn classify(event: &DebouncedEvent, roots: &[String]) -> Vec<Trigger> {
    // Set when the backend knows it dropped events, and by notify's own
    // `MaxFilesWatch` path. Nothing else about the event is trustworthy
    // then, so the whole library is what gets looked at.
    if event.flag() == Some(Flag::Rescan) {
        return vec![Trigger::Rescan];
    }
    let kept: Vec<&PathBuf> = event.paths.iter().filter(|p| !ignored(p, roots)).collect();
    match event.kind {
        // The write is finished: this, and the rename below, are the only
        // two ways a file becomes ready. `Create` never is, since the file
        // it announces is usually still being filled.
        EventKind::Access(AccessKind::Close(AccessMode::Write))
        | EventKind::Modify(ModifyKind::Name(RenameMode::To)) => kept
            .into_iter()
            .filter(|p| is_read(p))
            .map(|p| Trigger::Ingest(text(p)))
            .collect(),
        // Both halves of a rename in one event: the old path leaves the
        // library and the new one joins it, so it is two triggers.
        EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => {
            let mut out = Vec::new();
            if let Some(from) = event
                .paths
                .first()
                .filter(|p| !ignored(p, roots) && is_read(p))
            {
                out.push(Trigger::Removed(text(from)));
            }
            if let Some(to) = event.paths.get(1).filter(|p| !ignored(p, roots)) {
                if is_read(to) {
                    out.push(Trigger::Ingest(text(to)));
                } else if to.is_dir() {
                    out.push(Trigger::NewDirectory(text(to)));
                }
            }
            out
        }
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) | EventKind::Remove(_) => {
            kept.into_iter().filter_map(|p| gone(p, roots)).collect()
        }
        // FSEvents has no close-write: a video that was created or written
        // to is ready once its size holds still, which the core waits for
        // off this thread.
        #[cfg(not(target_os = "linux"))]
        EventKind::Create(CreateKind::File | CreateKind::Any)
        | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any)
            if kept.iter().any(|p| is_read(p)) =>
        {
            kept.into_iter()
                .filter(|p| is_read(p))
                .map(|p| Trigger::Settling(text(p)))
                .collect()
        }
        // FSEvents does not pair a rename either. The debouncer stitches the
        // halves it can match by file id; what reaches here is the half it
        // could not, a move in from outside the watch or a move out of it,
        // told apart by whether the path is still there.
        #[cfg(not(target_os = "linux"))]
        EventKind::Modify(ModifyKind::Name(RenameMode::Any)) => kept
            .into_iter()
            .filter_map(|p| {
                if p.is_dir() {
                    Some(Trigger::NewDirectory(text(p)))
                } else if p.exists() {
                    is_read(p).then(|| Trigger::Ingest(text(p)))
                } else {
                    gone(p, roots)
                }
            })
            .collect(),
        EventKind::Create(CreateKind::Folder) => kept
            .into_iter()
            .map(|p| Trigger::NewDirectory(text(p)))
            .collect(),
        // A backend that does not say what it created: only a directory is
        // worth walking, and a directory is still there to be asked.
        EventKind::Create(_) => kept
            .into_iter()
            .filter(|p| p.is_dir())
            .map(|p| Trigger::NewDirectory(text(p)))
            .collect(),
        _ => Vec::new(),
    }
}

/// The series a file belongs to is its folder, so a file event is reported
/// against the directory above it. A path with no parent speaks for itself.
pub fn parent_series_path(p: &str) -> String {
    Path::new(p)
        .parent()
        .map(text)
        .unwrap_or_else(|| p.to_string())
}

/// The fallback for a backend with no close-write: true once `path`'s size
/// has held for `hold`, looked at every `poll`; false as soon as the file is
/// gone, since its removal is an event of its own. Built everywhere so its
/// test runs on Linux too, but only a `Settling` trigger ever waits on it.
pub async fn size_holds(path: &Path, poll: Duration, hold: Duration) -> bool {
    let mut last = None;
    let mut since = tokio::time::Instant::now();
    loop {
        let Ok(meta) = tokio::fs::metadata(path).await else {
            return false;
        };
        if last != Some(meta.len()) {
            last = Some(meta.len());
            since = tokio::time::Instant::now();
        } else if since.elapsed() >= hold {
            return true;
        }
        tokio::time::sleep(poll).await;
    }
}

/// The notify backend under the debouncer. On a Mac it is FSEvents behind
/// the stale-create filter below; everywhere else notify's own choice.
#[cfg(target_os = "macos")]
type Backend = WithoutStaleCreates<RecommendedWatcher>;
#[cfg(not(target_os = "macos"))]
type Backend = RecommendedWatcher;

/// FSEvents keeps an item's flags while the item is fresh, so the event for
/// a file deleted soon after it arrived still says "created". notify turns
/// that into a `Create` and then a `Remove` for the same path, and the
/// debouncer reads the pair as a file that came and went inside one window
/// and reports neither: the deletion is lost. A create for a path that is
/// already gone is that stale flag, and dropping it before the debouncer
/// sees it leaves the `Remove` to arrive.
pub fn is_stale_create(event: &notify::Event) -> bool {
    matches!(event.kind, EventKind::Create(_)) && event.paths.iter().all(|p| !p.exists())
}

/// A notify watcher with [`is_stale_create`] events taken out of its stream.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct WithoutStaleCreates<W>(W);

impl<W: NotifyWatcher> NotifyWatcher for WithoutStaleCreates<W> {
    fn new<F: notify::EventHandler>(
        mut handler: F,
        config: notify::Config,
    ) -> notify::Result<Self> {
        let inner = W::new(
            move |event: notify::Result<notify::Event>| {
                if !matches!(&event, Ok(e) if is_stale_create(e)) {
                    handler.handle_event(event);
                }
            },
            config,
        )?;
        Ok(WithoutStaleCreates(inner))
    }

    fn watch(&mut self, path: &Path, recursive_mode: RecursiveMode) -> notify::Result<()> {
        self.0.watch(path, recursive_mode)
    }

    fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        self.0.unwatch(path)
    }

    fn configure(&mut self, option: notify::Config) -> notify::Result<bool> {
        self.0.configure(option)
    }

    fn kind() -> notify::WatcherKind {
        W::kind()
    }
}

type Watch = Debouncer<Backend, RecommendedCache>;

/// new_debouncer() with the backend named, so a Mac gets the filter.
fn debounced(handler: impl DebounceEventHandler) -> Result<Watch, CoreError> {
    let cache = RecommendedCache::new();
    new_debouncer_opt(DEBOUNCE, None, handler, cache, notify::Config::default()).map_err(no_watcher)
}

fn no_watcher(e: notify::Error) -> CoreError {
    CoreError::internal(format!("watcher: {e}"))
}

fn cannot_watch(path: &str, e: notify::Error) -> CoreError {
    CoreError::Io {
        path: Some(path.to_string()),
        message: e.to_string(),
    }
}

/// Where the last scan found a source to be, there or not.
struct Place {
    real: PathBuf,
    /// The folders above it that say when it comes or goes, and the watch on
    /// them. Its own rather than the library's, so that neither can take a
    /// directory out of the other's hands.
    above: Vec<PathBuf>,
    /// With no debouncer: that reads a folder deleted and made again on a Mac
    /// as nothing at all, and takes a moment to stop.
    _watch: Option<RecommendedWatcher>,
    /// While it is away on a mounted network share.
    share: Option<Look>,
}

/// A look at a network share.
struct Look {
    wait: ShareWait,
    /// For folders inside the source, which itself is there.
    inside: bool,
}

/// One debouncer and the roots it watches. Dropping this stops the watch.
pub struct Watcher {
    /// `None` once `stop` has taken it. `Debouncer::stop` consumes itself,
    /// which is why the field is an option rather than the debouncer.
    ///
    /// Behind its own lock, taken only around a call into notify. Notify
    /// wants `&mut` and installs a recursive watch by walking every
    /// directory under the root, which is disk work at library scale, so
    /// this lock is held for as long as that walk takes. Keeping it here
    /// rather than on the core's slot is what stops everything else that
    /// touches the watcher from waiting on the walk.
    debouncer: Mutex<Option<Watch>>,
    /// Shared with the handler, which needs them to tell a hidden entry in
    /// the library from a hidden directory the library merely sits under.
    /// Never held across a call into the debouncer, so it can never take
    /// part in a lock cycle with notify's own.
    roots: Arc<Mutex<Vec<Root>>>,
    /// Paths a `RemoveSource` asked to drop while an install walk had the
    /// debouncer. Notify wants `&mut`, so an unwatch cannot run beside a
    /// watch, and a call has to answer in milliseconds rather than wait for
    /// a library-scale walk: the path waits here instead, and whichever
    /// call next holds the debouncer drops it.
    pending_unwatch: Mutex<Vec<String>>,
    /// Roots whose watch may be on a folder that is no longer the one at
    /// that path. The next `watch` installs theirs again.
    stale: Mutex<HashSet<String>>,
    /// The same roots, until a scan has read the folder there now as the
    /// source, each with the number of the time it was last doubted. Its own
    /// list, so that a watch installed in between does not answer for the scan.
    doubted: Mutex<HashMap<String, u64>>,
    doubts: AtomicU64,
    /// Those of the doubted sources that no scan has read since the app started, so
    /// nobody saw what was renamed in them before.
    unseen: Mutex<HashSet<String>>,
    /// Those of the doubted folders where only something that is no drive came or went.
    scratch: Mutex<HashSet<String>>,
    /// By source, the folders inside it that something was mounted on. The next
    /// `watch` of the source goes into them.
    inner: Mutex<HashMap<String, HashSet<String>>>,
    /// By source. Never held across a call into notify.
    places: Arc<Mutex<HashMap<String, Place>>>,

    #[cfg(target_os = "linux")]
    mounts: Mutex<Option<mounts::MountWatch>>,
    library: Weak<Library>,
}

/// Every queued drop, applied. `installed` is the path the caller has just
/// watched, if any: a drop queued before that install is superseded by the
/// caller asking for the watch again, so it is thrown away rather than
/// undoing the install.
fn drain_unwatches(pending: &Mutex<Vec<String>>, debouncer: &mut Watch, installed: Option<&str>) {
    for waiting in std::mem::take(&mut *recover(pending)) {
        if installed == Some(waiting.as_str()) {
            continue;
        }
        let _ = debouncer.unwatch(Path::new(&waiting));
    }
}

/// Whether the watch failed on a folder that nobody but its owner may read.
fn refused(e: &notify::Error) -> bool {
    match &e.kind {
        notify::ErrorKind::Io(io) => io.kind() == std::io::ErrorKind::PermissionDenied,
        _ => false,
    }
}

/// Watches a folder and everything in it. notify stops at the first folder it may
/// not read, as the `lost+found` of an ext4 drive is, so when it does, each folder
/// in this one is asked for on its own. `seen` ends a loop of links.
fn watch_all(debouncer: &mut Watch, dir: &Path, seen: &mut HashSet<PathBuf>) -> notify::Result<()> {
    let Err(e) = debouncer.watch(dir, RecursiveMode::Recursive) else {
        return Ok(());
    };
    let real = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if !refused(&e) || !seen.insert(real) {
        return Err(e);
    }
    // The folder itself is the one that refuses.
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Err(e);
    };
    for entry in entries.flatten() {
        let at = entry.path();
        if at.is_dir()
            && let Err(e) = watch_all(debouncer, &at, seen)
            && !refused(&e)
        {
            return Err(e);
        }
    }
    Ok(())
}

/// One drop against a debouncer that may already have been stopped.
fn drop_watch(debouncer: Option<&mut Watch>, path: &str) {
    if let Some(debouncer) = debouncer {
        let _ = debouncer.unwatch(Path::new(path));
    }
}

/// What a change of the mount table means to one source, really at `real`.
#[cfg(target_os = "linux")]
fn moves(source: &str, real: &Path, points: &[mounts::Moved]) -> Vec<Trigger> {
    let mut moved = Vec::new();
    if points.iter().any(|m| real.starts_with(&m.at)) {
        moved.push(Trigger::Source(source.to_string()));
    }
    // Those inside it as well: they can go with the source and stay out when it
    // comes back.
    for m in points.iter().filter(|m| m.at != real) {
        let Ok(rest) = m.at.strip_prefix(real) else {
            continue;
        };
        let at = Path::new(source).join(rest);
        // The walk goes into no hidden folder.
        if ignored(&at, &[source.to_string()]) {
            continue;
        }
        let at = text(&at);
        if m.scratch {
            moved.push(Trigger::Scratch(at));
            continue;
        }
        let source = source.to_string();
        moved.push(match (m.came, m.again) {
            (true, false) => Trigger::Mounted { source, at },
            (true, true) => Trigger::Woken { source, at },
            (false, _) => Trigger::Unmounted { source, at },
        });
    }
    moved
}

/// A source at or below a mount point that came or went is looked at again, and
/// so is a folder inside a source that something was mounted on. Nothing here
/// touches a disk, so a share that hangs holds nothing up.
#[cfg(target_os = "linux")]
fn watch_mounts(
    library: Weak<Library>,
    places: Arc<Mutex<HashMap<String, Place>>>,
) -> Option<mounts::MountWatch> {
    mounts::MountWatch::new(move |points| {
        let mut moved: Vec<Trigger> = Vec::new();
        for (source, place) in recover(&places).iter() {
            moved.extend(moves(source, &place.real, &points));
        }
        if !moved.is_empty()
            && let Some(library) = library.upgrade()
        {
            library.on_watch_triggers(moved);
        }
    })
    .inspect_err(|e| tracing::warn!("the mount table cannot be watched: {e}"))
    .ok()
}

impl Watcher {
    pub fn new(library: Weak<Library>) -> Result<Watcher, CoreError> {
        let roots: Arc<Mutex<Vec<Root>>> = Arc::new(Mutex::new(Vec::new()));
        let handler_roots = roots.clone();
        let owner = library.clone();
        let handler = move |result: DebounceEventResult| {
            // The core is already going away: there is nothing left to tell.
            let Some(library) = library.upgrade() else {
                return;
            };
            match result {
                Ok(events) => {
                    let roots = recover(&handler_roots).clone();
                    let paths: Vec<String> = roots.iter().map(|r| r.path.clone()).collect();
                    let triggers: Vec<Trigger> = events
                        .into_iter()
                        .flat_map(|mut e| {
                            for p in &mut e.event.paths {
                                *p = as_watched(std::mem::take(p), &roots);
                            }
                            classify(&e, &paths)
                        })
                        .collect();
                    if triggers.is_empty() {
                        return;
                    }
                    library.on_watch_triggers(triggers);
                }
                Err(errors) => {
                    for e in errors {
                        // Out of inotify watches: what is watched from here
                        // on is arbitrary, so the library is re-read once
                        // and the user has a warning to act on. Any other is
                        // for the developer log, as when a drive is ejected.
                        let full = matches!(e.kind, notify::ErrorKind::MaxFilesWatch);
                        library.services.bus.emit(
                            if full { Level::Warn } else { Level::Info },
                            Stage::Library,
                            format!("watcher error: {e}"),
                            None,
                            EventBody::Notice,
                        );
                        if full {
                            library.on_watch_triggers(vec![Trigger::Rescan]);
                        }
                    }
                }
            }
        };
        let debouncer = debounced(handler)?;
        let places: Arc<Mutex<HashMap<String, Place>>> = Arc::default();

        Ok(Watcher {
            debouncer: Mutex::new(Some(debouncer)),
            roots,
            pending_unwatch: Mutex::new(Vec::new()),
            stale: Mutex::default(),
            doubted: Mutex::default(),
            unseen: Mutex::default(),
            doubts: AtomicU64::new(0),
            scratch: Mutex::default(),
            inner: Mutex::default(),
            #[cfg(target_os = "linux")]
            mounts: Mutex::new(watch_mounts(owner.clone(), places.clone())),
            places,
            library: owner,
        })
    }

    /// Installs one recursive watch on a source. Idempotent per root, which
    /// matters because every Scan job asks for it again.
    pub fn watch(&self, path: &str) -> Result<(), CoreError> {
        // Taken before the install, so a source that changes hands during
        // it is stale again and not forgotten.
        let stale = recover(&self.stale).remove(path);
        let known = recover(&self.roots).iter().any(|r| r.path == path);
        let inner = recover(&self.inner).remove(path).unwrap_or_default();
        if known && !stale {
            return self.watch_inner(path, inner);
        }
        {
            let mut held = self.debouncer();
            let Some(debouncer) = held.as_mut() else {
                return Ok(());
            };
            if known {
                let _ = debouncer.unwatch(Path::new(path));
                recover(&self.roots).retain(|r| r.path != path);
            }
            let installed = watch_all(debouncer, Path::new(path), &mut HashSet::new())
                .map_err(|e| cannot_watch(path, e));
            // Whatever the install did, this thread is holding the lock the
            // queued drops could not get, so it is the one that owes them.
            drain_unwatches(&self.pending_unwatch, debouncer, Some(path));
            installed?;
        }
        let real = Path::new(path).canonicalize();
        recover(&self.roots).push(Root {
            path: path.to_string(),
            real: real.unwrap_or_else(|_| PathBuf::from(path)),
        });
        Ok(())
    }

    /// The watch on a source does not reach into what was mounted inside it
    /// since, so each of those folders gets the same again. One that fails is
    /// tried again by the next `watch`.
    fn watch_inner(&self, source: &str, inner: HashSet<String>) -> Result<(), CoreError> {
        if inner.is_empty() {
            return Ok(());
        }
        let mut held = self.debouncer();
        let Some(debouncer) = held.as_mut() else {
            return Ok(());
        };
        let mut failed = Ok(());
        for at in inner {
            // notify keeps what it watched there of a mount that has gone.
            let _ = debouncer.unwatch(Path::new(&at));
            let installed = watch_all(debouncer, Path::new(&at), &mut HashSet::new());
            // One that is gone again has nothing to watch, and one that refuses
            // always will: the walk finds nothing in it either.
            if let Err(e) = installed
                && !refused(&e)
                && Path::new(&at).is_dir()
            {
                failed = failed.and(Err(cannot_watch(&at, e)));
                self.owe_inner(source, at);
            }
        }
        // As in `watch`: this thread held the lock they could not get.
        drain_unwatches(&self.pending_unwatch, debouncer, None);
        failed
    }

    /// Installs what a source is owed now, if it is watched at all.
    pub fn watch_owed(&self, source: &str) -> Result<(), CoreError> {
        if !recover(&self.roots).iter().any(|r| r.path == source) {
            return Ok(());
        }
        let inner = recover(&self.inner).remove(source).unwrap_or_default();
        self.watch_inner(source, inner)
    }

    /// The watch on `at` inside a source went with what was mounted there.
    pub fn owe_inner(&self, source: &str, at: String) {
        let mut inner = recover(&self.inner);
        inner.entry(source.to_string()).or_default().insert(at);
    }

    /// Something was mounted on the folder `at` inside a source, or is not any more.
    pub fn moved_inside(&self, source: &str, at: &str) {
        self.owe_inner(source, at.to_string());
        self.raise_doubt(at);
    }

    /// Every source a scan has looked for, there or not.
    pub fn sources(&self) -> Vec<String> {
        recover(&self.places).keys().cloned().collect()
    }

    /// The folder at `path` may not be the one that was watched there.
    pub fn distrust(&self, path: &str) {
        recover(&self.stale).insert(path.to_string());
        self.raise_doubt(path);
    }

    /// The same, for what is there and not for the watch on it.
    pub fn raise_doubt(&self, path: &str) {
        recover(&self.scratch).remove(path);
        self.doubt_again(path);
    }

    /// The same, for a source as the app starts. Nothing is watched yet, so no watch is
    /// in doubt with it.
    pub fn raise_unseen(&self, path: &str) {
        recover(&self.unseen).insert(path.to_string());
        self.raise_doubt(path);
    }

    /// Whether no scan has read a source since the app started.
    pub fn is_unseen(&self, path: &str) -> bool {
        recover(&self.unseen).contains(path)
    }

    fn doubt_again(&self, path: &str) {
        let nth = self.doubts.fetch_add(1, Ordering::SeqCst);
        recover(&self.doubted).insert(path.to_string(), nth);
    }

    /// The same, for something that is no drive.
    pub fn raise_scratch(&self, path: &str) {
        if self.doubt(path).is_none() {
            recover(&self.scratch).insert(path.to_string());
        }
        self.doubt_again(path);
    }

    /// Whether the doubt about a folder is only about something that is no drive.
    pub fn is_scratch(&self, path: &str) -> bool {
        recover(&self.scratch).contains(path)
    }

    /// Whether what is at `path` now may be another folder than the one that
    /// was there: a number of its own for each time it came or went.
    pub fn doubt(&self, path: &str) -> Option<u64> {
        recover(&self.doubted).get(path).copied()
    }

    /// The doubts about folders inside `source`.
    pub fn doubts_inside(&self, source: &str) -> Vec<(String, u64)> {
        let doubted = recover(&self.doubted);
        let inside = doubted
            .iter()
            .filter(|(path, _)| *path != source && under(path, source));
        let mut inside: Vec<_> = inside.map(|(path, nth)| (path.clone(), *nth)).collect();
        inside.sort_unstable();
        inside
    }

    /// The folder at `path` has been read as the source. A doubt raised since
    /// `doubt` stays.
    pub fn settle_doubt(&self, path: &str, doubt: u64) {
        let mut doubted = recover(&self.doubted);
        if doubted.get(path) == Some(&doubt) {
            doubted.remove(path);
            recover(&self.scratch).remove(path);
            recover(&self.unseen).remove(path);
        }
    }

    /// Notes where a source is, and watches above it for that to change.
    /// Called by every scan of it. True when a missing source turned up in
    /// the meantime, which no event is left to say.
    pub fn place(&self, path: &str, missing: bool) -> Result<bool, CoreError> {
        let source = Path::new(path);
        loop {
            let asleep = if missing {
                mounts::asleep()
            } else {
                Vec::new()
            };
            let (real, near) = if missing {
                let (real, near) = mounts::locate(source, &asleep);
                (real, Some(near))
            } else {
                let real = source.canonicalize();
                (real.unwrap_or_else(|_| source.to_path_buf()), None)
            };
            let watched = near.as_deref().filter(|n| !asleep.iter().any(|a| a == n));
            let above = mounts::above(source, &real, watched, missing);
            // The watch is renewed for a missing source, and for one that came
            // or went: the folders it is on may have been made again.
            if !missing && !recover(&self.stale).contains(path) {
                let mut places = recover(&self.places);
                let same = |p: &&mut Place| p.real == real && p.above == above;
                if let Some(place) = places.get_mut(path).filter(same) {
                    place.share = None;
                    return Ok(false);
                }
            }
            let (watch, all, failed) = match self.watch_above(path, &real, &above, missing) {
                Ok((watch, all)) => (watch, all, None),
                Err(e) => (None, false, Some(e)),
            };
            let mut place = Place {
                real: real.clone(),
                // A watch that failed is tried again by the next scan.
                above: if all { above.clone() } else { Vec::new() },
                _watch: watch,
                share: None,
            };
            let on_share = missing && mounts::on_share(&real);
            let old = {
                let mut places = recover(&self.places);
                if on_share {
                    // A look can hang, so a source never has two at a time. One for a
                    // folder inside it does not say that the source is back.
                    let look = places.get_mut(path).and_then(|p| p.share.take());
                    place.share = look.filter(|l| !l.inside);
                }
                places.insert(path.to_string(), place)
            };
            drop(old);
            // Anything from here on is an event. What happened before it is
            // looked for once more, and only past the first folder that was
            // missing when that one is there now. A watch can also fail
            // because the folder it was for has just gone.
            if let Some(near) = near {
                let next = real.strip_prefix(&near).ok();
                let next = next.and_then(|rest| rest.components().next());
                // Read again: the drive may have been mounted since.
                let asleep = mounts::asleep();
                let more = !asleep.contains(&near)
                    && next.is_some_and(|n| {
                        let next = near.join(n);
                        !asleep.contains(&next) && next.symlink_metadata().is_ok()
                    });
                if more && source.is_dir() {
                    return Ok(true);
                }
                if (more || failed.is_some()) && mounts::locate(source, &asleep) != (real, near) {
                    continue;
                }
                let source = source.to_path_buf();
                self.await_share(path, false, move || mounts::readable(&source));
            }
            return failed.map_or(Ok(false), Err);
        }
    }

    /// Looks now and then for a source on a mounted network share, which no
    /// event says is back. `ready` says whether it is, and `just_failed` that it
    /// was not a moment ago.
    pub fn await_share(
        &self,
        path: &str,
        just_failed: bool,
        ready: impl Fn() -> bool + Send + 'static,
    ) {
        let mut places = recover(&self.places);
        let Some(place) = places.get_mut(path) else {
            return;
        };
        if mounts::on_share(&place.real) {
            self.look(
                place,
                false,
                just_failed,
                ready,
                Trigger::Source(path.to_string()),
            );
        }
    }

    /// The same for the folders `inside` a source that was read without them.
    pub fn await_inside(
        &self,
        path: &str,
        inside: &[String],
        ready: impl Fn() -> bool + Send + 'static,
    ) {
        let mut places = recover(&self.places);
        let Some(place) = places.get_mut(path) else {
            return;
        };
        let shared = |at: &String| {
            let rest = Path::new(at).strip_prefix(path);
            rest.is_ok_and(|rest| mounts::on_share(&place.real.join(rest)))
        };
        if inside.iter().any(shared) {
            // The source is still the source.
            self.look(
                place,
                true,
                true,
                ready,
                Trigger::NewDirectory(path.to_string()),
            );
        }
    }

    /// One look for a source at a time, since it can hang. One for the source itself
    /// goes before one for folders `inside` it.
    fn look(
        &self,
        place: &mut Place,
        inside: bool,
        just_failed: bool,
        ready: impl Fn() -> bool + Send + 'static,
        back: Trigger,
    ) {
        let running = place.share.as_ref().filter(|l| !l.wait.is_over());
        if running.is_some_and(|l| inside || !l.inside) {
            return;
        }
        let library = self.library.clone();
        let back = move || {
            if let Some(library) = library.upgrade() {
                library.on_watch_triggers(vec![back]);
            }
        };
        place.share = Some(Look {
            wait: ShareWait::new(ready, just_failed, back),
            inside,
        });
    }

    /// Whether a source is looked for now and then, or was found so and has not
    /// been scanned since.
    pub fn awaits(&self, path: &str) -> bool {
        recover(&self.places)
            .get(path)
            .is_some_and(|p| p.share.is_some())
    }

    /// Watches the folders above a source. All of them must take a watch when
    /// the source is `missing`, since they are all that says it is back. For one that
    /// is there, says whether each has one that can.
    fn watch_above(
        &self,
        path: &str,
        real: &Path,
        above: &[PathBuf],
        missing: bool,
    ) -> Result<(Option<RecommendedWatcher>, bool), CoreError> {
        if above.is_empty() {
            return Ok((None, true));
        }
        let library = self.library.clone();
        let (source, real) = (path.to_string(), real.to_path_buf());
        let handler = move |result: notify::Result<notify::Event>| {
            let ways = [real.as_path(), Path::new(&source)];
            if result.is_ok_and(|e| ways.iter().any(|w| came_or_went(&e, w)))
                && let Some(library) = library.upgrade()
            {
                library.on_watch_triggers(vec![Trigger::Source(source.clone())]);
            }
        };
        let mut watch =
            RecommendedWatcher::new(handler, notify::Config::default()).map_err(no_watcher)?;
        let mut all = true;
        for dir in above {
            let Err(e) = watch.watch(dir, RecursiveMode::NonRecursive) else {
                continue;
            };
            if missing {
                return Err(cannot_watch(&text(dir), e));
            }
            all &= refused(&e);
        }
        Ok((Some(watch), all))
    }

    /// Drops a source's watch, without ever waiting for one to be installed.
    ///
    /// `RemoveSource` is a call, and a call answers in milliseconds; an
    /// install walk can hold the debouncer for as long as a library takes to
    /// walk. So the roots list is corrected at once, and the notify half is
    /// either done now or left for whoever has the lock. A path that was
    /// never watched, or a watch the OS already dropped with the directory,
    /// is not an error worth raising.
    pub fn unwatch(&self, path: &str) {
        // First and under its own lock, whichever way the debouncer goes:
        // this list is what `watch` tests for idempotence, so a path still
        // in it could never be watched again.
        recover(&self.roots).retain(|r| r.path != path);
        recover(&self.stale).remove(path);
        recover(&self.doubted).retain(|p, _| !under(p, path));
        recover(&self.scratch).retain(|p| !under(p, path));
        recover(&self.unseen).remove(path);
        recover(&self.inner).remove(path);
        let place = recover(&self.places).remove(path);
        drop(place);
        match self.debouncer.try_lock() {
            Ok(mut held) => drop_watch(held.as_mut(), path),
            Err(TryLockError::Poisoned(held)) => drop_watch(held.into_inner().as_mut(), path),
            Err(TryLockError::WouldBlock) => recover(&self.pending_unwatch).push(path.to_string()),
        }
    }

    /// Stops every watch, and waits for the threads of the debouncer and of the
    /// mount table. The watches above the sources and the looks at a share are
    /// only told to stop, since a look can take as long as its server is gone:
    /// `Library::stop_watcher` is what keeps them from starting a scan. A second
    /// call does nothing. This one may wait for an install walk: it joins the
    /// debouncer's own thread anyway, and it is the end of the core's life
    /// rather than a call anybody is waiting on.
    pub fn stop(&self) {
        #[cfg(target_os = "linux")]
        if let Some(mounts) = recover(&self.mounts).take() {
            mounts.stop();
        }
        let places = std::mem::take(&mut *recover(&self.places));
        drop(places);
        let debouncer = self.debouncer().take();
        if let Some(mut debouncer) = debouncer {
            drain_unwatches(&self.pending_unwatch, &mut debouncer, None);
            debouncer.stop();
        }
        recover(&self.pending_unwatch).clear();
        recover(&self.roots).clear();
    }

    /// How many drops are waiting on an install walk. For the test that
    /// proves an unwatch never blocks.
    #[cfg(test)]
    fn pending_unwatch_len(&self) -> usize {
        recover(&self.pending_unwatch).len()
    }

    fn debouncer(&self) -> std::sync::MutexGuard<'_, Option<Watch>> {
        recover(&self.debouncer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::Event as RawEvent;
    use notify::event::RemoveKind;
    #[cfg(target_os = "linux")]
    use std::ffi::OsString;
    use std::time::Instant;

    /// A create for a path that is still there is real; one for a path
    /// already gone is FSEvents repeating an old flag on the deletion.
    #[test]
    fn a_create_for_a_vanished_path_is_stale() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().join("ep01.mkv");
        std::fs::write(&here, b"x").unwrap();
        let create = |p: &Path| {
            notify::Event::new(EventKind::Create(CreateKind::File)).add_path(p.to_path_buf())
        };
        assert!(!is_stale_create(&create(&here)));
        assert!(is_stale_create(&create(&dir.path().join("gone.mkv"))));
        let removal = notify::Event::new(EventKind::Remove(RemoveKind::File))
            .add_path(dir.path().join("gone.mkv"));
        assert!(!is_stale_create(&removal), "only creates are ever dropped");
    }

    /// Off Linux a create or a write is a file still being written; a
    /// rename the debouncer could not pair is a move in or out.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn without_close_write_a_written_video_settles_first() {
        use notify::event::DataChange;
        let created = event(EventKind::Create(CreateKind::File), &["/lib/Show/ep1.mkv"]);
        assert_eq!(
            classify(&created, &["/lib".into()]),
            vec![Trigger::Settling("/lib/Show/ep1.mkv".into())]
        );
        let written = event(
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            &["/lib/Show/ep1.mkv", "/lib/Show/notes.txt"],
        );
        assert_eq!(
            classify(&written, &["/lib".into()]),
            vec![Trigger::Settling("/lib/Show/ep1.mkv".into())]
        );
        let gone = event(
            EventKind::Modify(ModifyKind::Name(RenameMode::Any)),
            &["/nowhere/Show/ep1.mkv"],
        );
        assert_eq!(
            classify(&gone, &["/nowhere".into()]),
            vec![Trigger::Removed("/nowhere/Show/ep1.mkv".into())]
        );
    }

    fn event(kind: EventKind, paths: &[&str]) -> DebouncedEvent {
        let mut e = RawEvent::new(kind);
        for p in paths {
            e = e.add_path(PathBuf::from(*p));
        }
        DebouncedEvent::new(e, Instant::now())
    }

    /// What a Mac says of a source reached through a link is about the source.
    #[test]
    fn an_event_below_where_a_link_leads_is_the_sources() {
        let root = |path: &str, real: &str| Root {
            path: path.into(),
            real: real.into(),
        };
        let roots = [
            root("/var/lib", "/private/var/lib"),
            root("/shows", "/private/var/lib/shows"),
            root("/plain", "/plain"),
        ];
        for (said, meant) in [
            ("/private/var/lib/A/ep.mkv", "/var/lib/A/ep.mkv"),
            ("/private/var/lib", "/var/lib"),
            ("/private/var/lib/shows/A/ep.mkv", "/shows/A/ep.mkv"),
            ("/private/var/library/ep.mkv", "/private/var/library/ep.mkv"),
            ("/var/lib/A/ep.mkv", "/var/lib/A/ep.mkv"),
            ("/plain/A/ep.mkv", "/plain/A/ep.mkv"),
        ] {
            let read = as_watched(said.into(), &roots);
            assert_eq!(read, Path::new(meant));
            // Paths compare equal with and without a separator at the end.
            assert!(!text(&read).ends_with(['/', '\\']), "{read:?}");
        }
    }

    fn watched(watcher: &Watcher, path: &str) -> bool {
        recover(&watcher.roots).iter().any(|r| r.path == path)
    }

    /// An unwatch must answer in milliseconds: RemoveSource is a call on the
    /// shell's own thread, and notify installs a recursive watch by walking
    /// every directory under the root, which is disk work at library scale.
    /// A path whose drop cannot get the debouncer leaves the roots at once
    /// and waits for whoever is holding it.
    #[test]
    fn an_unwatch_never_waits_on_an_install_walk() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            dir.path().join("a"),
            dir.path().join("b"),
            dir.path().join("c"),
        );
        for p in [&a, &b, &c] {
            std::fs::create_dir_all(p).unwrap();
        }
        let (a, b, c) = (
            a.to_string_lossy().into_owned(),
            b.to_string_lossy().into_owned(),
            c.to_string_lossy().into_owned(),
        );

        let watcher = Arc::new(Watcher::new(Weak::new()).unwrap());
        watcher.watch(&a).unwrap();
        watcher.watch(&b).unwrap();

        // Another thread holds the debouncer, exactly as an install walk
        // does for as long as the walk takes.
        let holder = Arc::clone(&watcher);
        let (release, wait_for_release) = std::sync::mpsc::channel::<()>();
        let (holding, held) = std::sync::mpsc::channel::<()>();
        let hold = std::thread::spawn(move || {
            let _guard = holder.debouncer();
            holding.send(()).unwrap();
            let _ = wait_for_release.recv();
        });
        held.recv().unwrap();

        // A blocking unwatch would hang here: the holder is only released
        // further down.
        watcher.unwatch(&b);
        assert!(!watched(&watcher, &b), "the root outlived its unwatch");
        assert_eq!(watcher.pending_unwatch_len(), 1);

        release.send(()).unwrap();
        hold.join().unwrap();

        // The next install drains the queue, and an install of the very
        // path that was queued wins: the caller asked for the watch back.
        watcher.watch(&b).unwrap();
        assert_eq!(watcher.pending_unwatch_len(), 0);
        assert!(watched(&watcher, &b));

        // A drop of another path is applied by the next install rather than
        // thrown away with it.
        let holder = Arc::clone(&watcher);
        let (release, wait_for_release) = std::sync::mpsc::channel::<()>();
        let (holding, held) = std::sync::mpsc::channel::<()>();
        let hold = std::thread::spawn(move || {
            let _guard = holder.debouncer();
            holding.send(()).unwrap();
            let _ = wait_for_release.recv();
        });
        held.recv().unwrap();
        watcher.unwatch(&a);
        assert_eq!(watcher.pending_unwatch_len(), 1);
        release.send(()).unwrap();
        hold.join().unwrap();

        watcher.watch(&c).unwrap();
        assert_eq!(watcher.pending_unwatch_len(), 0);
        assert!(!watched(&watcher, &a));
        watcher.stop();
    }

    /// As the `lost+found` of an ext4 drive does, wherever in the walk it comes.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_that_refuses_a_watch_does_not_end_the_others() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let shows: Vec<PathBuf> = (0..6)
            .map(|n| dir.path().join(format!("Show {n}")))
            .collect();
        let mut refused = Vec::new();
        for (n, show) in shows.iter().enumerate() {
            std::fs::create_dir_all(show.join("Season 1")).unwrap();
            refused.push(dir.path().join(format!("lost+found {n}")));
            refused.push(show.join("lost+found"));
        }
        let mode = |to: u32| {
            for at in &refused {
                std::fs::set_permissions(at, std::fs::Permissions::from_mode(to)).unwrap();
            }
        };
        refused
            .iter()
            .for_each(|at| std::fs::create_dir(at).unwrap());
        // A loop of links, which nothing may follow for ever
        std::os::unix::fs::symlink(dir.path(), shows[0].join("loop")).unwrap();
        mode(0);
        let (said, events) = std::sync::mpsc::channel();
        let mut watch = debounced(said).unwrap();
        watch_all(&mut watch, dir.path(), &mut HashSet::new()).unwrap();
        let mut waiting: HashSet<OsString> = HashSet::new();
        for (n, show) in shows.iter().enumerate() {
            let name = format!("{n}.mkv");
            std::fs::write(show.join("Season 1").join(&name), b"x").unwrap();
            waiting.insert(name.into());
        }
        while !waiting.is_empty() {
            let next = events.recv_timeout(Duration::from_secs(10));
            for e in next
                .unwrap_or_else(|_| panic!("not watched: {waiting:?}"))
                .unwrap()
            {
                for path in &e.paths {
                    waiting.remove(path.file_name().unwrap_or_default());
                }
            }
        }
        // A folder that refuses its own watch is still an error, but not one to
        // meet again at every scan when it is a drive inside a source.
        let failed = watch_all(&mut watch, &refused[0], &mut HashSet::new()).is_err();
        // Nothing refuses root.
        assert_eq!(failed, std::fs::read_dir(&refused[0]).is_err());
        let watcher = Watcher::new(Weak::new()).unwrap();
        let source = text(dir.path());
        watcher.watch(&source).unwrap();
        watcher.moved_inside(&source, &text(&refused[0]));
        watcher.watch(&source).unwrap();
        assert!(recover(&watcher.inner).get(&source).is_none());
        watcher.stop();
        mode(0o755);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_mount_that_takes_a_source_says_so_of_the_folders_inside_it_too() {
        let point = |at: &str, came| mounts::Moved {
            at: at.into(),
            came,
            again: false,
            scratch: false,
        };
        let said = |points: &[mounts::Moved]| moves("/lib", Path::new("/mnt/media"), points);
        let source = || Trigger::Source("/lib".into());
        let gone = [point("/mnt/media", false), point("/mnt/media/disk", false)];
        let (lib, at) = (|| "/lib".to_string(), || "/lib/disk".to_string());
        let unmounted = Trigger::Unmounted {
            source: lib(),
            at: at(),
        };
        assert_eq!(said(&gone), [source(), unmounted]);
        let came = [point("/mnt/media/disk", true), point("/mnt/other", true)];
        let mounted = Trigger::Mounted {
            source: lib(),
            at: at(),
        };
        assert_eq!(said(&came), [mounted]);
        let mut woken = point("/mnt/media/disk", true);
        woken.again = true;
        let only_watched = Trigger::Woken {
            source: lib(),
            at: at(),
        };
        assert_eq!(said(&[woken]), [only_watched]);
        let mut container = point("/mnt/media/disk", true);
        container.scratch = true;
        assert_eq!(said(&[container]), [Trigger::Scratch(at())]);
        assert!(said(&[point("/mnt/media/.snapshots/1", true)]).is_empty());
    }

    #[test]
    fn a_look_for_the_source_goes_before_one_for_a_folder_inside_it() {
        let watcher = Watcher::new(Weak::new()).unwrap();
        let mut place = Place {
            real: "/mnt/nas".into(),
            above: Vec::new(),
            _watch: None,
            share: None,
        };
        let mut look = |inside| {
            watcher.look(&mut place, inside, true, || false, Trigger::Rescan);
            place.share.as_ref().unwrap().inside
        };
        assert!(look(true));
        assert!(!look(false));
        assert!(!look(true), "the source is still looked for");
        watcher.stop();
    }

    /// Every one is watched for, and none of them is waited for.
    #[test]
    fn stopping_takes_no_longer_with_many_missing_sources() {
        let dir = tempfile::tempdir().unwrap();
        let watcher = Watcher::new(Weak::new()).unwrap();
        // Each takes an inotify instance, and a user may have only 128.
        for n in 0..10 {
            let missing = dir.path().join(format!("drive {n}/Anime"));
            assert!(!watcher.place(&text(&missing), true).unwrap());
        }
        assert_eq!(watcher.sources().len(), 10);
        let from = Instant::now();
        watcher.stop();
        assert!(from.elapsed() < Duration::from_millis(500));
    }

    /// Each event kind the watcher acts on, and the triggers it means.
    #[test]
    fn classify_maps_each_event_kind_to_its_trigger() {
        let close_write = EventKind::Access(AccessKind::Close(AccessMode::Write));
        let cases: Vec<(EventKind, Vec<&str>, Vec<Trigger>)> = vec![
            // A finished write of a video is the Linux ingest.
            (
                close_write,
                vec!["/lib/a/ep.mkv"],
                vec![Trigger::Ingest("/lib/a/ep.mkv".into())],
            ),
            // A subtitle put beside a video that is already in the library.
            (
                close_write,
                vec!["/lib/a/ep.da.srt"],
                vec![Trigger::Ingest("/lib/a/ep.da.srt".into())],
            ),
            (
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                vec!["/lib/a/ep.da.srt"],
                vec![Trigger::Ingest("/lib/a/ep.da.srt".into())],
            ),
            (
                EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
                vec!["/lib/a/ep.srt", "/lib/a/ep.da.srt"],
                vec![
                    Trigger::Removed("/lib/a/ep.srt".into()),
                    Trigger::Ingest("/lib/a/ep.da.srt".into()),
                ],
            ),
            (
                EventKind::Remove(RemoveKind::File),
                vec!["/lib/a/ep.da.srt"],
                vec![Trigger::Removed("/lib/a/ep.da.srt".into())],
            ),
            (close_write, vec!["/lib/a/cover.jpg"], vec![]),
            // An unfinished download is never ingested half written.
            (close_write, vec!["/lib/a/ep.mkv.part"], vec![]),
            // A rename removes the old path and ingests the new one.
            (
                EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
                vec!["/lib/a/from.mkv", "/lib/a/to.mkv"],
                vec![
                    Trigger::Removed("/lib/a/from.mkv".into()),
                    Trigger::Ingest("/lib/a/to.mkv".into()),
                ],
            ),
            (
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                vec!["/lib/a/ep.mkv"],
                vec![Trigger::Ingest("/lib/a/ep.mkv".into())],
            ),
            (
                EventKind::Remove(RemoveKind::File),
                vec!["/lib/a/ep.mkv"],
                vec![Trigger::Removed("/lib/a/ep.mkv".into())],
            ),
            // A gone folder has no extension and cannot be stat'd: the scan
            // decides what it meant.
            (
                EventKind::Remove(RemoveKind::Folder),
                vec!["/lib/a"],
                vec![Trigger::Removed("/lib/a".into())],
            ),
            (
                EventKind::Create(CreateKind::Folder),
                vec!["/lib/b"],
                vec![Trigger::NewDirectory("/lib/b".into())],
            ),
        ];
        for (kind, paths, want) in cases {
            assert_eq!(
                classify(&event(kind, &paths), &[]),
                want,
                "{kind:?} {paths:?}"
            );
        }

        // A file still being written never ingests on create.
        let created = event(EventKind::Create(CreateKind::File), &["/lib/a/ep.mkv"]);
        let triggers = classify(&created, &[]);
        assert!(!triggers.iter().any(|t| matches!(t, Trigger::Ingest(_))));
        // Off Linux it is a Settling file instead, waiting for its size.
        #[cfg(target_os = "linux")]
        assert!(triggers.is_empty());

        // The backend's rescan flag means a whole-library scan.
        let rescan = DebouncedEvent::new(
            RawEvent::new(EventKind::Other).set_flag(Flag::Rescan),
            Instant::now(),
        );
        assert_eq!(classify(&rescan, &[]), vec![Trigger::Rescan]);
    }

    /// Whatever the folder is called: a source named like a file is a source.
    #[test]
    fn a_sources_own_folder_going_is_the_source_going() {
        let roots = ["/lib/a.b".to_string()];
        for kind in [
            EventKind::Remove(RemoveKind::Folder),
            EventKind::Modify(ModifyKind::Name(RenameMode::From)),
        ] {
            assert_eq!(
                classify(&event(kind, &["/lib/a.b"]), &roots),
                vec![Trigger::Source("/lib/a.b".into())]
            );
        }
    }

    /// The watch above a source takes in its neighbours too, and every look
    /// the scan itself takes at the source.
    #[test]
    fn only_the_way_to_a_source_coming_or_going_is_news() {
        let source = Path::new("/media/DRIVE/Anime");
        let made = EventKind::Create(CreateKind::Folder);
        assert!(came_or_went(&event(made, &["/media/DRIVE"]), source));
        assert!(came_or_went(
            &event(EventKind::Remove(RemoveKind::Folder), &["/media"]),
            source
        ));
        assert!(!came_or_went(&event(made, &["/media/OTHER"]), source));
        let opened = EventKind::Access(AccessKind::Open(AccessMode::Any));
        assert!(!came_or_went(&event(opened, &["/media/DRIVE"]), source));
    }

    #[test]
    fn a_dot_entry_below_a_watched_root_is_dropped_but_a_dotted_root_is_not() {
        let hidden = event(
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            &["/tmp/.tmpXY/lib/.trash/ep.mkv"],
        );
        assert!(classify(&hidden, &["/tmp/.tmpXY/lib".to_string()]).is_empty());
        let under_a_dotted_root = event(
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            &["/tmp/.tmpXY/lib/a/ep.mkv"],
        );
        assert_eq!(
            classify(&under_a_dotted_root, &["/tmp/.tmpXY/lib".to_string()]),
            vec![Trigger::Ingest("/tmp/.tmpXY/lib/a/ep.mkv".into())]
        );
    }
}
