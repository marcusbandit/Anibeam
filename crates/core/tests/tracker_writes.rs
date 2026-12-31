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
            episode: None,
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
            episode: None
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
            episode: None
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
            episode: None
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
            episode: None,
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
            episode: None,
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
            episode: None,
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
/// one rewatch, not two. An episode more by then does not take it back.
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
        core.store()
            .write(|c| {
                c.execute("UPDATE anilist_media SET episodes = 13 WHERE id = 1", [])?;
                Ok(())
            })
            .unwrap();

        let repeat = u32::from(landed);
        let before = sent(&http).len();
        whole_list(&http, 12, "COMPLETED", repeat);
        entry(&http, 12, "COMPLETED", repeat);
        saved(&http);
        refresh(&core, &c);
        let after = graphql_variables(&http, "SaveMediaListEntry").split_off(before);
        match landed {
            true => assert!(after.is_empty(), "{after:?}"),
            false => {
                assert_eq!(after[0]["repeat"], 1);
                assert_eq!(after[0]["status"], "COMPLETED");
            }
        }
    }
}

/// The same for a list already on Rewatching at the last episode but one.
#[test]
fn a_kept_end_of_a_rewatch_goes_by_the_count_of_then() {
    // Or by the one of now, where nobody published one yet
    for (then, now) in [("12", "13"), ("NULL", "12")] {
        end_a_rewatch_late(then, now);
    }
}

fn end_a_rewatch_late(then: &str, now: &str) {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    let count = |count: &str| {
        let sql = format!("UPDATE anilist_media SET episodes = {count} WHERE id = 1");
        core.store()
            .write(move |c| Ok(c.execute(&sql, [])?))
            .unwrap();
    };
    count(then);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 11, "repeating", None);
    http.push_for("anilist", 502, "Bad Gateway");
    mark(&core, &c, series, 12.0);
    count(now);
    whole_list(&http, 11, "REPEATING", 0);
    entry(&http, 11, "REPEATING", 0);
    saved(&http);
    refresh(&core, &c);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(
        (&last["status"], &last["repeat"]),
        (&"COMPLETED".into(), &1.into())
    );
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
            let marked = core.call(Call::MarkEpisode { series, episode });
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
                episode: None,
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
            episode: None,
        })
        .unwrap()
    };
    let play = |episode: f64| {
        let marked = core.call(Call::MarkEpisode { series, episode });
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

// Files numbered past the entry's count (#2239) -------------------------------

/// Episodes 13 to 24 in a folder of their own, matched to the second season's
/// entry of twelve, both trackers connected and AniList at `progress`. Their
/// names say `season`, or none.
fn numbered_on(core: &Core, season: Option<u32>, progress: u32, status: &str) -> (u64, Vec<u64>) {
    let src = fixtures::insert_source(core, "/lib");
    let path = "/lib/Example Show 2";
    let series = fixtures::insert_series(core, src, SeriesKind::Show, path, "Example Show 2");
    let files = (13..=24)
        .map(|n| {
            let path = format!("{path}/Example Show 2 - {n}.mkv");
            fixtures::insert_file(core, series, &path, f64::from(n), season, "episode", 1)
        })
        .collect();
    fixtures::media(1, "Example Show 2")
        .episodes(12)
        .insert(core);
    fixtures::match_series(core, series, Some(1), Some(21));
    fixtures::connect_tracker(core, Tracker::Anilist, 42, "atok");
    fixtures::connect_tracker(core, Tracker::Mal, 7, "mtok");
    fixtures::insert_tracker_entry(core, "anilist", 1, progress, status, None);
    (series, files)
}

const UNMATCHED: CoreError = CoreError::Refused {
    reason: Refusal::Unmatched,
};

/// The episodes the activity log said were past the count, oldest first.
fn said_past(c: &anibeam_core::events::Collector) -> Vec<String> {
    c.events()
        .iter()
        .filter_map(|e| e.plain_words.as_ref())
        .filter(|w| w.id.starts_with("core-trackers-past-the-count"))
        .map(|w| match &w.args["episode"] {
            WordValue::Number { value } => value.to_string(),
            WordValue::Text { value } => value.clone(),
        })
        .collect()
}

/// How often the activity log said a rewatch went nowhere.
fn said_endless(c: &anibeam_core::events::Collector) -> usize {
    let words = |e: &Event| e.plain_words.as_ref().map(|w| w.id.clone());
    let ids: Vec<String> = c.events().iter().filter_map(words).collect();
    let line = "core-trackers-rewatch-past-the-count";
    ids.iter().filter(|id| *id == line).count()
}

fn ticked(core: &Core, series: u64) -> Vec<f64> {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    // One that names no season is listed under the files that are no episode
    let files = detail.episodes.iter().chain(&detail.unmatched_files);
    files.filter(|e| e.watched).map(|e| e.number).collect()
}

/// Neither the first file nor the last says anything to a tracker, on a first
/// watch or a rewatch, by the player's button or by playing it. The log says
/// why each time.
#[test]
fn a_season_numbered_on_marks_nothing() {
    for (progress, status) in [(0, "watching"), (4, "repeating")] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let (series, files) = numbered_on(&core, None, progress, status);
        for episode in [13.0, 24.0] {
            let answer = core.call(Call::MarkEpisode { series, episode });
            assert_eq!(answer, Err(UNMATCHED), "{status} {episode}");
        }
        assert_eq!(said_past(&c), ["13", "24"]);

        let Reply::Playback { session } = core.call(Call::OpenPlayback { file: files[0] }).unwrap()
        else {
            panic!("expected a session");
        };
        let session = session.session;
        core.call(Call::ReportChapters {
            session,
            chapters: Vec::new(),
            duration: 1400.0,
        })
        .unwrap();
        core.call(Call::ClosePlayback {
            session,
            position: 1399.0,
            reason: CloseReason::Ended,
        })
        .unwrap();
        assert_eq!(said_past(&c), ["13", "24", "13"], "{status}");
        if status == "watching" {
            assert_eq!(ticked(&core, series), [13.0], "watched here all the same");
        }
        assert!(sent(&http).is_empty() && mal_forms(&http).is_empty());
    }
}

