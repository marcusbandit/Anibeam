//! Airing now (#202): every show on air, read once and kept, with the
//! shows marked not interested left out, one AniList entry at a time.

mod common;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

fn refresh(core: &Core, season: SeasonPick, force: bool) -> Option<u64> {
    match core.call(Call::RefreshAiringNow { season, force }).unwrap() {
        Reply::Started { job } => Some(job),
        Reply::Ok => None,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_mal_only_account_and_a_show_with_no_mal_id_is_refused_not_ok() {
    let http = FakeHttp::new();
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "pageInfo": { "hasNextPage": false }, "media": [
            { "id": 600, "title": { "romaji": "No MAL id" }, "format": "ONA" },
        ] } } }),
    );
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "pageInfo": { "hasNextPage": false }, "airingSchedules": [] } } }),
    );
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    common::wait_job(&c, refresh(&core, SeasonPick::Now, true).unwrap());
    fixtures::connect_tracker(&core, Tracker::Mal, 7, "mal-token");
    let err = core
        .call(Call::PlanToWatch { anilist_id: 600 })
        .unwrap_err();
    assert!(
        matches!(
            err,
            CoreError::Refused {
                reason: Refusal::NoMatch
            }
        ),
        "{err:?}"
    );
}
