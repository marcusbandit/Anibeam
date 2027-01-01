//! Moving a show's files to the trash. "Delete files" on the downloads page
//! never deletes: it moves what the torrents downloaded and the library
//! series' folder to the freedesktop trash, where they can be put back, on
//! the same drive as the files (`$topdir/.Trash-$uid`), so a season is a
//! rename, not a copy. Deleting episodes (`library::delete`) goes the same
//! way, so the trash sits with the library, below the downloads (#854).
//!
//! Every target is checked before anything goes. A path that is not
//! absolute, holds a `..`, does not exist, is the filesystem root, is the
//! home folder or holds it, or is a library source or holds one, is
//! refused, and with it the whole removal: one bad target means the
//! request was not what it looked like.

use std::path::{Component, Path, PathBuf};

use anibeam_contract::*;

/// One path offered for the trash, and where it came from.
#[derive(Clone, Debug, PartialEq)]
pub enum Candidate {
    /// A torrent's content path. `save_path` is the folder the client saved
    /// it under: content that is that folder itself (a torrent laid out
    /// without its own subfolder) would take everything else saved there,
    /// so it is refused unless it is also the series' own folder.
    Torrent { content: String, save_path: String },
    /// The library series' own folder (a film: its file), which must sit
    /// strictly inside a library source.
    Series { path: String },
}

/// A refusal of the whole request, `why` naming the catalog message that says what is
/// wrong with `path`.
fn refuse(path: &str, why: &str) -> CoreError {
    CoreError::invalid(
        "files",
        anibeam_contract::i18n::tr(why, &[("path", path.into())]),
    )
}

fn clean(path: &str) -> PathBuf {
    PathBuf::from(anibeam_foundation::paths::trim_separators(path.trim()))
}

/// A path offered for the trash, as it is on the disk: a name may end in a space, and without
/// it the path is another file's, or the folder's.
fn exact(path: &str) -> PathBuf {
    PathBuf::from(anibeam_foundation::paths::trim_separators(path))
}

fn has_parent_step(p: &Path) -> bool {
    p.components().any(|c| matches!(c, Component::ParentDir))
}

/// The paths to move, checked and with any path inside another dropped. A
/// candidate that is simply not on disk any more (a torrent the client
/// remembers under a mount that is gone) is skipped, not refused.
pub fn targets(
    candidates: &[Candidate],
    sources: &[String],
    home: Option<&Path>,
) -> Result<Vec<PathBuf>, CoreError> {
    let sources: Vec<PathBuf> = sources.iter().map(|s| clean(s)).collect();
    let series_paths: Vec<PathBuf> = candidates
        .iter()
        .filter_map(|c| match c {
            Candidate::Series { path } => Some(exact(path)),
            _ => None,
        })
        .collect();
    let mut out: Vec<PathBuf> = Vec::new();
    for c in candidates {
        let (raw, p) = match c {
            Candidate::Torrent { content, .. } | Candidate::Series { path: content } => {
                (content.as_str(), exact(content))
            }
        };
        if raw.trim().is_empty() {
            continue;
        }
        if !p.is_absolute() || has_parent_step(&p) {
            return Err(refuse(raw, "core-downloads-refuse-not-absolute"));
        }
        if p.parent().is_none() {
            return Err(refuse(raw, "core-downloads-refuse-root"));
        }
        if std::fs::symlink_metadata(&p).is_err() {
            continue;
        }
        if let Some(home) = home
            && home.starts_with(&p)
        {
            return Err(refuse(raw, "core-downloads-refuse-home-folder"));
        }
        if sources.iter().any(|s| s.starts_with(&p)) {
            return Err(refuse(raw, "core-downloads-refuse-library-folder"));
        }
        match c {
            Candidate::Series { .. } => {
                if !sources.iter().any(|s| p.starts_with(s)) {
                    return Err(refuse(raw, "core-downloads-refuse-outside-library"));
                }
            }
            Candidate::Torrent { save_path, .. } => {
                if exact(save_path) == p && !series_paths.contains(&p) {
                    return Err(refuse(raw, "core-downloads-refuse-save-folder"));
                }
            }
        }
        out.push(p);
    }
    out.sort();
    out.dedup();
    // Drop a path inside another: the outer one takes it along
    let mut kept: Vec<PathBuf> = Vec::new();
    for p in out {
        if !kept.iter().any(|k| p.starts_with(k)) {
            kept.push(p);
        }
    }
    Ok(kept)
}