/// Presses the watched box of `episode`, which asks for `progress`.
fn press(
    core: &Core,
    series: u64,
    progress: u32,
    season: u32,
    episode: Option<f64>,
) -> Result<Reply, CoreError> {
    core.call(Call::SetProgress {
        series,
        progress,
        season: Some(season),
        episode,
    })
}

/// The watched box on such a season changes nothing, ticked or taken back:
/// taking 13 back asks for 12, which would complete the show. A client that
/// does not say which box it was gets the same answer. An episode of the
/// entry's own, watched elsewhere, still marks.
#[test]
fn the_box_on_a_season_numbered_on_changes_nothing() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, Some(2), 0, "watching");
    fixtures::insert_completed(&core, series, "S02E13", 1);
    assert_eq!(ticked(&core, series), [13.0]);
    let asked = [
        (14, Some(14.0)),
        (12, Some(13.0)),
        (14, None),
        (12, None),
        (0, None),
    ];
    for (progress, episode) in asked {
        let answer = press(&core, series, progress, 2, episode);
        assert_eq!(answer, Err(UNMATCHED), "{progress} {episode:?}");
        assert_eq!(ticked(&core, series), [13.0]);
    }
    assert_eq!(said_past(&c), ["14", "14"], "taking one back is no news");
    assert!(http.requests().is_empty(), "{:?}", http.requests());

    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    let job = job_of(press(&core, series, 5, 2, Some(5.0)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(sent(&http), [5]);
}

/// Renumbered with the fix the page offers, the files mark as any others: the
/// first is episode 1, and the last completes the show.
#[test]
fn renumbered_files_mark_the_entry() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, None, 0, "watching");
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    let fixes = detail.suggested_fix.expect("a fix is offered").fixes;
    core.call(Call::FixFiles { series, fixes }).unwrap();
    for (episode, before, status) in [(1, 0, "CURRENT"), (12, 11, "COMPLETED")] {
        entry(&http, before, "CURRENT", 0);
        saved(&http);
        let outcomes = mark(&core, &c, series, f64::from(episode));
        assert!(outcome(&outcomes, Tracker::Anilist).ok, "{outcomes:?}");
        let last = graphql_variables(&http, "SaveMediaListEntry")
            .pop()
            .unwrap();
        assert_eq!(
            (&last["progress"], &last["status"]),
            (&episode.into(), &status.into())
        );
    }
    // Undo goes back to where the list stood, also past the count, where an
    // older version left it: that is the whole of it
    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    let job = job_of(press(&core, series, 13, 1, Some(1.0)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(sent(&http), [1, 12, 12]);
    assert!(said_past(&c).is_empty());
}

/// A stray 13 beside 1 to 12 is turned away by a mark and by the box, taken
/// back too, and the twelfth's own box still completes the show.
#[test]
fn a_stray_past_the_end_marks_nothing() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    for n in 2..=13 {
        let path = format!("/lib/Bebop/{n:02}.mkv");
        fixtures::insert_episode_file(&core, series, &path, f64::from(n), 1);
    }
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 5, "watching", None);
    let episode = 13.0;
    assert_eq!(
        core.call(Call::MarkEpisode { series, episode }),
        Err(UNMATCHED)
    );
    for progress in [13, 12] {
        let answer = press(&core, series, progress, 1, Some(13.0));
        assert_eq!(answer, Err(UNMATCHED), "{progress}");
    }
    assert_eq!(said_past(&c), ["13", "13"]);
    let asked = |e: &Event| {
        let words = e.plain_words.as_ref();
        words.is_some_and(|w| w.id == "core-trackers-past-the-count")
    };
    assert!(!c.events().iter().any(asked), "1 to 12 are numbered right");
    assert!(http.requests().is_empty());

    entry(&http, 5, "CURRENT", 0);
    saved(&http);
    let job = job_of(press(&core, series, 12, 1, Some(12.0)).unwrap());
    common::wait_job(&c, job);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(last["status"], "COMPLETED");
}

