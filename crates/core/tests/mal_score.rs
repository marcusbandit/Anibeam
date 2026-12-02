//! MyAnimeList's community score (#1654): a match of a series with a MAL id
//! asks Jikan for it and the card carries it as `mal_score`, a refresh that
//! gets no answer keeps the one an earlier fetch wrote, an answer with no
//! score clears it, and a MAL-only match gets one too. A score no fetch got
//! is asked again by the score walk: after an outage, after a miss's
//! backoff, and for a series matched before scores existed. Every id and
//! title here is invented.

mod common;
use common::started;
mod fixtures;

use std::path::Path;

use anibeam_core::library::cards;
use anibeam_core::net::FakeHttp;
use anibeam_core::*;

const ANILIST_ID: u64 = 900_201;
const MAL_ID: u64 = 900_301;

fn media_json() -> serde_json::Value {
    serde_json::json!({ "data": { "Media": {
        "id": ANILIST_ID,
        "idMal": MAL_ID,
        "title": { "romaji": "Rei no Tou", "english": "Example Tower", "native": null },
        "synonyms": [],
        "episodes": 2,
        "status": "FINISHED",
        "format": "TV",
        "seasonYear": 2031,
        "startDate": { "year": 2031, "month": 1, "day": 5 },
        "averageScore": 81,
        "coverImage": null,
        "studios": { "nodes": [] }
    } } })
}

fn enrichment_json() -> serde_json::Value {
    serde_json::json!({ "data": { "Media": {
        "id": ANILIST_ID,
        "idMal": MAL_ID,
        "type": "ANIME",
        "streamingEpisodes": [],
        "tags": [],
        "studios": { "edges": [] },
        "characters": { "edges": [] },
        "recommendations": { "edges": [] },
        "relations": { "edges": [] }
    } } })
}

fn schedule_json() -> serde_json::Value {
    serde_json::json!({ "data": { "Media": { "id": ANILIST_ID, "nextAiringEpisode": null, "airingSchedule": { "nodes": [] } } } })
}

fn jikan_episodes() -> String {
    serde_json::json!({ "pagination": { "has_next_page": false }, "data": [] }).to_string()
}

fn jikan_anime(score: Option<f64>) -> String {
    serde_json::json!({ "data": { "mal_id": MAL_ID, "score": score, "scored_by": 4_321 } })
        .to_string()
}

/// AniList's three replies, Jikan's episode list, and ani.zip with nothing
/// mapped; Jikan's score is queued by each test, after the episode list so
/// the list takes the reply meant for it.
fn queue_record(http: &FakeHttp) {
    http.push_for("anilist", 200, media_json().to_string());
    http.push_for("anilist", 200, enrichment_json().to_string());
    http.push_for("anilist", 200, schedule_json().to_string());
    http.push_for("/episodes", 200, jikan_episodes());
    http.push_for("api.ani.zip", 404, "not found");
}

fn show(core: &Core) -> u64 {
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(
        core,
        src,
        SeriesKind::Show,
        "/lib/Example Tower",
        "Example Tower",
    );
    for n in 1..=2 {
        fixtures::insert_episode_file(
            core,
            series,
            &format!("/lib/Example Tower/{n:02}.mkv"),
            f64::from(n),
            1,
        );
    }
    series
}

fn card(core: &Core, series: u64) -> SeriesCard {
    core.store()
        .read(move |c| cards::cards_for(c, Path::new("/images"), &[series]))
        .unwrap()
        .remove(0)
}

fn score_requests(http: &FakeHttp) -> usize {
    http.requests()
        .iter()
        .filter(|r| r.url == format!("https://api.jikan.moe/v4/anime/{MAL_ID}"))
        .count()
}

/// Every kept score as if fetched long ago.
fn age_scores(core: &Core) {
    core.store()
        .write(|c| Ok(c.execute("UPDATE mal_scores SET fetched_at = 0", [])?))
        .unwrap();
}

