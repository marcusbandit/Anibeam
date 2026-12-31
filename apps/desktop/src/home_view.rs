//! What Home shows, read in one go: the library, last viewed first, and the series to go on
//! with. Home used to ask for each of those series on its own, up to thirty-two reads one
//! after the other on the Qt thread; here they are one read that can run on any thread, and
//! at a launch it runs on the one that opened the core, while Qt is still loading the window.

use std::sync::{Condvar, Mutex};

use anibeam_core::{Call, Core, contract::*};
use serde::Serialize;
use serde_json::{Value, json};

use crate::json;

/// How many series Continue holds, and how many are read to find them: one with nothing to
/// go on with takes no place.
const SHOWN: usize = 16;
const READ: usize = 32;

/// What the page is handed.
#[derive(Serialize)]
struct Home {
    library: Library,
    continues: Vec<Continue>,
}

#[derive(Serialize)]
struct Library {
    series: Vec<SeriesCard>,
    airing: Vec<SeriesCard>,
    counts: TabCounts,
    rewatching: Vec<SeriesCard>,
}

/// `episode` is the one to play, `partial` whether it was stopped before its end.
#[derive(Serialize)]
struct Continue {
    id: u64,
    detail: Hero,
    episode: Episode,
    partial: bool,
}

/// Only what the hero shows of a series.
#[derive(Serialize)]
struct Hero {
    backdrop: Option<String>,
    banner: Option<String>,
    logo: Option<String>,
    synopsis: String,
}

/// `Home`, or `{ error }` when the library cannot be read or written.
pub fn read(core: &Core) -> Value {
    home(core)
        .and_then(|h| json::written(&h))
        .unwrap_or_else(|e| json!({ "error": json::error_json(&e) }))
}

fn home(core: &Core) -> Result<Home, CoreError> {
    let (series, airing, counts, rewatching) = match core.call(Call::ListLibrary {
        tab: Tab::All,
        query: String::new(),
        sort: Sort::LastViewed,
        direction: Direction::Desc,
        reveal_hidden: false,
    })? {
        Reply::Library {
            series,
            airing,
            counts,
            rewatching,
        } => (series, airing, counts, rewatching),
        _ => return Err(CoreError::internal("not a library")),
    };
    let mut continues = Vec::new();
    for card in started(&series, &rewatching).into_iter().take(READ) {
        if continues.len() == SHOWN {
            break;
        }
        let Ok(Reply::SeriesDetail { detail }) = core.call(Call::GetSeries { series: card.id })
        else {
            continue;
        };
        if let Some((episode, partial)) = to_play(&detail.episodes, detail.next_up, card.rewatching)
        {
            continues.push(Continue {
                id: card.id,
                episode: episode.clone(),
                partial,
                detail: Hero {
                    backdrop: detail.backdrop,
                    banner: detail.banner,
                    logo: detail.logo,
                    synopsis: detail.synopsis,
                },
            });
        }
    }
    Ok(Home {
        library: Library {
            series,
            airing,
            counts,
            rewatching,
        },
        continues,
    })
}

/// The series to go on with, in Continue's order. One counts as started when it was played
/// here, when the season before it was finished here (#1697), or when the tracker says it is
/// being watched with episodes seen, since plenty get watched somewhere else. They go by the
/// latest of the last play here, that finished season and, while an episode is out and
/// unseen, the day it arrived. A dropped one is never among them, nor one on hold (#1464);
/// a completed one only while it is being watched again (#1677). One on Rewatching always
/// is (#1915).
fn started<'a>(series: &'a [SeriesCard], rewatching: &'a [SeriesCard]) -> Vec<&'a SeriesCard> {
    let on_shelf: std::collections::HashSet<u64> = series.iter().map(|c| c.id).collect();
    let mut out: Vec<&SeriesCard> = series
        .iter()
        .chain(rewatching.iter().filter(|c| !on_shelf.contains(&c.id)))
        .filter(|c| match c.list_status {
            Some(ListStatus::Completed) => c.rewatching,
            Some(ListStatus::Dropped | ListStatus::Paused) => false,
            Some(ListStatus::Repeating) => true,
            status => {
                c.last_viewed_at.is_some()
                    || c.previous_season_finished_at.is_some()
                    || (c.watched.unwrap_or(0) > 0 && status == Some(ListStatus::Watching))
            }
        })
        .collect();
    out.sort_by_key(|c| {
        let arrived = (c.watched_state == WatchedState::Behind).then_some(c.latest_activity_at);
        std::cmp::Reverse(
            c.last_viewed_at
                .max(c.previous_season_finished_at)
                .max(arrived),
        )
    });
    out
}