/// A file on its own in a source is filed as a movie. The entry says whether
/// it is one: an episode past its count is turned away, and a film is the film
/// whatever its files read as, also once it has left the library.
#[test]
fn the_entry_says_what_is_a_film() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    let src = fixtures::insert_source(&core, "/lib");
    let path = "/lib/Example Show 2 - 13.mkv";
    let loose = fixtures::insert_series(&core, src, SeriesKind::Movie, path, "Example Show 2");
    fixtures::insert_episode_file(&core, loose, path, 13.0, 1);
    fixtures::media(6, "Example Show 2")
        .episodes(12)
        .insert(&core);
    fixtures::match_series(&core, loose, Some(6), None);
    let (series, episode) = (loose, 13.0);
    assert_eq!(
        core.call(Call::MarkEpisode { series, episode }),
        Err(UNMATCHED)
    );
    assert!(http.requests().is_empty());

    // Two releases in a folder are filed as a show, and keep their number
    let film = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Film 2", "Film 2");
    for release in ["a", "b"] {
        let path = format!("/lib/Film 2/Film 2 [{release}].mkv");
        fixtures::insert_episode_file(&core, film, &path, 2.0, 1);
    }
    fixtures::media(1, "Film 2")
        .episodes(1)
        .format("MOVIE")
        .insert(&core);
    fixtures::match_series(&core, film, Some(1), None);
    http.push_for("anilist", 502, "Bad Gateway");
    assert!(!mark(&core, &c, film, 2.0)[0].ok);
    core.store()
        .write(move |c| {
            c.execute("DELETE FROM series WHERE id = ?1", [film as i64])?;
            Ok(())
        })
        .unwrap();
    whole_list(&http, 0, "CURRENT", 0);
    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(last["status"], "COMPLETED");
}

