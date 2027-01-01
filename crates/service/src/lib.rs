//! The host service: the core and its tailnet host with no window and no player, for a
//! machine other devices connect to (#381). `anibeam serve` and `anibeam-cli serve` both run
//! it (#1756), so a machine that only builds the CLI can be the host. It runs until SIGTERM
//! or SIGINT, which is what `systemctl --user stop anibeam-host` sends.
//!
//! The service and the window share one database, so only one of them has the core open at
//! a time, and the single-instance lock is how that is kept. The service takes the lock and
//! serves. A window launched while it does asks it to step aside over the service socket:
//! the service closes its core, lets the lock go and says `ok`, and the window opens the
//! library in its place, holding the host on as the service would. The window keeps that
//! connection for the life of its process, so the socket closing is the service's sign to
//! wait for the lock again; it serves once the window is gone. A service started while a
//! window is already open waits for the lock the same way.
//!
//! A window that was open before the service started never asks, so the service tells it
//! through the callback its binary supplies: the desktop's says `hold-host` over the
//! window's org.freedesktop.Application while it waits, and `release-host` when it stops
//! waiting without taking over. The CLI has no window to tell and supplies none.
//!
//! The socket speaks one line each way, and only its owner may connect. `status` answers
//! `serving` or `waiting`; `yield` answers `ok` once the lock is free, or `waiting` when the
//! service does not hold it. `call <json>` runs a call on the service's core: `waiting` when
//! it holds none, else one JSON line with the reply or the error, then one line for each
//! event of the jobs the call started, until the last of them finishes. `send-usage` is the
//! one way `SendUsage` travels, which `call` refuses, and `events` streams every event until
//! the asker hangs up. `version` answers which build the service runs: a window of another
//! build restarts it, since a service outlives the update that replaced its program and would
//! go on reading the library the way the old one did. A second lock beside the socket keeps a second service from starting
//! at all.

use std::path::{Path, PathBuf};

pub mod lock;
pub mod send;
#[cfg(unix)]
mod unix;
pub mod wire;

pub use send::Remote;
#[cfg(unix)]
pub use unix::{
    Service, Stopper, ask_to_yield, call, events, other_build, run, send_usage, status,
};

/// The exit code for a second service, which the unit does not restart.
pub const ALREADY_RUNNING: i32 = 3;

/// What the service tells a window it is waiting on: `true` to hold the host, `false` to let
/// it go.
pub type TellWindow = std::sync::Arc<dyn Fn(bool) + Send + Sync>;

/// A service with no window to tell, as the CLI's.
pub fn tell_nobody() -> TellWindow {
    std::sync::Arc::new(|_| {})
}

/// What a running service is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// It holds the library and the host is up.
    Serving,
    /// A window has the library; the service takes it back when the window closes.
    Waiting,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Serving => "serving",
            State::Waiting => "waiting",
        }
    }
}

/// The directory the lock and the socket live in. Under `root` that is `<root>/runtime`, so
/// a sandbox window and a sandbox service find each other and nothing else. Otherwise it is
/// the per-user one: `$XDG_RUNTIME_DIR` on Linux, and on a Mac, which has no such thing,
/// `$TMPDIR`, which is already per user (`/var/folders/.../T/`).
pub fn runtime_dir(root: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(r) = root {
        return Ok(r.join("runtime"));
    }
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return Ok(PathBuf::from(dir));
    }
    // Windows' temp directory is per user too.
    if cfg!(any(target_os = "macos", windows)) {
        return Ok(std::env::temp_dir());
    }
    Err("XDG_RUNTIME_DIR is not set".to_string())
}

/// Makes `dir` and any parent missing, readable by the owner alone, so a socket bound in a
/// `--root` runtime directory is never open to other users between its bind and its chmod.
/// A directory already there keeps its mode: `$XDG_RUNTIME_DIR` is the owner's already.
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// The single-instance lock the window and the service take turns holding.
pub fn lock_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("anibeam.lock")
}

/// Where the service answers the window that wants the library back, and the CLI's calls.
pub fn socket_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("anibeam-host.sock")
}

/// Prints what the host warns about on its own account, for the service's log.
struct Journal;

impl anibeam_core::EventListener for Journal {
    fn on_event(&self, event: anibeam_core::Event) {
        if event.level == anibeam_core::Level::Warn && event.stage == anibeam_core::Stage::System {
            eprintln!("anibeam: {}", event.message);
        }
    }
}

/// Holds the host on and starts the core a service has opened. Downloads that were set up
/// come up with it, so Anibeam's own qBittorrent keeps fetching what the subscriptions find;
/// a sandbox root leaves the owner's real clients alone, as the window does.
pub fn start_serving(
    core: &anibeam_core::Core,
    sandbox: bool,
) -> Result<(), anibeam_core::CoreError> {
    use anibeam_core::{Call, Reply, TorrentMode};
    // Heard for as long as the core lives: there is no window to show it.
    core.services().bus.subscribe(std::sync::Arc::new(Journal));
    core.hold_host(true);
    core.start()?;
    if !sandbox
        && let Ok(Reply::Downloads { status }) = core.call(Call::GetDownloads)
        && status.settings.torrent_mode != TorrentMode::Auto
    {
        let _ = core.call(Call::ConnectDownloads);
    }
    Ok(())
}

#[cfg(not(unix))]
mod elsewhere {
    use super::{State, TellWindow};
    use std::path::{Path, PathBuf};

    pub fn run(
        _lock_path: PathBuf,
        _socket: PathBuf,
        _tell: TellWindow,
        _open: impl Fn() -> Result<std::sync::Arc<anibeam_core::Core>, anibeam_core::CoreError>,
    ) -> i32 {
        eprintln!("anibeam: serve needs a Unix socket, and this platform has none");
        2
    }

    pub fn status(_socket: &Path) -> Option<State> {
        None
    }

    pub fn other_build(_socket: &Path) -> bool {
        false
    }

    pub fn ask_to_yield(_socket: &Path) -> Option<()> {
        None
    }

    pub fn call(
        _socket: &Path,
        _call: &anibeam_core::Call,
    ) -> Option<std::io::Result<crate::Remote>> {
        None
    }

    pub fn send_usage(_socket: &Path) -> Option<std::io::Result<crate::Remote>> {
        None
    }

    pub fn events(_socket: &Path) -> Option<std::iter::Empty<anibeam_core::Event>> {
        None
    }
}
#[cfg(not(unix))]
pub use elsewhere::{ask_to_yield, call, events, other_build, run, send_usage, status};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_keeps_the_lock_and_the_socket_inside_it() {
        let dir = runtime_dir(Some(Path::new("/tmp/sandbox"))).unwrap();
        assert_eq!(
            lock_path(&dir),
            PathBuf::from("/tmp/sandbox/runtime/anibeam.lock")
        );
        assert_eq!(
            socket_path(&dir),
            PathBuf::from("/tmp/sandbox/runtime/anibeam-host.sock")
        );
    }
}
