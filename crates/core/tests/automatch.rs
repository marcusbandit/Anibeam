mod common;
use common::started;
mod fixtures;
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

/// Gives the series the name `Some Film` and takes its match, as a scan does, once
/// `after` requests have gone out.
struct Renames {
    inner: Arc<FakeHttp>,
    after: usize,
    series: OnceLock<(Arc<Store>, u64)>,
}

impl Renames {
    fn new(inner: &Arc<FakeHttp>, after: usize) -> Arc<Renames> {
        Arc::new(Renames {
            inner: inner.clone(),
            after,
            series: OnceLock::new(),
        })
    }
}

impl Http for Renames {
    fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        if self.inner.requests().len() == self.after {
            let (store, id) = self.series.get().unwrap();
            let id = *id as i64;
            store
                .tx(move |tx| {
                    tx.execute(
                        "UPDATE series SET folder_name = 'Some Film', provider = NULL, tvmaze_id = NULL
                         WHERE id = ?1",
                        params![id],
                    )?;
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
    let http = Renames::new(&fake, 0);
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
        // The old name at TVmaze, then the new one at both
        let found = serde_json::json!([{ "score": 1.0, "show": show.clone() }]);
        let found = if by == Provider::Tvmaze {
            found.to_string()
        } else {
            "[]".to_string()
        };
        fake.push_for("search/shows?q=Wing", 200, found);
        fake.push_for("api.tvmaze.com/shows/7?embed", 200, show.to_string());
        fake.push_for("graphql.anilist.co", 200, page(serde_json::json!([])));
        fake.push_for("search/shows?q=Some%20Film", 200, "[]");
        let http = Renames::new(&fake, after);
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
        let last = urls.last().unwrap();
        assert!(last.ends_with("q=Some%20Film"), "{by:?}: {last}");
        core.shutdown();
    }
}

/// A refresh of an automatic match does not bring back the one a scan took meanwhile
/// (#2238).
#[test]
fn a_refresh_does_not_bring_back_a_match_a_scan_took() {
    let fake = FakeHttp::new();
    let show = serde_json::json!({ "id": 7, "name": "Wing" });
    fake.push_for("api.tvmaze.com/shows/7?embed", 200, show.to_string());
    let http = Renames::new(&fake, 0);
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Wing", "Wing");
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE series SET provider = 'tvmaze', tvmaze_id = 7 WHERE id = ?1",
                params![series as i64],
            )?;
            Ok(())
        })
        .unwrap();
    let _ = http.series.set((core.store().clone(), series));

    let job = started(&core, Call::RefreshSeries { series });
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::RefreshFinished { refreshed: 1, .. }),
        "{done:?}"
    );
    assert_eq!(provider(&core, series), None);
    core.shutdown();
}