/// The one episode of an OVA may be numbered as the second of its kind. It is
/// the whole of an entry of one episode, in a folder of its own and once that
/// has left the library. Beside another one, the number is not the entry's.
#[test]
fn one_file_is_the_whole_of_an_entry_of_one_episode() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    let src = fixtures::insert_source(&core, "/lib");
    let path = "/lib/Show OVA 2";
    let ova = fixtures::insert_series(&core, src, SeriesKind::Show, path, "Show OVA 2");
    fixtures::insert_episode_file(&core, ova, &format!("{path}/Show - OVA 2.mkv"), 2.0, 1);
    fixtures::media(1, "Show OVA 2")
        .episodes(1)
        .format("OVA")
        .insert(&core);
    fixtures::match_series(&core, ova, Some(1), None);
    // Marked, it is the whole of it, and the player hears of its own episode
    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    let job = started(
        &core,
        Call::MarkEpisode {
            series: ova,
            episode: 2.0,
        },
    );
    let EventBody::Marked { episode, .. } = common::wait_job(&c, job).body else {
        panic!("expected a mark");
    };
    assert_eq!((episode, sent(&http)), (2, vec![1]));
    // So is its box, which stays ticked
    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    let job = job_of(press(&core, ova, 2, 1, Some(2.0)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(sent(&http), [1, 1]);
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series: ova }).unwrap() else {
        panic!("expected series detail");
    };
    assert_eq!(
        detail.unmatched_files,
        [],
        "listed as an episode, box and all"
    );
    assert_eq!(ticked(&core, ova), [2.0]);
    // Taking it back asks for 1, which is none of it
    entry(&http, 1, "COMPLETED", 0);
    saved(&http);
    let job = job_of(press(&core, ova, 1, 1, Some(2.0)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(sent(&http), [1, 1, 0]);
    assert!(ticked(&core, ova).is_empty());

    // Taken on, then kept through an outage
    http.push_for("anilist", 502, "Bad Gateway");
    assert!(!mark(&core, &c, ova, 2.0)[0].ok);
    core.store()
        .write(move |c| {
            c.execute("DELETE FROM series WHERE id = ?1", [ova as i64])?;
            Ok(())
        })
        .unwrap();
    whole_list(&http, 0, "CURRENT", 0);
    entry(&http, 0, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(last["status"], "COMPLETED");
    assert_eq!(last["progress"], 1);

    let both = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show OVA", "Show OVA");
    for n in [1.0, 2.0] {
        let path = format!("/lib/Show OVA/Show - OVA {n}.mkv");
        fixtures::insert_episode_file(&core, both, &path, n, 1);
    }
    fixtures::match_series(&core, both, Some(1), None);
    let (series, episode) = (both, 2.0);
    assert_eq!(
        core.call(Call::MarkEpisode { series, episode }),
        Err(UNMATCHED)
    );
    // With the first one watched and gone, nothing says the second was
    fixtures::insert_tracker_entry(&core, "anilist", 1, 1, "completed", None);
    core.store()
        .write(move |c| {
            let sql = "DELETE FROM files WHERE series_id = ?1 AND number = 1";
            c.execute(sql, [series as i64])?;
            Ok(())
        })
        .unwrap();
    assert!(ticked(&core, both).is_empty());
}

/// No mark on a season numbered on could end a rewatch of it, so the player
/// does not ask about one and none is started.
#[test]
fn a_season_numbered_on_starts_no_rewatch() {
    for season in [Some(2), None] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let (series, _) = numbered_on(&core, season, 12, "completed");
        let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
            panic!("expected series detail");
        };
        assert_eq!(detail.card.list_status, Some(ListStatus::Completed));
        assert!(detail.asks_rewatch.is_empty(), "{:?}", detail.asks_rewatch);
        let episode = 13.0;
        let started = core.call(Call::StartRewatch {
            series,
            episode,
            season,
        });
        assert_eq!(started, Err(UNMATCHED));
        assert_eq!(said_endless(&c), 1);
        assert!(http.requests().is_empty(), "{:?}", http.requests());

        // Nor asked about where the list does not have the show yet
        core.store()
            .write(|c| {
                c.execute("DELETE FROM tracker_entries", [])?;
                c.execute(
                    "INSERT INTO local_entries (series_id, status, updated_at)
                     SELECT id, 'completed', 1 FROM series",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
            panic!("expected series detail");
        };
        assert_eq!(detail.card.list_status, Some(ListStatus::Completed));
        assert!(detail.asks_rewatch.is_empty(), "{:?}", detail.asks_rewatch);
    }
}

/// After 12.5 of 12 no episode is left to mark, so a rewatch cannot start
/// there either.
#[test]
fn a_rewatch_does_not_start_after_the_last_episode() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, files) = numbered_on(&core, Some(2), 12, "completed");
    core.store()
        .write(move |c| {
            for (n, file) in files.iter().enumerate() {
                let number = if n == 11 { 12.5 } else { n as f64 + 1.0 };
                c.execute(
                    "UPDATE files SET number = ?2 WHERE id = ?1",
                    rusqlite::params![*file as i64, number],
                )?;
            }
            Ok(())
        })
        .unwrap();
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    assert_eq!(detail.asks_rewatch.len(), 11);
    let started = core.call(Call::StartRewatch {
        series,
        episode: 12.5,
        season: Some(2),
    });
    assert_eq!(started, Err(UNMATCHED));
    assert_eq!(said_endless(&c), 1);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A rewatch of such a season kept here stays here when the list moves up to a
/// tracker, where nothing could end it.
#[test]
fn a_rewatch_past_the_count_does_not_move_up() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, files) = numbered_on(&core, Some(2), 0, "watching");
    for tracker in [Tracker::Anilist, Tracker::Mal] {
        core.call(Call::DisconnectTracker { tracker }).unwrap();
    }
    core.store()
        .write(|c| {
            c.execute("DELETE FROM tracker_entries", [])?;
            Ok(())
        })
        .unwrap();
    let status = ListStatus::Completed;
    core.call(Call::SetListStatus { series, status }).unwrap();
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    assert_eq!(detail.asks_rewatch, files, "the list kept here ends it");
    core.call(Call::StartRewatch {
        series,
        episode: 13.0,
        season: Some(2),
    })
    .unwrap();

    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    let job = job_of(core.call(move_up(series)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(said_endless(&c), 1);
    assert!(http.requests().is_empty(), "{:?}", http.requests());

    // The score kept beside it still goes to a show the tracker has
    let score = Some(8.0);
    core.call(Call::DisconnectTracker {
        tracker: Tracker::Anilist,
    })
    .unwrap();
    core.call(Call::SetScore { series, score }).unwrap();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    age_entry(&core, "anilist", 1, 86_400);
    entry(&http, 12, "COMPLETED", 0);
    // This computer's clock is behind AniList's
    let stamp = anibeam_core::time::now_secs() + 30;
    let reply = format!(r#"{{"data":{{"SaveMediaListEntry":{{"id":9,"updatedAt":{stamp}}}}}}}"#);
    http.push_for("anilist", 200, reply);
    let job = job_of(core.call(move_up(series)).unwrap());
    let EventBody::ListsMoved { moved, failed, .. } = common::wait_job(&c, job).body else {
        panic!("expected a move");
    };
    assert_eq!((moved, failed), (0, 1));
    let writes = graphql_variables(&http, "SaveMediaListEntry");
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert_eq!(writes[0]["scoreRaw"], 80);
    // and the rewatch stays on offer, for when the files are renumbered
    let tracker = Tracker::Anilist;
    let Reply::ListMove { rows } = core.call(Call::PreviewListMove { tracker }).unwrap() else {
        panic!("expected the preview");
    };
    let offered: Vec<_> = rows.iter().map(|r| (r.series, r.status)).collect();
    assert_eq!(offered, [(series, Some(ListStatus::Repeating))]);
}

/// A score given on MyAnimeList since is newer than the one kept here, also
/// once a rewatch was held back from AniList.
#[test]
fn a_rewatch_held_back_leaves_the_other_tracker_alone() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, Some(2), 0, "watching");
    for tracker in [Tracker::Anilist, Tracker::Mal] {
        core.call(Call::DisconnectTracker { tracker }).unwrap();
    }
    core.call(Call::StartRewatch {
        series,
        episode: 13.0,
        season: Some(2),
    })
    .unwrap();
    let score = Some(8.0);
    core.call(Call::SetScore { series, score }).unwrap();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 12, "completed", None);
    age_entry(&core, "anilist", 1, 86_400);
    fixtures::insert_tracker_entry(&core, "mal", 21, 12, "completed", Some(9.0));
    age_entry(&core, "mal", 21, -1);
    entry(&http, 12, "COMPLETED", 0);
    // Well after MyAnimeList's
    let stamp = anibeam_core::time::now_secs() + 60;
    let reply = format!(r#"{{"data":{{"SaveMediaListEntry":{{"id":9,"updatedAt":{stamp}}}}}}}"#);
    http.push_for("anilist", 200, reply);
    let job = job_of(core.call(move_up(series)).unwrap());
    common::wait_job(&c, job);
    let writes = graphql_variables(&http, "SaveMediaListEntry");
    assert_eq!(writes.len(), 1, "{writes:?}");
    let tracker = Tracker::Mal;
    let preview = core.call(Call::PreviewListMove { tracker });
    assert_eq!(preview, Ok(Reply::ListMove { rows: Vec::new() }));
}

