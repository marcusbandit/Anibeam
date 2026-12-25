//! The series pages of a computer's series, on the device that reads it (#1919): asked for
//! when a page opens, kept on disk so the next open is full with the computer away, and
//! laid over the page the snapshot makes (`library::overlay::lay_page`).
//!
//! A page is asked for with the tag of the one kept, so an unchanged one costs an empty
//! answer. The art comes with a new page; an episode's still only when a shell asks for
//! the rows on screen ([`want_stills`]). Both are sized as posters are. The pages kept
//! and the images are each held under a bound, the oldest going first.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anibeam_contract::*;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use anibeam_library::overlay::{self, HostPage};

use crate::Host;
use crate::libraries::{READ_FOR, Way};

/// A page is asked for again no sooner than this after the last ask.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// The most a page's body may be, packed and unpacked.
const PAGE_MAX: usize = 1024 * 1024;
const PAGE_UNPACKED_MAX: usize = 16 * 1024 * 1024;
/// The most one image may be.
const IMAGE_MAX: usize = 1024 * 1024;
/// Images on their way at once.
const IMAGES_AT_ONCE: usize = 4;
/// The pages kept on disk, across every computer.
const PAGES_KEPT: usize = 400;
/// The pages held in memory.
const PAGES_HELD: usize = 64;
/// The bytes the images take, across every computer.
const IMAGES_MAX_BYTES: u64 = 192 * 1024 * 1024;

/// Pixels across, by what an image is for: a phone's widest, at about 3x.
const WIDE: u32 = 720;
const LOGO: u32 = 480;
const POSTER: u32 = 360;
const STILL: u32 = 360;
const FACE: u32 = 240;

/// What this core holds of the pages.
#[derive(Default)]
pub struct Pages {
    /// The pages read or loaded, by remote series id.
    held: Mutex<HashMap<u64, Arc<wire::SeriesPage>>>,
    /// When each page was last asked for, by remote series id.
    asked: Mutex<HashMap<u64, Instant>>,
    /// The image files on their way.
    coming: Mutex<HashSet<PathBuf>>,
}

/// The folder a computer's pages, or its images, are kept in: one per address.
fn folder(cache: &str, kind: &str, base: &str) -> PathBuf {
    let name: String = base
        .trim_start_matches("http://")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Path::new(cache).join(kind).join(name)
}

/// Where the page of a computer's series `id` (its own id) is kept.
pub fn page_file(cache: &str, base: &str, id: u64) -> PathBuf {
    folder(cache, "hosts-pages", base).join(format!("{id}.json.gz"))
}

fn image_dir(cache: &str, base: &str) -> PathBuf {
    folder(cache, "hosts-images", base)
}

/// The images already here in one computer's folder, by tag: `<tag>.<ext>`.
fn images_here(dir: &Path) -> HashMap<String, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (tag, ext) = name.split_once('.')?;
            (ext != "part" && wire::is_tag(tag))
                .then(|| (tag.to_string(), e.path().to_string_lossy().into_owned()))
        })
        .collect()
}

/// The page kept of a computer's series, by remote id, with the images of it already
/// here. Read from disk the first time.
pub fn page(host: &Host, id: u64) -> Option<HostPage> {
    let (index, sid) = overlay::split(id)?;
    let base = host.libraries.base(index)?;
    let cache = &host.services.paths.cache_dir;
    let pages = &host.libraries.pages;
    let held = recover(&pages.held).get(&id).cloned();
    let page = match held {
        Some(page) => page,
        None => {
            let bytes = std::fs::read(page_file(cache, &base, sid)).ok()?;
            let page = Arc::new(crate::series::decode(&bytes, PAGE_UNPACKED_MAX)?);
            hold(pages, id, page.clone());
            page
        }
    };
    let here = images_here(&image_dir(cache, &base));
    let images = page
        .images()
        .filter_map(|tag| Some((tag.to_string(), here.get(tag)?.clone())))
        .collect();
    Some(HostPage { page, images })
}

