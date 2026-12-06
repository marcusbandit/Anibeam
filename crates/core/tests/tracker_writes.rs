//! Marks, progress and scores: the guards that answer before a request is
//! made, the writes that go to every connected tracker, and what a failed
//! tracker leaves behind. Both trackers are connected through the fixtures
//! rather than through a flow, so these tests are about the writes alone.

mod common;
use common::{job_of, started};
mod fixtures;

use anibeam_core::net::{Body, FakeHttp, Method};
use anibeam_core::*;

/// One matched series, both ids carried, twelve episodes published, and the
/// file it needs to be listed at all.
fn library(core: &Core) -> u64 {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    fixtures::insert_episode_file(core, series, "/lib/Bebop/01.mkv", 1.0, now);
    fixtures::media(1, "Cowboy Bebop")
        .episodes(12)
        .score(86)
        .insert(core);
    fixtures::match_series(core, series, Some(1), Some(21));
    series
}

/// Every GraphQL request whose query names `operation`, newest last, as the
/// variables it carried.
fn graphql_variables(http: &FakeHttp, operation: &str) -> Vec<serde_json::Value> {
    http.requests()
        .into_iter()
        .filter_map(|r| match r.body {
            Some(Body::Json(v)) if v["query"].as_str().is_some_and(|q| q.contains(operation)) => {
                Some(v["variables"].clone())
            }
            _ => None,
        })
        .collect()
}

/// Every MAL list write, as the form it carried.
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

fn outcome(outcomes: &[TrackerOutcome], t: Tracker) -> TrackerOutcome {
    outcomes
        .iter()
        .find(|o| o.tracker == t)
        .unwrap_or_else(|| panic!("no {t:?} outcome in {outcomes:?}"))
        .clone()
}

/// The monotonic guard answers off the cache, before a request is made.
#[test]
fn a_mark_the_list_already_covers_is_refused_at_once() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);

    let err = core
        .call(Call::MarkEpisode {
            series,
            episode: 12.0,
        })
        .err()
        .unwrap();
    assert_eq!(
        err,
        CoreError::Refused {
            reason: Refusal::NotNewer
        }
    );
    assert!(http.requests().is_empty());
}

/// A hidden series is absent from every tracker write, whichever id carries
/// it.
#[test]
fn a_hidden_series_is_refused() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    core.call(Call::SetHidden {
        series,
        hidden: true,
    })
    .unwrap();

    for call in [
        Call::MarkEpisode {
            series,
            episode: 3.0,
        },
        Call::SetProgress {
            series,
            progress: 3,
            season: None,
        },
        Call::SetScore {
            series,
            score: Some(8.0),
        },
        Call::SetListStatus {
            series,
            status: ListStatus::Dropped,
        },
    ] {
        assert_eq!(
            core.call(call).err().unwrap(),
            CoreError::Refused {
                reason: Refusal::Hidden
            }
        );
    }
    assert!(http.requests().is_empty());
}

/// Nothing to write to: an unmatched series carries neither id. Progress, a
/// score and a status are kept here instead.
#[test]
fn an_unmatched_series_is_refused() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Nothing", "Nothing");
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");

    assert_eq!(
        core.call(Call::MarkEpisode {
            series,
            episode: 1.0
        })
        .err()
        .unwrap(),
        CoreError::Refused {
            reason: Refusal::NoMatch
        }
    );
    // Progress, a score and a status still land: on this device, with no
    // job (#213)
    assert_eq!(
        core.call(Call::SetProgress {
            series,
            progress: 1,
            season: None,
        })
        .unwrap(),
        Reply::Ok
    );
    assert_eq!(
        core.call(Call::SetScore {
            series,
            score: None
        })
        .unwrap(),
        Reply::Ok
    );
    assert!(http.requests().is_empty());
}

