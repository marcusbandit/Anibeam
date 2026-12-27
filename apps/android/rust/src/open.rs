//! Opens the phone's own core over the app's files, where the Slint app kept it, so an
//! update finds its library, history and sign-ins.
//!
//! The database, cache and secrets sit under `files/core`, and the one library folder is
//! `files/Anime`.

use std::path::{Component, Path};
use std::sync::{Arc, OnceLock};

use anibeam_core::trackers::Secrets;
use anibeam_core::{Call, Core, CoreError, CorePaths, Reply};

use crate::log;

/// Where downloads land and what the library scans.
pub const LIBRARY_DIR: &str = "Anime";

/// The process's one core. Android can take the activity down and bring it back in the same
/// process, and the download service outlives it.
static CORE: OnceLock<Arc<Core>> = OnceLock::new();

/// The core, once [`open`] is done.
pub fn opened() -> Option<&'static Arc<Core>> {
    CORE.get()
}

/// Opens and starts the process's core. A second call finds it open.
pub fn open(data_dir: &Path) -> Result<(), CoreError> {
    if CORE.get().is_some() {
        return Ok(());
    }
    let core = core(data_dir)?;
    let _ = CORE.set(core.clone());
    // The computers it reads, named before the first read
    crate::hosts::start(&core, data_dir);
    core.start()
}

/// A core over `data_dir`, not started: with its library folder made and known.
pub fn core(data_dir: &Path) -> Result<Arc<Core>, CoreError> {
    // `/data/data/<pkg>` and `/data/user/0/<pkg>` are the same folder; one spelling keeps
    // the library from being added twice under two names.
    let io = |e: std::io::Error| CoreError::internal(e.to_string());
    std::fs::create_dir_all(data_dir).map_err(io)?;
    let data_dir = data_dir.canonicalize().map_err(io)?;
    let paths = CorePaths::under(&data_dir.join("core"));
    let secrets = Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_secrets(paths, secrets)?;
    // Every write goes through a call, so the reads of one beat can share one load
    core.set_snapshot_cache(true);
    let library = data_dir.join(LIBRARY_DIR);
    std::fs::create_dir_all(&library).map_err(io)?;
    seed(&library);
    let path = library.to_string_lossy().into_owned();
    let sources = match core.call(Call::ListSources)? {
        Reply::Sources { sources } => sources,
        _ => Vec::new(),
    };
    if !sources.iter().any(|s| s.path == path) {
        // A reinstall or a restore can bring the app's files back under a new absolute
        // path. The library's source follows them, as the Slint app's does, so its shows,
        // matches and history stay; a new source would leave them behind on a missing one.
        // Of several left behind, the one holding the most shows (the latest of equals) is
        // the library; the others stay as they are.
        match sources
            .iter()
            .filter(|s| moved_library(Path::new(&s.path), &library))
            .max_by_key(|s| (s.series_count, s.id))
        {
            Some(old) => {
                log(&format!("library moved from {} to {path}", old.path));
                core.call(Call::MoveSource {
                    source: old.id,
                    path,
                })?;
            }
            None => {
                core.call(Call::AddSource { path })?;
            }
        }
    }
    Ok(core)
}

/// `old` is this app's library at a folder it has left: gone from the disk, and named as
/// the library is from the app's own folder down (`files/Anime`), so a folder the app never
/// owned is never taken for it.
fn moved_library(old: &Path, library: &Path) -> bool {
    fn tail(p: &Path) -> Vec<Component<'_>> {
        let mut names = p.components().rev().take(2).collect::<Vec<_>>();
        names.reverse();
        names
    }
    // Case-blind, as the Slint app's is: the iPhone's folder once changed case.
    let same = |a: &[Component<'_>], b: &[Component<'_>]| {
        a.len() == b.len()
            && a.iter().zip(b).all(|(x, y)| {
                x.as_os_str()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&y.as_os_str().to_string_lossy())
            })
    };
    old != library && !old.is_dir() && tail(old).len() == 2 && same(&tail(old), &tail(library))
}

/// A test hook: each line of `/data/local/tmp/anibeam-seed` names a file to create, empty,
/// under the library folder, so a scan and a match can be tried without a download. A line
/// `name < /data/local/tmp/file.mkv` copies that file there instead, for the player.
fn seed(library: &Path) {
    let Ok(list) = std::fs::read_to_string("/data/local/tmp/anibeam-seed") else {
        return;
    };
    for line in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (name, source) = match line.split_once(" < ") {
            Some((name, source)) => (name.trim(), Some(source.trim())),
            None => (line, None),
        };
        // Only a plain relative path stays inside the library
        if !Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            log(&format!("seed refused {name}"));
            continue;
        }
        let path = library.join(name);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let done = match source {
            Some(source) => std::fs::copy(source, &path).is_ok(),
            None => std::fs::write(&path, b"").is_ok(),
        };
        if done {
            log(&format!("seeded {name}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("anibeam-open-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sources(core: &Core) -> Vec<anibeam_core::contract::Source> {
        match core.call(Call::ListSources).unwrap() {
            Reply::Sources { sources } => sources,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_library_follows_the_app_to_a_new_folder() {
        let root = scratch("moved");
        let old = root.join("old/files");
        let first = core(&old).unwrap();
        let before = sources(&first);
        assert_eq!(before.len(), 1);
        drop(first);

        // The app's files come back somewhere else; the old folder is gone.
        let new = root.join("new/files");
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::rename(&old, &new).unwrap();
        let second = core(&new).unwrap();
        let after = sources(&second);
        let library = new.canonicalize().unwrap().join(LIBRARY_DIR);
        let _ = std::fs::remove_dir_all(&root);

        // The same source, moved: nothing deleted, nothing left behind.
        assert_eq!(after.len(), 1, "{after:?}");
        assert_eq!(after[0].id, before[0].id);
        assert_eq!(after[0].path, library.to_string_lossy());
    }

    #[test]
    fn only_a_library_left_behind_is_taken_for_this_one() {
        let new = Path::new("/data/user/0/app/files/Anime");
        assert!(moved_library(Path::new("/data/data/old/files/Anime"), new));
        assert!(!moved_library(new, new));
        assert!(!moved_library(Path::new("/nowhere/Other/Anime"), new));
        // A folder that is still there is a source of its own.
        let here = scratch("here").join("files/Anime");
        std::fs::create_dir_all(&here).unwrap();
        let still_there = moved_library(&here, new);
        let _ = std::fs::remove_dir_all(here.parent().unwrap().parent().unwrap());
        assert!(!still_there);
    }
}