fn move_up(series: u64) -> Call {
    Call::MoveLists {
        tracker: Tracker::Anilist,
        series: vec![series],
    }
}

/// Both seasons in one folder: a rewatch of the second counts the whole first
/// one as seen again, and stands at 12 of 12 with nothing left to end it.
#[test]
fn a_rewatch_at_the_count_does_not_move_up() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, Some(2), 0, "watching");
    for n in 1..=12 {
        let path = format!("/lib/Example Show 2/S01E{n:02}.mkv");
        fixtures::insert_file(&core, series, &path, f64::from(n), Some(1), "episode", 1);
    }
    for tracker in [Tracker::Anilist, Tracker::Mal] {
        core.call(Call::DisconnectTracker { tracker }).unwrap();
    }
    core.store()
        .write(|c| {
            c.execute("DELETE FROM tracker_entries", [])?;
            Ok(())
        })
        .unwrap();
    core.call(Call::StartRewatch {
        series,
        episode: 13.0,
        season: Some(2),
    })
    .unwrap();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    let job = job_of(core.call(move_up(series)).unwrap());
    common::wait_job(&c, job);
    assert_eq!(said_endless(&c), 1);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// Only MyAnimeList is connected, and no id of the show's is known there: the
/// list kept here holds the ticks and the rewatch, so the player asks about one.
#[test]
fn a_rewatch_the_tracker_does_not_carry_is_asked_about() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let (series, files) = numbered_on(&core, Some(2), 0, "watching");
    core.call(Call::DisconnectTracker {
        tracker: Tracker::Anilist,
    })
    .unwrap();
    fixtures::match_series(&core, series, Some(1), None);
    core.store()
        .write(|c| {
            c.execute("DELETE FROM tracker_entries", [])?;
            Ok(())
        })
        .unwrap();
    let marked = press(&core, series, 14, 2, Some(14.0));
    assert_eq!(marked, Ok(Reply::Ok));
    assert_eq!(ticked(&core, series), [13.0, 14.0]);

    // Once a search has come back with nothing the status stays here too
    core.store()
        .write(|c| {
            c.execute(
                "INSERT INTO mal_lookups (anilist_id, mal_id, looked_at) VALUES (1, NULL, ?1)",
                [anibeam_core::time::now_secs()],
            )?;
            Ok(())
        })
        .unwrap();
    let status = ListStatus::Completed;
    core.call(Call::SetListStatus { series, status }).unwrap();
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("expected series detail");
    };
    assert_eq!(detail.asks_rewatch, files);
    let started = core.call(Call::StartRewatch {
        series,
        episode: 13.0,
        season: Some(2),
    });
    assert_eq!(started, Ok(Reply::Ok));

    // No search is remembered: the rewatch started here ends here
    core.store()
        .write(|c| {
            c.execute("DELETE FROM mal_lookups", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(core.call(Call::StopRewatch { series }), Ok(Reply::Ok));
    let status = core.call(Call::GetSeries { series }).unwrap();
    let Reply::SeriesDetail { detail } = status else {
        panic!("expected series detail");
    };
    assert_eq!(detail.card.list_status, Some(ListStatus::Completed));
}

/// A show whose count nobody publishes takes any number, also past the count
/// a rewatch noted.
#[test]
fn only_a_published_count_turns_a_number_away() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, None, 12, "watching");
    fixtures::media(1, "Example Show 2")
        .episodes(None)
        .insert(&core);
    fixtures::match_series(&core, series, Some(1), None);
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO rewatches (profile_id, series_id, total) VALUES (1, ?1, 12)",
                [series as i64],
            )?;
            Ok(())
        })
        .unwrap();
    entry(&http, 12, "CURRENT", 0);
    saved(&http);
    mark(&core, &c, series, 13.0);
    assert_eq!(sent(&http), [13]);
}

