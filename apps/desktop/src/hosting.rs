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

// The unit, its folder and its text are Linux's alone; elsewhere the switch only shares
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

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
    /// This is the answer to a change, not a plain read: only it ends the change in QML.
    pub changed: bool,
}

/// A sandbox root as the user manager will see it: absolute, since the service runs in the
/// manager's directory, not this one.
fn sandbox_root(root: &Path) -> PathBuf {
    std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf())
}

/// The unit's name: the packaged one, or one per sandbox root, so two sandboxes never take
/// each other's service for their own.
fn unit(root: Option<&Path>) -> String {
    use std::hash::{Hash, Hasher};
    match root {
        Some(root) => {
            // DefaultHasher::new has fixed keys, so a root keeps its name across runs
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            sandbox_root(root).hash(&mut hash);
            format!("anibeam-host-sandbox-{:08x}.service", hash.finish() as u32)
        }
        None => "anibeam-host.service".into(),
    }
}

/// `/proc/self/exe` of a file replaced under the running process (a Dev install, a
/// self-update) reads `<path> (deleted)`; the file now at `<path>` is the one to run.
fn undeleted(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(path) => PathBuf::from(path),
        None => exe,
    }
}

/// The binary the unit runs: an AppImage's own file rather than its mount, which is gone
/// once the window closes. `$APPIMAGE` is inherited by everything an AppImage starts, so it
/// counts only for a binary inside that AppImage's mount, as in `Install::classify`.
fn binary() -> Result<PathBuf, String> {
    let exe = undeleted(std::env::current_exe().map_err(|e| format!("this program: {e}"))?);
    let image = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .zip(std::env::var_os("APPDIR").map(PathBuf::from))
        .filter(|(image, dir)| {
            image.is_absolute() && !dir.as_os_str().is_empty() && exe.starts_with(dir)
        })
        .map(|(image, _)| image);
    let binary = image.unwrap_or(exe);
    if binary.exists() {
        Ok(binary)
    } else {
        Err(format!("{}: not found", binary.display()))
    }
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

/// The binary a unit written by this switch runs: the first word of `ExecStart=`, read back
/// as `exec_word` wrote it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn runs(unit: &str) -> PathBuf {
    let line = unit
        .lines()
        .find_map(|l| l.strip_prefix("ExecStart="))
        .unwrap_or("");
    let word = line.strip_suffix(" serve").unwrap_or(line);
    let word = match word.strip_prefix('"').and_then(|w| w.strip_suffix('"')) {
        Some(quoted) => quoted.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => word.to_string(),
    };
    PathBuf::from(word.replace("$$", "$").replace("%%", "%"))
}

/// How a unit this switch wrote starts, so it can tell its own file from one the person or a
/// package wrote, and rewrite only its own.
const WRITTEN: &str = "# Written by Anibeam's Host switch";

/// The entries of the manager's `UnitPath` from `busctl --json=short get-property`, which
/// prints `{"type":"as","data":[...]}`. `systemctl show` cannot be used for it: it prints
/// `[unprintable]` for an entry with a space in it.
fn unit_path_entries(json: &str) -> Result<Vec<String>, String> {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()
        .and_then(|v| v.get("data").cloned())
        .and_then(|d| serde_json::from_value(d).ok())
        .ok_or_else(|| format!("unexpected busctl reply: {}", json.trim()))
}

/// The person's own unit folder: the first of `candidates` (`$XDG_CONFIG_HOME/systemd/user`,
/// then `$HOME/.config/systemd/user`) that is an entry of the manager's `UnitPath`, so a home
/// under `/var` (Fedora's atomic desktops) or with a space in it works.
fn own_unit_dir(entries: &[String], candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|c| c.is_absolute() && entries.iter().any(|e| Path::new(e) == c.as_path()))
        .cloned()
}