/// The misses written down, by MAL id with their tries.
fn misses(core: &Core) -> Vec<(u64, i64)> {
    core.store()
        .read(|c| {
            let mut stmt =
                c.prepare("SELECT mal_id, tries FROM mal_score_misses ORDER BY mal_id")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap()
}

/// Starts the score walk the way a launch does, and waits for it.
fn walk(core: &Core, c: &anibeam_core::events::Collector) -> Option<Event> {
    let job = anibeam_core::metadata::mal_score::start(core.metadata())?;
    Some(common::wait_job(c, job))
}

/// A MAL-only match: AniList has nothing under the MAL id.
fn match_mal_only(core: &Core, c: &anibeam_core::events::Collector, http: &FakeHttp, series: u64) {
    http.push_for(
        "anilist",
        200,
        serde_json::json!({ "data": null, "errors": [ { "message": "Not Found.", "status": 404 } ] })
            .to_string(),
    );
    let job = started(
        core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Mal { id: MAL_ID },
        },
    );
    let done = wait_ok(c, job);
    assert_eq!(done.body, EventBody::MatchApplied { series });
}

fn wait_ok(c: &anibeam_core::events::Collector, job: u64) -> Event {
    let done = common::wait_job(c, job);
    assert_eq!(done.level, Level::Info, "{done:#?}");
    done
}

#[test]
fn a_match_keeps_mals_score_and_a_refresh_without_an_answer_keeps_it() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);
    assert_eq!(card(&core, series).mal_score, None);

    queue_record(&http);
    http.push_for("jikan.moe", 200, jikan_anime(Some(8.61)));
    let job = started(
        &core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Anilist {
                id: ANILIST_ID,
                season: None,
            },
        },
    );
    let done = wait_ok(&c, job);
    assert_eq!(done.body, EventBody::MatchApplied { series });
    assert_eq!(score_requests(&http), 1, "{:#?}", http.requests());
    assert_eq!(card(&core, series).mal_score, Some(8.61));
    // Stored as MyAnimeList wrote it, the member count beside it.
    let row: (f64, i64) = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT score, votes FROM mal_scores WHERE mal_id = ?1",
                [MAL_ID as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap();
    assert_eq!(row, (8.61, 4_321));

    // A refresh the same day does not ask again.
    queue_record(&http);
    wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(score_requests(&http), 1);

    // A day on, a refresh whose score request fails keeps the score it had
    // and writes the miss down.
    age_scores(&core);
    queue_record(&http);
    http.push_for("jikan.moe", 400, "bad request");
    wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(score_requests(&http), 2);
    assert_eq!(card(&core, series).mal_score, Some(8.61));
    assert_eq!(misses(&core), vec![(MAL_ID, 1)]);

    // One that answers with no score takes it away, and the miss with it.
    queue_record(&http);
    http.push_for("jikan.moe", 200, jikan_anime(None));
    wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(score_requests(&http), 3);
    assert_eq!(card(&core, series).mal_score, None);
    assert!(misses(&core).is_empty());

    core.shutdown();
}

/// A MAL id AniList cannot resolve is a MAL-only match, and it still gets
/// MyAnimeList's score.
#[test]
fn a_mal_only_match_gets_mals_score() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);

    http.push_for("jikan.moe", 200, jikan_anime(Some(7.25)));
    match_mal_only(&core, &c, &http, series);
    let card = card(&core, series);
    assert_eq!(
        card.match_info.as_ref().map(|m| (m.provider, m.mal_id)),
        Some((Provider::Mal, Some(MAL_ID)))
    );
    assert_eq!(card.mal_score, Some(7.25));

    core.shutdown();
}

