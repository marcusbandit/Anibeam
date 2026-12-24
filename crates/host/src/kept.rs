//! Each named computer's last read, kept on disk (#1919), so a cold start shows the whole
//! collective library at once, offline too, and the next read asks only for what changed
//! since it.
//!
//! One gzipped JSON file per computer, `<cache>/hosts-kept/<address>.json.gz`, written
//! beside and moved in, so a file read halfway is never taken. It sits apart from the
//! poster folders, whose reads take away every file that is not a poster.

use std::path::{Path, PathBuf};

use anibeam_host_api as wire;
use serde::{Deserialize, Serialize};

/// A kept read bigger than this unpacked is not one.
const KEPT_MAX: usize = 64 * 1024 * 1024;

/// One computer's last read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The id it was read as: a read kept for another computer at the same address
    /// (another key) is not taken.
    pub id: String,
    /// What to name as `since` next time; empty from a computer with only the snapshot.
    #[serde(default)]
    pub rev: String,
    /// Its name and what its hello said it serves.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub features: Vec<String>,
    /// When it answered: Unix seconds.
    #[serde(default)]
    pub read_at: i64,
    /// Its series as last read.
    #[serde(default)]
    pub series: Vec<wire::Series>,
}

/// Where a computer's read is kept.
pub fn path(cache: &str, base: &str) -> PathBuf {
    let name: String = base
        .trim_start_matches("http://")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    dir(cache).join(format!("{name}.json.gz"))
}

pub fn dir(cache: &str) -> PathBuf {
    Path::new(cache).join("hosts-kept")
}

/// The read kept at `path`, when there is a whole one.
pub fn load(path: &Path) -> Option<Kept> {
    let bytes = std::fs::read(path).ok()?;
    let mut out = Vec::new();
    let z = flate2::read::GzDecoder::new(bytes.as_slice());
    std::io::Read::read_to_end(&mut std::io::Read::take(z, KEPT_MAX as u64 + 1), &mut out).ok()?;
    if out.len() > KEPT_MAX {
        return None;
    }
    serde_json::from_slice(&out).ok()
}

/// Keeps a read, replacing the one before.
pub fn save(path: &Path, kept: &Kept) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec(kept).map_err(std::io::Error::other)?;
    // Fast rather than small: it is written on every change and read once a start.
    let mut z = flate2::write::GzEncoder::new(
        Vec::with_capacity(json.len() / 4),
        flate2::Compression::fast(),
    );
    z.write_all(&json)?;
    let bytes = z.finish()?;
    anibeam_foundation::atomic_file::write_private(path, &bytes)?;
    Ok(())
}

/// Takes away the kept read of every computer not in `keep`.
pub fn forget_others(cache: &str, keep: &[PathBuf]) {
    let Ok(entries) = std::fs::read_dir(dir(cache)) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // Kept reads only: a save on its way is a temporary file beside them.
        let read = path.to_string_lossy().ends_with(".json.gz");
        if read && !keep.contains(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_read_comes_back_whole_and_a_broken_one_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().to_string_lossy().into_owned();
        let at = path(&cache, "http://198.51.100.7:8790");
        assert!(at.ends_with("hosts-kept/198-51-100-7-8790.json.gz"));
        assert_eq!(load(&at), None);
        let kept = Kept {
            id: "ab".into(),
            rev: "x.3".into(),
            name: "desk".into(),
            features: vec!["stream".into()],
            read_at: 5,
            series: vec![wire::Series {
                id: 1,
                title: "Lantern Tide".into(),
                ..wire::Series::default()
            }],
        };
        save(&at, &kept).unwrap();
        assert_eq!(load(&at), Some(kept));
        std::fs::write(&at, b"\x1f\x8bnot really").unwrap();
        assert_eq!(load(&at), None);

        let other = path(&cache, "http://desk:8790");
        save(&other, &Kept::default()).unwrap();
        forget_others(&cache, std::slice::from_ref(&at));
        assert!(at.exists() && !other.exists());
    }
}
