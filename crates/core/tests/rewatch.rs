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
    assert!(before.asks_rewatch == files && !before.rewatch_under_way);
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
            season: None,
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
    assert!(d.rewatch_under_way && d.asks_rewatch.is_empty());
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
    assert!(d.asks_rewatch == files && d.rewatch_under_way && d.card.rewatching);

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

/// A special beside the seasons is no place in a rewatch kept here: ticking
/// one leaves the rewatch where it is, and one watched before stays watched.
#[test]
fn a_special_leaves_the_rewatch_kept_here_where_it_is() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let (series, files) = library(&core);
    for n in 1..=3 {
        let path = format!("/lib/Bebop/S00E{n:02}.mkv");
        fixtures::insert_file(&core, series, &path, f64::from(n), Some(0), "episode", 0);
    }
    let long_ago = anibeam_core::time::now_secs() - 30 * DAY;
    for n in 1..=12 {
        fixtures::insert_completed(&core, series, &n.to_string(), long_ago);
    }
    fixtures::insert_completed(&core, series, "S00E01", long_ago);
    for call in [
        Call::SetListStatus {
            series,
            status: ListStatus::Completed,
        },
        Call::StartRewatch {
            series,
            episode: 9.0,
            season: None,
        },
    ] {
        core.call(call).unwrap();
    }
    let seen = || {
        let d = detail(&core, series);
        let special = |e: &&Episode| e.season == Some(0) && e.watched;
        let specials = d.episodes.iter().filter(special).count();
        (specials, watched(&d) - specials, d.next_up)
    };
    assert_eq!(seen(), (1, 8, Some(files[8])));
    for (progress, specials) in [(2, 2), (3, 3), (0, 0)] {
        core.call(Call::SetProgress {
            series,
            progress,
            season: Some(0),
            episode: None,
        })
        .unwrap();
        let (ticked, place, _) = seen();
        assert_eq!((ticked, place), (specials, 8));
    }
    assert_eq!(
        detail(&core, series).card.list_status,
        Some(ListStatus::Repeating)
    );
}

/// A folder of nothing but specials is rewatched like any other: it goes on
/// from the special asked for, and its last one ends it.
#[test]
fn a_rewatch_of_specials_ends_at_the_last() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Example Show");
    for n in 1..=6 {
        let path = format!("/lib/Show/Example Show S00E{n:02}.mkv");
        fixtures::insert_file(&core, series, &path, f64::from(n), Some(0), "episode", 0);
    }
    let status = |status| Call::SetListStatus { series, status };
    core.call(status(ListStatus::Completed)).unwrap();
    let again = Call::StartRewatch {
        series,
        episode: 3.0,
        season: Some(0),
    };
    core.call(again).unwrap();
    for (progress, status) in [(4, ListStatus::Repeating), (6, ListStatus::Completed)] {
        assert_eq!(
            detail(&core, series).card.list_status,
            Some(ListStatus::Repeating)
        );
        let season = Some(0);
        core.call(Call::SetProgress {
            series,
            progress,
            season,
            episode: None,
        })
        .unwrap();
        assert_eq!(detail(&core, series).card.list_status, Some(status));
    }
}

/// The player's button on the show's last episode ends a rewatch kept here, in
/// a later season too, as playing it to the end does (#2165).
#[test]
fn the_players_button_on_the_last_episode_ends_the_rewatch() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Example Show");
    for (season, n) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        let path = format!("/lib/Show/Example Show S{season:02}E{n:02}.mkv");
        fixtures::insert_file(
            &core,
            series,
            &path,
            f64::from(n),
            Some(season),
            "episode",
            0,
        );
    }
    fixtures::media(4242, "Example Show")
        .episodes(2)
        .insert(&core);
    fixtures::match_series(&core, series, Some(4242), None);
    let status = |status| Call::SetListStatus { series, status };
    core.call(status(ListStatus::Completed)).unwrap();
    let again = Call::StartRewatch {
        series,
        episode: 1.0,
        season: Some(2),
    };
    core.call(again).unwrap();
    for (episode, status) in [(1.0, ListStatus::Repeating), (2.0, ListStatus::Completed)] {
        let season = Some(2);
        core.call(Call::MarkEpisode {
            series,
            episode,
            season,
        })
        .unwrap();
        assert_eq!(detail(&core, series).card.list_status, Some(status));
    }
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
        season: None,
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
        episode: None,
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
                anibeam_core::trackers::local::finish_rewatch(c, 1, series, key, false, now + 9)
            })
            .unwrap();
        assert_eq!(detail(&core, series).card.list_status, Some(status));
    }

    // From the menu a finished show starts over at its first episode. Every
    // finish so far is made older, as one before a rewatch is.
    core.store()
        .write(move |c| {
            c.execute("UPDATE completed SET at = ?1", [now - DAY])?;
            Ok(())
        })
        .unwrap();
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
    assert!(detail(&core, series).asks_rewatch.is_empty());
    core.call(Call::SetListStatus {
        series,
        status: ListStatus::Watching,
    })
    .unwrap();
    assert!(detail(&core, series).asks_rewatch.is_empty());

    let src = fixtures::insert_source(&core, "/films");
    let film = fixtures::insert_series(&core, src, SeriesKind::Movie, "/films/Film.mkv", "Film");
    let now = anibeam_core::time::now_secs();
    fixtures::insert_episode_file(&core, film, "/films/Film.mkv", 1.0, now);
    core.call(Call::SetListStatus {
        series: film,
        status: ListStatus::Completed,
    })
    .unwrap();
    assert!(detail(&core, film).asks_rewatch.is_empty());
}