/// A mark an older version kept through an outage is dropped, not sent. The
/// log says so, whether or not MyAnimeList is there to hear of it too.
#[test]
fn a_kept_mark_past_the_count_is_dropped() {
    for mal in [true, false] {
        drop_a_kept_mark(mal);
    }
}

fn drop_a_kept_mark(mal: bool) {
    use anibeam_core::store::settings;
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, None, 0, "watching");
    if !mal {
        let tracker = Tracker::Mal;
        core.call(Call::DisconnectTracker { tracker }).unwrap();
    }
    core.store()
        .tx(move |tx| {
            let owed = [("Anilist", 42), ("Mal", 7)].map(|(tracker, user)| {
                serde_json::json!({
                    "profile": 1, "tracker": tracker, "user": user, "series": series,
                    "anilist": 1, "mal": 21, "total": 12, "name": "Example Show 2",
                    "episode": 13, "again": false, "kept": { "at": 1, "first": 1, "repeat": null }
                })
            });
            settings::set(tx, settings::TRACKER_OWED, &owed.to_vec())
        })
        .unwrap();
    whole_list(&http, 0, "CURRENT", 0);
    http.push_for("users/@me/animelist", 200, r#"{"data":[],"paging":{}}"#);
    entry(&http, 0, "CURRENT", 0);
    http.push_for(
        "anime/21",
        200,
        r#"{"my_list_status":{"status":"watching","num_episodes_watched":0}}"#,
    );
    refresh(&core, &c);
    assert!(sent(&http).is_empty());
    assert!(kept(&core).is_empty());
    assert!(mal_forms(&http).is_empty());
    assert_eq!(said_past(&c), ["13"], "once, for both lists or one");
}

