//! The Host switch in Settings, Connections (#1777): one control that makes this computer
//! the host for the person's other devices. QML turns sharing and streaming on through the
//! preferences; this module does the rest, which is the part that outlives the window: the
//! host service (`anibeam serve`, see `serve.rs`) as a systemd user unit that starts with the
//! session, and lingering, so the unit keeps running after logout and comes up at boot.
//!
//! The unit is the packaged `anibeam-host.service` when the system has one. A build that
//! brought none (the Dev tree, an AppImage, a build from a checkout) gets a unit of its own in
//! `$XDG_CONFIG_HOME/systemd/user`, pointed at this very binary. Lingering is switched on only
//! when it was off, and a marker in the config directory remembers that it was this switch
//! that did it, so switching the host off turns lingering off again only then.
//!
//! A sandbox run (`--root`) never writes a unit or touches lingering: it starts a transient
//! unit with `systemd-run`, which is gone once stopped, under a name of its own.
//!
//! Elsewhere (macOS, Windows, a Flatpak, a Linux with no user manager) there is no
//! background: the switch shares while the window is open, and `background` says so.
//!
//! Every call here blocks on `systemctl`, so the bridge runs it off the GUI thread.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// What the switch shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Hosting {
    /// This desktop can keep the host running with no window.
    pub background: bool,
    /// The unit starts with the session (or, in a sandbox, has been started).
    pub enabled: bool,
    /// systemd's ActiveState for the unit: `active`, `activating`, `failed`, `inactive`, or
    /// empty where there is no background.
    pub active: String,
    /// What the running service says: `serving`, `waiting` while a window has the library,
    /// or empty when none answers.
    pub service: String,
    /// It keeps running after logout.
    pub linger: bool,
    /// Why the last change did not go through, as the tool put it; empty when it did.
    pub error: String,
}

/// The unit's name: the packaged one, or a sandbox's own.
fn unit(root: Option<&Path>) -> &'static str {
    match root {
        Some(_) => "anibeam-host-sandbox.service",
        None => "anibeam-host.service",
    }
}

/// The binary the unit runs: an AppImage's own file rather than its mount, which is gone
/// once the window closes.
fn binary() -> Option<PathBuf> {
    if let Some(image) = std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(image));
    }
    std::env::current_exe().ok()
}

/// One word of an `ExecStart=` line, quoted the way systemd reads it: `%` and `$` doubled,
/// so neither expands, and anything with a space, a quote or a backslash in double quotes
/// with those escaped.
fn exec_word(word: &str) -> String {
    let word = word.replace('%', "%%").replace('$', "$$");
    if word.is_empty() || word.contains([' ', '\t', '"', '\'', '\\', ';']) {
        format!("\"{}\"", word.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        word
    }
}

/// The unit this switch writes when the system has none: the packaged unit, pointed at
/// `binary`.
fn unit_text(binary: &Path) -> String {
    let exec = exec_word(&binary.to_string_lossy());
    format!(
        "{WRITTEN} (Settings, Connections). Switching the host off\n\
         # disables it; delete this file to forget it.\n\
         \n\
         [Unit]\n\
         Description=Anibeam host service for other devices\n\
         StartLimitIntervalSec=120\n\
         StartLimitBurst=5\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={exec} serve\n\
         Restart=on-failure\n\
         RestartSec=10\n\
         RestartPreventExitStatus=3\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n"
    )
}

/// How a unit this switch wrote starts, so it can tell its own file from one the person or a
/// package wrote, and rewrite only its own.
const WRITTEN: &str = "# Written by Anibeam's Host switch";

/// `Key=Value` lines, as `systemctl show` prints them.
fn property<'a>(shown: &'a str, key: &str) -> &'a str {
    shown
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or("")
}