fn hold(pages: &Pages, id: u64, page: Arc<wire::SeriesPage>) {
    let mut held = recover(&pages.held);
    if held.len() >= PAGES_HELD && !held.contains_key(&id) {
        held.clear();
    }
    held.insert(id, page);
}

/// Asks the computer for its page of a series, by remote id, unless it serves none or it
/// was asked for a moment ago. A page that changed is kept, its art comes after it, and
/// the series' card says so; an unchanged one costs an empty answer.
pub fn want(host: &Arc<Host>, id: u64) {
    let Some((index, sid)) = overlay::split(id) else {
        return;
    };
    let serves = host
        .libraries
        .libraries()
        .iter()
        .any(|l| l.index == index && l.features.iter().any(|f| f == wire::FEATURE_SERIES));
    let Some(base) = host.libraries.base(index).filter(|_| serves) else {
        return;
    };
    {
        let mut asked = recover(&host.libraries.pages.asked);
        if asked
            .get(&id)
            .is_some_and(|at| at.elapsed() < ASK_AGAIN_AFTER)
        {
            return;
        }
        asked.insert(id, Instant::now());
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        let changed = match read(&host, &base, id, sid).await {
            Ok(changed) => changed,
            Err(e) => {
                tracing::debug!("host pages: series {sid} from {base}: {e}");
                false
            }
        };
        let kept = page_blocking(&host, id).await;
        let mut came = 0;
        if let Some(kept) = kept {
            // Opened now: what the trim takes first is what was opened longest ago
            let mut used: Vec<PathBuf> = kept.images.values().map(PathBuf::from).collect();
            used.push(page_file(&host.services.paths.cache_dir, &base, sid));
            let _ = tokio::task::spawn_blocking(move || touch(&used)).await;
            let art = art(&kept.page)
                .filter(|(tag, _)| !kept.images.contains_key(tag))
                .collect();
            came = fetch(&host, &base, sid, art).await;
        }
        if changed || came > 0 {
            let _ = tokio::task::spawn_blocking(move || announce(&host, id)).await;
        }
    });
}

/// The art of a page, at the width each is drawn: everything but the stills.
fn art(page: &wire::SeriesPage) -> impl Iterator<Item = (String, u32)> + '_ {
    let wide = [
        (&page.banner, WIDE),
        (&page.backdrop, WIDE),
        (&page.logo, LOGO),
    ]
    .into_iter()
    .filter_map(|(t, w)| Some((t.clone()?, w)));
    let faces = page
        .characters
        .iter()
        .filter_map(|c| Some((c.image.clone()?, FACE)));
    let posters = page
        .related
        .iter()
        .filter(|r| !r.current)
        .filter_map(|r| r.poster.clone())
        .chain(page.recommended.iter().filter_map(|r| r.poster.clone()))
        .map(|t| (t, POSTER));
    wide.chain(faces).chain(posters)
}

async fn page_blocking(host: &Arc<Host>, id: u64) -> Option<HostPage> {
    let host = host.clone();
    tokio::task::spawn_blocking(move || page(&host, id))
        .await
        .ok()
        .flatten()
}

