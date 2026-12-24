//! Activity: the core's own log, worded for a person, as the Slint app and the desktop's
//! drawer show it. Newest first, runs of identical lines folded into one row, Everything or
//! only Problems. The page formats the time itself, in the phone's zone and language.

use std::collections::HashSet;
use std::time::UNIX_EPOCH;

use anibeam_core::{Call, Core, CoreError, Event, Level, Reply};
use serde::{Deserialize, Serialize};

/// The lines the page keeps, as the desktop keeps them.
const KEPT: u64 = 2000;

#[derive(Debug, Default, Deserialize)]
pub struct Ask {
    /// Warnings and errors only.
    #[serde(default)]
    problems: bool,
    /// The runs opened, by the seq of their oldest line.
    #[serde(default)]
    open: Vec<u64>,
}

#[derive(Debug, Serialize)]
pub struct Activity {
    rows: Vec<Row>,
    /// Whether the log holds any line at all, so an empty Problems says so and not "nothing yet".
    any: bool,
}

/// A line, or a folded run of identical ones.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    /// The line's seq; a folded run's is its oldest line's, which stays as the run grows.
    key: u64,
    /// Seconds since the epoch.
    at: u64,
    /// 0 info, 1 warning, 2 error.
    level: u8,
    msg: String,
    #[serde(skip_serializing_if = "one")]
    count: u32,
    /// On the first line of an open run: the key that folds it back up.
    #[serde(skip_serializing_if = "Option::is_none")]
    fold: Option<u64>,
}

fn one(n: &u32) -> bool {
    *n == 1
}

pub fn read(core: &Core, ask: Ask) -> Result<Activity, CoreError> {
    let events = match core.call(Call::RecentEvents { limit: KEPT })? {
        Reply::Events { events } => events,
        _ => return Err(CoreError::internal("RecentEvents answered something else")),
    };
    // The core answers oldest first
    let newest: Vec<&Event> = events.iter().rev().collect();
    let any = newest.iter().any(|e| shown(e, false));
    let open: HashSet<u64> = ask.open.into_iter().collect();
    Ok(Activity {
        rows: rows(&newest, ask.problems, &open),
        any,
    })
}

fn shown(e: &Event, problems: bool) -> bool {
    let worded = e.plain.as_deref().is_some_and(|p| !p.is_empty());
    let level = match e.level {
        Level::Debug => false,
        Level::Info => !problems,
        Level::Warn | Level::Error => true,
    };
    worded && level
}

/// `events` is newest first, so a run's newest line comes first and its oldest last; the
/// run is keyed by the oldest, which never changes as the run grows at the top, so an open
/// run stays open.
fn rows(events: &[&Event], problems: bool, open: &HashSet<u64>) -> Vec<Row> {
    let mut runs: Vec<(Row, Vec<Row>)> = Vec::new();
    for e in events.iter().filter(|e| shown(e, problems)) {
        let line = Row {
            key: e.seq,
            at: e.at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            level: match e.level {
                Level::Error => 2,
                Level::Warn => 1,
                _ => 0,
            },
            msg: e.plain.clone().unwrap_or_default(),
            count: 1,
            fold: None,
        };
        match runs.last_mut() {
            Some((run, lines)) if run.level == line.level && run.msg == line.msg => {
                run.count += 1;
                run.key = line.key;
                lines.push(line);
            }
            _ => runs.push((line.clone(), vec![line])),
        }
    }
    let mut out = Vec::new();
    for (run, lines) in runs {
        if run.count > 1 && open.contains(&run.key) {
            for (n, mut line) in lines.into_iter().enumerate() {
                line.fold = (n == 0).then_some(run.key);
                out.push(line);
            }
        } else {
            out.push(run);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_core::{EventBody, Stage};
    use std::time::{Duration, SystemTime};

    fn e(seq: u64, level: Level, plain: &str) -> Event {
        Event {
            seq,
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 + seq),
            level,
            stage: Stage::System,
            message: format!("raw {seq}"),
            plain: (!plain.is_empty()).then(|| plain.into()),
            plain_words: None,
            job: None,
            body: EventBody::Ready,
        }
    }

    fn of(log: &[Event]) -> Vec<&Event> {
        log.iter().collect()
    }

    #[test]
    fn identical_lines_in_a_row_fold_and_key_on_the_oldest() {
        let log = [
            e(5, Level::Info, "Scanned"),
            e(4, Level::Info, "Scanned"),
            e(3, Level::Warn, "Slow"),
            e(2, Level::Info, "Scanned"),
        ];
        let r = rows(&of(&log), false, &HashSet::new());
        assert_eq!(r.len(), 3);
        assert_eq!((r[0].count, r[0].key, r[0].at), (2, 4, 1_005));
        assert_eq!((r[1].level, r[2].count), (1, 1));
    }

    #[test]
    fn unworded_and_debug_lines_and_info_when_problems_only_are_left_out() {
        let log = [
            e(4, Level::Debug, "Tick"),
            e(3, Level::Info, "Done"),
            e(2, Level::Error, "Failed"),
            e(1, Level::Info, ""),
        ];
        assert_eq!(rows(&of(&log), false, &HashSet::new()).len(), 2);
        let r = rows(&of(&log), true, &HashSet::new());
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].level, 2);
    }

    #[test]
    fn an_open_run_lists_each_line_and_keeps_a_fold_on_its_first() {
        let log = [e(3, Level::Info, "Scanned"), e(2, Level::Info, "Scanned")];
        let open: HashSet<u64> = [2].into_iter().collect();
        let r = rows(&of(&log), false, &open);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].key, r[0].fold), (3, Some(2)));
        assert_eq!((r[1].key, r[1].fold), (2, None));
        assert!(r.iter().all(|r| r.count == 1));
    }

    #[test]
    fn a_fresh_core_reads_and_clears() {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-activity-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let core = crate::open::core(&dir).unwrap();
        read(&core, Ask::default()).unwrap();
        core.call(Call::ClearEvents).unwrap();
        let ask = Ask {
            problems: true,
            open: vec![],
        };
        // A fresh core's own lines are all Info, so Problems is empty after Clear
        let after = read(&core, ask).unwrap();
        assert!(after.rows.is_empty());
        let json = serde_json::to_string(&after).unwrap();
        assert!(json.starts_with(r#"{"rows":[],"any":"#), "{json}");
    }
}
