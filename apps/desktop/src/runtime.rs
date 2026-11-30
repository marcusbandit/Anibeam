//! The process-wide singletons the QML engine cannot be handed through a constructor: the
//! tokio runtime, the core, the parsed arguments and what the core logged at its earlier
//! starts. `main` installs each once; the bridge objects, which the QML engine constructs,
//! find them here.

use std::sync::{Arc, Mutex, OnceLock};

use anibeam_core::Core;

use crate::args::Args;
use crate::paths::ShellPaths;

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
static CORE: OnceLock<Arc<Core>> = OnceLock::new();
static ARGS: OnceLock<Args> = OnceLock::new();
static PATHS: OnceLock<ShellPaths> = OnceLock::new();
static EARLIER: OnceLock<Earlier> = OnceLock::new();
/// What waits for the core: the Door, built by the engine while the core is still opening
/// on its own thread (#1623). The lock also orders a waiter against the install, so none is
/// left behind.
type Waiter = Box<dyn FnOnce() + Send>;
static WAITERS: Mutex<Vec<Waiter>> = Mutex::new(Vec::new());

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
    let waiters = {
        let mut w = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        CORE.set(core).ok();
        std::mem::take(&mut *w)
    };
    for f in waiters {
        f();
    }
}

/// The core, once it is open. It opens on its own thread while Qt starts, so a caller that
/// comes before that waits for it; the window's own first steps never call this, they wait
/// through `when_core`.
pub fn core() -> &'static Arc<Core> {
    CORE.wait()
}

/// Runs `f` once the core is open: now, on this thread, when it already is, and otherwise
/// on the thread that opened it, right after.
pub fn when_core(f: impl FnOnce() + Send + 'static) {
    {
        let mut w = WAITERS.lock().unwrap_or_else(|e| e.into_inner());
        if CORE.get().is_none() {
            w.push(Box::new(f));
            return;
        }
    }
    f();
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
