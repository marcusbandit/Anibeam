//! What was watched where (#1919): the host's [`wire::WATCH_LOG`], and a phone's read of it
//! from the computers it names, for Stats.
//!
//! The host answers the finishes the player reached here, for the asking device's person,
//! and nothing that came here from elsewhere: a finish merged in from another computer's
//! history, or sent over with an episode from a phone, is `imported` here and `played`
//! where it was watched, so only that device counts it.
//!
//! A phone asks each computer it names whose last read answered and whose hello listed
//! [`wire::FEATURE_WATCH_LOG`], all at once, and waits [`ASK_FOR`] at most: Stats shows
//! what came, and a computer that is away adds nothing. An answer is kept for
//! [`KEEP_FOR`], so turning the page's year asks nobody again.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_host_api as wire;
use anibeam_library::history::How;
use anibeam_library::snapshot::Snapshot;
use rusqlite::Connection;

use crate::Host;

/// The longest Stats waits for the computers.
pub const ASK_FOR: Duration = Duration::from_secs(4);
/// How long one computer's answer stands in for asking it again.
pub const KEEP_FOR: Duration = Duration::from_secs(60);
/// An answer bigger than this unpacked is not one.
const LOG_MAX: usize = 64 * 1024 * 1024;

/// The finishes the player reached here for `profile`, by series, oldest first.
fn played(conn: &Connection, profile: u64) -> Result<HashMap<u64, Vec<(String, i64)>>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT series_id, episode_key, at FROM watch_log
         WHERE profile_id = ?1 AND how = ?2 ORDER BY at, id",
    )?;
    let rows = stmt.query_map(
        rusqlite::params![profile as i64, How::Played.as_str()],
        |r| {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        },
    )?;
    let mut out: HashMap<u64, Vec<(String, i64)>> = HashMap::new();
    for row in rows {
        let (series, key, at) = row?;
        out.entry(series).or_default().push((key, at));
    }
    Ok(out)
}

/// [`wire::WATCH_LOG`] for `profile`: each series with a finish played here, and what Stats
/// adds up for it. A finish whose series is gone from the library has nothing to count by,
/// and is left out as the host's own Stats leaves it out. Blocking.
pub fn log_of(services: &Services, profile: u64, host: &str) -> Result<wire::WatchLog, CoreError> {
    let images_dir = services.paths.images_dir();
    let now = time::now();
    services.store.read(|c| {
        let mut finishes = played(c, profile)?;
        let mut log = wire::WatchLog {
            host: host.to_string(),
            series: Vec::new(),
        };
        if finishes.is_empty() {
            return Ok(log);
        }
        let ids: Vec<u64> = finishes.keys().copied().collect();
        let snap = Snapshot::load_for(c, profile, &images_dir, now, Some(&ids))?;
        for row in &snap.series {
            let Some(done) = finishes.remove(&row.id) else {
                continue;
            };
            let media = row.media.as_ref();
            let text = |f: fn(&anibeam_library::snapshot::MediaRow) -> Option<&String>| {
                media.and_then(f).filter(|s| !s.is_empty()).cloned()
            };
            log.series.push(wire::Watched {
                id: row.id,
                kind: match row.kind {
                    SeriesKind::Movie => wire::Kind::Movie,
                    _ => wire::Kind::Show,
                },
                title: anibeam_foundation::titles::resolve(
                    snap.lang,
                    media.and_then(|m| m.title_romaji.as_deref()),
                    media.and_then(|m| m.title_english.as_deref()),
                    media.and_then(|m| m.title_native.as_deref()),
                    &row.folder_name,
                ),
                titles: wire::Titles {
                    romaji: text(|m| m.title_romaji.as_ref()),
                    english: text(|m| m.title_english.as_ref()),
                    native: text(|m| m.title_native.as_ref()),
                },
                anilist_id: row.anilist_id,
                mal_id: row.mal_id,
                tvmaze_id: row.tvmaze_id,
                genres: media.map(|m| m.genres.clone()).unwrap_or_default(),
                studio: text(|m| m.studio.as_ref()),
                season: text(|m| m.season.as_ref()),
                year: media.and_then(|m| m.year),
                minutes: media.and_then(|m| m.duration).filter(|d| *d > 0),
                status: text(|m| m.status.as_ref()),
                total_episodes: media.and_then(|m| m.episodes).filter(|n| *n > 0),
                my_score: snap.list_of(row).1.filter(|s| s.is_finite() && *s > 0.0),
                finishes: done,
            });
        }
        log.series.sort_by_key(|s| s.id);
        Ok(log)
    })
}

/// One named computer's [`wire::WatchLog`], with this core's number for it and the local
/// copies of its posters, by its series id.
pub struct Away {
    pub index: u16,
    pub posters: HashMap<u64, String>,
    pub log: wire::WatchLog,
}

/// The watch log of every named computer that answers within [`ASK_FOR`]: those whose last
/// read reached them and whose hello listed [`wire::FEATURE_WATCH_LOG`]. Blocking. Empty on
/// a desktop, which names no computers: it has their history merged in already
/// (`history`), so asking them would count it again.
pub fn from_computers(host: &Arc<Host>) -> Vec<Away> {
    let libs = &host.libraries;
    let computers = libs.computers();
    if computers.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (tx, rx) = mpsc::channel();
    let mut waiting = 0usize;
    for (computer, seen) in computers.iter().zip(libs.seen()) {
        let base = computer.base();
        let serves = libs
            .kept_of(&base)
            .is_some_and(|k| k.features.iter().any(|f| f == wire::FEATURE_WATCH_LOG));
        if !seen.online || !serves {
            continue;
        }
        let Some(index) = libs.number(&base) else {
            continue;
        };
        let kept = recover(&libs.watch_logs)
            .get(&base)
            .filter(|(at, _)| at.elapsed() < KEEP_FOR)
            .map(|(_, log)| log.clone());
        if let Some(log) = kept {
            out.push((index, log));
            continue;
        }
        let Some(reach) = libs.reach_for(&base) else {
            continue;
        };
        let tx = tx.clone();
        // A thread each, not a task: the client blocks, and one that outlasts the wait
        // ends on its own with nobody listening.
        std::thread::spawn(move || {
            let answer = reach.get(&base, wire::WATCH_LOG);
            let _ = tx.send((base, index, answer));
        });
        waiting += 1;
    }
    drop(tx);
    let until = Instant::now() + ASK_FOR;
    while waiting > 0 {
        let Ok((base, index, answer)) =
            rx.recv_timeout(until.saturating_duration_since(Instant::now()))
        else {
            break;
        };
        waiting -= 1;
        let log = match answer {
            Ok(body) => crate::changes::unpack::<wire::WatchLog>(&body, LOG_MAX),
            Err(e) => {
                tracing::debug!("watch log: {base}: {e}");
                None
            }
        };
        if let Some(log) = log {
            recover(&libs.watch_logs).insert(base, (Instant::now(), log.clone()));
            out.push((index, log));
        }
    }
    let libraries = libs.libraries();
    out.into_iter()
        .map(|(index, log)| Away {
            index,
            posters: libraries
                .iter()
                .find(|l| l.index == index)
                .map(|l| l.posters.clone())
                .unwrap_or_default(),
            log,
        })
        .collect()
}