/// On a matched show with no tracker connected, `SetProgress` falls back to
/// local completion on this device (the same way `SetScore` and `SetListStatus`
/// do, #1569), so episodes can still be marked and unmarked offline.
#[test]
fn set_progress_marks_locally_when_no_tracker_is_connected() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    for ep in 2..=3 {
        fixtures::insert_episode_file(
            &core,
            series,
            &format!("/lib/Bebop/{ep:02}.mkv"),
            f64::from(ep),
            1_700_000_000 + i64::from(ep),
        );
    }

    assert_eq!(
        core.call(Call::SetProgress {
            series,
            progress: 2,
            season: None,
        })
        .unwrap(),
        Reply::Ok
    );
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    let watched: Vec<bool> = detail.episodes.iter().map(|e| e.watched).collect();
    assert_eq!(watched, vec![true, true, false]);
    assert!(
        detail.card.cubes.starts_with("lld"),
        "expected lld prefix, got {}",
        detail.card.cubes
    );

    assert_eq!(
        core.call(Call::SetProgress {
            series,
            progress: 0,
            season: None,
        })
        .unwrap(),
        Reply::Ok
    );
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    assert!(detail.episodes.iter().all(|e| !e.watched));
    assert!(
        detail.card.cubes.starts_with("ddd"),
        "expected ddd prefix, got {}",
        detail.card.cubes
    );
    assert!(http.requests().is_empty());
}

/// Episode nought or below is the caller's mistake, and so is a score off
/// the ten point scale.
#[test]
fn an_impossible_episode_or_score_is_invalid() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");

    for episode in [0.0, 0.5, -1.0, f64::NAN] {
        let err = core
            .call(Call::MarkEpisode { series, episode })
            .err()
            .unwrap();
        assert!(
            matches!(&err, CoreError::Invalid { field, .. } if field == "episode"),
            "{episode} gave {err:?}"
        );
    }
    for score in [-0.1, 10.5, f64::INFINITY] {
        let err = core
            .call(Call::SetScore {
                series,
                score: Some(score),
            })
            .err()
            .unwrap();
        assert!(
            matches!(&err, CoreError::Invalid { field, .. } if field == "score"),
            "{score} gave {err:?}"
        );
    }
    assert!(http.requests().is_empty());
}

// Rewatches and notes (#211) -------------------------------------------

/// The cached entry's own timestamp, put back by `secs`, as if the list
/// last changed that long ago.
fn age_entry(core: &Core, tracker: &str, media_id: u64, secs: i64) {
    let tracker = tracker.to_string();
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE tracker_entries SET updated_at = updated_at - ?3 WHERE tracker = ?1 AND media_id = ?2",
                rusqlite::params![tracker, media_id as i64, secs],
            )?;
            Ok(())
        })
        .unwrap();
}

/// Two marks of one rewatch finish (the rule at the end and the player's
/// button, say) count one rewatch: the second finds the first still writing
/// and answers with its job, or, once that job is done, finds the list
/// covering the finish and is refused. The cached progress sits below the
/// last episode, so a plain mark would not be covered and its write would
/// race the rewatch's (#1042).
#[test]
fn a_second_mark_of_one_rewatch_finish_counts_one_rewatch() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 11, "completed", None);
    age_entry(&core, "anilist", 1, 30 * 86_400);
    fixtures::insert_completed(&core, series, "1", anibeam_core::time::now_secs());

    http.push_for(
        "anilist",
        200,
        r#"{"data":{"MediaList":{"progress":11,"status":"COMPLETED","repeat":1,"startedAt":{"year":2025},"completedAt":{"year":2025}}}}"#,
    );
    http.push_for(
        "anilist",
        200,
        r#"{"data":{"SaveMediaListEntry":{"id":9,"progress":12,"status":"COMPLETED"}}}"#,
    );

    let mark = Call::MarkEpisode {
        series,
        episode: 12.0,
    };
    let job = started(&core, mark.clone());
    let second = core.call(mark);
    let done = common::wait_job(&c, job);
    assert!(matches!(done.body, EventBody::Marked { .. }), "{done:?}");
    match second {
        Ok(Reply::Started { job: same }) => assert_eq!(same, job, "the first mark's job"),
        Err(CoreError::Refused {
            reason: Refusal::NotNewer,
        }) => {}
        other => panic!("{other:?}"),
    }
    assert_eq!(
        graphql_variables(&http, "SaveMediaListEntry"),
        vec![
            serde_json::json!({ "mediaId": 1, "progress": 12, "status": "COMPLETED", "repeat": 2 })
        ]
    );
}

