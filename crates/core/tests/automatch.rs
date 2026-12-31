mod common;
use common::started;
mod fixtures;
use anibeam_core::events::Collector;
use anibeam_core::net::{BoxFuture, FakeHttp, Http, HttpError, HttpRequest, HttpResponse};
use anibeam_core::store::Store;
use anibeam_core::*;
use rusqlite::params;
use std::sync::{Arc, OnceLock};

fn attempted_at(core: &Core, series: u64) -> Option<i64> {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT attempted_at FROM series WHERE id = ?1",
                params![series as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

/// A transport failure is AniList not answering at all, which is no more
/// this series' fault than a rate limit is. The job ends and stamps
/// nothing, so an outage during a launch does not cost a whole library its
/// one attempt each.
#[test]
fn a_transport_failure_fails_the_job_and_stamps_nothing() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let first = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Aaa", "Aaa");
    fixtures::insert_episode_file(&core, first, "/lib/Aaa/01.mkv", 1.0, 1);
    let second = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Bbb", "Bbb");
    fixtures::insert_episode_file(&core, second, "/lib/Bbb/01.mkv", 1.0, 1);

    // A connection that never opened. The limiter does not retry one, so
    // this is a single request and the walk never reaches the second
    // series.
    http.fail_next("connection refused");

    let job = started(&core, Call::AutoMatch);
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::JobFailed {
                error: CoreError::Provider { status: None, .. }
            }
        ),
        "{done:?}"
    );
    assert!(
        attempted_at(&core, first).is_none(),
        "the first was stamped"
    );
    assert!(
        attempted_at(&core, second).is_none(),
        "the second was stamped"
    );
    assert_eq!(
        http.requests().len(),
        1,
        "the walk carried on past an outage"
    );
    core.shutdown();
}

/// An error from the last provider in the order, after the first missed,
/// is no miss either: only every provider answering with a miss stamps.
#[test]
fn an_error_from_the_last_provider_leaves_the_series_unstamped() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Aaa", "Aaa");
    fixtures::insert_episode_file(&core, series, "/lib/Aaa/01.mkv", 1.0, 1);
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "media": [] } } }),
    );
    http.push_for("api.tvmaze.com/search/shows?q=Aaa", 500, "boom");

    let job = started(&core, Call::AutoMatch);
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::AutoMatchFinished { unmatched: 1, .. }),
        "{done:?}"
    );
    assert_eq!(http.requests().len(), 2, "{:#?}", http.requests());
    assert!(attempted_at(&core, series).is_none());
    core.shutdown();
}

/// Changes the series with `sql` once `after` requests have gone out, as a scan or the
/// user may at any moment.
struct Meanwhile {
    inner: Arc<FakeHttp>,
    after: usize,
    sql: &'static str,
    series: OnceLock<(Arc<Store>, u64)>,
}

const RENAMED: &str = "UPDATE series SET folder_name = 'Some Film' WHERE id = ?1";

impl Meanwhile {
    fn new(inner: &Arc<FakeHttp>, after: usize, sql: &'static str) -> Arc<Meanwhile> {
        Arc::new(Meanwhile {
            inner: inner.clone(),
            after,
            sql,
            series: OnceLock::new(),
        })
    }
}

impl Http for Meanwhile {
    fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        if self.inner.requests().len() == self.after {
            let (store, id) = self.series.get().unwrap();
            let (id, sql) = (*id as i64, self.sql);
            store
                .tx(move |tx| {
                    tx.execute(sql, params![id])?;
                    Ok(())
                })
                .unwrap();
        }
        self.inner.send(req)
    }
}

/// A scan can title a film better while the auto-match is still searching
/// for its old name. That search's miss says nothing about the new name, so
/// the film is searched again by it in the same run, and only that miss is
/// recorded (#1909).
#[test]
fn a_film_renamed_during_its_search_is_searched_by_the_new_name() {
    let fake = FakeHttp::new();
    for query in ["Some%20Film%201080p", "Some%20Film"] {
        fake.push_json(
            200,
            serde_json::json!({ "data": { "Page": { "media": [] } } }),
        );
        fake.push_for(&format!("search/shows?q={query}"), 200, "[]");
    }
    let http = Meanwhile::new(&fake, 0, RENAMED);
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let film = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Movie,
        "/lib/film.mkv",
        "Some Film 1080p",
    );
    fixtures::insert_episode_file(&core, film, "/lib/film.mkv", 1.0, 1);
    let _ = http.series.set((core.store().clone(), film));

    let job = started(&core, Call::AutoMatch);
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::AutoMatchFinished { unmatched: 1, .. }),
        "{done:?}"
    );
    assert_eq!(fake.requests().len(), 4, "{:#?}", fake.requests());
    assert!(fake.requests()[3].url.ends_with("q=Some%20Film"));
    assert!(attempted_at(&core, film).is_some());
    core.shutdown();
}

