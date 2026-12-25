//! The pictures of a show another of the owner's devices holds (#2008). A host's page names
//! its backdrop, logo, stills and frames as files on its own disk. Each is named for what it
//! is of, so the name alone asks the host for it ([`wire::picture_path`]) and names the copy
//! kept here, under `<cache>/host-pictures`. A page is answered with the copies already here,
//! and the rest are fetched behind it.
//!
//! Home asks for what it draws of a show alone; the show's own page asks for all of it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_foundation::atomic_file;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use anibeam_library::overlay::HostLibrary;
use tokio::sync::Semaphore;

use crate::Host;
use crate::libraries::Way;

/// How long one picture may take.
const PICTURE_FOR: Duration = Duration::from_secs(30);
/// A picture bigger than this is not fetched.
const PICTURE_MAX: usize = 8 * 1024 * 1024;
/// Pictures fetched from one host at a time, over every show.
const AT_ONCE: usize = 4;
/// A picture that could not be fetched is asked for again only after this long.
const AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);
/// A picture that took this long to fail says its host is away: the rest are not tried.
const AWAY_AFTER: Duration = Duration::from_secs(10);
/// The most the folder holds; past it the least recently used go.
const MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILES: usize = 4_000;

/// What is on its way, and what did not come.
#[derive(Default)]
pub struct Pictures {
    /// The shows whose pictures are being fetched, and whether more were asked for
    /// meanwhile.
    fetching: Mutex<HashMap<u64, bool>>,
    failed: Mutex<HashMap<String, Instant>>,
    /// One gate a host, by its number, so one that is away holds up no other.
    gates: Mutex<HashMap<u16, Arc<Semaphore>>>,
}

/// Finds the copies here of the pictures a host names, and notes the ones not here yet.
pub(crate) struct Finder {
    dir: PathBuf,
    missing: RefCell<HashSet<String>>,
}

impl Finder {
    pub(crate) fn new(host: &Host) -> Self {
        Self {
            dir: host.services.paths.host_pictures_dir(),
            missing: RefCell::default(),
        }
    }

    /// The copy of the picture the host has at `path`, if it is here.
    pub(crate) fn find(&self, path: &str) -> Option<String> {
        let name = wire::picture_name(path)?;
        let here = self.dir.join(name);
        if here.is_file() {
            return Some(here.to_string_lossy().into_owned());
        }
        self.missing.borrow_mut().insert(name.to_string());
        None
    }

    /// The pictures not here yet; with `only`, those among them.
    pub(crate) fn missing(self, only: Option<&HashSet<String>>) -> Vec<String> {
        self.missing
            .into_inner()
            .into_iter()
            .filter(|name| only.is_none_or(|o| o.contains(name)))
            .collect()
    }
}

/// The pictures Home draws of a show, by name: its backdrop, its logo, and the still or
/// frame of an episode Continue may stand on. `detail` is the host's own.
pub(crate) fn on_home(detail: &SeriesDetail) -> HashSet<String> {
    let episodes = detail
        .episodes
        .iter()
        .filter(|e| e.next_up || e.stopped_short)
        .flat_map(|e| [&e.still, &e.frame]);
    [&detail.backdrop, &detail.logo]
        .into_iter()
        .chain(episodes)
        .flatten()
        .filter_map(|p| wire::picture_name(p))
        .map(str::to_string)
        .collect()
}

/// Fetches pictures of `series` from the host that holds it, on a worker, then says the
/// show changed. Nothing from a host that hands none out.
pub(crate) fn fetch(host: &Arc<Host>, library: &HostLibrary, series: u64, mut names: Vec<String>) {
    if !library.own || !library.features.iter().any(|f| f == wire::FEATURE_PICTURES) {
        return;
    }
    let pictures = &host.libraries.pictures;
    {
        let mut failed = recover(&pictures.failed);
        failed.retain(|_, at| at.elapsed() < AGAIN_AFTER);
        names.retain(|n| !failed.contains_key(n));
    }
    if names.is_empty() {
        return;
    }
    {
        let mut fetching = recover(&pictures.fetching);
        if let Some(more) = fetching.get_mut(&series) {
            *more = true;
            return;
        }
        fetching.insert(series, false);
    }
    let (owner, index) = (host.clone(), library.index);
    host.services.handle.spawn(async move {
        let got = fetch_all(&owner, index, names).await;
        let more = recover(&owner.libraries.pictures.fetching)
            .remove(&series)
            .unwrap_or(false);
        // The page reads itself again, and what it asked for meanwhile is asked for then.
        if got || more {
            let _ =
                tokio::task::spawn_blocking(move || crate::edits::announce(&owner, series)).await;
        }
    });
}

/// Whether any of them came.
async fn fetch_all(host: &Arc<Host>, index: u16, names: Vec<String>) -> bool {
    let Some(base) = host.libraries.base(index) else {
        return false;
    };
    let Ok(way) = Way::to(&host.libraries, &base, || {
        anibeam_net::lan_client(PICTURE_FOR)
    }) else {
        return false;
    };
    let dir = host.services.paths.host_pictures_dir();
    let gate = recover(&host.libraries.pictures.gates)
        .entry(index)
        .or_insert_with(|| Arc::new(Semaphore::new(AT_ONCE)))
        .clone();
    let away = Arc::new(AtomicBool::new(false));
    let mut set = tokio::task::JoinSet::new();
    for name in names {
        let (host, way, base, dir) = (host.clone(), way.clone(), base.clone(), dir.clone());
        let (gate, away) = (gate.clone(), away.clone());
        set.spawn(async move {
            let Ok(_permit) = gate.acquire().await else {
                return false;
            };
            if away.load(Ordering::Relaxed) {
                return false;
            }
            let began = Instant::now();
            match one(&way, &base, &dir, &name).await {
                Ok(()) => true,
                Err(e) => {
                    tracing::debug!("a picture from {base}: {e}");
                    if began.elapsed() >= AWAY_AFTER {
                        away.store(true, Ordering::Relaxed);
                    }
                    recover(&host.libraries.pictures.failed).insert(name, Instant::now());
                    false
                }
            }
        });
    }
    let mut got = false;
    while let Some(done) = set.join_next().await {
        got |= done.unwrap_or(false);
    }
    if got {
        let _ = tokio::task::spawn_blocking(move || {
            anibeam_library::frames::sweep(&dir, MAX_BYTES, MAX_FILES)
        })
        .await;
    }
    got
}

async fn one(way: &Way, base: &str, dir: &Path, name: &str) -> Result<(), CoreError> {
    let bytes = way.picture(base, name, PICTURE_MAX).await?;
    if !crate::server::content_type(Path::new(name), &bytes).starts_with("image/")
        || bytes.is_empty()
    {
        return Err(CoreError::internal("not a picture"));
    }
    atomic_file::write_async(&dir.join(name), bytes)
        .await
        .map_err(|e| CoreError::internal(format!("picture: {e}")))
}