/// Reads the page, naming the tag of the one kept; whether a new one came and was kept.
async fn read(host: &Arc<Host>, base: &str, id: u64, sid: u64) -> Result<bool, CoreError> {
    let have = page_blocking(host, id)
        .await
        .map(|p| p.page.tag.clone())
        .filter(|t| wire::is_tag(t));
    let way = Way::to(&host.libraries, base, || anibeam_net::lan_client(READ_FOR))?;
    let (body, _) = way
        .get(base, &wire::series_path(sid, have.as_deref()), PAGE_MAX)
        .await?;
    if body.is_empty() {
        return Ok(false);
    }
    let page = crate::series::decode(&body, PAGE_UNPACKED_MAX)
        .ok_or_else(|| CoreError::internal("the page does not read"))?;
    if have.as_deref() == Some(page.tag.as_str()) {
        return Ok(false);
    }
    let path = page_file(&host.services.paths.cache_dir, base, sid);
    let (keep, cache) = (page.clone(), host.services.paths.cache_dir.clone());
    let saved = tokio::task::spawn_blocking(move || {
        let (bytes, _) = crate::series::encode(&keep)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| CoreError::internal(e.to_string()))?;
        }
        anibeam_foundation::atomic_file::write_private(&path, &bytes)
            .map_err(|e| CoreError::internal(e.to_string()))?;
        trim(
            &Path::new(&cache).join("hosts-pages"),
            Bound::Files(PAGES_KEPT),
        );
        Ok::<_, CoreError>(())
    })
    .await
    .map_err(|e| CoreError::internal(format!("page save: {e}")))?;
    if let Err(e) = saved {
        tracing::debug!("host pages: series {sid} not kept: {e}");
    }
    hold(&host.libraries.pages, id, Arc::new(page));
    Ok(true)
}

/// Fetches the stills of the episodes a shell shows, by the remote ids of their files,
/// where the kept page names one not here yet; the series' card says so once they came.
pub fn want_stills(host: &Arc<Host>, id: u64, files: &[u64]) {
    let Some((index, sid)) = overlay::split(id) else {
        return;
    };
    let Some(base) = host.libraries.base(index) else {
        return;
    };
    let Some(kept) = page(host, id) else {
        return;
    };
    let libraries = host.libraries.libraries();
    let Some(series) = libraries
        .iter()
        .find(|l| l.index == index)
        .and_then(|l| l.series(sid))
    else {
        return;
    };
    // Each file's season and number, by the host's own file id
    let wanted: HashSet<u64> = files
        .iter()
        .filter_map(|f| overlay::split(*f))
        .filter(|(i, _)| *i == index)
        .map(|(_, f)| f)
        .collect();
    let slots: HashSet<(u32, u64)> = series
        .episodes
        .iter()
        .filter(|e| {
            e.file.is_some_and(|f| wanted.contains(&f))
                || e.versions.iter().any(|v| wanted.contains(&v.file))
        })
        .map(|e| (e.season.unwrap_or(1), e.number.to_bits()))
        .collect();
    let stills: Vec<(String, u32)> = kept
        .page
        .episodes
        .iter()
        .filter(|e| slots.contains(&(e.season.unwrap_or(1), e.number.to_bits())))
        .filter_map(|e| e.still.clone())
        .filter(|t| !kept.images.contains_key(t))
        .map(|t| (t, STILL))
        .collect();
    if stills.is_empty() {
        return;
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        if fetch(&host, &base, sid, stills).await > 0 {
            let _ = tokio::task::spawn_blocking(move || announce(&host, id)).await;
        }
    });
}