/// Two seasons in one folder. The list kept here holds both, so a rewatch
/// from the second goes on there; a tracker's entry finishes the first alone,
/// so an episode of the second is not asked about.
#[test]
fn a_rewatch_knows_its_season() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Two", "Two");
    let mut files = Vec::new();
    for (season, number) in [(1, 0), (1, 1), (1, 2), (1, 3), (2, 1), (2, 2), (2, 3)] {
        let path = format!("/lib/Two/S{season:02}E{number:02}.mkv");
        let number = f64::from(number);
        files.push(fixtures::insert_file(
            &core,
            series,
            &path,
            number,
            Some(season),
            "episode",
            1,
        ));
    }
    let status = |status| {
        core.call(Call::SetListStatus { series, status }).unwrap();
    };
    status(ListStatus::Completed);
    assert_eq!(detail(&core, series).asks_rewatch, files);

    core.call(Call::StartRewatch {
        series,
        episode: 2.0,
        season: Some(2),
    })
    .unwrap();
    let seen = |core: &Core| -> Vec<u64> {
        let d = detail(core, series);
        let watched = d.episodes.iter().filter(|e| e.watched);
        watched.map(|e| e.file).collect()
    };
    assert_eq!(detail(&core, series).next_up, Some(files[5]));
    assert_eq!(seen(&core), files[1..5]);

    // The last one marked by hand ends it
    let mark = |progress, season| {
        core.call(Call::SetProgress {
            series,
            progress,
            season: Some(season),
            episode: None,
        })
        .unwrap();
        detail(&core, series).card.list_status
    };
    assert_eq!(mark(3, 1), Some(ListStatus::Repeating));
    assert_eq!(detail(&core, series).next_up, Some(files[4]));
    assert_eq!(mark(3, 2), Some(ListStatus::Completed));

    // Started from the menu nothing is seen again yet, an episode 0 neither
    status(ListStatus::Repeating);
    assert!(seen(&core).is_empty());

    fixtures::media(7, "Two").episodes(3).insert(&core);
    fixtures::match_series(&core, series, Some(7), None);
    fixtures::insert_tracker_entry(&core, "anilist", 7, 3, "completed", None);
    assert_eq!(detail(&core, series).asks_rewatch, files[..4]);
}

/// Five of twelve on disk: the newest file is not the last episode.
#[test]
fn a_show_partly_on_disk_is_not_over_at_its_newest_file() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Part", "Part");
    for n in 1..=5 {
        fixtures::insert_episode_file(&core, series, &format!("/lib/Part/{n}.mkv"), n.into(), 1);
    }
    let last = |number: f64| {
        core.store()
            .read(|c| anibeam_core::trackers::local::is_last(c, series, 1, number, false))
            .unwrap()
    };
    assert!(last(5.0));
    fixtures::media(1, "Part").episodes(12).insert(&core);
    fixtures::match_series(&core, series, Some(1), None);
    assert!(!last(5.0) && last(12.0));
}

/// MyAnimeList alone gives no length here, so the count the rewatch lowered
/// is what going back to Completed fills in again.
#[test]
fn a_show_of_unknown_length_gets_its_count_back() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = library(&core);
    fixtures::match_series(&core, series, None, Some(21));
    fixtures::connect_tracker(&core, Tracker::Mal, 43, "mtok");
    for (reply, call) in [
        (
            r#"{"my_list_status":{"status":"completed","num_episodes_watched":24}}"#,
            Call::StartRewatch {
                series,
                episode: 1.0,
                season: None,
            },
        ),
        (
            r#"{"my_list_status":{"status":"watching","is_rewatching":true,"num_episodes_watched":0}}"#,
            Call::StopRewatch { series },
        ),
    ] {
        http.push_for("myanimelist", 200, reply);
        http.push_for("myanimelist", 200, r#"{"status":"watching"}"#);
        let job = job_of(core.call(call).unwrap());
        common::wait_job(&c, job);
    }
    let counts: Vec<String> = mal_forms(&http)
        .into_iter()
        .flatten()
        .filter(|(name, _)| name == "num_watched_episodes")
        .map(|(_, value)| value)
        .collect();
    assert_eq!(counts, ["0", "24"]);
}

/// A rewatch on the list kept here goes into an export with its place, comes
/// out of it in another library, and moves up to a tracker with its count.
#[test]
fn a_rewatch_keeps_its_place_when_it_travels() {
    let (dir, core, c) = common::open_core();
    let (series, _) = library(&core);
    let now = anibeam_core::time::now_secs();
    core.call(Call::StartRewatch {
        series,
        episode: 5.0,
        season: None,
    })
    .unwrap();
    let count = |core: &Core, series: u64| {
        core.store()
            .read(|c| anibeam_core::trackers::local::rewatched(c, 1, series))
            .unwrap()
    };
    assert_eq!(count(&core, series), 4);
    // Five and six since then
    core.store()
        .write(move |c| {
            c.execute("UPDATE rewatches SET began_at = ?1", [now - DAY])?;
            Ok(())
        })
        .unwrap();
    for n in 5..=6 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - 60 + n);
    }
    assert_eq!(count(&core, series), 6);

    let path = dir.path().join("out.json").to_string_lossy().into_owned();
    let export = Call::Export {
        path: path.clone(),
        private: true,
    };
    common::wait_job(&c, common::started(&core, export));
    let (_other, fresh, events) = common::open_core();
    common::wait_job(&events, common::started(&fresh, Call::Import { path }));
    let row: (i64, u32, Option<u32>) = fresh
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT began_at, progress, season FROM rewatches",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .unwrap();
    assert_eq!(row, (now - DAY, 4, None));
}