/// One variable of `systemctl show-environment`, which prints a value with spaces or shell
/// characters as `$'...'` with backslash escapes.
fn manager_value(env: &str, name: &str) -> Option<String> {
    let raw = env
        .lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))?;
    let value = match raw.strip_prefix("$'").and_then(|r| r.strip_suffix('\'')) {
        Some(quoted) => {
            let mut out = String::new();
            let mut chars = quoted.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    out.extend(chars.next());
                } else {
                    out.push(c);
                }
            }
            out
        }
        None => raw.to_string(),
    };
    (!value.is_empty()).then_some(value)
}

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

    /// A user manager to ask, outside a Flatpak, whose sandbox has no systemctl to reach.
    pub fn background() -> bool {
        !Path::new("/.flatpak-info").exists() && systemctl(&["show-environment"]).is_ok()
    }

    /// A `--root` sandbox starts a service of its own only when `ANIBEAM_SANDBOX_SERVICE=1`
    /// asks for it: its service would outlive the window, so a test window (`anibeam ctl
    /// open`) shares while it is open and leaves nothing running behind it. One already
    /// running is still read and can still be stopped.
    fn sandbox_service() -> bool {
        std::env::var("ANIBEAM_SANDBOX_SERVICE").is_ok_and(|v| v == "1")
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
        let shown = shown(&unit(root));
        if root.is_some() && !sandbox_service() && property(&shown, "LoadState") != "loaded" {
            return Hosting {
                service,
                ..Hosting::default()
            };
        }
        let active = property(&shown, "ActiveState").to_string();
        let enabled = match root {
            // A transient unit is never enabled: it is on while it is loaded, and one that
            // failed stays loaded so the failure shows.
            Some(_) => matches!(
                active.as_str(),
                "active" | "activating" | "reloading" | "failed"
            ),
            None => property(&shown, "UnitFileState") == "enabled",
        };
        Hosting {
            background: true,
            enabled,
            active,
            service,
            linger: root.is_none() && lingering(),
            error: String::new(),
            changed: false,
        }
    }

    pub fn set(on: bool, root: Option<&Path>) -> Result<(), String> {
        let unit = unit(root);
        let unit = unit.as_str();
        let shown = shown(unit);
        let load = property(&shown, "LoadState");
        match (on, root) {
            // No service of its own: a failed one left from an earlier run is cleared, so the
            // sandbox drops back to sharing while it is open
            (true, Some(_)) if !sandbox_service() => {
                let cleared = systemctl(&["reset-failed", unit]).map(drop);
                if load == "loaded" { cleared } else { Ok(()) }
            }
            (true, Some(root)) => {
                let binary = binary()?;
                let _ = systemctl(&["reset-failed", unit]);
                let root = sandbox_root(root);
                let (binary, root) = (binary.to_string_lossy(), root.to_string_lossy());
                let name = format!("--unit={unit}");
                // The manager's environment would drop what a dev or capture sandbox set for
                // itself (a bind address, a stand-in tailscale status): pass those on by name.
                let setenv: Vec<String> = std::env::vars_os()
                    .filter_map(|(k, _)| k.into_string().ok())
                    .filter(|k| k.starts_with("ANIBEAM_"))
                    .map(|k| format!("--setenv={k}"))
                    .collect();
                // No --collect: a service that fails at once stays loaded as failed, so the
                // switch can say so; switching off resets it.
                let mut args = vec!["--user", "--quiet", &name];
                args.extend(setenv.iter().map(String::as_str));
                args.extend([&*binary, "--root", &*root, "serve"]);
                run("systemd-run", &args).map(drop)
            }
            (false, Some(_)) => {
                if load == "not-found" {
                    return Ok(());
                }
                let stopped = systemctl(&["stop", unit]).map(drop);
                let _ = systemctl(&["reset-failed", unit]);
                stopped
            }
            (true, None) => {
                if load == "loaded" {
                    // A packaged or hand-written unit needs nothing written, so no folder
                    // lookup stands in its way
                    if let Some(fragment) = stale(&shown)? {
                        write_unit(&fragment)?;
                        systemctl(&["daemon-reload"])?;
                    }
                } else {
                    let path = unit_dir()?.join(unit);
                    let ours = std::fs::read_to_string(&path).is_ok_and(|t| t.starts_with(WRITTEN));
                    if path.exists() && !ours {
                        // A unit someone else wrote, that systemd cannot load: theirs to fix
                        return Err(format!("{}: {load}", path.display()));
                    }
                    write_unit(&path)?;
                    systemctl(&["daemon-reload"])?;
                }
                let _ = systemctl(&["reset-failed", unit]);
                systemctl(&["enable", "--now", unit])?;
                // The host runs either way; without lingering it runs while logged in, and
                // the switch says so through `linger`.
                if !lingering() && run("loginctl", &["enable-linger"]).is_ok() {
                    let _ = std::fs::write(linger_marker(), "");
                }
                Ok(())
            }
            (false, None) => {
                let stopped = if load == "not-found" {
                    Ok(())
                } else {
                    systemctl(&["disable", "--now", unit]).map(drop)
                };
                if linger_marker().exists() {
                    run("loginctl", &["disable-linger"])?;
                    let _ = std::fs::remove_file(linger_marker());
                }
                stopped
            }
        }
    }

    /// Restarts the service when the unit is what runs it. A unit the switch wrote for a
    /// binary that is gone is pointed at this one first, if `write` allows it.
    pub fn restart(root: Option<&Path>, write: bool) -> Result<(), String> {
        let unit = unit(root);
        if root.is_none()
            && write
            && let Some(fragment) = stale(&shown(&unit))?
            && std::fs::read_to_string(&fragment).is_ok_and(|text| !runs(&text).exists())
        {
            write_unit(&fragment)?;
            systemctl(&["daemon-reload"])?;
        }
        systemctl(&["try-restart", &unit]).map(drop)
    }

    /// Where the user manager reads the person's own units from: this window's
    /// `$XDG_CONFIG_HOME/systemd/user` or `$HOME/.config/systemd/user`, whichever the
    /// manager's search path (`UnitPath`, fixed when it started) holds. Only a unit that
    /// is not loaded yet needs it.
    fn unit_dir() -> Result<PathBuf, String> {
        // busctl goes over the session bus, which a session started with its own bus
        // (`dbus-run-session`) or an old systemd may not offer; systemctl's own list then
        // still serves every home without a space in it
        let busctl = run(
            "busctl",
            &[
                "--user",
                "--json=short",
                "get-property",
                "org.freedesktop.systemd1",
                "/org/freedesktop/systemd1",
                "org.freedesktop.systemd1.Manager",
                "UnitPath",
            ],
        )
        .and_then(|json| unit_path_entries(&json));
        let entries = match busctl {
            Ok(entries) if !entries.is_empty() => entries,
            Ok(_) | Err(_) => systemctl(&["show", "--property=UnitPath", "--value"])?
                .split_whitespace()
                .map(str::to_string)
                .collect(),
        };
        own_unit_dir(&entries, &unit_dir_candidates())
            .ok_or_else(|| "no user unit folder in the user manager's search path".into())
    }

    /// The folders a person's own units can live in: `systemd/user` under this window's
    /// `$XDG_CONFIG_HOME` or `$HOME/.config`, then under the user manager's (which may
    /// differ, set through environment.d).
    fn unit_dir_candidates() -> Vec<PathBuf> {
        let window = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let env = systemctl(&["show-environment"]).unwrap_or_default();
        [
            (window("XDG_CONFIG_HOME"), "systemd/user"),
            (window("HOME"), ".config/systemd/user"),
            (manager_value(&env, "XDG_CONFIG_HOME"), "systemd/user"),
            (manager_value(&env, "HOME"), ".config/systemd/user"),
        ]
        .into_iter()
        .filter_map(|(base, sub)| base.map(|b| PathBuf::from(b).join(sub)))
        .collect()
    }

    /// The loaded unit's file, when it is one this switch wrote (its header says so) in one
    /// of the person's own unit folders, for a binary that is no longer this one: an AppImage
    /// updated under a new name, or another build of Anibeam. A unit someone else wrote, or
    /// one in a system folder, is left as it is.
    fn stale(shown: &str) -> Result<Option<PathBuf>, String> {
        let fragment = PathBuf::from(property(shown, "FragmentPath"));
        let Ok(text) = std::fs::read_to_string(&fragment) else {
            return Ok(None);
        };
        if !text.starts_with(WRITTEN)
            || !fragment
                .parent()
                .is_some_and(|dir| unit_dir_candidates().iter().any(|c| c == dir))
        {
            return Ok(None);
        }
        Ok((text != unit_text(&binary()?)).then_some(fragment))
    }

    fn write_unit(path: &Path) -> Result<(), String> {
        let binary = binary()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, unit_text(&binary)).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// What the switch shows now. Also lets go of a host the window held for a service that has
