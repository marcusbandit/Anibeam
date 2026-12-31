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
            season: None,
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
            season: None,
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
            episode: 1.0,
            season: None,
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
            .call(Call::MarkEpisode {
                series,
                episode,
                season: None,
            })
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

/// With MyAnimeList the main tracker and signed out, a rewatch is judged by
/// the list the mark reaches (#1416).
#[test]
fn a_rewatch_counts_on_anilist_while_the_main_tracker_is_signed_out() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    core.call(Call::SetMainTracker {
        tracker: Tracker::Mal,
    })
    .unwrap();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    age_entry(&core, "anilist", 1, 30 * 86_400);
    fixtures::insert_completed(&core, series, "1", anibeam_core::time::now_secs());
    entry(&http, 12, "COMPLETED", 0);
    saved(&http);

    let outcomes = mark(&core, &c, series, 12.0);
    assert!(outcome(&outcomes, Tracker::Anilist).ok, "{outcomes:?}");
    let sent = graphql_variables(&http, "SaveMediaListEntry");
    assert_eq!(sent[0]["repeat"], 1, "{sent:?}");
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
        season: None,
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
            season: None,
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
            season: None,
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
            season: None,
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
    let job = started(
        core,
        Call::MarkEpisode {
            series,
            episode,
            season: None,
        },
    );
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
            episode: 4.0,
            season: None,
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

// Marks a tracker could not be told of (#2082) --------------------------------

/// AniList's answer to a write's first read, of an entry last changed long
/// ago.
fn entry(http: &FakeHttp, progress: u32, status: &str, repeat: u32) {
    entry_changed(http, progress, status, repeat, 1);
}

fn entry_changed(http: &FakeHttp, progress: u32, status: &str, repeat: u32, at: i64) {
    http.push_for(
        "anilist",
        200,
        format!(
            r#"{{"data":{{"MediaList":{{"progress":{progress},"status":"{status}","repeat":{repeat},"updatedAt":{at},"startedAt":{{"year":2025}},"completedAt":{{"year":2025}}}}}}}}"#
        ),
    );
}

/// AniList's answer to a save.
fn saved(http: &FakeHttp) {
    http.push_for(
        "anilist",
        200,
        r#"{"data":{"SaveMediaListEntry":{"id":9}}}"#,
    );
}

/// The whole list, as a refresh reads it: one show at this progress.
fn whole_list(http: &FakeHttp, progress: u32, status: &str, repeat: u32) {
    http.push_for(
        "anilist",
        200,
        format!(
            r#"{{"data":{{"MediaListCollection":{{"lists":[{{"entries":[{{"progress":{progress},"status":"{status}","score":0,"repeat":{repeat},"media":{{"id":1}}}}]}}]}}}}}}"#
        ),
    );
}

/// The progress of every save AniList was sent, oldest first.
fn sent(http: &FakeHttp) -> Vec<u64> {
    graphql_variables(http, "SaveMediaListEntry")
        .iter()
        .filter_map(|v| v["progress"].as_u64())
        .collect()
}

