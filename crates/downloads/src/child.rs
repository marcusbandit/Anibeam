//! What every helper program the downloads start shares: the `PATH` it gets,
//! and a free port for one that listens.

use std::sync::atomic::{AtomicBool, Ordering};

/// A port nobody is listening on right now. Bound and released, so there
/// is a window in which something else could take it; a client that then
/// fails to bind says so when it is started, and the next connect picks
/// another.
pub(crate) fn free_port() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

/// `~/.local/bin` ahead of `PATH` when it is not already on it, so a
/// launch from a `.desktop` entry with a sparse `PATH` still finds a
/// user-installed helper (qbittorrent-nox, an endpoint's start command). A Mac app opened from Finder gets launchd's
/// `/usr/bin:/bin:/usr/sbin:/sbin`, so there Homebrew's two prefixes join it.
/// `None` when nothing needs changing, or when a test switched the extra
/// directories off with `set_child_path_extras`.
pub(crate) fn child_path() -> Option<String> {
    // Windows apps get the user's whole PATH; there is nothing to add.
    if cfg!(windows) || !EXTRA_DIRS.load(Ordering::Relaxed) {
        return None;
    }
    let home = std::env::var("HOME").ok()?;
    let mut wanted = vec![format!("{home}/.local/bin")];
    if cfg!(target_os = "macos") {
        wanted.extend([
            "/opt/homebrew/bin".to_string(),
            "/usr/local/bin".to_string(),
        ]);
    }
    with_dirs(&std::env::var("PATH").unwrap_or_default(), &wanted)
}

/// Whether `child_path` may add directories at all. Only a test turns it
/// off.
static EXTRA_DIRS: AtomicBool = AtomicBool::new(true);

/// With `false`, `child_path` adds no directory until it is called again
/// with `true`, so a child sees exactly the `PATH` a test set and a fake
/// helper on it is the one that runs, whatever the machine has in
/// `~/.local/bin` or Homebrew's prefixes. Process-wide. Not part of the
/// contract: public only so the integration tests can reach it, and no
/// shell may call it.
#[doc(hidden)]
pub fn set_child_path_extras(on: bool) {
    EXTRA_DIRS.store(on, Ordering::Relaxed);
}

/// `path` with each of `dirs` it lacks put in front, in order; `None` when
/// it has them all.
fn with_dirs(path: &str, dirs: &[String]) -> Option<String> {
    let missing: Vec<&str> = dirs
        .iter()
        .map(String::as_str)
        .filter(|d| !path.split(':').any(|segment| segment == *d))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let mut parts = missing;
    if !path.is_empty() {
        parts.push(path);
    }
    Some(parts.join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_missing_dirs_go_in_front_of_path() {
        let dirs = ["/h/.local/bin".to_string(), "/opt/homebrew/bin".to_string()];
        assert_eq!(
            with_dirs("/usr/bin:/bin", &dirs).as_deref(),
            Some("/h/.local/bin:/opt/homebrew/bin:/usr/bin:/bin")
        );
        assert_eq!(
            with_dirs("/opt/homebrew/bin:/usr/bin", &dirs).as_deref(),
            Some("/h/.local/bin:/opt/homebrew/bin:/usr/bin")
        );
        assert_eq!(with_dirs("/h/.local/bin:/opt/homebrew/bin", &dirs), None);
        assert_eq!(with_dirs("", &dirs[..1]).as_deref(), Some("/h/.local/bin"));
    }
}