/// A show that ended at 13 where the count stored says 12: the episode is on
/// the entry's own schedule and out, so its mark goes. One of 24 is on none.
#[test]
fn an_episode_that_is_out_goes_past_an_old_count() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let (series, _) = numbered_on(&core, None, 12, "watching");
    // MyAnimeList's row, dated to the day, may be of an entry of both seasons
    fixtures::insert_episode(&core, 1, 13, None, Some(86_400));
    let episode = 13.0;
    let refused = core.call(Call::MarkEpisode { series, episode });
    assert_eq!(refused, Err(UNMATCHED));
    fixtures::insert_episode(&core, 1, 13, None, Some(1));
    let episode = 24.0;
    let refused = core.call(Call::MarkEpisode { series, episode });
    assert_eq!(refused, Err(UNMATCHED));
    entry(&http, 12, "CURRENT", 0);
    saved(&http);
    mark(&core, &c, series, 13.0);
    assert_eq!(sent(&http), [13]);
}

/// AniList planned an episode 13 and took it away again: the last one left
/// still completes the show.
#[test]
fn an_episode_taken_off_the_schedule_does_not_keep_a_show_open() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = library(&core);
    fixtures::insert_episode(&core, 1, 13, None, Some(1));
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    entry(&http, 11, "CURRENT", 0);
    saved(&http);
    mark(&core, &c, series, 12.0);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(last["status"], "COMPLETED");
}

/// A film in parts has a number for each: progress on the first ones ticks no
/// later one, also where that is the only file left.
#[test]
fn a_film_in_parts_ticks_by_its_numbers() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let src = fixtures::insert_source(&core, "/lib");
    let film = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Film", "Film");
    fixtures::insert_episode_file(&core, film, "/lib/Film/Film - 4.mkv", 4.0, 1);
    let media = fixtures::media(1, "Film").episodes(6).format("MOVIE");
    media.insert(&core);
    fixtures::match_series(&core, film, Some(1), None);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 3, "watching", None);
    assert!(ticked(&core, film).is_empty());
}