/// The marker that says this switch turned lingering on.
fn linger_marker() -> PathBuf {
    crate::runtime::paths().config_dir().join("host-linger")
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use anibeam_core::foundation::process::blocking;

    /// Runs a tool and returns its output, or what it said on the way out.
    fn run(program: &str, args: &[&str]) -> Result<String, String> {
        let out = blocking(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if said.is_empty() {
                format!("{program} {}: {}", args.join(" "), out.status)
            } else {
                said
            })
        }
    }

    fn systemctl(args: &[&str]) -> Result<String, String> {
        let mut all = vec!["--user"];
        all.extend_from_slice(args);
        run("systemctl", &all)
    }

    /// A user manager to ask, outside a Flatpak, whose sandbox has no systemctl to reach.
    /// Whether this user lingers, as logind says, by the uid that owns this process's
    /// `/proc/self` (no `$USER` to trust or miss).
    fn lingering() -> bool {
        use std::os::unix::fs::MetadataExt;
        let Ok(uid) = std::fs::metadata("/proc/self").map(|m| m.uid()) else {
            return false;
        };
        run(
            "loginctl",
            &[
                "show-user",
                &uid.to_string(),
                "--property=Linger",
                "--value",
            ],
        )
        .is_ok_and(|said| said.trim() == "yes")
    }

    pub fn background() -> bool {
        !Path::new("/.flatpak-info").exists() && systemctl(&["show-environment"]).is_ok()
    }

    fn shown(unit: &str) -> String {
        systemctl(&[
            "show",
            unit,
            "-p",
            "LoadState",
            "-p",
            "UnitFileState",
            "-p",
            "ActiveState",
            "-p",
            "FragmentPath",
        ])
        .unwrap_or_default()
    }

    pub fn read(root: Option<&Path>, socket: &Path) -> Hosting {
        let service = crate::serve::status(socket).map_or(String::new(), |s| s.word().into());
        if !background() {
            return Hosting {
                service,
                ..Hosting::default()
            };
        }
        let shown = shown(unit(root));
        let active = property(&shown, "ActiveState").to_string();
        let enabled = match root {
            // A transient unit is never enabled: it is on while it runs.
            Some(_) => matches!(active.as_str(), "active" | "activating" | "reloading"),
            None => property(&shown, "UnitFileState") == "enabled",
        };
        Hosting {
            background: true,
            enabled,
            active,
            service,
            linger: root.is_none() && lingering(),
            error: String::new(),
        }
    }

    pub fn set(on: bool, root: Option<&Path>) -> Result<(), String> {
        let unit = unit(root);
        match (on, root) {
            (true, Some(root)) => {
                let binary = binary().ok_or("no path to this program")?;
                let _ = systemctl(&["reset-failed", unit]);
                // The user manager runs the unit in its own directory, not this one
                let root =
                    std::path::absolute(root).map_err(|e| format!("{}: {e}", root.display()))?;
                let (binary, root) = (binary.to_string_lossy(), root.to_string_lossy());
                let name = format!("--unit={unit}");
                run(
                    "systemd-run",
                    &[
                        "--user",
                        "--collect",
                        "--quiet",
                        &name,
                        &binary,
                        "--root",
                        &root,
                        "serve",
                    ],
                )
                .map(drop)
            }
            (false, Some(_)) => systemctl(&["stop", unit]).map(drop),
            (true, None) => {
                let shown = shown(unit);
                if property(&shown, "LoadState") != "loaded" || stale(&shown)? {
                    write_unit(unit)?;
                    systemctl(&["daemon-reload"])?;
                }
                let _ = systemctl(&["reset-failed", unit]);
                systemctl(&["enable", "--now", unit])?;
                if !lingering() {
                    // logind lets a user in an active session linger without a password.
                    run("loginctl", &["enable-linger"])?;
                    let _ = std::fs::write(linger_marker(), "");
                }
                Ok(())
            }
            (false, None) => {
                let stopped = systemctl(&["disable", "--now", unit]).map(drop);
                if linger_marker().exists() {
                    run("loginctl", &["disable-linger"])?;
                    let _ = std::fs::remove_file(linger_marker());
                }
                stopped
            }
        }
    }

    fn unit_dir() -> Result<PathBuf, String> {
        Ok(std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .ok_or("no config directory")?
            .join("systemd/user"))
    }

    /// The loaded unit is one this switch wrote, for a binary that is no longer this one: an
    /// AppImage updated under a new name, or another build of Anibeam. A unit someone else
    /// wrote is theirs and stays as it is.
    fn stale(shown: &str) -> Result<bool, String> {
        let fragment = Path::new(property(shown, "FragmentPath"));
        let ours = unit_dir()?;
        if fragment.parent() != Some(ours.as_path()) {
            return Ok(false);
        }
        let Ok(text) = std::fs::read_to_string(fragment) else {
            return Ok(false);
        };
        let binary = binary().ok_or("no path to this program")?;
        Ok(text.starts_with(WRITTEN) && text != unit_text(&binary))
    }

    fn write_unit(unit: &str) -> Result<(), String> {
        let binary = binary().ok_or("no path to this program")?;
        let dir = unit_dir()?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(unit);
        std::fs::write(&path, unit_text(&binary)).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// What the switch shows now.
pub fn read() -> Hosting {
    let root = crate::runtime::args().root.as_deref();
    let socket = crate::runtime::paths().service_socket();
    #[cfg(target_os = "linux")]
    {
        linux::read(root, &socket)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = root;
        Hosting {
            service: crate::serve::status(&socket).map_or(String::new(), |s| s.word().into()),
            ..Hosting::default()
        }
    }
}

/// Starts the host service and keeps it across logout, or stops it and lets lingering go
/// if this switch turned it on. Returns what the switch shows after, with the error when
/// the change did not go through.
pub fn set(on: bool) -> Hosting {
    #[cfg(target_os = "linux")]
    let result = if linux::background() {
        linux::set(on, crate::runtime::args().root.as_deref())
    } else {
        Ok(())
    };
    #[cfg(not(target_os = "linux"))]
    let result: Result<(), String> = {
        let _ = on;
        Ok(())
    };
    let mut after = read();
    if let Err(e) = result {
        after.error = e;
    }
    after
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_unit_runs_this_binary_quoted_for_systemd() {
        let text = unit_text(Path::new("/opt/My Apps/anibeam%1"));
        assert!(
            text.contains("ExecStart=\"/opt/My Apps/anibeam%%1\" serve\n"),
            "{text}"
        );
        let dollar = unit_text(Path::new("/opt/$HOME/anibeam"));
        assert!(
            dollar.contains("ExecStart=/opt/$$HOME/anibeam serve\n"),
            "{dollar}"
        );
        assert!(text.starts_with(WRITTEN));
        let plain = unit_text(Path::new("/opt/example/bin/anibeam"));
        assert!(plain.contains("ExecStart=/opt/example/bin/anibeam serve\n"));
        assert!(plain.contains("RestartPreventExitStatus=3"));
        assert!(plain.contains("WantedBy=default.target"));
    }

    #[test]
    fn a_sandbox_never_names_the_real_unit() {
        assert_eq!(unit(None), "anibeam-host.service");
        assert_ne!(unit(Some(Path::new("/tmp/x"))), unit(None));
    }

    #[test]
    fn properties_read_from_systemctl_show() {
        let shown = "LoadState=loaded\nUnitFileState=enabled\nActiveState=active\n";
        assert_eq!(property(shown, "LoadState"), "loaded");
        assert_eq!(property(shown, "ActiveState"), "active");
        assert_eq!(property(shown, "SubState"), "");
    }
}