/// The episode to go on with: one stopped short of its end first, else the
/// series' next up. A stop in the credits is a finished episode, one before them is not. One
/// a torrent is still writing is never it. `again`, a rewatch, saw every episode once, so one
/// stopped short counts though it is watched.
fn to_play(episodes: &[Episode], next_up: Option<u64>, again: bool) -> Option<(&Episode, bool)> {
    let here = || episodes.iter().filter(|e| e.downloading.is_none());
    let partial = here().rfind(|e| {
        (!e.watched || again)
            && e.stopped_short
            && e.resume.as_ref().is_some_and(|r| r.duration > 0.0)
    });
    match partial {
        Some(e) => Some((e, true)),
        None => here()
            .rfind(|e| Some(e.file) == next_up)
            .map(|e| (e, false)),
    }
}

/// The launch's own read: none was started, one is running, or here it is, with the state
/// generation it was read under.
enum Warm {
    None,
    Reading,
    Read(u64, Value),
}
static WARM: Mutex<Warm> = Mutex::new(Warm::None);
static READ_IN: Condvar = Condvar::new();

/// Says the launch's read is coming, before the core is handed over, so a page that asks
/// meanwhile waits for it instead of reading beside it.
pub fn warming() {
    *WARM.lock().unwrap_or_else(|e| e.into_inner()) = Warm::Reading;
}

/// The launch's read, on the calling thread; `warming` came first.
pub fn warm() {
    let read = std::panic::catch_unwind(|| {
        let core = crate::runtime::core();
        (core.generation(), read(core))
    });
    *WARM.lock().unwrap_or_else(|e| e.into_inner()) = match read {
        Ok((generation, v)) => Warm::Read(generation, v),
        Err(_) => Warm::None,
    };
    READ_IN.notify_all();
}