fn provider(core: &Core, series: u64) -> Option<String> {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT provider FROM series WHERE id = ?1",
                params![series as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

/// The match of the old name is no match for the new one either, when the scan names the
/// show anew after the search and before the record is in (#2238).
#[test]
fn a_match_that_lands_after_a_rename_is_not_written() {
    let page = |media: serde_json::Value| {
        serde_json::json!({ "data": { "Page": { "media": media } } }).to_string()
    };
    let hit = serde_json::json!([{
        "id": 7, "title": { "romaji": "Wing" },
        "coverImage": { "large": "https://img/7.jpg" }
    }]);
    let record = serde_json::json!({ "data": { "Media": { "id": 7 } } }).to_string();
    let show = serde_json::json!({
        "id": 7, "name": "Wing", "image": { "original": "https://img/7.jpg" }
    });
    for by in [Provider::Anilist, Provider::Tvmaze] {
        let fake = FakeHttp::new();
        let after = if by == Provider::Anilist {
            fake.push_for("graphql.anilist.co", 200, page(hit.clone()));
            fake.push_for("graphql.anilist.co", 200, record.clone());
            fake.push_for("graphql.anilist.co", 200, record.clone());
            1
        } else {
            fake.push_for("graphql.anilist.co", 200, page(serde_json::json!([])));
            2
        };
        // Overtaken, the old name goes to no other provider
        let found = serde_json::json!([{ "score": 1.0, "show": show.clone() }]);
        fake.push_for("search/shows?q=Wing", 200, found.to_string());
        fake.push_for("api.tvmaze.com/shows/7?embed", 200, show.to_string());
        fake.push_for("graphql.anilist.co", 200, page(serde_json::json!([])));
        fake.push_for("search/shows?q=Some%20Film", 200, "[]");
        let http = Meanwhile::new(&fake, after, RENAMED);
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let src = fixtures::insert_source(&core, "/lib");
        let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Wing", "Wing");
        fixtures::insert_episode_file(&core, series, "/lib/Wing/01.mkv", 1.0, 1);
        let _ = http.series.set((core.store().clone(), series));

        let job = started(&core, Call::AutoMatch);
        let done = common::wait_job(&c, job);
        assert!(
            matches!(
                done.body,
                EventBody::AutoMatchFinished {
                    matched: 0,
                    unmatched: 1,
                    ..
                }
            ),
            "{by:?}: {done:?}"
        );
        assert_eq!(provider(&core, series), None, "{by:?}");
        let urls: Vec<String> = fake.requests().into_iter().map(|r| r.url).collect();
        let asked = |part: &str| urls.iter().filter(|url| url.contains(part)).count();
        let (records, shows) = if by == Provider::Anilist {
            (4, 0)
        } else {
            (2, 1)
        };
        assert_eq!(asked("graphql.anilist.co"), records, "{urls:#?}");
        assert_eq!(asked("shows/7?embed"), shows, "{urls:#?}");
        assert_eq!(asked("q=Wing"), shows, "{urls:#?}");
        let last = urls.last().unwrap();
        assert!(last.ends_with("q=Some%20Film"), "{by:?}: {last}");
        core.shutdown();
    }
}

/// TVmaze's search reply and record for a show of this name.
fn push_tvmaze(fake: &FakeHttp, query: &str, id: u64, name: &str) {
    let show = serde_json::json!({
        "id": id, "name": name, "image": { "original": "https://img/7.jpg" }
    });
    let found = serde_json::json!([{ "score": 1.0, "show": show.clone() }]);
    fake.push_for(
        "graphql.anilist.co",
        200,
        serde_json::json!({ "data": { "Page": { "media": [] } } }).to_string(),
    );
    fake.push_for(&format!("search/shows?q={query}"), 200, found.to_string());
    fake.push_for(
        &format!("api.tvmaze.com/shows/{id}?embed"),
        200,
        show.to_string(),
    );
}

fn tvmaze_match(core: &Core, series: u64) -> (Option<i64>, bool) {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT tvmaze_id, confirmed FROM series WHERE id = ?1",
                params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap()
}

/// A show called Wing, changed with `sql` once `after` requests have gone out.
fn wing(
    fake: &Arc<FakeHttp>,
    after: usize,
    sql: &'static str,
) -> (common::Dir, Arc<Core>, Arc<Collector>, u64) {
    let http = Meanwhile::new(fake, after, sql);
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Wing", "Wing");
    fixtures::insert_episode_file(&core, series, "/lib/Wing/01.mkv", 1.0, 1);
    let _ = http.series.set((core.store().clone(), series));
    (dir, core, c, series)
}

/// The user's own pick stands when the automatic match it overtook comes in (#2238).
#[test]
fn a_match_the_user_picks_during_the_search_stands() {
    const PICKED: &str =
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 9, confirmed = 1 WHERE id = ?1";
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    let (_dir, core, c, series) = wing(&fake, 2, PICKED);
    let job = started(&core, Call::AutoMatch);
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::AutoMatchFinished {
                matched: 0,
                unmatched: 0,
                ..
            }
        ),
        "{done:?}"
    );
    assert_eq!(tvmaze_match(&core, series), (Some(9), true));
    core.shutdown();
}

