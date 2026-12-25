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
    /// The shows whose pictures are being fetched, and the ones asked for meanwhile.
    fetching: Mutex<HashMap<u64, HashSet<String>>>,
    /// The ones not asked for again for a while: they could not be fetched, or [`sweep`]
    /// took them, and fetching those at once would push out others in turn, without end.
    failed: Mutex<HashMap<String, Instant>>,
    /// One gate a host, by its number, so one that is away holds up no other.
    gates: Mutex<HashMap<u16, Arc<Semaphore>>>,
}

impl Pictures {
    /// Without the ones that failed or were swept a moment ago.
    fn worth_asking(&self, names: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut failed = recover(&self.failed);
        failed.retain(|_, at| at.elapsed() < AGAIN_AFTER);
        names
            .into_iter()
            .filter(|n| !failed.contains_key(n))
            .collect()
    }

    /// Whether the caller is to fetch `names` itself. With a fetch of the show on its way
    /// they are left for that one.
    fn begin(&self, series: u64, names: &[String]) -> bool {
        let mut fetching = recover(&self.fetching);
        if let Some(meanwhile) = fetching.get_mut(&series) {
            meanwhile.extend(names.iter().cloned());
            return false;
        }
        fetching.insert(series, HashSet::new());
        true
    }

    /// What was asked for since the last batch, or nothing, which ends the fetch.
    fn next(&self, series: u64) -> Option<Vec<String>> {
        let mut fetching = recover(&self.fetching);
        let meanwhile = fetching.get_mut(&series).map(std::mem::take);
        match meanwhile {
            Some(names) if !names.is_empty() => Some(names.into_iter().collect()),
            _ => {
                fetching.remove(&series);
                None
            }
        }
    }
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
pub(crate) fn fetch(host: &Arc<Host>, library: &HostLibrary, series: u64, names: Vec<String>) {
    if !library.own || !library.features.iter().any(|f| f == wire::FEATURE_PICTURES) {
        return;
    }
    let pictures = &host.libraries.pictures;
    let names = pictures.worth_asking(names);
    if names.is_empty() || !pictures.begin(series, &names) {
        return;
    }
    let (owner, index) = (host.clone(), library.index);
    host.services.handle.spawn(async move {
        let pictures = &owner.libraries.pictures;
        let mut batch = Some(names);
        while let Some(names) = batch {
            if fetch_all(&owner, index, names).await {
                let owner = owner.clone();
                let _ = tokio::task::spawn_blocking(move || crate::edits::announce(&owner, series))
                    .await;
            }
            batch = pictures
                .next(series)
                .map(|names| pictures.worth_asking(names));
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
            // Asked for twice, or by another show meanwhile.
            if dir.join(&name).is_file() {
                return true;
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
        let host = host.clone();
        let _ = tokio::task::spawn_blocking(move || {
            sweep(&host.libraries.pictures, &dir, MAX_BYTES, MAX_FILES);
        })
        .await;
    }
    got
}

/// Brings the folder under its limits, and notes what went.
fn sweep(pictures: &Pictures, dir: &Path, max_bytes: u64, max_files: usize) {
    let names = || -> HashSet<String> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    };
    let before = names();
    if anibeam_library::frames::sweep(dir, max_bytes, max_files) == 0 {
        return;
    }
    let after = names();
    let now = Instant::now();
    recover(&pictures.failed).extend(before.difference(&after).map(|n| (n.clone(), now)));
}

async fn one(way: &Way, base: &str, dir: &Path, name: &str) -> Result<(), CoreError> {
    let bytes = way.picture(base, name, PICTURE_MAX).await?;
    // By its bytes alone: the name says a picture whatever came.
    if !crate::server::content_type(Path::new(""), &bytes).starts_with("image/") {
        return Err(CoreError::internal("not a picture"));
    }
    atomic_file::write_async(&dir.join(name), bytes)
        .await
        .map_err(|e| CoreError::internal(format!("picture: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_for_during_a_fetch_is_fetched_after_it() {
        let pictures = Pictures::default();
        let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert!(pictures.begin(1, &names(&["page.jpg"])));
        assert!(!pictures.begin(1, &names(&["graph.jpg"])));
        assert!(
            pictures.begin(2, &names(&["other.jpg"])),
            "a show of its own"
        );
        assert_eq!(pictures.next(1), Some(names(&["graph.jpg"])));
        assert_eq!(pictures.next(1), None);
        assert!(pictures.begin(1, &names(&["page.jpg"])), "it ended");
    }

    #[test]
    fn what_the_sweep_takes_is_not_fetched_again_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<String> = (0..5).map(|n| format!("{n}.jpg")).collect();
        for name in &names {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        let pictures = Pictures::default();
        sweep(&pictures, dir.path(), 1024, 3);
        let (here, gone): (Vec<_>, Vec<_>) = names
            .into_iter()
            .partition(|n| dir.path().join(n).is_file());
        assert_eq!((here.len(), gone.len()), (3, 2));
        assert!(pictures.worth_asking(gone).is_empty());
        assert_eq!(pictures.worth_asking(here.clone()), here);
    }
}
