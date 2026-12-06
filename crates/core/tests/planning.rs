//! The planning list (#210): the AniList entries on Planning, read off the
//! same refresh as the watching list, each saying whether the library has it.

mod common;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

fn planning(core: &Core) -> WatchingList {
    match core.call(Call::ListPlanning).unwrap() {
        Reply::Planning { list } => list,
        other => panic!("{other:?}"),
    }
}

fn entry(id: u64, status: &str, title: &str, updated_at: i64) -> serde_json::Value {
    serde_json::json!({
        "progress": 0, "status": status, "score": null, "updatedAt": updated_at,
        "media": {
            "id": id, "idMal": null, "siteUrl": format!("https://anilist.co/anime/{id}"),
            "episodes": 12, "averageScore": 80,
            "title": { "romaji": title, "english": null },
            "coverImage": { "large": null },
            "nextAiringEpisode": null
        }
    })
}

#[test]
fn a_hidden_series_keeps_its_entry_off_the_planning_list() {
    let (_dir, core, _c) = common::open_core();
    let src = fixtures::insert_source(&core, "/lib");
    let s = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Mushishi", "Mushishi");
    fixtures::media(2, "Mushishi")
        .episodes(26)
        .score(86)
        .insert(&core);
    fixtures::match_series(&core, s, Some(2), None);
    fixtures::insert_tracker_entry(&core, "anilist", 2, 0, "planning", None);
    assert_eq!(planning(&core).entries.len(), 1);
    core.call(Call::SetHidden {
        series: s,
        hidden: true,
    })
    .unwrap();
    assert!(planning(&core).entries.is_empty());
}

fn status_of(core: &Core, media_id: u64) -> Option<String> {
    core.store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT status FROM tracker_entries WHERE tracker = 'anilist' AND media_id = ?1",
                [media_id as i64],
                |r| r.get(0),
            )
            .ok())
        })
        .unwrap()
}

fn refresh(core: &Core, c: &anibeam_core::events::Collector) {
    let job = match core.call(Call::RefreshWatching { force: true }).unwrap() {
        Reply::Started { job } => job,
        other => panic!("{other:?}"),
    };
    common::wait_job(c, job);
}

#[test]
fn a_status_written_while_a_refresh_is_out_is_not_undone() {
    let http = FakeHttp::new();
    // What AniList said when the fetch left: Mushishi still planned, and
    // nothing at all about Planetes.
    http.push_json(
        200,
        serde_json::json!({ "data": { "MediaListCollection": { "lists": [ { "entries": [
            entry(2, "PLANNING", "Mushishi", 1000),
        ] } ] } } }),
    );
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "tok");
    // Two writes stamped after the fetch went out: Start watching on
    // Mushishi, Plan to watch on Planetes.
    core.store()
        .write(|c| {
            let later = anibeam_core::time::now_secs() + 60;
            for (id, status) in [(2i64, "watching"), (3, "planning")] {
                c.execute(
                    "INSERT OR REPLACE INTO tracker_entries (tracker, media_id, status, progress, score, repeat, updated_at, fetched_at)
                     VALUES ('anilist', ?1, ?2, 0, NULL, 0, ?3, ?3)",
                    rusqlite::params![id, status, later],
                )?;
            }
            Ok(())
        })
        .unwrap();
    refresh(&core, &c);
    assert_eq!(status_of(&core, 2).as_deref(), Some("watching"));
    assert_eq!(status_of(&core, 3).as_deref(), Some("planning"));
}