/// A series whose score request failed, or that was matched before scores
/// existed, gets its score from the walk at the next launch. A miss waits
/// out its backoff first; one with no row at all is asked straight away.
#[test]
fn the_walk_asks_what_no_fetch_got_and_a_miss_waits_its_backoff() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);

    // The match's score request fails the way an outage does.
    queue_record(&http);
    http.push_for("jikan.moe", 503, "down");
    wait_ok(
        &c,
        started(
            &core,
            Call::ApplyMatch {
                series,
                target: MatchTarget::Anilist {
                    id: ANILIST_ID,
                    season: None,
                },
            },
        ),
    );
    assert_eq!(card(&core, series).mal_score, None);
    assert_eq!(misses(&core), vec![(MAL_ID, 1)]);
    // Inside its backoff the walk has nothing to ask.
    assert!(walk(&core, &c).is_none());
    assert_eq!(score_requests(&http), 1);

    // Past it, the walk asks and the card gets its score.
    core.store()
        .write(|c| Ok(c.execute("UPDATE mal_score_misses SET retry_at = 0", [])?))
        .unwrap();
    http.push_for("jikan.moe", 200, jikan_anime(Some(6.4)));
    let done = walk(&core, &c).expect("the score is due");
    assert_eq!(done.level, Level::Info, "{done:#?}");
    assert_eq!(score_requests(&http), 2);
    assert_eq!(card(&core, series).mal_score, Some(6.4));
    assert!(misses(&core).is_empty());

    // A series matched before scores existed has no row, and the walk
    // fills it in; one with a row is left alone.
    assert!(walk(&core, &c).is_none());
    core.store()
        .write(|c| Ok(c.execute("DELETE FROM mal_scores", [])?))
        .unwrap();
    http.push_for("jikan.moe", 200, jikan_anime(Some(6.5)));
    walk(&core, &c).expect("the missing score is due");
    assert_eq!(score_requests(&http), 3);
    assert_eq!(card(&core, series).mal_score, Some(6.5));

    core.shutdown();
}

/// A match inside Jikan's outage window asks for no score and writes no
/// miss, so the walk after the outage asks straight away (#1654).
#[test]
fn a_score_the_outage_kept_back_is_asked_once_jikan_is_back() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);

    // AniList answers, Jikan's episode list fails and opens the window, and
    // nothing asks for the score inside it.
    http.push_for("anilist", 200, media_json().to_string());
    http.push_for("anilist", 200, enrichment_json().to_string());
    http.push_for("anilist", 200, schedule_json().to_string());
    http.push_for("/episodes", 503, "down");
    http.push_for("api.ani.zip", 404, "not found");
    wait_ok(
        &c,
        started(
            &core,
            Call::ApplyMatch {
                series,
                target: MatchTarget::Anilist {
                    id: ANILIST_ID,
                    season: None,
                },
            },
        ),
    );
    assert_eq!(score_requests(&http), 0, "{:#?}", http.requests());
    assert!(misses(&core).is_empty());
    // Still inside the window, the walk stops before asking.
    walk(&core, &c).expect("the score is due");
    assert_eq!(score_requests(&http), 0);

    // The window passes; the next walk asks.
    core.metadata()
        .jikan_window_ms
        .store(0, std::sync::atomic::Ordering::SeqCst);
    http.push_for("jikan.moe/v4/anime/", 200, jikan_anime(Some(7.7)));
    walk(&core, &c).expect("the score is due");
    assert_eq!(score_requests(&http), 1);
    assert_eq!(card(&core, series).mal_score, Some(7.7));

    core.shutdown();
}

/// A MAL-only match's score is not asked once and never again: its own
/// Refresh asks, fresh or not, and the walk asks again once it is stale.
#[test]
fn a_mal_only_match_refreshes_its_score() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);

    http.push_for("jikan.moe", 200, jikan_anime(Some(7.25)));
    match_mal_only(&core, &c, &http, series);
    assert_eq!(card(&core, series).mal_score, Some(7.25));

    // Refresh asks for the score straight away, and says so.
    http.push_for("jikan.moe", 200, jikan_anime(Some(7.5)));
    let done = wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(
        done.body,
        EventBody::RefreshFinished {
            refreshed: 1,
            failed: 0
        }
    );
    assert_eq!(score_requests(&http), 2);
    assert_eq!(card(&core, series).mal_score, Some(7.5));

    // A failed one says that instead and keeps the score.
    http.push_for("jikan.moe", 400, "bad request");
    let done = common::wait_job(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(
        done.body,
        EventBody::RefreshFinished {
            refreshed: 0,
            failed: 1
        }
    );
    assert_eq!(card(&core, series).mal_score, Some(7.5));

    // A fresh score is no walk's business; a month-old one is.
    core.store()
        .write(|c| Ok(c.execute("DELETE FROM mal_score_misses", [])?))
        .unwrap();
    assert!(walk(&core, &c).is_none());
    age_scores(&core);
    http.push_for("jikan.moe", 200, jikan_anime(Some(7.9)));
    walk(&core, &c).expect("the stale score is due");
    assert_eq!(card(&core, series).mal_score, Some(7.9));

    core.shutdown();
}
