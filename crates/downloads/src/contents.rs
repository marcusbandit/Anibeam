//! What a batch holds, read from its `.torrent`: a release title that names
//! no range ("Complete Season", "[Batch]") says nothing about which
//! episodes are inside, so the show view asks for the torrent file and the
//! core counts the episodes in its file list. Only the metadata is read;
//! nothing is added to the client. A magnet link carries no file list and
//! answers with nothing.

use std::collections::BTreeSet;

use anibeam_contract::*;
use anibeam_net::{Http, HttpRequest};

/// The files a `.torrent` lists, path and size; empty when the bytes are
/// not a torrent.
pub fn files_of(bytes: &[u8]) -> Vec<(String, u64)> {
    let Some((root, _)) = parse(bytes, 0, 0) else {
        return Vec::new();
    };
    let Some(info) = root.get(b"info") else {
        return Vec::new();
    };
    let name = info.get(b"name").and_then(Value::text).unwrap_or_default();
    let size = |v: &Value| v.get(b"length").and_then(Value::int).unwrap_or(0).max(0) as u64;
    match info.get(b"files").and_then(Value::list) {
        Some(files) => files
            .iter()
            .filter_map(|f| {
                let parts = f.get(b"path").and_then(Value::list)?;
                let path: Vec<String> = parts.iter().filter_map(Value::text).collect();
                Some((format!("{name}/{}", path.join("/")), size(f)))
            })
            .collect(),
        None if name.is_empty() => Vec::new(),
        None => vec![(name, size(info))],
    }
}

/// The largest `.torrent` read; past this the link is not a torrent file.
const MAX_TORRENT: usize = 16 * 1024 * 1024;

/// What a `.torrent` file list reveals about a batch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inspection {
    pub episodes: Vec<u32>,
    pub files: u64,
    pub videos: u64,
    pub folders: Vec<String>,
    pub extras: Vec<String>,
}

/// Strips a leading `[group]` bracket and trailing `[tag]` groups from a subfolder name.
fn clean_folder(name: &str) -> String {
    let mut s = name.trim();
    if let Some(rest) = s.strip_prefix('[')
        && let Some((_, after)) = rest.split_once(']')
    {
        s = after.trim();
    }
    while let Some(trimmed) = s.strip_suffix(']') {
        let Some(open) = trimmed.rfind('[') else {
            break;
        };
        s = trimmed[..open].trim_end();
    }
    s.to_string()
}

/// Summarises a `.torrent`'s file list into episodes, video count, cleaned top-level video
/// folders, and extra-content tokens (`ova`, `ovas`, `specials`, `movie`, `movies`, `extras`).
pub fn summarize(files: &[(String, u64)]) -> Inspection {
    let mut episodes = BTreeSet::new();
    let mut folders = BTreeSet::new();
    let mut has_ova = false;
    let mut has_ovas = false;
    let mut has_specials = false;
    let mut has_movie = false;
    let mut has_movies = false;
    let mut has_extras = false;
    let mut videos: u64 = 0;

    let mut absorb = |text: &str| {
        for tag in super::facts::extra_markers(text) {
            match tag.as_str() {
                "ovas" => has_ovas = true,
                "ova" => has_ova = true,
                "specials" => has_specials = true,
                "movies" => has_movies = true,
                "movie" => has_movie = true,
                "extras" => has_extras = true,
                _ => {}
            }
        }
    };

    for (path, _) in files {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let Some(&base) = segs.last() else {
            continue;
        };
        if !anibeam_foundation::names::is_video(base) {
            continue;
        }
        videos += 1;
        let facts = super::facts::read_name(base);
        if let Some(n) = facts
            .episode
            .filter(|n| n.is_finite() && *n >= 1.0 && n.fract() == 0.0)
        {
            episodes.insert(n as u32);
        }
        // Inspect subfolders inside the torrent root (skip segs[0], which is info.name)
        if segs.len() >= 3 {
            let sub = segs[1];
            let cleaned = clean_folder(sub);
            if !cleaned.is_empty() {
                folders.insert(cleaned);
            }
            for &dir in &segs[1..segs.len() - 1] {
                if dir.eq_ignore_ascii_case("nc") {
                    absorb("extras");
                }
                absorb(&clean_folder(dir));
            }
        }
        if facts.episode.is_none() {
            let clean_base = clean_folder(base);
            absorb(&clean_base);
        }
    }

    let mut extras = Vec::new();
    if has_ovas {
        extras.push("ovas".to_string());
    } else if has_ova {
        extras.push("ova".to_string());
    }
    if has_specials {
        extras.push("specials".to_string());
    }
    if has_movies {
        extras.push("movies".to_string());
    } else if has_movie {
        extras.push("movie".to_string());
    }
    if has_extras {
        extras.push("extras".to_string());
    }

    Inspection {
        episodes: episodes.into_iter().collect(),
        files: files.len() as u64,
        videos,
        folders: folders.into_iter().take(12).collect(),
        extras,
    }
}