/// A match the user picks and clears again while its record is fetched stays gone (#2238).
#[test]
fn a_picked_match_that_is_cleared_meanwhile_does_not_come_back() {
    const CLEARED: &str =
        "UPDATE series SET provider = NULL, anilist_id = NULL, confirmed = 0 WHERE id = ?1";
    let fake = FakeHttp::new();
    let record = serde_json::json!({ "data": { "Media": { "id": 7 } } }).to_string();
    for _ in 0..4 {
        fake.push_for("graphql.anilist.co", 200, record.clone());
    }
    let (_dir, core, c, series) = wing(&fake, 1, CLEARED);
    let target = MatchTarget::Anilist {
        id: 7,
        season: None,
    };
    let job = started(&core, Call::ApplyMatch { series, target });
    let done = common::wait_job(&c, job);
    assert_eq!(done.body, EventBody::Notice, "{done:?}");
    assert_eq!(provider(&core, series), None);
    core.shutdown();
}

/// A TVmaze pick is written once its record is in: not over a match the user picks after it,
/// and over an automatic one that lands meanwhile (#2238).
#[test]
fn a_later_pick_stands_when_the_earlier_ones_record_comes_in() {
    const PICKED: &str =
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 9, confirmed = 1 WHERE id = ?1";
    const FOUND: &str = "UPDATE series SET provider = 'tvmaze', tvmaze_id = 9 WHERE id = ?1";
    for (sql, left) in [(PICKED, 9), (FOUND, 7)] {
        let fake = FakeHttp::new();
        push_tvmaze(&fake, "Wing", 7, "Wing");
        let (_dir, core, c, series) = wing(&fake, 0, sql);
        let target = MatchTarget::Tvmaze { id: 7 };
        let job = started(&core, Call::ApplyMatch { series, target });
        common::wait_job(&c, job);
        assert_eq!(tvmaze_match(&core, series), (Some(left), true));
        core.shutdown();
    }
}

/// Find a match searches a show a scan names anew meanwhile by its new name (#2238).
#[test]
fn find_a_match_goes_on_with_the_new_name() {
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    push_tvmaze(&fake, "Some%20Film", 8, "Some Film");
    let (_dir, core, c, series) = wing(&fake, 2, RENAMED);
    let action = SeriesAction::FindMatch;
    let job = started(
        &core,
        Call::ActOnSeries {
            series: vec![series],
            action,
        },
    );
    common::wait_job(&c, job);
    assert_eq!(tvmaze_match(&core, series), (Some(8), false));
    core.shutdown();
}

/// A refresh is written while the series has the match it is for, whatever a scan calls the
/// show by then, and never brings back a match that is gone (#2238).
#[test]
fn a_refresh_is_written_only_to_the_match_it_is_for() {
    const TAKEN: &str = "UPDATE series SET provider = NULL, tvmaze_id = NULL WHERE id = ?1";
    for (sql, kept) in [(RENAMED, true), (TAKEN, false)] {
        let fake = FakeHttp::new();
        push_tvmaze(&fake, "Wing", 7, "Wing");
        let (_dir, core, c, series) = wing(&fake, 0, sql);
        core.store()
            .write(move |c| {
                c.execute(
                    "UPDATE series SET provider = 'tvmaze', tvmaze_id = 7 WHERE id = ?1",
                    params![series as i64],
                )?;
                Ok(())
            })
            .unwrap();
        let job = started(&core, Call::RefreshSeries { series });
        let done = common::wait_job(&c, job);
        let expected = u64::from(kept);
        assert!(
            matches!(done.body, EventBody::RefreshFinished { refreshed, failed: 0 } if refreshed == expected),
            "{done:?}"
        );
        assert_eq!(tvmaze_match(&core, series), (kept.then_some(7), false));
        core.shutdown();
    }
}