/// Fetches images of one page into its computer's folder, a few at a time; how many came.
async fn fetch(host: &Arc<Host>, base: &str, sid: u64, want: Vec<(String, u32)>) -> usize {
    if want.is_empty() {
        return 0;
    }
    let Ok(way) = Way::to(&host.libraries, base, || anibeam_net::lan_client(READ_FOR)) else {
        return 0;
    };
    let dir = image_dir(&host.services.paths.cache_dir, base);
    if tokio::fs::create_dir_all(&dir).await.is_err() {
        return 0;
    }
    let gate = Arc::new(tokio::sync::Semaphore::new(IMAGES_AT_ONCE));
    let mut set = tokio::task::JoinSet::new();
    for (tag, width) in want {
        // The tag names a file here, so one that is not a plain tag is never asked for
        if !wire::is_tag(&tag) {
            continue;
        }
        let part = dir.join(format!("{tag}.part"));
        // Asked for already, by this page or another naming the same image
        if !recover(&host.libraries.pages.coming).insert(part.clone()) {
            continue;
        }
        let Ok(permit) = gate.clone().acquire_owned().await else {
            break;
        };
        let (way, base, dir, host) = (way.clone(), base.to_string(), dir.clone(), host.clone());
        set.spawn(async move {
            let _permit = permit;
            let path = wire::series_image_path(sid, &tag, width);
            let got = match way.get(&base, &path, IMAGE_MAX).await {
                Ok((bytes, kind)) if !bytes.is_empty() => {
                    let kind = kind.unwrap_or_else(|| {
                        crate::server::content_type(Path::new(""), &bytes).to_string()
                    });
                    let ext = match kind.as_str() {
                        k if k.contains("png") => "png",
                        k if k.contains("webp") => "webp",
                        _ => "jpg",
                    };
                    // Written beside and moved in, so an image read halfway is never shown
                    tokio::fs::write(&part, &bytes).await.is_ok()
                        && tokio::fs::rename(&part, dir.join(format!("{tag}.{ext}")))
                            .await
                            .is_ok()
                }
                Ok(_) => false,
                Err(e) => {
                    tracing::debug!("host pages: an image from {base}: {e}");
                    false
                }
            };
            recover(&host.libraries.pages.coming).remove(&part);
            got
        });
    }
    let mut came = 0;
    while let Some(done) = set.join_next().await {
        came += usize::from(done.unwrap_or(false));
    }
    if came > 0 {
        let root = Path::new(&host.services.paths.cache_dir).join("hosts-images");
        let _ =
            tokio::task::spawn_blocking(move || trim(&root, Bound::Bytes(IMAGES_MAX_BYTES))).await;
    }
    came
}

/// Marks files as used now, for [`trim`].
fn touch(paths: &[PathBuf]) {
    let now = SystemTime::now();
    for path in paths {
        if let Ok(file) = std::fs::File::options().write(true).open(path) {
            let _ = file.set_modified(now);
        }
    }
}

enum Bound {
    Files(usize),
    Bytes(u64),
}

/// Takes the files under `root`, one folder down, used longest ago away until what is left
/// fits.
fn trim(root: &Path, bound: Bound) {
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let Ok(folders) = std::fs::read_dir(root) else {
        return;
    };
    for folder in folders.flatten() {
        let Ok(entries) = std::fs::read_dir(folder.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_file() {
                let at = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                files.push((at, meta.len(), entry.path()));
            }
        }
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut bytes = 0u64;
    for (i, (_, len, path)) in files.into_iter().enumerate() {
        bytes += len;
        let over = match bound {
            Bound::Files(most) => i >= most,
            Bound::Bytes(most) => bytes > most,
        };
        if over {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The franchise of a computer's series, by remote id, from the page kept of it.
pub fn graph(host: &Host, id: u64) -> Result<Reply, CoreError> {
    let libraries = host.libraries.libraries();
    let layout = page(host, id).and_then(|kept| overlay::host_graph(&libraries, id, &kept));
    Ok(Reply::Graph { layout })
}

/// Tells the shells a computer's series has more to show now.
fn announce(host: &Arc<Host>, id: u64) {
    let Ok(cards) = anibeam_library::reads::all_cards(&host.library) else {
        return;
    };
    let series: Vec<SeriesCard> = cards.into_iter().filter(|c| c.id == id).collect();
    if !series.is_empty() {
        host.services.bus.debug(
            Stage::Library,
            "a computer's series page came",
            EventBody::SeriesChanged { series },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_files_go_first_past_the_bound() {
        let root = std::env::temp_dir().join(format!("anibeam-pages-trim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("desk-8790");
        std::fs::create_dir_all(&dir).unwrap();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let path = dir.join(name);
            std::fs::write(&path, [0u8; 10]).unwrap();
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 + i as u64);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        trim(&root, Bound::Bytes(20));
        assert!(!dir.join("a").exists() && dir.join("b").exists() && dir.join("c").exists());
        trim(&root, Bound::Files(1));
        assert!(!dir.join("b").exists() && dir.join("c").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