/// The whole episode numbers among the video files, each read as a release
/// title is.
pub fn episodes_of(files: &[(String, u64)]) -> Vec<u32> {
    summarize(files).episodes
}

/// Fetches the torrent file behind `link` and summarises its contents. A link
/// that is not http(s), a magnet among them, answers with an empty summary.
pub async fn inspect(http: &dyn Http, link: &str) -> Result<Inspection, CoreError> {
    if !(link.starts_with("http://") || link.starts_with("https://")) {
        return Ok(Inspection::default());
    }
    let r = http
        .send(HttpRequest::get(link).timeout(std::time::Duration::from_secs(20)))
        .await
        .map_err(|e| {
            CoreError::service(
                "torrent",
                "unreachable",
                anibeam_contract::i18n::tr(
                    "core-downloads-torrent-file-no-answer",
                    &[("message", e.message.into())],
                ),
            )
        })?;
    if r.status >= 400 {
        return Err(CoreError::service(
            "torrent",
            format!("http_{}", r.status),
            anibeam_contract::i18n::tr(
                "core-downloads-torrent-file-answered",
                &[("status", r.status.to_string().into())],
            ),
        ));
    }
    // A torrent file is metadata: a few hundred kilobytes for even a long batch
    if r.body.len() > MAX_TORRENT {
        return Ok(Inspection::default());
    }
    let files = files_of(&r.body);
    Ok(summarize(&files))
}

// A bencode reader, just enough for a torrent's info dictionary ----------

#[derive(Debug)]
enum Value {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<Value>),
    Dict(Vec<(Vec<u8>, Value)>),
}

