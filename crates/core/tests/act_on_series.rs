//! Several series at once (#208): the library's picking hides, rates, rescans,
//! matches and moves a selection to a list, and the activity log gets one line
//! for the whole selection rather than one per series.

mod common;
use common::started;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

/// Matched series, each with one file, its own AniList id and twelve episodes.
fn matched_shows(core: &Core, titles: &[&str]) -> Vec<u64> {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    titles
        .iter()
        .enumerate()
        .map(|(i, title)| {
            let id = i as u64 + 1;
            let path = format!("/lib/{title}");
            let series = fixtures::insert_series(core, src, SeriesKind::Show, &path, title);
            fixtures::insert_episode_file(core, series, &format!("{path}/01.mkv"), 1.0, now);
            fixtures::media(id, title)
                .episodes(12)
                .score(80)
                .insert(core);
            fixtures::match_series(core, series, Some(id), None);
            series
        })
        .collect()
}

/// Every line a person reads in the plain activity log, oldest first.
fn plain_lines(c: &anibeam_core::events::Collector) -> Vec<String> {
    c.events().into_iter().filter_map(|e| e.plain).collect()
}

/// A pick no tracker carries keeps the score on this computer (#213), so a
/// selection of only those answers at once with no job.
#[test]
fn picks_no_tracker_carries_keep_the_score_here() {
    let (_dir, core, _c) = common::open_core();
    let src = fixtures::insert_source(&core, "/lib");
    let loose = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Loose", "Loose");
    assert_eq!(
        core.call(Call::ActOnSeries {
            series: vec![loose],
            action: SeriesAction::Score { score: Some(8.0) },
        })
        .unwrap(),
        Reply::Ok
    );
    let kept: Option<f64> = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT score FROM local_entries WHERE series_id = ?1",
                [loose as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(kept, Some(8.0));
}

#[test]
fn find_a_match_searches_only_the_picks_without_one() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let ids = matched_shows(&core, &["Bebop"]);
    let src = fixtures::insert_source(&core, "/other");
    let loose = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        "/other/Zzz Unknown",
        "Zzz Unknown",
    );
    fixtures::insert_episode_file(&core, loose, "/other/Zzz Unknown/01.mkv", 1.0, 1);
    // A match the user cleared stays out of the automatic run, but asking is
    // asking: the pick is searched all the same.
    core.call(Call::ClearMatch { series: loose }).unwrap();
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "media": [] } } }),
    );
    http.push_for("api.tvmaze.com/search/shows", 200, "[]");

    let job = started(
        &core,
        Call::ActOnSeries {
            series: vec![ids[0], loose],
            action: SeriesAction::FindMatch,
        },
    );
    common::wait_job(&c, job);
    assert_eq!(
        plain_lines(&c),
        vec!["No match found for Zzz Unknown. 1 show had a match already.".to_string()]
    );
    // One search on each provider for the one series without a match.
    let searches = http
        .requests()
        .iter()
        .filter(|r| r.url.contains("tvmaze") || r.url.contains("anilist"))
        .count();
    assert_eq!(searches, 2, "{:#?}", http.requests());
}

fn attempt_version(core: &Core, series: u64) -> (Option<i64>, Option<i64>) {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT attempted_at, attempt_version FROM series WHERE id = ?1",
                rusqlite::params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap()
}

#[test]
fn a_cleared_match_that_still_finds_nothing_stays_cleared() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let loose = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        "/lib/Zzz Unknown",
        "Zzz Unknown",
    );
    fixtures::insert_episode_file(&core, loose, "/lib/Zzz Unknown/01.mkv", 1.0, 1);
    core.call(Call::ClearMatch { series: loose }).unwrap();
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "media": [] } } }),
    );
    http.push_for("api.tvmaze.com/search/shows", 200, "[]");

    let job = started(
        &core,
        Call::ActOnSeries {
            series: vec![loose],
            action: SeriesAction::FindMatch,
        },
    );
    common::wait_job(&c, job);
    let (at, version) = attempt_version(&core, loose);
    assert!(at.is_some());
    assert_eq!(
        version, None,
        "still the user's clear, which no matcher version resets"
    );
}