/// AniList at episode 3 of the show, the marks of `episodes` lost to it one
/// after the other.
fn watched_in_an_outage(
    http: &FakeHttp,
    core: &Core,
    c: &anibeam_core::events::Collector,
    episodes: &[f64],
) -> u64 {
    let series = library(core);
    fixtures::connect_tracker(core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(core, "anilist", 1, 3, "watching", None);
    for episode in episodes {
        http.push_for("anilist", 502, "Bad Gateway");
        let outcomes = mark(core, c, series, *episode);
        assert!(!outcome(&outcomes, Tracker::Anilist).ok);
    }
    assert!(sent(http).is_empty());
    series
}

fn refresh(core: &Core, c: &anibeam_core::events::Collector) {
    let job = started(core, Call::RefreshProgress { tracker: None });
    common::wait_job(c, job);
    sending_done(c);
}

/// Waits for the job a refresh starts to send what is owed.
fn sending_done(c: &anibeam_core::events::Collector) {
    let marks = |events: &[Event], phase: JobPhase| {
        events
            .iter()
            .filter_map(|e| e.job.as_ref())
            .filter(|j| j.kind == JobKind::Mark && j.phase == phase)
            .count()
    };
    assert!(c.wait_for(
        |e| marks(e, JobPhase::Started) == marks(e, JobPhase::Finished),
        std::time::Duration::from_secs(30),
    ));
}

/// Three episodes watched while AniList is down reach it as the last of
/// them, once, when the list is next read, and the card follows.
#[test]
fn marks_made_in_an_outage_are_sent_once_it_is_over() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = watched_in_an_outage(&http, &core, &c, &[4.0, 5.0, 6.0]);

    // Still down, for the list and for the mark: nothing is lost by trying
    http.push_for("anilist", 502, "Bad Gateway");
    http.push_for("anilist", 502, "Bad Gateway");
    refresh(&core, &c);
    assert!(sent(&http).is_empty());

    whole_list(&http, 3, "CURRENT", 0);
    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    assert_eq!(sent(&http), vec![6]);
    let card = common::cards(&core, Tab::All, false)
        .into_iter()
        .find(|card| card.id == series)
        .unwrap();
    assert_eq!(card.watched, Some(6));

    // Nothing is owed any more: a list just read asks for nothing
    let requests = http.requests().len();
    refresh(&core, &c);
    assert_eq!(http.requests().len(), requests);
}

/// A save that landed before its answer was lost is not sent again, and a
/// list that went further by itself is not moved back.
#[test]
fn a_kept_mark_never_moves_a_list_back() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    watched_in_an_outage(&http, &core, &c, &[6.0]);

    whole_list(&http, 8, "CURRENT", 0);
    entry(&http, 8, "CURRENT", 0);
    refresh(&core, &c);
    assert!(sent(&http).is_empty());

    let requests = http.requests().len();
    refresh(&core, &c);
    assert_eq!(http.requests().len(), requests, "crossed off");
}

/// A count set by hand after the outage replaces the mark kept from it.
#[test]
fn a_count_set_by_hand_replaces_a_kept_mark() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = watched_in_an_outage(&http, &core, &c, &[6.0]);

    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    let job = started(
        &core,
        Call::SetProgress {
            series,
            progress: 4,
            season: None,
        },
    );
    common::wait_job(&c, job);
    assert_eq!(sent(&http), vec![4]);

    whole_list(&http, 4, "CURRENT", 0);
    refresh(&core, &c);
    assert_eq!(sent(&http), vec![4]);
}

/// A count set by hand while AniList is still down takes the mark back, even
/// though it does not land itself.
#[test]
fn a_correction_that_fails_still_takes_a_kept_mark_back() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = watched_in_an_outage(&http, &core, &c, &[6.0]);
    http.push_for("anilist", 502, "Bad Gateway");
    let job = started(
        &core,
        Call::SetProgress {
            series,
            progress: 4,
            season: None,
        },
    );
    common::wait_job(&c, job);

    whole_list(&http, 3, "CURRENT", 0);
    refresh(&core, &c);
    assert!(sent(&http).is_empty());
}

/// A higher count set by hand that fails too leaves the mark kept before it.
#[test]
fn a_higher_count_that_fails_leaves_a_kept_mark() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = watched_in_an_outage(&http, &core, &c, &[6.0]);
    http.push_for("anilist", 502, "Bad Gateway");
    let job = started(
        &core,
        Call::SetProgress {
            series,
            progress: 7,
            season: None,
        },
    );
    common::wait_job(&c, job);

    whole_list(&http, 3, "CURRENT", 0);
    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    assert_eq!(sent(&http), vec![6]);
}

/// A status set after the outage comes after the mark, as it was made, so
/// the show ends dropped at the episode it was watched to.
#[test]
fn a_status_waits_for_the_mark_kept_before_it() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = watched_in_an_outage(&http, &core, &c, &[6.0]);

    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    entry(&http, 6, "CURRENT", 0);
    saved(&http);
    let job = started(
        &core,
        Call::SetListStatus {
            series,
            status: ListStatus::Dropped,
        },
    );
    common::wait_job(&c, job);
    let saves = graphql_variables(&http, "SaveMediaListEntry");
    assert_eq!(saves.len(), 2, "{saves:?}");
    assert_eq!(saves[0]["progress"], 6);
    assert_eq!(saves[1]["status"], "DROPPED");
}

