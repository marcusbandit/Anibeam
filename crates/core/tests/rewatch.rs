//! Watching a finished show again (#1915): starting a rewatch on the trackers
//! or on the list kept here, where its page goes on, and ending it.

mod common;
use common::job_of;
mod fixtures;

use anibeam_core::net::{Body, FakeHttp, Method};
use anibeam_core::*;

const DAY: i64 = 86_400;

/// Twelve episodes on disk of a show with both ids, and its files in order.
fn library(core: &Core) -> (u64, Vec<u64>) {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    for n in 1..=12 {
        let path = format!("/lib/Bebop/{n:02}.mkv");
        fixtures::insert_episode_file(core, series, &path, f64::from(n), now);
    }
    fixtures::media(1, "Cowboy Bebop").episodes(12).insert(core);
    fixtures::match_series(core, series, Some(1), Some(21));
    let files = detail(core, series)
        .episodes
        .iter()
        .map(|e| e.file)
        .collect();
    (series, files)
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

fn watched(d: &SeriesDetail) -> usize {
    d.episodes.iter().filter(|e| e.watched).count()
}

/// The variables of every AniList save, oldest first.
fn saves(http: &FakeHttp) -> Vec<serde_json::Value> {
    http.requests()
        .into_iter()
        .filter_map(|r| match r.body {
            Some(Body::Json(v))
                if v["query"]
                    .as_str()
                    .is_some_and(|q| q.contains("SaveMediaListEntry")) =>
            {
                Some(v["variables"].clone())
            }
            _ => None,
        })
        .collect()
}

fn mal_forms(http: &FakeHttp) -> Vec<Vec<(String, String)>> {
    http.requests()
        .into_iter()
        .filter(|r| r.method == Method::Patch)
        .filter_map(|r| match r.body {
            Some(Body::Form(pairs)) => Some(pairs),
            _ => None,
        })
        .collect()
}

fn listed_ago(core: &Core, secs: i64) {
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE tracker_entries SET updated_at = updated_at - ?1",
                [secs],
            )?;
            Ok(())
        })
        .unwrap();
}

