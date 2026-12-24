//! Moving the list kept on this phone up to a tracker, as the Slint app offered it (#749). A
//! show with a status or a score only here is not on the tracker. `read` says, per connected
//! tracker, what moving would change, off the cache and sending nothing; `start` is the one
//! ask that sends the list anywhere, and only when Move is pressed.

use anibeam_core::i18n::{Arg, tr};
use anibeam_core::{Call, Core, CoreError, ListStatus, MoveRow, Reply, Tracker};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct Moves {
    lists: Vec<List>,
}

/// What moving to one tracker would change, worded.
#[derive(Debug, Serialize)]
pub struct List {
    tracker: Tracker,
    title: String,
    lead: String,
    go: String,
    rows: Vec<Row>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    series: u64,
    title: String,
    here: String,
    there: String,
}

pub fn site(t: Tracker) -> String {
    tr(
        match t {
            Tracker::Anilist => "tracker-anilist",
            Tracker::Mal => "tracker-mal",
        },
        &[],
    )
}

fn status_word(s: ListStatus) -> String {
    tr(
        match s {
            ListStatus::Watching => "show-status-watching",
            ListStatus::Planning => "show-status-planning",
            ListStatus::Completed => "show-status-completed",
            ListStatus::Paused => "show-status-paused",
            ListStatus::Dropped => "show-status-dropped",
            ListStatus::Repeating => "show-status-repeating",
        },
        &[],
    )
}

/// A score as the Slint app wrote it: one place, two for a quarter step.
fn score(x: f64) -> String {
    let quarters = x * 4.0;
    if quarters.fract() == 0.0 && (quarters as i64).rem_euclid(2) != 0 {
        format!("{:.1}", (x * 10.0).round() / 10.0)
    } else {
        format!("{x:.1}")
    }
}

fn side(status: Option<ListStatus>, score_of: Option<f64>, empty: &str) -> String {
    match (status, score_of) {
        (Some(s), Some(x)) => tr(
            "move-side-status-score",
            &[
                ("status", Arg::from(status_word(s))),
                ("score", Arg::from(score(x))),
            ],
        ),
        (Some(s), None) => status_word(s),
        (None, Some(x)) => tr("move-side-score", &[("score", Arg::from(score(x)))]),
        (None, None) => empty.to_string(),
    }
}

fn list(tracker: Tracker, rows: Vec<MoveRow>) -> List {
    let at = site(tracker);
    let (nothing, absent) = (tr("move-nothing", &[]), tr("move-not-on-list", &[]));
    let n = Arg::Num(rows.len() as f64);
    List {
        tracker,
        title: tr("move-title", &[("site", Arg::from(at.clone()))]),
        lead: tr(
            "move-lead",
            &[("count", n.clone()), ("site", Arg::from(at.clone()))],
        ),
        go: tr("move-label", &[("count", n)]),
        rows: rows
            .into_iter()
            .map(|r| Row {
                series: r.series,
                here: tr(
                    "move-here",
                    &[("list", Arg::from(side(r.status, r.score, &nothing)))],
                ),
                there: tr(
                    "move-there",
                    &[
                        ("site", Arg::from(at.clone())),
                        (
                            "list",
                            Arg::from(side(r.tracker_status, r.tracker_score, &absent)),
                        ),
                    ],
                ),
                title: r.title,
            })
            .collect(),
    }
}

/// Every connected tracker the list kept here has something for.
pub fn read(core: &Core) -> Result<Moves, CoreError> {
    let Reply::Trackers { state } = core.call(Call::GetTrackers)? else {
        return Ok(Moves { lists: Vec::new() });
    };
    let mut lists = Vec::new();
    for (tracker, on) in [
        (Tracker::Anilist, state.anilist.connected),
        (Tracker::Mal, state.mal.connected),
    ] {
        if !on {
            continue;
        }
        if let Reply::ListMove { rows } = core.call(Call::PreviewListMove { tracker })?
            && !rows.is_empty()
        {
            lists.push(list(tracker, rows));
        }
    }
    Ok(Moves { lists })
}

#[derive(Debug, Deserialize)]
pub struct Go {
    tracker: Tracker,
    series: Vec<u64>,
}

#[derive(Debug, Serialize)]
pub struct Started {
    line: String,
}

/// Moves the named shows up to the tracker; the job ends in `ListsMoved`.
pub fn start(core: &Core, go: Go) -> Result<Started, CoreError> {
    let n = go.series.len();
    core.call(Call::MoveLists {
        tracker: go.tracker,
        series: go.series,
    })?;
    Ok(Started {
        line: tr(
            "move-moving",
            &[
                ("count", Arg::Num(n as f64)),
                ("site", Arg::from(site(go.tracker))),
            ],
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_says_what_it_holds() {
        let l = list(
            Tracker::Anilist,
            vec![
                MoveRow {
                    series: 7,
                    title: "Example Show".into(),
                    status: Some(ListStatus::Paused),
                    score: Some(8.25),
                    tracker_status: None,
                    tracker_score: None,
                },
                MoveRow {
                    series: 8,
                    title: "Another Example".into(),
                    status: None,
                    score: Some(6.0),
                    tracker_status: Some(ListStatus::Planning),
                    tracker_score: None,
                },
            ],
        );
        assert_eq!(l.title, "Move your list to AniList");
        assert_eq!(l.go, "Move 2 shows");
        assert_eq!(l.rows[0].here, "On this phone: On hold, score 8.3");
        assert_eq!(l.rows[0].there, "On AniList now: Not on your list");
        assert_eq!(l.rows[1].here, "On this phone: score 6.0");
        assert_eq!(l.rows[1].there, "On AniList now: Planning");
    }

    #[test]
    fn a_phone_without_trackers_has_nothing_to_move() {
        let dir = std::env::temp_dir().join(format!("anibeam-lists-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = crate::open::core(&dir).unwrap();
        assert!(read(&core).unwrap().lists.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