/// The end of a rewatch whose save landed but whose answer was lost counts
/// one rewatch, not two.
#[test]
fn a_kept_rewatch_is_counted_once() {
    for landed in [false, true] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let series = library(&core);
        fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
        fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
        age_entry(&core, "anilist", 1, 30 * 86_400);
        fixtures::insert_completed(&core, series, "1", anibeam_core::time::now_secs());
        entry(&http, 12, "COMPLETED", 0);
        http.push_for("anilist", 504, "Gateway Timeout");
        mark(&core, &c, series, 12.0);

        let repeat = u32::from(landed);
        let before = sent(&http).len();
        whole_list(&http, 12, "COMPLETED", repeat);
        entry(&http, 12, "COMPLETED", repeat);
        saved(&http);
        refresh(&core, &c);
        let after = graphql_variables(&http, "SaveMediaListEntry").split_off(before);
        match landed {
            true => assert!(after.is_empty(), "{after:?}"),
            false => assert_eq!(after[0]["repeat"], 1),
        }
    }
}

/// A show dropped on AniList's own site after the outage stays dropped,
/// where one only put on hold long before is picked up again.
#[test]
fn a_kept_mark_gives_way_to_a_later_change() {
    for (changed, expected) in [(i64::from(u32::MAX), vec![]), (1, vec![6])] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        watched_in_an_outage(&http, &core, &c, &[6.0]);

        whole_list(&http, 3, "DROPPED", 0);
        entry_changed(&http, 3, "DROPPED", 0, changed);
        saved(&http);
        refresh(&core, &c);
        assert_eq!(sent(&http), expected);
    }
}

/// A mark made after the sign-in ran out reaches the list once the account
/// answers again.
#[test]
fn a_mark_waits_for_a_sign_in() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    http.push_for(
        "anilist",
        400,
        r#"{"errors":[{"message":"Invalid token","status":400}],"data":null}"#,
    );
    mark(&core, &c, series, 6.0);

    whole_list(&http, 3, "CURRENT", 0);
    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    assert_eq!(sent(&http), vec![6]);
}

/// One mark AniList cannot answer for does not hold up the others for good.
#[test]
fn a_mark_that_keeps_failing_lets_the_others_past() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let first = library(&core);
    let src = fixtures::insert_source(&core, "/other");
    let second = fixtures::insert_series(&core, src, SeriesKind::Show, "/other/Trigun", "Trigun");
    let now = anibeam_core::time::now_secs();
    fixtures::insert_episode_file(&core, second, "/other/Trigun/01.mkv", 1.0, now);
    fixtures::media(2, "Trigun").episodes(26).insert(&core);
    fixtures::match_series(&core, second, Some(2), None);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    for (series, episode) in [(first, 4.0), (second, 5.0)] {
        http.push_for("anilist", 502, "Bad Gateway");
        mark(&core, &c, series, episode);
    }

    // The list and the first mark fail; the second goes next time
    http.push_for("anilist", 502, "Bad Gateway");
    http.push_for("anilist", 500, "no");
    refresh(&core, &c);
    whole_list(&http, 3, "CURRENT", 0);
    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    http.push_for("anilist", 500, "no");
    refresh(&core, &c);
    assert_eq!(sent(&http), vec![5]);
}

/// A mark AniList turns down for good is not asked for again.
#[test]
fn a_refused_mark_is_not_kept() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    http.push_for("anilist", 400, "no");
    mark(&core, &c, series, 4.0);

    whole_list(&http, 3, "CURRENT", 0);
    refresh(&core, &c);
    assert!(sent(&http).is_empty());
}

/// While the app stays open the mark goes by itself, with nobody asking.
#[test]
fn a_kept_mark_is_tried_again_by_itself() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_owed_retry_ms(50);
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    // The mark's own failure, then all three answers of the try after it
    http.push_for("anilist", 502, "Bad Gateway");
    whole_list(&http, 3, "CURRENT", 0);
    entry(&http, 3, "CURRENT", 0);
    saved(&http);
    mark(&core, &c, series, 6.0);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while sent(&http).is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(sent(&http), vec![6]);
}

