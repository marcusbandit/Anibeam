//! MyAnimeList's community score (#1654): a match of a series with a MAL id
//! asks Jikan for it and the card carries it as `mal_score`, a refresh that
//! gets no answer keeps the one an earlier fetch wrote, an answer with no
//! score clears it, and a MAL-only match gets one too. Every id and title
//! here is invented.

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

    // A refresh whose score request fails keeps the score it had.
    queue_record(&http);
    http.push_for("jikan.moe", 500, "boom");
    wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(score_requests(&http), 2);
    assert_eq!(card(&core, series).mal_score, Some(8.61));

    // One that answers with no score takes it away.
    queue_record(&http);
    http.push_for("jikan.moe", 200, jikan_anime(None));
    wait_ok(&c, started(&core, Call::RefreshSeries { series }));
    assert_eq!(score_requests(&http), 3);
    assert_eq!(card(&core, series).mal_score, None);

    core.shutdown();
}

/// A MAL id AniList cannot resolve is a MAL-only match, and it still gets
/// MyAnimeList's score.
#[test]
fn a_mal_only_match_gets_mals_score() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);

    http.push_for(
        "anilist",
        200,
        serde_json::json!({ "data": null, "errors": [ { "message": "Not Found.", "status": 404 } ] })
            .to_string(),
    );
    http.push_for("jikan.moe", 200, jikan_anime(Some(7.25)));
    let job = started(
        &core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Mal { id: MAL_ID },
        },
    );
    let done = wait_ok(&c, job);
    assert_eq!(done.body, EventBody::MatchApplied { series });
    let card = card(&core, series);
    assert_eq!(
        card.match_info.as_ref().map(|m| (m.provider, m.mal_id)),
        Some((Provider::Mal, Some(MAL_ID)))
    );
    assert_eq!(card.mal_score, Some(7.25));

    core.shutdown();
}