/// The launch's read, once: waited for while it runs, `None` when there was none.
pub fn take_warm() -> Option<(u64, Value)> {
    let mut w = WARM.lock().unwrap_or_else(|e| e.into_inner());
    while matches!(*w, Warm::Reading) {
        w = READ_IN.wait(w).unwrap_or_else(|e| e.into_inner());
    }
    match std::mem::replace(&mut *w, Warm::None) {
        Warm::Read(generation, v) => Some((generation, v)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: i64) -> Value {
        json!({ "secs_since_epoch": secs, "nanos_since_epoch": 0 })
    }

    fn with(mut base: Value, fields: Value) -> Value {
        let base_map = base.as_object_mut().unwrap();
        base_map.extend(fields.as_object().unwrap().clone());
        base
    }

    fn card(id: u64, fields: Value) -> SeriesCard {
        let base = json!({
            "id": id, "kind": "Show", "path": "", "title": "", "titles": { "folder": "" },
            "genres": [], "hidden": false, "missing": false, "episodes_on_disk": 12,
            "extras_on_disk": 0, "total_is_estimate": false, "watched_state": "CaughtUp",
            "strip": { "watched": 0.0, "aired_unwatched": 0.0, "unknown": 0.0 },
            "distinct_episodes": 12, "episodes_here": [], "week_airings": [], "downloading": [],
            "rewatching": false, "latest_activity_at": at(0), "added_at": at(0),
        });
        serde_json::from_value(with(base, fields)).unwrap()
    }

    fn episode(file: u64, fields: Value) -> Episode {
        let base = json!({
            "file": file, "number": file as f64, "code": "", "path": "", "sidecars": [],
            "stopped_short": false, "watched": false, "next_up": false,
        });
        serde_json::from_value(with(base, fields)).unwrap()
    }

    #[test]
    fn continue_holds_what_was_started_latest_first() {
        let shelf = [
            card(1, json!({})),
            card(2, json!({ "last_viewed_at": at(10) })),
            card(3, json!({ "previous_season_finished_at": at(30) })),
            card(4, json!({ "list_status": "Watching", "watched": 3 })),
            card(5, json!({ "list_status": "Watching", "watched": 0 })),
            // A rewatch begun and with nothing seen again yet
            card(12, json!({ "list_status": "Repeating", "watched": 0 })),
            card(
                6,
                json!({ "last_viewed_at": at(90), "list_status": "Dropped" }),
            ),
            card(
                7,
                json!({ "last_viewed_at": at(90), "list_status": "Paused" }),
            ),
            card(
                8,
                json!({ "last_viewed_at": at(90), "list_status": "Completed" }),
            ),
            // An unseen episode's arrival counts as well as the last play
            card(
                9,
                json!({ "last_viewed_at": at(5), "watched_state": "Behind", "latest_activity_at": at(40) }),
            ),
            // One seen to the end does not move up when a file lands
            card(
                10,
                json!({ "last_viewed_at": at(6), "latest_activity_at": at(80) }),
            ),
        ];
        // A rewatch comes from its own list, and once where the shelf has it too
        let again =
            json!({ "last_viewed_at": at(50), "list_status": "Completed", "rewatching": true });
        let rewatching = [
            card(11, again),
            card(2, json!({ "last_viewed_at": at(10) })),
        ];
        let ids: Vec<u64> = started(&shelf, &rewatching).iter().map(|c| c.id).collect();
        assert_eq!(ids, [11, 9, 3, 2, 10, 4, 12]);
    }

    #[test]
    fn a_show_from_1963_is_written_like_any_other() {
        // 23 November 1963
        let aired = -192_758_400;
        let old = json!({ "latest_activity_at": at(aired), "added_at": at(aired) });
        let home = Home {
            library: Library {
                series: vec![card(1, old)],
                airing: vec![],
                counts: TabCounts::default(),
                rewatching: vec![],
            },
            continues: vec![Continue {
                id: 1,
                detail: Hero {
                    backdrop: None,
                    banner: None,
                    logo: None,
                    synopsis: String::new(),
                },
                episode: episode(1, json!({ "air_date": at(aired) })),
                partial: false,
            }],
        };
        let v = json::written(&home).unwrap();
        let seconds = json!(aired as f64);
        assert_eq!(v["library"]["series"][0]["latest_activity_at"], seconds);
        assert_eq!(v["continues"][0]["episode"]["air_date"], seconds);
    }

    #[test]
    fn an_episode_stopped_short_comes_before_next_up() {
        let stopped =
            json!({ "stopped_short": true, "resume": { "position": 60.0, "duration": 1400.0 } });
        let seen = with(stopped.clone(), json!({ "watched": true }));
        let writing = with(stopped.clone(), json!({ "downloading": 0.4 }));
        let unknown =
            json!({ "stopped_short": true, "resume": { "position": 60.0, "duration": 0.0 } });
        let pick = |list: &[Episode], again| {
            to_play(list, Some(3), again).map(|(e, partial)| (e.file, partial))
        };

        let list = [episode(1, seen), episode(2, stopped), episode(3, json!({}))];
        assert_eq!(pick(&list, false), Some((2, true)));
        // A rewatch saw every episode once, so one stopped short counts though it is watched
        assert_eq!(pick(&list[..1], true), Some((1, true)));
        assert_eq!(pick(&list[..1], false), None);
        // Neither one a torrent still writes nor one whose length is unknown was stopped short
        let list = [
            episode(1, writing),
            episode(2, unknown),
            episode(3, json!({})),
        ];
        assert_eq!(pick(&list, false), Some((3, false)));
        assert_eq!(
            pick(&[episode(3, json!({ "downloading": 0.9 }))], false),
            None
        );
    }
}