/// since stopped, as `Shell.hostService` does, so the switch never reads off while the
/// window still answers devices for a service that is gone.
pub fn read() -> Hosting {
    let root = crate::runtime::args().root.as_deref();
    let socket = crate::runtime::paths().service_socket();
    #[cfg(target_os = "linux")]
    let state = linux::read(root, &socket);
    #[cfg(not(target_os = "linux"))]
    let state = {
        let _ = root;
        Hosting {
            service: crate::serve::status(&socket).map_or(String::new(), |s| s.word().into()),
            ..Hosting::default()
        }
    };
    crate::runtime::core().hold_host(!state.service.is_empty());
    state
}

/// Starts the host service and keeps it across logout, or stops it and lets lingering go
/// if this switch turned it on. Returns what the switch shows after, with the error when
/// the change did not go through.
pub fn set(on: bool) -> Hosting {
    let args = crate::runtime::args();
    // A drive or a shot clicks through the app and must leave the account as it found it,
    // as every other path that touches the system does
    let scripted = args.drive.is_some() || args.shoot.is_some();
    #[cfg(target_os = "linux")]
    let result = if !scripted && linux::background() {
        linux::set(on, args.root.as_deref())
    } else {
        Ok(())
    };
    #[cfg(not(target_os = "linux"))]
    let result: Result<(), String> = {
        let _ = (on, scripted);
        Ok(())
    };
    let mut after = read();
    after.changed = true;
    if let Err(e) = result {
        after.error = e;
    }
    after
}

