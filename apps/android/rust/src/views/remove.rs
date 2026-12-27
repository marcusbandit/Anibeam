//! What Delete episodes on a show's menu takes off this phone, read before anything goes so
//! the sheet can say it: how many episodes, how much space and from which folder.
//!
//! Only whole episodes this phone holds are offered: one a torrent is still writing stays
//! with its download, and one only a computer holds is the computer's (#1778).

use std::collections::HashSet;
use std::path::Path;

use anibeam_core::{Call, Core, CoreError, Episode, Holder, Reply, SeriesKind, Source};
use serde::{Deserialize, Serialize};

fn no(b: &bool) -> bool {
    !b
}

#[derive(Debug, Deserialize)]
pub struct Ask {
    pub series: u64,
}

#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub title: String,
    #[serde(skip_serializing_if = "no")]
    pub film: bool,
    /// The files `DeleteEpisodes` is given.
    pub files: Vec<u64>,
    /// Different episodes among them: two releases of one episode are one.
    pub episodes: u32,
    pub bytes: u64,
    /// The show's folder, from the library folder's own name down.
    pub folder: String,
}

pub fn plan(core: &Core, ask: Ask) -> Result<Plan, CoreError> {
    let detail = match core.call(Call::GetSeries { series: ask.series })? {
        Reply::SeriesDetail { detail } => detail,
        _ => return Err(CoreError::internal("GetSeries answered something else")),
    };
    let sources = match core.call(Call::ListSources)? {
        Reply::Sources { sources } => sources,
        _ => Vec::new(),
    };
    let film = detail.card.kind == SeriesKind::Movie;
    let mut plan = shape(&detail.episodes, film);
    plan.title = detail.card.title.clone();
    plan.folder = folder(&detail.card.path, &sources);
    Ok(plan)
}

/// The files, episodes and bytes of `episodes` that can go.
fn shape(episodes: &[Episode], film: bool) -> Plan {
    let mut plan = Plan {
        film,
        ..Plan::default()
    };
    let mut seen = HashSet::new();
    for e in episodes.iter().filter(|e| deletable(e)) {
        plan.files.push(e.file);
        plan.bytes += e.size;
        if seen.insert((e.season, e.number.to_bits())) {
            plan.episodes += 1;
        }
    }
    // A film is one film, whatever number its files read as
    if film {
        plan.episodes = plan.episodes.min(1);
    }
    plan
}

fn deletable(e: &Episode) -> bool {
    let here = e.places.is_empty() || e.places.iter().any(|p| p.holder == Holder::Here);
    e.downloading.is_none() && here && !e.path.is_empty()
}

/// `path` from the name of the library folder holding it, so the sheet says `Anime/Show`
/// rather than the app's whole private path.
fn folder(path: &str, sources: &[Source]) -> String {
    let p = Path::new(path);
    sources
        .iter()
        .map(|s| Path::new(&s.path))
        .filter(|s| p.starts_with(s))
        .max_by_key(|s| s.components().count())
        .and_then(|s| {
            let name = s.file_name()?;
            Some(Path::new(name).join(p.strip_prefix(s).ok()?))
        })
        .unwrap_or_else(|| p.file_name().map(Path::new).unwrap_or(p).to_path_buf())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn episode(file: u64, number: f64, size: u64, more: serde_json::Value) -> Episode {
        let mut e = json!({
            "file": file, "number": number, "season": null, "code": "", "title": null,
            "air_date": null, "path": format!("/lib/Anime/Show/{file}.mkv"), "sidecars": [],
            "resume": null, "stopped_short": false, "watched": false, "next_up": false,
            "size": size,
        });
        for (k, v) in more.as_object().unwrap() {
            e[k] = v.clone();
        }
        serde_json::from_value(e).unwrap()
    }

    #[test]
    fn only_whole_episodes_held_here_go() {
        let host =
            json!({"places": [{"holder": "Host", "id": "a", "device": "Desk", "episodes": 1}]});
        let both = json!({"places": [
            {"holder": "Here", "id": "", "device": "", "episodes": 1},
            {"holder": "Host", "id": "a", "device": "Desk", "episodes": 1},
        ]});
        let eps = [
            episode(1, 1.0, 100, json!({})),
            // A second release of episode 1
            episode(2, 1.0, 50, json!({})),
            episode(3, 2.0, 70, json!({"downloading": 0.4})),
            episode(4, 3.0, 90, host),
            episode(5, 4.0, 10, both),
        ];
        let p = shape(&eps, false);
        assert_eq!(p.files, [1, 2, 5]);
        assert_eq!(p.episodes, 2);
        assert_eq!(p.bytes, 160);
    }

    #[test]
    fn a_film_is_one_film() {
        let eps = [
            episode(1, 1.0, 10, json!({})),
            episode(2, 2.0, 10, json!({})),
        ];
        let p = shape(&eps, true);
        assert_eq!((p.episodes, p.files.len()), (1, 2));
    }

    #[test]
    fn the_folder_is_named_from_the_library_folder_down() {
        let sources = [Source {
            id: 1,
            path: "/data/app/files/Anime".into(),
            available: true,
            series_count: 1,
            movie_folders: Vec::new(),
        }];
        assert_eq!(
            folder("/data/app/files/Anime/Show/Season 2", &sources),
            "Anime/Show/Season 2"
        );
        assert_eq!(folder("/elsewhere/Show", &sources), "Show");
    }
}
