//! `anibeam://` links reach the app (#888), and so do magnet links (#1391). The desktop
//! entry declares both types; at launch the user's own entry for this app becomes the
//! handler of each when nothing else is. Settings, Downloads makes it the magnet handler
//! when another app is.
//!
//! Only the user's entry is named (`$XDG_DATA_HOME/applications`), never a system one, and
//! nothing at all happens when there is none. It runs off the main thread, says nothing,
//! and a failure leaves startup alone.

/// Claims the link types nobody handles, in the background. A sandbox run (`--root`, a
/// drive or a shot) leaves the user's settings alone.
pub fn ensure() {
    #[cfg(target_os = "linux")]
    {
        let args = crate::runtime::args();
        if args.root.is_some() || args.drive.is_some() || args.shoot.is_some() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("scheme".into())
            .spawn(linux::ensure);
    }
}

/// The scheme's MIME type, as desktop entries and xdg-mime name it.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const MIME: &str = "x-scheme-handler/anibeam";
/// Magnet links' MIME type.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const MAGNET: &str = "x-scheme-handler/magnet";
/// Every link type the entry declares.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
const TYPES: [&str; 2] = [MIME, MAGNET];

/// Who opens magnet links: "anibeam", "other" or "none". None where the desktop has no such
/// setting, or no entry of this app's to name.
pub fn magnet_handler() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        linux::magnet_handler()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Makes this app the magnet handler, then says who is. A sandbox run changes nothing.
pub fn make_magnet_default() -> Option<&'static str> {
    #[cfg(target_os = "linux")]
    {
        let args = crate::runtime::args();
        if args.root.is_none() && args.drive.is_none() && args.shoot.is_none() {
            linux::make_magnet_default();
        }
        linux::magnet_handler()
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Who `current`, the entry xdg-mime names, is: `ours` (this run's own entry), another app,
/// or nobody. The other build's entry (Dev beside an installed Nightly) counts as another
/// app, since links then open in that build and not this one.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn handler_word(current: &str, ours: &str) -> &'static str {
    let current = current.trim();
    if current.is_empty() {
        "none"
    } else if current == ours {
        "anibeam"
    } else {
        "other"
    }
}

/// The program an Exec line runs: the first word that is not `env` or a `NAME=value`
/// assignment, unquoted.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub(crate) fn program(exec: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut any = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    let mut words = words.into_iter().peekable();
    if words
        .peek()
        .is_some_and(|w| w == "env" || w.ends_with("/env"))
    {
        words.next();
    }
    words.find(|w| !(w.contains('=') && !w.starts_with('/')) && !w.starts_with('-'))
}

#[cfg(target_os = "linux")]
pub(crate) mod linux {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use super::{MAGNET, TYPES, program};

    const MAIN: &str = "com.marcusrosado.Anibeam.desktop";
    const DEV: &str = "com.marcusrosado.Anibeam.Dev.desktop";

    /// The user's own applications folder, `$XDG_DATA_HOME/applications`.
    pub(crate) fn applications() -> Option<PathBuf> {
        let data = std::env::var_os("XDG_DATA_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(data.join("applications"))
    }

    /// What is running: the AppImage file rather than its mount, else the binary.
    fn running() -> Option<PathBuf> {
        let exe = std::env::var_os("APPIMAGE")
            .filter(|a| !a.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok())?;
        exe.canonicalize().ok()
    }

    fn runs(entry: &Path, exe: &Path) -> bool {
        let Ok(text) = std::fs::read_to_string(entry) else {
            return false;
        };
        text.lines()
            .find_map(|l| l.strip_prefix("Exec="))
            .and_then(program)
            .and_then(|p| Path::new(&p).canonicalize().ok())
            .is_some_and(|p| p == exe)
    }

    /// The entry that launched this run: the one the launcher named, else the one whose
    /// Exec is this binary, else the app's own entry when it exists.
    fn pick(dir: &Path) -> Option<&'static str> {
        let ours = [MAIN, DEV];
        if let Some(launched) = std::env::var_os("GIO_LAUNCHED_DESKTOP_FILE").map(PathBuf::from)
            && launched.parent() == Some(dir)
            && let Some(name) = ours
                .iter()
                .find(|n| launched.file_name() == Some(n.as_ref()))
        {
            return Some(name);
        }
        if let Some(exe) = running()
            && let Some(name) = ours.iter().find(|n| runs(&dir.join(n), &exe))
        {
            return Some(name);
        }
        dir.join(MAIN).is_file().then_some(MAIN)
    }

    pub fn ensure() {
        let Some(dir) = applications() else { return };
        let Some(name) = pick(&dir) else { return };
        if !dir.join(name).is_file() {
            return;
        }
        for mime in TYPES {
            if default_of(mime).is_some_and(|d| d.is_empty()) {
                quiet(
                    anibeam_core::foundation::process::blocking("xdg-mime")
                        .args(["default", name, mime]),
                );
            }
        }
    }

    /// The desktop entry xdg-mime names for `mime`, empty when there is none; None when
    /// xdg-mime itself cannot be run.
    fn default_of(mime: &str) -> Option<String> {
        let out = anibeam_core::foundation::process::blocking("xdg-mime")
            .args(["query", "default", mime])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// This app's entry by name: the user's own that launched it, else the first of the
    /// app's entries any data directory holds (a package's, under /usr/share).
    fn entry_name() -> Option<&'static str> {
        if let Some(name) = applications().as_deref().and_then(pick) {
            return Some(name);
        }
        let dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        [MAIN, DEV].into_iter().find(|name| {
            dirs.split(':')
                .any(|d| Path::new(d).join("applications").join(name).is_file())
        })
    }

    pub fn magnet_handler() -> Option<&'static str> {
        let ours = entry_name()?;
        let current = default_of(MAGNET)?;
        Some(super::handler_word(&current, ours))
    }

    pub fn make_magnet_default() {
        if let Some(name) = entry_name() {
            quiet(
                anibeam_core::foundation::process::blocking("xdg-mime")
                    .args(["default", name, MAGNET]),
            );
        }
    }

    /// The user's own entry that launched this run, for another handler to start the app
    /// the same way (#966).
    pub fn launcher_entry() -> Option<PathBuf> {
        let dir = applications()?;
        let name = pick(&dir)?;
        Some(dir.join(name))
    }

    pub(crate) fn quiet(cmd: &mut Command) {
        let _ = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_magnet_handler_is_ours_anothers_or_nobodys() {
        let ours = "com.marcusrosado.Anibeam.desktop";
        assert_eq!(
            handler_word("com.marcusrosado.Anibeam.desktop\n", ours),
            "anibeam"
        );
        // The other build's entry opens links in that build, not in this one
        assert_eq!(
            handler_word("com.marcusrosado.Anibeam.Dev.desktop", ours),
            "other"
        );
        assert_eq!(handler_word("org.example.Torrents.desktop", ours), "other");
        assert_eq!(handler_word("  ", ours), "none");
    }

    #[test]
    fn the_program_an_exec_runs() {
        assert_eq!(
            program("env APPIMAGELAUNCHER_DISABLE=1 /opt/example/bin/anibeam %U").as_deref(),
            Some("/opt/example/bin/anibeam")
        );
        assert_eq!(
            program("env A=/x B=2 \"/path with space/anibeam\" %u").as_deref(),
            Some("/path with space/anibeam")
        );
        assert_eq!(program("anibeam %u").as_deref(), Some("anibeam"));
    }
}