/// Episodes watched between a launch that signed 2.5.0's MyAnimeList app out
/// (#1416) and the sign-in it asks for reach the list once that is done,
/// whether or not AniList took them meanwhile.
#[test]
fn marks_made_while_mal_waits_for_a_new_sign_in_are_kept_for_it() {
    // The app id every fixture account signs in with
    let app = "a665a45920422f9d417e4867efdc4fb8a04a1f3fff1fa07e998e86f7f7a27ae3";
    for with_anilist in [true, false] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let series = library(&core);
        fixtures::connect_tracker(&core, Tracker::Mal, 7, "retired");
        let launch = || {
            anibeam_core::trackers::accounts::retire_mal_app_matching(core.services(), app).unwrap()
        };
        assert!(launch());

        if with_anilist {
            fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
            fixtures::insert_tracker_entry(&core, "anilist", 1, 3, "watching", None);
            entry(&http, 3, "CURRENT", 0);
            saved(&http);
            let outcomes = mark(&core, &c, series, 4.0);
            assert_eq!(outcomes.len(), 1, "{outcomes:?}");
            assert!(outcome(&outcomes, Tracker::Anilist).ok);
        }
        // Refused here, the first by a list that has it already
        for episode in [4.0, 2.0] {
            let marked = core.call(Call::MarkEpisode {
                series,
                episode,
                season: None,
            });
            assert!(marked.is_err());
        }
        // Un-watched by hand, then ticked again on the series page: the last
        // count is what MyAnimeList is told.
        // Kept here, a count is within its season, and the second one's says
        // nothing about the entry.
        fixtures::insert_file(
            &core,
            series,
            "/lib/Bebop/S02E01.mkv",
            1.0,
            Some(2),
            "episode",
            1_700_000_000,
        );
        let counts = [(0, 1), (5, 1), (3, 1), (6, 2), (0, 2)];
        let here = if with_anilist { 3 } else { 5 };
        for (progress, season) in counts.into_iter().take(here) {
            let set = Call::SetProgress {
                series,
                progress,
                season: Some(season),
            };
            if with_anilist {
                entry(&http, 4, "CURRENT", 0);
                saved(&http);
                common::wait_job(&c, started(&core, set));
            } else {
                core.call(set).unwrap();
            }
        }
        assert!(mal_forms(&http).is_empty());

        // The new sign-in, with an app of its own
        fixtures::connect_tracker(&core, Tracker::Mal, 7, "mtok");
        core.store()
            .write(|c| {
                c.execute(
                    "UPDATE tracker_accounts SET client_id = 'new' WHERE tracker = 'mal'",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        assert!(!launch());
        http.push_for("users/@me/animelist", 200, r#"{"data":[],"paging":{}}"#);
        http.push_for(
            "/anime/21",
            200,
            r#"{"my_list_status":{"status":"watching","num_episodes_watched":2}}"#,
        );
        http.push_for("/anime/21", 200, r#"{"status":"watching"}"#);
        let tracker = Some(Tracker::Mal);
        let job = started(&core, Call::RefreshProgress { tracker });
        common::wait_job(&c, job);
        sending_done(&c);
        let forms = mal_forms(&http);
        assert_eq!(forms.len(), 1, "{forms:?}");
        let watched = ("num_watched_episodes".to_string(), "3".to_string());
        assert!(forms[0].contains(&watched), "{forms:?}");
    }
}

/// The episodes kept for MyAnimeList, by the order they were kept in.
fn kept(core: &Core) -> Vec<u64> {
    use anibeam_core::store::settings;
    let owed = core
        .store()
        .read(|c| settings::get_or_default::<Vec<serde_json::Value>>(c, settings::TRACKER_OWED));
    let episode = |o: &serde_json::Value| o["episode"].as_u64().unwrap();
    owed.unwrap().iter().map(episode).collect()
}

/// A count set by hand is the last word on what is kept, but for one that
/// counts another season or a rewatch (#1416).
#[test]
fn a_count_set_by_hand_changes_what_is_kept_for_mal() {
    // The app id every fixture account signs in with
    let app = "a665a45920422f9d417e4867efdc4fb8a04a1f3fff1fa07e998e86f7f7a27ae3";
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::connect_tracker(&core, Tracker::Mal, 7, "retired");
    assert!(
        anibeam_core::trackers::accounts::retire_mal_app_matching(core.services(), app).unwrap()
    );
    let file = |path: &str, number: f64| {
        fixtures::insert_file(&core, series, path, number, Some(2), "episode", 0);
    };
    let set = |progress: u32, season: u32| {
        core.call(Call::SetProgress {
            series,
            progress,
            season: Some(season),
        })
        .unwrap()
    };
    let play = |episode: f64| {
        let marked = core.call(Call::MarkEpisode {
            series,
            episode,
            season: None,
        });
        assert!(marked.is_err(), "nothing is connected");
    };

    // A second season whose numbers run on counts the same entry
    file("/lib/Bebop/S2/02.mkv", 2.0);
    play(2.0);
    set(1, 2);
    assert_eq!(kept(&core), [1]);
    set(2, 2);
    assert_eq!(kept(&core), [2]);
    // One that starts over does not
    file("/lib/Bebop/S2/01.mkv", 1.0);
    set(1, 2);
    assert_eq!(kept(&core), [2]);

    // AniList has it on a rewatch, whose count is not the first watch's
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 0, "repeating", None);
    entry(&http, 0, "REPEATING", 0);
    saved(&http);
    let Reply::Started { job } = set(1, 1) else {
        panic!("AniList is told")
    };
    common::wait_job(&c, job);
    assert_eq!(kept(&core), [2]);
    core.call(Call::DisconnectTracker {
        tracker: Tracker::Anilist,
    })
    .unwrap();

    // The notice closed: nothing new is kept, and less still takes it back
    core.call(Call::DismissTrackerNotice).unwrap();
    play(5.0);
    set(5, 1);
    assert_eq!(kept(&core), [2]);
    set(1, 1);
    assert_eq!(kept(&core), [1]);
    set(0, 1);
    assert!(kept(&core).is_empty());
}

// A folder of more than one season (#2165) ------------------------------------

/// A folder of these seasons, twelve episodes each, matched to one entry of
/// twelve on a connected AniList.
fn seasons(core: &Core, on_disk: &[u32], progress: u32, status: &str) -> (u64, Vec<u64>) {
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Show", "Example Show");
    let mut files = Vec::new();
    for &season in on_disk {
        for n in 1..=12 {
            let path = format!("/lib/Show/Example Show S{season:02}E{n:02}.mkv");
            let number = f64::from(n);
            let file =
                fixtures::insert_file(core, series, &path, number, Some(season), "episode", 0);
            files.push(file);
        }
    }
    fixtures::media(1, "Example Show").episodes(12).insert(core);
    fixtures::match_series(core, series, Some(1), Some(21));
    fixtures::connect_tracker(core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(core, "anilist", 1, progress, status, None);
    age_entry(core, "anilist", 1, 30 * 86_400);
    (series, files)
}

/// The watched episodes on the series page, as season and number.
fn watched(core: &Core, series: u64) -> Vec<(u32, u32)> {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    let watched = detail.episodes.iter().filter(|e| e.watched);
    watched
        .map(|e| (e.season.unwrap_or(1), e.number as u32))
        .collect()
}

fn of(season: u32, last: u32) -> Vec<(u32, u32)> {
    (1..=last).map(|n| (season, n)).collect()
}

fn tick(series: u64, progress: u32, season: Option<u32>) -> Call {
    Call::SetProgress {
        series,
        progress,
        season,
    }
}

fn button(series: u64, episode: u32, season: Option<u32>) -> Call {
    Call::MarkEpisode {
        series,
        episode: f64::from(episode),
        season,
    }
}

/// The page's ticks: a later season's are kept here, and the first one's go
/// to the list, as does a call that names no season.
#[test]
fn a_tick_in_a_later_season_is_kept_here() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = seasons(&core, &[1, 2], 12, "completed");

    for (progress, there) in [(5, 5), (4, 4), (0, 0)] {
        let kept = core.call(tick(series, progress, Some(2))).unwrap();
        assert_eq!(kept, Reply::Ok);
        assert_eq!(watched(&core, series), [of(1, 12), of(2, there)].concat());
    }
    // A special is in no count either
    assert_eq!(core.call(tick(series, 1, Some(0))).unwrap(), Reply::Ok);
    assert!(http.requests().is_empty());

    for (progress, season) in [(7, Some(1)), (6, Some(1)), (3, None)] {
        entry(&http, 12, "COMPLETED", 0);
        saved(&http);
        common::wait_job(&c, started(&core, tick(series, progress, season)));
        assert_eq!(sent(&http).last(), Some(&u64::from(progress)));
    }
}

/// The first season on disk is the list's, whatever its number.
#[test]
fn a_folder_that_starts_at_season_2_counts_season_2() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = seasons(&core, &[2, 3], 3, "watching");

    assert_eq!(core.call(tick(series, 5, Some(3))).unwrap(), Reply::Ok);
    assert_eq!(core.call(button(series, 6, Some(3))).unwrap(), Reply::Ok);
    assert!(http.requests().is_empty());
    assert_eq!(watched(&core, series), [of(2, 3), of(3, 6)].concat());

    for (call, count) in [
        (tick(series, 5, Some(2)), 5),
        (button(series, 6, Some(2)), 6),
    ] {
        entry(&http, 3, "CURRENT", 0);
        saved(&http);
        common::wait_job(&c, started(&core, call));
        assert_eq!(sent(&http).last(), Some(&count));
    }
}

/// A list's rewatch is of the season its entry holds. A later season keeps what
/// was finished of it, takes ticks as always, and the list's next change
/// hides none of them.
#[test]
fn a_lists_rewatch_leaves_a_later_season_alone() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let (series, _) = seasons(&core, &[1, 2], 2, "repeating");
    let long_ago = anibeam_core::time::now_secs() - 90 * 86_400;
    for key in ["S01E05", "S02E01", "S02E02", "S02E03"] {
        fixtures::insert_completed(&core, series, key, long_ago);
    }
    assert_eq!(watched(&core, series), [of(1, 2), of(2, 3)].concat());

    for progress in [4, 3, 5] {
        core.call(tick(series, progress, Some(2))).unwrap();
        let seen = [of(1, 2), of(2, progress)].concat();
        assert_eq!(watched(&core, series), seen);
    }
    let first = core.store().read(|c| {
        Ok(c.query_row(
            "SELECT at FROM completed WHERE episode_key = 'S02E03'",
            [],
            |r| r.get::<_, i64>(0),
        )?)
    });
    assert_eq!(first.unwrap(), long_ago);

    // The entry changes after those ticks
    age_entry(&core, "anilist", 1, -60 * 86_400);
    assert_eq!(watched(&core, series), [of(1, 2), of(2, 5)].concat());
    assert!(http.requests().is_empty());
}

/// An episode of season 1 with no file here is listed under the newest
/// season's name, and its tick still reaches the list.
#[test]
fn a_tick_on_an_episode_not_here_reaches_the_list() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = seasons(&core, &[1, 2], 10, "watching");
    core.store()
        .write(|c| {
            c.execute(
                "DELETE FROM files WHERE number > 10 OR (season = 2 AND number > 5)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    let absent = detail.absent.iter();
    let rows: Vec<_> = absent.map(|a| (a.number, a.season, a.counts_in)).collect();
    assert_eq!(rows, [(11, Some(2), Some(1)), (12, Some(2), Some(1))]);

    entry(&http, 10, "CURRENT", 0);
    saved(&http);
    common::wait_job(&c, started(&core, tick(series, 11, rows[0].2)));
    assert_eq!(sent(&http), [11]);
}

/// A folder of nothing but specials is counted by an entry of any kind but a
/// TV show's.
#[test]
fn specials_alone_count_for_an_entry_of_their_own() {
    for (format, counts) in [("TV", false), ("OVA", true), ("ONA", true)] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let (series, _) = seasons(&core, &[0], 0, "watching");
        core.store()
            .write(move |c| {
                c.execute("UPDATE anilist_media SET format = ?1", [format])?;
                Ok(())
            })
            .unwrap();
        if counts {
            entry(&http, 0, "CURRENT", 0);
            saved(&http);
            common::wait_job(&c, started(&core, tick(series, 1, Some(0))));
            assert_eq!(sent(&http), [1]);
        } else {
            assert_eq!(core.call(tick(series, 1, Some(0))).unwrap(), Reply::Ok);
            assert!(http.requests().is_empty());
        }
        assert_eq!(watched(&core, series), [(0, 1)]);
    }
}

/// The player's button on a later season finishes that one episode here, with
/// season 1 Completed and with it behind.
#[test]
fn the_players_button_on_a_later_season_writes_no_list() {
    for (progress, status) in [(12, "completed"), (3, "watching")] {
        let http = FakeHttp::new();
        let (_dir, core, _c) = common::open_core_with_http(http.clone());
        let (series, _) = seasons(&core, &[1, 2], progress, status);
        for episode in [1, 12, 12] {
            let marked = core.call(button(series, episode, Some(2))).unwrap();
            assert_eq!(marked, Reply::Ok);
        }
        let seen = [of(1, progress), vec![(2, 1), (2, 12)]].concat();
        assert_eq!(watched(&core, series), seen);

        // Nor is the first episode of season 2 the start of a rewatch
        if status == "completed" {
            let again = core.call(button(series, 12, Some(1))).err().unwrap();
            let reason = Refusal::NotNewer;
            assert_eq!(again, CoreError::Refused { reason });
        }
        assert!(http.requests().is_empty());
    }
}

/// Episodes another device sets go by when they were set: nothing newer done
/// here is undone, however late or often the call comes.
#[test]
fn what_another_device_kept_undoes_nothing_newer() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    let (series, _) = seasons(&core, &[2], 0, "watching");
    let now = anibeam_core::time::now_secs();
    let keep = |watched: &[f64], unwatched: &[f64], at: i64| {
        let (watched, unwatched) = (watched.to_vec(), unwatched.to_vec());
        let set = core.call(Call::KeepEpisodes {
            series,
            season: 2,
            watched,
            unwatched,
            at,
        });
        assert_eq!(set.unwrap(), Reply::Ok);
        watched_in(&core, series)
    };
    fixtures::insert_completed(&core, series, "S02E06", now - 10);
    assert_eq!(keep(&[1.0, 2.0], &[], now - 50), [1, 2, 6]);
    assert_eq!(keep(&[], &[2.0, 6.0], now - 40), [1, 6]);
    // The first of them again, and one from before it
    assert_eq!(keep(&[1.0, 2.0], &[], now - 50), [1, 6]);
    assert_eq!(keep(&[], &[1.0], now - 60), [1, 6]);
    assert_eq!(keep(&[2.0], &[], now - 30), [1, 2, 6]);
    assert!(http.requests().is_empty());
}

/// The numbers of the watched episodes, whatever their season.
fn watched_in(core: &Core, series: u64) -> Vec<u32> {
    watched(core, series).into_iter().map(|(_, n)| n).collect()
}

/// Played to the end, an episode of a later season is finished here and the
/// list hears nothing. One of the first season still reaches it.
#[test]
fn playing_a_later_season_writes_no_list() {
    for (progress, status) in [(12, "completed"), (3, "watching")] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let (series, files) = seasons(&core, &[1, 2], progress, status);
        let play = |file: u64| {
            let Reply::Playback { session } = core.call(Call::OpenPlayback { file }).unwrap()
            else {
                panic!("expected a session");
            };
            core.call(Call::ReportChapters {
                session: session.session,
                duration: 1400.0,
                chapters: Vec::new(),
            })
            .unwrap();
            core.call(Call::ClosePlayback {
                session: session.session,
                position: 1400.0,
                reason: CloseReason::Ended,
            })
            .unwrap();
        };
        let marks = || {
            let marked = |e: &&EventBody| matches!(e, EventBody::Marked { .. });
            c.bodies().iter().filter(marked).count()
        };
        files[12..].iter().for_each(|file| play(*file));
        assert_eq!(
            watched(&core, series),
            [of(1, progress), of(2, 12)].concat()
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(marks(), 0);
        assert!(sent(&http).is_empty());

        if status == "watching" {
            entry(&http, 3, "CURRENT", 0);
            saved(&http);
            play(files[3]);
            let marked = |e: &Event| matches!(e.body, EventBody::Marked { .. });
            common::wait_for(&c, marked, std::time::Duration::from_secs(10));
            assert_eq!(sent(&http), [4]);
        }
    }
}
