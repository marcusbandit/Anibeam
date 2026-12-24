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
    let known = match core.call(Call::ListSources)? {
        Reply::Sources { sources } => sources.iter().any(|s| s.path == path),
        _ => false,
    };
    if !known {
        core.call(Call::AddSource { path })?;
    }
    Ok(core)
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
