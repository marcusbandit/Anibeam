//! The process-wide singletons the QML engine cannot be handed through a constructor: the
//! tokio runtime, the core, the parsed arguments and what the core logged at its earlier
//! starts. `main` installs each once; the bridge objects, which the QML engine constructs,
//! find them here.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use anibeam_core::Core;

use crate::args::Args;
use crate::paths::ShellPaths;

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static CORE: OnceLock<Arc<Core>> = OnceLock::new();
static ARGS: OnceLock<Args> = OnceLock::new();
static PATHS: OnceLock<ShellPaths> = OnceLock::new();
static EARLIER: OnceLock<Earlier> = OnceLock::new();
/// What waits for the core: the Door, built by the engine while the core is still opening
/// on its own thread (#1623), and the bus calls that can arrive meanwhile. Each is told
/// whether the core opened. The lock also orders a waiter against the outcome, so none is
/// left behind.
type Waiter = Box<dyn FnOnce(bool) + Send>;
static WAITERS: Mutex<Vec<Waiter>> = Mutex::new(Vec::new());
/// Set when the core could not open; the Door then quits the app with an error.
static FAILED: AtomicBool = AtomicBool::new(false);
/// Wakes a `core()` caller that came before the core opened.
static SETTLED: Condvar = Condvar::new();

pub fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("anibeam-shell")
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// Opens the core over the paths `main` installed. A run under --root keeps its secrets in
/// that root's own secrets.json and never probes the machine's keyring: a sandbox is asked
/// for precisely so it touches nothing outside itself. It also runs a copy of the library
/// against the owner's real anirss and qBittorrent, so nothing may change there on its own.
pub fn open_core() -> Result<Arc<Core>, anibeam_core::CoreError> {
    let core_paths = paths().core.clone();
    match args().root.as_deref() {
        Some(_) => {
            let secrets = anibeam_core::trackers::Secrets::file_only(core_paths.secrets_path());
            let core = Core::open_with_secrets(core_paths, secrets)?;
            core.disable_unattended_changes();
            Ok(core)
        }
        None => Core::open(core_paths),
    }
}

pub fn install_core(core: Arc<Core>) {
    settle(|| {
        CORE.set(core).ok();
    });
}

/// The core could not open: everything waiting for it hears so, and `when_core` answers
/// false from here on.
pub fn fail_core() {
    settle(|| FAILED.store(true, Ordering::SeqCst));
}

fn settle(outcome: impl FnOnce()) {
    let waiters = {
        let mut w = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        outcome();
        SETTLED.notify_all();
        std::mem::take(&mut *w)
    };
    let opened = CORE.get().is_some();
    for f in waiters {
        f(opened);
    }
}

/// The core, once it is open. It opens on its own thread while Qt starts (#1623), so a
/// caller that comes before that waits for it. The window's own first steps and the bus
/// calls that can arrive early never wait here; they go through `when_core`.
pub fn core() -> &'static Arc<Core> {
    if let Some(core) = CORE.get() {
        return core;
    }
    let mut w = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(core) = CORE.get() {
            return core;
        }
        assert!(
            !FAILED.load(Ordering::SeqCst),
            "the core did not open, so there is none to call"
        );
        w = SETTLED.wait(w).unwrap_or_else(|e| e.into_inner());
    }
}

/// The core if it opened, for the shutdown at the end of `main`.
pub fn opened_core() -> Option<&'static Arc<Core>> {
    CORE.get()
}

/// Runs `f` once the core has opened or failed to, with whether it opened: now, on this
/// thread, when that is already known, and otherwise on the thread that opened it.
pub fn when_core(f: impl FnOnce(bool) + Send + 'static) {
    {
        let mut w = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        if CORE.get().is_none() && !FAILED.load(Ordering::SeqCst) {
            w.push(Box::new(f));
            return;
        }
    }
    f(CORE.get().is_some());
}

pub fn install_paths(paths: ShellPaths) {
    PATHS.set(paths).ok();
}

pub fn paths() -> &'static ShellPaths {
    PATHS
        .get()
        .expect("the paths are installed before the QML engine loads")
}

pub fn install_args(args: Args) {
    ARGS.set(args).ok();
}

pub fn args() -> &'static Args {
    ARGS.get()
        .expect("the arguments are installed before the QML engine loads")
}

/// What the core logged at its starts before this run, read before this run's own: whether
/// the app ever started here, and the newest app version among them. What's new takes them
/// for an install that ran before it kept a record of its own. Never installed means never
/// started.
#[derive(Clone, Debug, Default)]
pub struct Earlier {
    pub started: bool,
    pub version: Option<String>,
}

pub fn install_earlier(earlier: Earlier) {
    EARLIER.set(earlier).ok();
}

pub fn earlier() -> Earlier {
    EARLIER.get().cloned().unwrap_or_default()
}