/// The first watch was here, a month ago. Rewatching from the fifth episode
/// puts both trackers there, the page counts only those four, and ending it
/// goes back to Completed with no rewatch counted.
#[test]
fn a_rewatch_starts_where_it_was_asked_and_ends_uncounted() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, files) = library(&core);
    let now = anibeam_core::time::now_secs();
    for n in 1..=12 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - 30 * DAY + n);
    }
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::connect_tracker(&core, Tracker::Mal, 43, "mtok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    listed_ago(&core, 30 * DAY);
    let before = detail(&core, series);
    assert!(before.asks_rewatch && !before.rewatch_under_way);
    assert_eq!(before.next_up, None);

    http.push_for(
        "anilist",
        200,
        r#"{"data":{"MediaList":{"progress":12,"status":"COMPLETED","repeat":0,"startedAt":{"year":2025},"completedAt":{"year":2025}}}}"#,
    );
    http.push_for(
        "anilist",
        200,
        format!(r#"{{"data":{{"SaveMediaListEntry":{{"id":9,"updatedAt":{now}}}}}}}"#),
    );
    http.push_for(
        "myanimelist",
        200,
        r#"{"my_list_status":{"status":"completed","num_episodes_watched":12}}"#,
    );
    http.push_for("myanimelist", 200, r#"{"status":"watching"}"#);
    let job = job_of(
        core.call(Call::StartRewatch {
            series,
            episode: 5.0,
        })
        .unwrap(),
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::ListStatusSet {
                status: ListStatus::Repeating,
                ..
            }
        ),
        "{done:?}"
    );
    assert_eq!(
        saves(&http),
        [serde_json::json!({ "mediaId": 1, "progress": 4, "status": "REPEATING" })]
    );
    let form = &mal_forms(&http)[0];
    for (name, value) in [
        ("status", "watching"),
        ("is_rewatching", "true"),
        ("num_watched_episodes", "4"),
    ] {
        assert!(
            form.contains(&(name.to_string(), value.to_string())),
            "{form:?}"
        );
    }
    let d = detail(&core, series);
    assert_eq!(d.card.list_status, Some(ListStatus::Repeating));
    assert!(d.rewatch_under_way && !d.asks_rewatch);
    assert_eq!(d.next_up, Some(files[4]));
    assert_eq!(watched(&d), 4);
    assert!(d.card.cubes.starts_with("wwwwd"), "{}", d.card.cubes);

    http.push_for(
        "anilist",
        200,
        r#"{"data":{"MediaList":{"progress":4,"status":"REPEATING","repeat":0,"startedAt":{"year":2025},"completedAt":{"year":2025}}}}"#,
    );
    http.push_for(
        "anilist",
        200,
        r#"{"data":{"SaveMediaListEntry":{"id":9}}}"#,
    );
    http.push_for(
        "myanimelist",
        200,
        r#"{"my_list_status":{"status":"watching","is_rewatching":true,"num_episodes_watched":4}}"#,
    );
    http.push_for("myanimelist", 200, r#"{"status":"completed"}"#);
    let job = job_of(core.call(Call::StopRewatch { series }).unwrap());
    common::wait_job(&c, job);
    assert_eq!(
        saves(&http)[1],
        serde_json::json!({ "mediaId": 1, "progress": 12, "status": "COMPLETED" })
    );
    let form = &mal_forms(&http)[1];
    assert!(form.contains(&("is_rewatching".to_string(), "false".to_string())));
    let d = detail(&core, series);
    assert_eq!(d.card.list_status, Some(ListStatus::Completed));
    assert!(!d.rewatch_under_way);
    assert_eq!(watched(&d), 12);
}

/// The first watch was elsewhere, so nothing here says these five episodes
/// were seen before but the list, completed long ago. The page goes on at the
/// sixth, and stopping says so to nobody.
#[test]
fn a_show_first_watched_elsewhere_goes_on_where_the_rewatch_is() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let (series, files) = library(&core);
    let now = anibeam_core::time::now_secs();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    listed_ago(&core, 400 * DAY);
    for n in 1..=5 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - (6 - n) * 7_200);
    }
    fixtures::insert_view(&core, series, "5", now - 7_200 - 1_000);

    let d = detail(&core, series);
    assert_eq!(d.next_up, Some(files[5]));
    assert!(d.asks_rewatch && d.rewatch_under_way && d.card.rewatching);

    assert!(matches!(
        core.call(Call::StopRewatch { series }).unwrap(),
        Reply::Ok
    ));
    let d = detail(&core, series);
    assert!(!d.rewatch_under_way && !d.card.rewatching);
    assert_eq!(d.next_up, None);

    // The sitting it was said for is no rewatch either; the next day's is
    fixtures::insert_view(&core, series, "6", now);
    for (hours, rewatching) in [(1, false), (20, true)] {
        core.store()
            .write(move |c| {
                c.execute(
                    "UPDATE rewatches SET stopped_at = ?1",
                    [now - hours * 3_600],
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(detail(&core, series).rewatch_under_way, rewatching);
    }
    assert!(http.requests().is_empty());
}

/// With no tracker the list kept here holds the rewatch: where it began, what
/// is finished from then on, and a count set by hand, which leaves the first
/// watch's history alone. The last episode completes the show again.
#[test]
fn the_list_kept_here_holds_a_rewatch() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let (series, files) = library(&core);
    let now = anibeam_core::time::now_secs();
    for n in 1..=12 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - 30 * DAY + n);
    }
    core.call(Call::SetListStatus {
        series,
        status: ListStatus::Completed,
    })
    .unwrap();
    core.call(Call::StartRewatch {
        series,
        episode: 3.0,
    })
    .unwrap();
    let d = detail(&core, series);
    assert_eq!(d.card.list_status, Some(ListStatus::Repeating));
    assert_eq!((d.next_up, watched(&d)), (Some(files[2]), 2));

    fixtures::insert_completed(&core, series, "3", now + 5);
    let d = detail(&core, series);
    assert_eq!((d.next_up, watched(&d)), (Some(files[3]), 3));

    core.call(Call::SetProgress {
        series,
        progress: 6,
        season: None,
    })
    .unwrap();
    assert_eq!(detail(&core, series).next_up, Some(files[6]));
    let kept: i64 = core
        .store()
        .read(|c| Ok(c.query_row("SELECT count(*) FROM completed", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(kept, 12);

    for (key, status) in [("11", ListStatus::Repeating), ("12", ListStatus::Completed)] {
        core.store()
            .write(move |c| {
                anibeam_core::trackers::local::finish_rewatch(c, 1, series, key, now + 9)
            })
            .unwrap();
        assert_eq!(detail(&core, series).card.list_status, Some(status));
    }

    // From the menu a finished show starts over at its first episode
    core.call(Call::SetListStatus {
        series,
        status: ListStatus::Repeating,
    })
    .unwrap();
    let d = detail(&core, series);
    assert_eq!((d.next_up, watched(&d)), (Some(files[0]), 0));
}

/// A film is watched again in one sitting, and a show being watched is no
/// rewatch: neither is asked about.
#[test]
fn only_a_finished_show_is_asked_about() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let (series, _) = library(&core);
    assert!(!detail(&core, series).asks_rewatch);
    core.call(Call::SetListStatus {
        series,
        status: ListStatus::Watching,
    })
    .unwrap();
    assert!(!detail(&core, series).asks_rewatch);

    let src = fixtures::insert_source(&core, "/films");
    let film = fixtures::insert_series(&core, src, SeriesKind::Movie, "/films/Film.mkv", "Film");
    let now = anibeam_core::time::now_secs();
    fixtures::insert_episode_file(&core, film, "/films/Film.mkv", 1.0, now);
    core.call(Call::SetListStatus {
        series: film,
        status: ListStatus::Completed,
    })
    .unwrap();
    assert!(!detail(&core, film).asks_rewatch);
}
