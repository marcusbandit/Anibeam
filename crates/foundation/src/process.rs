//! Starting a helper program (qBittorrent, ffmpeg) the same way on every
//! desktop. On Windows a child gets no console window.

use tokio::process::Command;

/// CREATE_NO_WINDOW, from WinBase.h.
#[cfg(windows)]
pub const NO_WINDOW: u32 = 0x0800_0000;

/// A command for `program`. Everywhere but Windows this is `Command::new`.
pub fn command(program: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new(program);
        cmd.creation_flags(NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(program)
}