/// Playing only the last episode of a completed show again is not a
/// rewatch: the mark is refused before a request, as any covered mark is.
#[test]
fn the_last_episode_alone_again_is_not_a_rewatch() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::insert_episode_file(
        &core,
        series,
        "/lib/Bebop/12.mkv",
        12.0,
        anibeam_core::time::now_secs(),
    );
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    age_entry(&core, "anilist", 1, 30 * 86_400);
    fixtures::insert_completed(&core, series, "12", anibeam_core::time::now_secs());

    let err = core
        .call(Call::MarkEpisode {
            series,
            episode: 12.0,
        })
        .err()
        .unwrap();
    assert_eq!(
        err,
        CoreError::Refused {
            reason: Refusal::NotNewer
        }
    );
    assert!(http.requests().is_empty());
}

/// A show the person put on Completed by hand partway through, then
/// finished here from where they were, was watched once: only a run from
/// the first episode is a rewatch, and a list with no stamp is no evidence.
#[test]
fn finishing_after_completing_by_hand_is_not_a_rewatch() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    let now = anibeam_core::time::now_secs();
    fixtures::insert_episode_file(&core, series, "/lib/Bebop/11.mkv", 11.0, now);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    age_entry(&core, "anilist", 1, 30 * 86_400);
    fixtures::insert_completed(&core, series, "11", now);
    let refused = |core: &Core| {
        core.call(Call::MarkEpisode {
            series,
            episode: 12.0,
        })
        .err()
            == Some(CoreError::Refused {
                reason: Refusal::NotNewer,
            })
    };
    assert!(refused(&core));

    // Episode 1 again, but the cached entry carries no stamp to compare.
    fixtures::insert_completed(&core, series, "1", now);
    core.store()
        .write(|c| {
            c.execute("UPDATE tracker_entries SET updated_at = NULL", [])?;
            Ok(())
        })
        .unwrap();
    assert!(refused(&core));
    assert!(http.requests().is_empty());
}

/// A film finished, then marked again the same evening, is the same
/// viewing; a day later it is a rewatch.
#[test]
fn a_film_counts_again_only_once_the_list_has_stood_still() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, "/lib");
    let film = fixtures::insert_series(&core, src, SeriesKind::Movie, "/lib/Film.mkv", "Film");
    fixtures::insert_episode_file(&core, film, "/lib/Film.mkv", 1.0, now);
    fixtures::media(5, "Film")
        .episodes(1)
        .format("MOVIE")
        .insert(&core);
    fixtures::match_series(&core, film, Some(5), None);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 5, 1, "completed", None);

    let mark = |core: &Core| {
        core.call(Call::MarkEpisode {
            series: film,
            episode: 1.0,
        })
    };
    assert!(mark(&core).is_err());

    age_entry(&core, "anilist", 5, 86_400);
    http.push_for(
        "anilist",
        200,
        r#"{"data":{"MediaList":{"progress":1,"status":"COMPLETED","repeat":0,"startedAt":{"year":2025},"completedAt":{"year":2025}}}}"#,
    );
    http.push_for(
        "anilist",
        200,
        r#"{"data":{"SaveMediaListEntry":{"id":9}}}"#,
    );
    let job = job_of(mark(&core).unwrap());
    common::wait_job(&c, job);
    assert_eq!(
        graphql_variables(&http, "SaveMediaListEntry"),
        vec![
            serde_json::json!({ "mediaId": 5, "progress": 1, "status": "COMPLETED", "repeat": 1 })
        ]
    );
    // The count moved the list's stamp, so the same viewing marked again
    // is refused before a request.
    assert!(mark(&core).is_err());
    assert_eq!(graphql_variables(&http, "SaveMediaListEntry").len(), 1);
}

