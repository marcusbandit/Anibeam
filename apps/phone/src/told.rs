//! What happened, out of the core's log (#1698): one row per show and day, newest first, as the
//! desktop's activity panel tells it. Of the rest only today's problems are told.

use std::collections::HashMap;

use anibeam_core::{Event, EventBody, Level, ListStatus, WordValue};
use chrono::{DateTime, Local, NaiveDate};

/// One thing that happened to a show.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Watched(u32),
    Scored(Option<f64>),
    Moved(ListStatus),
    Out(u32),
    /// Episodes put in the folder of this name.
    Added(String, u64),
}

/// What an event tells. `series` is 0 when only a folder names the show.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub series: u64,
    pub title: String,
    pub did: Did,
}

pub fn about(e: &Event) -> Option<About> {
    let (series, did) = match &e.body {
        EventBody::Marked {
            series, episode, ..
        } => (*series, Did::Watched(*episode)),
        EventBody::Scored { series, score, .. } => (*series, Did::Scored(*score)),
        EventBody::ListStatusSet { series, status, .. } => (*series, Did::Moved(*status)),
        EventBody::EpisodeOut { episode } => (episode.series?, Did::Out(episode.episode)),
        EventBody::TorrentsAdded { result } => {
            let folder = result.save_path.rsplit(['/', '\\']).next()?;
            (0, Did::Added(folder.into(), result.count))
        }
        _ => return None,
    };
    let title = e.plain_words.as_ref().and_then(|w| {
        ["show", "title"].iter().find_map(|k| match w.args.get(*k) {
            Some(WordValue::Text { value }) => Some(value.clone()),
            _ => None,
        })
    });
    Some(About {
        series,
        title: title.unwrap_or_default(),
        did,
    })
}

/// A show's day. What came last counts, except for the episodes, which add up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub series: u64,
    pub title: String,
    pub seen: Vec<u32>,
    pub score: Option<f64>,
    pub list: Option<ListStatus>,
    pub out: Option<u32>,
    pub added: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Day(NaiveDate),
    Show(Day),
    Problem(String),
}

/// `log` is newest first: when, how bad, what it says of a show, and the line for a person.
/// `folders` are the library's, by name.
pub fn tell<'a>(
    log: impl Iterator<Item = (DateTime<Local>, Level, Option<&'a About>, &'a str)>,
    folders: &HashMap<String, u64>,
    today: NaiveDate,
) -> Vec<Told> {
    let mut out: Vec<Told> = Vec::new();
    let mut day = None;
    // Where the day's rows are in `out`.
    let mut first = 0;
    for (at, level, about, line) in log {
        let date = at.date_naive();
        let show = about.filter(|_| level == Level::Info).and_then(|a| {
            let series = match &a.did {
                Did::Added(folder, _) => *folders.get(folder)?,
                _ => a.series,
            };
            Some((series, a))
        });
        let problem = level != Level::Info && date == today && !line.is_empty();
        if show.is_none() && !problem {
            continue;
        }
        if day != Some(date) {
            day = Some(date);
            out.push(Told::Day(date));
            first = out.len();
        }
        let Some((series, about)) = show else {
            let told = Told::Problem(line.into());
            if !out[first..].contains(&told) {
                out.push(told);
            }
            continue;
        };
        let at = out[first..]
            .iter()
            .position(|t| matches!(t, Told::Show(d) if d.series == series))
            .map_or(out.len(), |i| first + i);
        if at == out.len() {
            out.push(Told::Show(Day {
                series,
                title: about.title.clone(),
                ..Day::default()
            }));
        }
        let Told::Show(row) = &mut out[at] else {
            continue;
        };
        match &about.did {
            Did::Watched(n) if !row.seen.contains(n) => row.seen.push(*n),
            Did::Watched(_) => {}
            Did::Scored(score) => row.score = row.score.or(*score),
            Did::Moved(list) => row.list = row.list.or(Some(*list)),
            Did::Out(n) => row.out = row.out.or(Some(*n)),
            Did::Added(_, count) => row.added += count,
        }
    }
    for t in &mut out {
        if let Told::Show(row) = t {
            row.seen.sort_unstable();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, day, hour, 0, 0).unwrap()
    }

    fn did(series: u64, did: Did) -> About {
        About {
            series,
            title: format!("Show {series}"),
            did,
        }
    }

    #[test]
    fn a_show_has_one_row_a_day_and_only_todays_problems_are_told() {
        let events = [
            (
                at(12, 21),
                Level::Info,
                Some(did(1, Did::Scored(Some(8.0)))),
            ),
            (at(12, 20), Level::Info, Some(did(1, Did::Watched(4)))),
            (at(12, 19), Level::Error, None),
            (at(12, 18), Level::Info, Some(did(2, Did::Watched(1)))),
            (at(12, 17), Level::Info, Some(did(1, Did::Watched(3)))),
            (
                at(12, 16),
                Level::Info,
                Some(did(0, Did::Added("Two".into(), 3))),
            ),
            (
                at(12, 16),
                Level::Info,
                Some(did(0, Did::Added("Gone".into(), 1))),
            ),
            (at(12, 15), Level::Info, None),
            (at(11, 22), Level::Error, None),
            (at(11, 21), Level::Info, Some(did(1, Did::Watched(2)))),
        ];
        let told = tell(
            events
                .iter()
                .map(|(t, l, a)| (*t, *l, a.as_ref(), "A line")),
            &HashMap::from([("Two".into(), 2)]),
            at(12, 0).date_naive(),
        );
        let show = |series, seen: &[u32], score, added| {
            Told::Show(Day {
                series,
                title: format!("Show {series}"),
                seen: seen.into(),
                score,
                added,
                ..Day::default()
            })
        };
        assert_eq!(
            told,
            [
                Told::Day(at(12, 0).date_naive()),
                show(1, &[3, 4], Some(8.0), 0),
                Told::Problem("A line".into()),
                show(2, &[1], None, 3),
                Told::Day(at(11, 0).date_naive()),
                show(1, &[2], None, 0),
            ]
        );
    }
}