/// A special numbered 2 on an entry of one episode: nothing comes before it,
/// so its rewatch starts at nought on the list too, and can end.
#[test]
fn a_rewatch_of_a_lone_special_starts_at_nought() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let path = "/lib/Show OVA 2";
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, path, "Show OVA 2");
    fixtures::insert_episode_file(&core, series, &format!("{path}/Show - OVA 2.mkv"), 2.0, 1);
    let media = fixtures::media(1, "Show OVA 2").episodes(1).format("OVA");
    media.insert(&core);
    fixtures::match_series(&core, series, Some(1), None);
    let started = core.call(Call::StartRewatch {
        series,
        episode: 2.0,
        season: None,
    });
    assert_eq!(started, Ok(Reply::Ok));
    // As an older version noted it
    core.store()
        .write(|c| {
            assert_eq!(
                c.query_row("SELECT progress FROM rewatches", [], |r| r.get(0)),
                Ok(0)
            );
            c.execute("UPDATE rewatches SET progress = 1", [])?;
            Ok(())
        })
        .unwrap();
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    entry(&http, 1, "COMPLETED", 0);
    saved(&http);
    let job = job_of(core.call(move_up(series)).unwrap());
    common::wait_job(&c, job);
    let up = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(
        (&up["status"], &up["progress"]),
        (&"REPEATING".into(), &0.into())
    );
}

/// Episode 12 kept while the count was 12, sent once it is 13: the show is not
/// over yet.
#[test]
fn a_kept_mark_goes_by_the_count_of_now() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let path = "/lib/Example Show";
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, path, "Example Show");
    fixtures::insert_episode_file(&core, series, &format!("{path}/12.mkv"), 12.0, 1);
    fixtures::media(1, "Example Show")
        .episodes(12)
        .insert(&core);
    fixtures::match_series(&core, series, Some(1), None);
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "atok");
    http.push_for("anilist", 502, "Bad Gateway");
    assert!(!mark(&core, &c, series, 12.0)[0].ok);
    fixtures::media(1, "Example Show")
        .episodes(13)
        .insert(&core);
    whole_list(&http, 11, "CURRENT", 0);
    entry(&http, 11, "CURRENT", 0);
    saved(&http);
    refresh(&core, &c);
    let last = graphql_variables(&http, "SaveMediaListEntry")
        .pop()
        .unwrap();
    assert_eq!(
        (&last["progress"], &last["status"]),
        (&12.into(), &"CURRENT".into())
    );
}

/// One an older version kept for a MyAnimeList sign-in does not hide the marks
/// made once the files are renumbered.
#[test]
fn a_kept_mark_past_the_count_gives_way_to_the_next() {
    use anibeam_core::store::settings;
    // The app id every fixture account signs in with
    let app = "a665a45920422f9d417e4867efdc4fb8a04a1f3fff1fa07e998e86f7f7a27ae3";
    let (_dir, core, c) = common::open_core_with_http(FakeHttp::new());
    let (series, files) = numbered_on(&core, None, 0, "watching");
    core.call(Call::DisconnectTracker {
        tracker: Tracker::Anilist,
    })
    .unwrap();
    assert!(
        anibeam_core::trackers::accounts::retire_mal_app_matching(core.services(), app).unwrap()
    );
    core.store()
        .tx(move |tx| {
            let owed = serde_json::json!([{
                "profile": 1, "tracker": "Mal", "user": 7, "series": series,
                "anilist": 1, "mal": 21, "total": 12, "name": "Example Show 2",
                "episode": 13, "again": false, "kept": { "at": 1, "first": 1, "repeat": null }
            }]);
            settings::set(tx, settings::TRACKER_OWED, &owed)?;
            for (n, file) in files.iter().enumerate() {
                tx.execute(
                    "UPDATE files SET number = ?2 WHERE id = ?1",
                    [*file as i64, n as i64 + 1],
                )?;
            }
            Ok(())
        })
        .unwrap();
    for episode in [1.0, 5.0, 3.0] {
        assert!(core.call(Call::MarkEpisode { series, episode }).is_err());
    }
    assert_eq!(kept(&core), [5]);
    assert_eq!(said_past(&c), ["13"], "gone, and said to be");
}