/// Notes on a show the list does not hold would add it to the list, so
/// that tracker says so and nothing is written.
#[test]
fn notes_on_a_show_not_on_the_list_write_nothing() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    http.push_for(
        "anilist",
        404,
        r#"{"errors":[{"message":"Not Found.","status":404}],"data":{"MediaList":null}}"#,
    );
    let job = started(
        &core,
        Call::SetSeriesNotes {
            series,
            notes: "later".into(),
        },
    );
    let done = common::wait_job(&c, job);
    match done.body {
        EventBody::NotesSet { outcomes, .. } => {
            assert!(!outcomes[0].ok);
            assert!(
                outcomes[0]
                    .message
                    .as_deref()
                    .unwrap_or("")
                    .contains("Add it to a list"),
                "{outcomes:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(graphql_variables(&http, "notes: $notes").is_empty());
}

// MAL behind, and MAL ids AniList does not carry (#782) ----------------------

/// A series AniList gave no MAL id, with only MAL connected.
fn anilist_only(core: &Core) -> u64 {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    fixtures::insert_episode_file(core, series, "/lib/Bebop/01.mkv", 1.0, now);
    fixtures::media(1, "Cowboy Bebop").episodes(26).insert(core);
    fixtures::match_series(core, series, Some(1), None);
    fixtures::connect_tracker(core, Tracker::Mal, 7, "mtok");
    series
}

fn no_match() -> TrackerOutcome {
    TrackerOutcome {
        tracker: Tracker::Mal,
        ok: false,
        progress: None,
        reason: Some(Refusal::NoMatch),
        message: None,
    }
}

fn searches(http: &FakeHttp) -> usize {
    http.requests()
        .iter()
        .filter(|r| r.url.contains("/anime?q="))
        .count()
}

fn saved_lookup(core: &Core) -> Option<Option<i64>> {
    core.store()
        .read(|c| {
            use rusqlite::OptionalExtension;
            Ok(c.query_row(
                "SELECT mal_id FROM mal_lookups WHERE anilist_id = 1",
                [],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()?)
        })
        .unwrap()
}

fn mark(
    core: &Core,
    c: &anibeam_core::events::Collector,
    series: u64,
    episode: f64,
) -> Vec<TrackerOutcome> {
    let job = started(core, Call::MarkEpisode { series, episode });
    match common::wait_job(c, job).body {
        EventBody::Marked { outcomes, .. } => outcomes,
        other => panic!("{other:?}"),
    }
}

/// A search with no sure answer writes nowhere, says so as MAL's NoMatch,
/// and is kept as no answer, so the show is not searched again and the next
/// mark is refused at once.
#[test]
fn a_search_with_no_sure_answer_is_not_asked_again() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = anilist_only(&core);

    // Two results that both fit are as good as none.
    http.push_for(
        "/anime?q=",
        200,
        r#"{"data":[
            {"node":{"id":21,"title":"Cowboy Bebop","media_type":"tv"}},
            {"node":{"id":22,"title":"Cowboy Bebop","media_type":"tv"}}
        ]}"#,
    );
    let outcomes = mark(&core, &c, series, 3.0);
    assert_eq!(outcomes, vec![no_match()]);
    assert!(mal_forms(&http).is_empty());
    assert_eq!(saved_lookup(&core), Some(None));

    let requests = http.requests().len();
    assert_eq!(
        core.call(Call::MarkEpisode {
            series,
            episode: 4.0
        })
        .err()
        .unwrap(),
        CoreError::NotConnected {
            tracker: Tracker::Anilist
        }
    );
    assert_eq!(http.requests().len(), requests);
}

/// A search that fails is MAL's failed outcome and keeps nothing, so the
/// next mark searches again.
#[test]
fn a_failed_search_is_tried_again_next_time() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = anilist_only(&core);

    http.push_for("/anime?q=", 500, "oops");
    let outcomes = mark(&core, &c, series, 3.0);
    let mal = outcome(&outcomes, Tracker::Mal);
    assert!(!mal.ok);
    assert!(mal.message.is_some());
    assert_eq!(saved_lookup(&core), None);

    http.push_for("/anime?q=", 200, r#"{"data":[]}"#);
    let outcomes = mark(&core, &c, series, 3.0);
    assert_eq!(outcomes, vec![no_match()]);
    assert_eq!(searches(&http), 2);
    assert_eq!(saved_lookup(&core), Some(None));
}