/// Where `move_to_trash` sends paths, as a message says it.
#[cfg(not(phone_os))]
pub const WHERE: &str = "to the trash";
#[cfg(phone_os)]
pub const WHERE: &str = "deleted";

/// Moves the paths to the trash, all or as many as it can before the first
/// failure, which it reports. On Windows a failed path is tried again and keeps
/// none of the others back. Android and iOS have no trash, so a phone deletes them.
pub fn move_to_trash(paths: &[PathBuf]) -> Result<(), CoreError> {
    if paths.is_empty() {
        return Ok(());
    }
    #[cfg(phone_os)]
    return delete_outright(paths);
    #[cfg(not(phone_os))]
    {
        // Windows refuses a file that another program, a virus scanner say, has open for a
        // moment. Elsewhere a refusal is an answer, and a Mac would ask for the password again.
        let waits: &[u64] = if cfg!(windows) {
            &[250, 750, 2000]
        } else {
            &[]
        };
        all_that_can(paths, waits, |p| trash::delete_all(p)).map_err(|(e, stayed)| {
            let stayed: Vec<_> = stayed.iter().map(|p| p.display().to_string()).collect();
            CoreError::service("trash", "failed", format!("{e}: {}", stayed.join(", ")))
        })
    }
}

/// Runs `go` on all the paths at once. When it fails, it runs again after each of `waits`
/// milliseconds for every path still there, one at a time, so one that stays keeps none of
/// the others back. Fails with the last error and the paths that stayed.
#[cfg_attr(phone_os, allow(dead_code))]
fn all_that_can<E>(
    paths: &[PathBuf],
    waits: &[u64],
    go: impl Fn(&[PathBuf]) -> Result<(), E>,
) -> Result<(), (E, Vec<PathBuf>)> {
    // Only a path that is not there has gone: a drive that dropped out fails otherwise
    let there = |p: &PathBuf| !matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    let mut failed = match go(paths) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    let mut left = paths.to_vec();
    left.retain(there);
    for wait in waits {
        std::thread::sleep(std::time::Duration::from_millis(*wait));
        left.retain(there);
        let mut still = Vec::new();
        for p in left {
            if let Err(e) = go(std::slice::from_ref(&p)) {
                failed = e;
                still.push(p);
            }
        }
        if still.is_empty() {
            return Ok(());
        }
        left = still;
    }
    Err((failed, left))
}