/// Puts a host service of another build on the one now installed, once this window has opened
/// the library. A service keeps running the program it was started with through an update,
/// and one from before the library was split into its own files would take `anibeam.db` up
/// again when the window closes, and write there what no newer build reads.
pub fn follow() {
    let socket = crate::runtime::paths().service_socket();
    if !crate::serve::other_build(&socket) {
        return;
    }
    #[cfg(target_os = "linux")]
    if linux::background() {
        let args = crate::runtime::args();
        // A drive or a shot took the library like any window, but writes nobody's unit
        let write = args.drive.is_none() && args.shoot.is_none();
        if let Err(e) = linux::restart(args.root.as_deref(), write) {
            eprintln!("anibeam: the host service could not be restarted: {e}");
        }
        // It binds its socket a moment after systemd has started it
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            if crate::serve::status(&socket).is_some() && !crate::serve::other_build(&socket) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    eprintln!(
        "anibeam: the host service runs another build of Anibeam; \
         stop it and start it again with this one"
    );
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
    fn the_binary_a_unit_runs_reads_back() {
        for path in [
            "/opt/example/bin/anibeam",
            "/opt/My Apps/anibeam%1",
            "/opt/$HOME/say \"hi\"/anibeam",
        ] {
            assert_eq!(runs(&unit_text(Path::new(path))), Path::new(path));
        }
    }

    #[test]
    fn a_sandbox_never_names_the_real_unit() {
        assert_eq!(unit(None), "anibeam-host.service");
        assert_ne!(unit(Some(Path::new("/tmp/x"))), unit(None));
        // One name per root, the same each time
        assert_ne!(
            unit(Some(Path::new("/tmp/x"))),
            unit(Some(Path::new("/tmp/y")))
        );
        assert_eq!(
            unit(Some(Path::new("/tmp/x"))),
            unit(Some(Path::new("/tmp/x")))
        );
        assert!(unit(Some(Path::new("/tmp/x"))).starts_with("anibeam-host-sandbox-"));
    }

    // Unix paths: `/srv/...` is not absolute on Windows, and the units are Linux's alone
    #[cfg(unix)]
    #[test]
    fn the_own_unit_folder_comes_from_the_managers_search_path() {
        let home = PathBuf::from("/var/home/Alex Example/.config/systemd/user");
        // As busctl prints it
        let json = r#"{"type":"as","data":["/var/home/Alex Example/.config/systemd/user.control","/run/user/1000/systemd/transient","/var/home/Alex Example/.config/systemd/user","/etc/systemd/user"]}"#;
        let entries = unit_path_entries(json).unwrap();
        assert_eq!(entries.len(), 4);
        let elsewhere = PathBuf::from("/srv/example/config/systemd/user");
        assert_eq!(
            own_unit_dir(&entries, &[elsewhere, home.clone()]),
            Some(home.clone())
        );
        assert_eq!(own_unit_dir(&["/etc/systemd/user".into()], &[home]), None);
        assert_eq!(
            own_unit_dir(
                &["relative/systemd/user".into()],
                &[PathBuf::from("relative/systemd/user")]
            ),
            None
        );
        assert!(unit_path_entries("not json").is_err());
    }

    #[test]
    fn the_managers_environment_is_read_with_its_quoting() {
        let env = "HOME=/srv/example\nXDG_CONFIG_HOME=$'/srv/My Config'\nLANG=C\n";
        assert_eq!(manager_value(env, "HOME").as_deref(), Some("/srv/example"));
        assert_eq!(
            manager_value(env, "XDG_CONFIG_HOME").as_deref(),
            Some("/srv/My Config")
        );
        assert_eq!(manager_value(env, "XDG_DATA_HOME"), None);
    }

    #[test]
    fn a_replaced_binary_is_named_by_its_path() {
        assert_eq!(
            undeleted(PathBuf::from("/opt/example/anibeam (deleted)")),
            PathBuf::from("/opt/example/anibeam")
        );
        assert_eq!(
            undeleted(PathBuf::from("/opt/example/anibeam")),
            PathBuf::from("/opt/example/anibeam")
        );
    }

    #[test]
    fn properties_read_from_systemctl_show() {
        let shown = "LoadState=loaded\nUnitFileState=enabled\nActiveState=active\n";
        assert_eq!(property(shown, "LoadState"), "loaded");
        assert_eq!(property(shown, "ActiveState"), "active");
        assert_eq!(property(shown, "SubState"), "");
    }
}
