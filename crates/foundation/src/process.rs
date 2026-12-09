//! Every program Anibeam starts goes through here: helpers (qBittorrent, ffmpeg,
//! tailscale), the system tools it asks (xdg-mime, rpm), the agents it runs and its own
//! relaunch. An audit of what the app can execute reads this module's callers
//! (`scripts/ci/fences.py` keeps `Command::new` out of everywhere else).
//! On Windows a child gets no console window.

use std::ffi::OsStr;

/// CREATE_NO_WINDOW, from WinBase.h.
#[cfg(windows)]
pub const NO_WINDOW: u32 = 0x0800_0000;

/// An async command for `program`.
pub fn command(program: impl AsRef<OsStr>) -> tokio::process::Command {
    #[allow(unused_mut)]
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(NO_WINDOW);
    cmd
}

/// A blocking command for `program`, for callers off the async runtime.
pub fn blocking(program: impl AsRef<OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(NO_WINDOW);
    }
    cmd
}