impl Value {
    fn get(&self, key: &[u8]) -> Option<&Value> {
        match self {
            Value::Dict(d) => d.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn list(&self) -> Option<&Vec<Value>> {
        match self {
            Value::List(l) => Some(l),
            _ => None,
        }
    }
    fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    fn text(&self) -> Option<String> {
        match self {
            Value::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
            _ => None,
        }
    }
}

/// How deep lists and dictionaries may nest. A torrent's info dictionary
/// needs four; anything past this is refused rather than recursed into.
const MAX_DEPTH: usize = 32;

/// One value from `at`, and where the next one starts. Nesting is capped at
/// `MAX_DEPTH`, so a hostile file is refused instead of running the stack out.
fn parse(b: &[u8], at: usize, depth: usize) -> Option<(Value, usize)> {
    if depth > MAX_DEPTH {
        return None;
    }
    match *b.get(at)? {
        b'i' => {
            let end = at + 1 + b[at + 1..].iter().position(|c| *c == b'e')?;
            let n = std::str::from_utf8(&b[at + 1..end]).ok()?.parse().ok()?;
            Some((Value::Int(n), end + 1))
        }
        b'l' => {
            let mut out = Vec::new();
            let mut i = at + 1;
            while *b.get(i)? != b'e' {
                let (v, next) = parse(b, i, depth + 1)?;
                out.push(v);
                i = next;
            }
            Some((Value::List(out), i + 1))
        }
        b'd' => {
            let mut out = Vec::new();
            let mut i = at + 1;
            while *b.get(i)? != b'e' {
                let (k, next) = parse(b, i, depth + 1)?;
                let Value::Bytes(k) = k else { return None };
                let (v, after) = parse(b, next, depth + 1)?;
                out.push((k, v));
                i = after;
            }
            Some((Value::Dict(out), i + 1))
        }
        b'0'..=b'9' => {
            let colon = at + b[at..].iter().position(|c| *c == b':')?;
            let len: usize = std::str::from_utf8(&b[at..colon]).ok()?.parse().ok()?;
            let start = colon + 1;
            let end = start.checked_add(len)?;
            Some((Value::Bytes(b.get(start..end)?.to_vec()), end))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bstr(s: &str) -> String {
        format!("{}:{s}", s.len())
    }

    fn torrent(name: &str, files: &[&str]) -> Vec<u8> {
        let list: String = files
            .iter()
            .map(|f| format!("d6:lengthi100e4:pathl{}ee", bstr(f)))
            .collect();
        format!(
            "d8:announce{}4:infod5:filesl{list}e4:name{}12:piece lengthi16384eee",
            bstr("http://t"),
            bstr(name)
        )
        .into_bytes()
    }

    #[test]
    fn a_batch_without_a_range_counts_its_episode_files() {
        let t = torrent(
            "[Group] Show (Complete Season) [1080p]",
            &[
                "[Group] Show - 01 [1080p].mkv",
                "[Group] Show - 02 [1080p].mkv",
                "[Group] Show - 03 [1080p].mkv",
                "[Group] Show - 05 [1080p].mkv",
                "Extras/NCOP.mkv",
                "readme.txt",
            ],
        );
        let files = files_of(&t);
        assert_eq!(files.len(), 6);
        assert_eq!(episodes_of(&files), vec![1, 2, 3, 5]);
        let summary = summarize(&files);
        assert_eq!(summary.files, 6);
        assert_eq!(summary.videos, 5);
        assert_eq!(summary.extras, vec!["extras"]);
    }

    #[test]
    fn a_complete_collection_reports_video_count_folders_and_extras() {
        fn multi(name: &str, paths: &[&[&str]]) -> Vec<u8> {
            let list: String = paths
                .iter()
                .map(|parts| {
                    let p: String = parts.iter().map(|s| bstr(s)).collect();
                    format!("d6:lengthi100e4:pathl{p}ee")
                })
                .collect();
            format!(
                "d8:announce{}4:infod5:filesl{list}e4:name{}12:piece lengthi16384eee",
                bstr("http://t"),
                bstr(name)
            )
            .into_bytes()
        }
        let t = multi(
            "[Group] Example Show Complete Collection",
            &[
                &[
                    "[Group] Example Show [BD 1080p]",
                    "[Group] Example Show - 01.mkv",
                ],
                &[
                    "[Group] Example Show [BD 1080p]",
                    "[Group] Example Show - 02.mkv",
                ],
                &[
                    "[Group] Example Show 0 [BD 1080p]",
                    "[Group] Example Show 0 - 01.mkv",
                ],
                &[
                    "[Group] Example Show - Movie [BD 1080p]",
                    "[Group] Example Show - Movie.mkv",
                ],
                &["[Group] Example Show [BD 1080p]", "Specials", "SP01.mkv"],
                &["[Group] Example Show [BD 1080p]", "NC", "OP.mkv"],
                &["Fonts", "font.ttf"],
                &["readme.txt"],
            ],
        );
        let summary = summarize(&files_of(&t));
        assert_eq!(summary.files, 8);
        assert_eq!(summary.videos, 6);
        assert_eq!(summary.episodes, vec![1, 2]);
        assert_eq!(
            summary.folders,
            vec!["Example Show", "Example Show - Movie", "Example Show 0",]
        );
        assert_eq!(summary.extras, vec!["specials", "movie", "extras"]);
    }

    #[test]
    fn episode_titles_with_special_or_movie_do_not_trigger_false_extras() {
        let t = torrent(
            "[Group] Example Show [1080p]",
            &[
                "[Group] Example Show - 01 - First Day [1080p].mkv",
                "[Group] Example Show - 05 - A Special Day [1080p].mkv",
                "[Group] Example Show - 09 - Movie Night [1080p].mkv",
                "[Group] Example Show - 12 - Extra Credit [1080p].mkv",
            ],
        );
        let summary = summarize(&files_of(&t));
        assert_eq!(summary.episodes, vec![1, 5, 9, 12]);
        assert_eq!(summary.videos, 4);
        assert!(summary.extras.is_empty(), "got {:?}", summary.extras);

        // Non-episode files and extra subfolders still register as extras.
        let with_ova = torrent(
            "[Group] Example Show + OVA [1080p]",
            &[
                "[Group] Example Show - 05 - A Special Day [1080p].mkv",
                "[Group] Example Show - OVA [1080p].mkv",
            ],
        );
        let summary = summarize(&files_of(&with_ova));
        assert_eq!(summary.episodes, vec![5]);
        assert_eq!(summary.videos, 2);
        assert_eq!(summary.extras, vec!["ova"]);
    }

    #[test]
    fn three_digit_episodes_and_a_single_file() {
        let t = torrent(
            "Naruto",
            &["Naruto - 001.mkv", "Naruto - 219.mkv", "Naruto - 220.mkv"],
        );
        assert_eq!(episodes_of(&files_of(&t)), vec![1, 219, 220]);
        let single = format!(
            "d4:infod6:lengthi5e4:name{}ee",
            bstr("[G] Film - 07 [720p].mkv")
        )
        .into_bytes();
        assert_eq!(
            files_of(&single),
            vec![("[G] Film - 07 [720p].mkv".to_string(), 5)]
        );
    }

    #[test]
    fn not_a_torrent_is_no_files() {
        assert!(files_of(b"<html>nope</html>").is_empty());
        assert!(files_of(b"d4:infod5:filesl").is_empty());
        assert!(files_of(b"99999999999999999999:x").is_empty());
        let deep = "l".repeat(500_000).into_bytes();
        assert!(
            files_of(&deep).is_empty(),
            "deep nesting is refused, not recursed"
        );
    }
}