#[cfg_attr(not(phone_os), allow(dead_code))]
fn delete_outright(paths: &[PathBuf]) -> Result<(), CoreError> {
    for p in paths {
        let gone = if p.is_dir() {
            std::fs::remove_dir_all(p)
        } else {
            std::fs::remove_file(p)
        };
        match gone {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(CoreError::service(
                    "trash",
                    "failed",
                    format!("{}: {e}", p.display()),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for p in ["lib/Frieren", "lib/Frieren/sub", "dl/Frieren", "home/me"] {
            std::fs::create_dir_all(d.path().join(p)).unwrap();
        }
        std::fs::write(d.path().join("dl/one.mkv"), b"x").unwrap();
        d
    }

    fn s(d: &tempfile::TempDir, p: &str) -> String {
        d.path().join(p).to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_ends_in_a_space_is_never_another_ones() {
        let d = tree();
        std::fs::write(d.path().join("dl/Frieren/ "), b"x").unwrap();
        std::fs::write(d.path().join("dl/one.mkv "), b"x").unwrap();
        let torrent = |content: String| Candidate::Torrent {
            content,
            save_path: s(&d, "dl"),
        };
        let offered = [
            torrent(s(&d, "dl/Frieren/ ")),
            torrent(s(&d, "dl/one.mkv ")),
        ];
        let got = targets(&offered, &[s(&d, "lib")], None).unwrap();
        assert_eq!(
            got,
            [d.path().join("dl/Frieren/ "), d.path().join("dl/one.mkv ")]
        );
    }

    #[test]
    fn a_file_held_for_a_moment_goes_on_a_later_try_and_one_that_stays_keeps_none_back() {
        let d = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = ["1", "2", "3"].iter().map(|n| d.path().join(n)).collect();
        // Stops at the first path it is refused, as Windows does
        let held = |until: usize| {
            let asked = std::cell::Cell::new(0);
            move |ps: &[PathBuf]| {
                for p in ps {
                    if p.ends_with("2") {
                        asked.set(asked.get() + 1);
                        if asked.get() <= until {
                            return Err("held");
                        }
                    }
                    std::fs::remove_file(p).unwrap();
                }
                Ok(())
            }
        };
        let fill = || paths.iter().for_each(|p| std::fs::write(p, b"x").unwrap());
        fill();
        assert_eq!(all_that_can(&paths, &[0, 0], held(2)), Ok(()));
        assert!(paths.iter().all(|p| !p.exists()));
        fill();
        assert_eq!(
            all_that_can(&paths, &[0, 0], held(9)),
            Err(("held", vec![paths[1].clone()]))
        );
        assert_eq!(
            paths.iter().map(|p| p.exists()).collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    // /srv/gone is not an absolute path on Windows.
    #[cfg(unix)]
    #[test]
    fn the_series_folder_and_what_the_torrents_wrote_go_inner_paths_folded() {
        let d = tree();
        let got = targets(
            &[
                Candidate::Series {
                    path: s(&d, "lib/Frieren"),
                },
                Candidate::Torrent {
                    content: s(&d, "lib/Frieren/sub"),
                    save_path: s(&d, "lib/Frieren"),
                },
                Candidate::Torrent {
                    content: s(&d, "dl/one.mkv"),
                    save_path: s(&d, "dl"),
                },
                Candidate::Torrent {
                    content: "/srv/gone/Frieren/01.mkv".into(),
                    save_path: "/srv/gone/Frieren".into(),
                },
            ],
            &[s(&d, "lib")],
            Some(&d.path().join("home/me")),
        )
        .unwrap();
        assert_eq!(
            got,
            vec![d.path().join("dl/one.mkv"), d.path().join("lib/Frieren")]
        );
    }

    #[test]
    fn a_library_root_home_or_save_folder_refuses_the_whole_request() {
        let d = tree();
        let sources = [s(&d, "lib")];
        let home = d.path().join("home/me");
        let refused = |c: Candidate| targets(&[c], &sources, Some(&home)).is_err();
        assert!(
            refused(Candidate::Series { path: s(&d, "lib") }),
            "the source itself"
        );
        assert!(
            refused(Candidate::Torrent {
                content: d.path().to_string_lossy().into_owned(),
                save_path: "/x".into()
            }),
            "holds the source"
        );
        assert!(
            refused(Candidate::Torrent {
                content: s(&d, "home"),
                save_path: "/x".into()
            }),
            "holds home"
        );
        assert!(
            refused(Candidate::Torrent {
                content: s(&d, "dl"),
                save_path: s(&d, "dl")
            }),
            "the save folder itself"
        );
        assert!(
            refused(Candidate::Series {
                path: s(&d, "dl/Frieren")
            }),
            "a series outside every source"
        );
        assert!(
            refused(Candidate::Series {
                path: format!("{}/../dl", s(&d, "lib"))
            }),
            "a .. step"
        );
        assert!(refused(Candidate::Torrent {
            content: "relative/x".into(),
            save_path: "relative".into()
        }));
        assert!(refused(Candidate::Torrent {
            content: "/".into(),
            save_path: "/".into()
        }));
    }

    #[test]
    fn a_save_folder_that_is_also_the_series_folder_may_go() {
        let d = tree();
        let got = targets(
            &[
                Candidate::Series {
                    path: s(&d, "lib/Frieren"),
                },
                Candidate::Torrent {
                    content: s(&d, "lib/Frieren"),
                    save_path: s(&d, "lib/Frieren"),
                },
            ],
            &[s(&d, "lib")],
            None,
        )
        .unwrap();
        assert_eq!(got, vec![d.path().join("lib/Frieren")]);
    }
}
