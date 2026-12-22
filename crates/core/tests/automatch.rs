mod common;
use common::started;
mod fixtures;
use anibeam_core::*;
use rusqlite::params;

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

/// A scan can title a film better while the auto-match is still searching
/// for its old name. That search's miss says nothing about the new name, so
/// the film is searched again by it in the same run, and only that miss is
/// recorded (#1909).
#[test]
fn a_film_renamed_during_its_search_is_searched_by_the_new_name() {
    use anibeam_core::net::{BoxFuture, FakeHttp, Http, HttpError, HttpRequest, HttpResponse};
    use anibeam_core::store::Store;
    use std::sync::{Arc, OnceLock};

    /// Renames the series as the first search goes out.
    struct Renames {
        inner: Arc<FakeHttp>,
        film: OnceLock<(Arc<Store>, u64)>,
    }
    impl Http for Renames {
        fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
            if self.inner.requests().is_empty() {
                let (store, id) = self.film.get().unwrap();
                let id = *id as i64;
                store
                    .tx(move |tx| {
                        tx.execute(
                            "UPDATE series SET folder_name = 'Some Film' WHERE id = ?1",
                            params![id],
                        )?;
                        Ok(())
                    })
                    .unwrap();
            }
            self.inner.send(req)
        }
    }

    let fake = FakeHttp::new();
    for query in ["Some%20Film%201080p", "Some%20Film"] {
        fake.push_json(
            200,
            serde_json::json!({ "data": { "Page": { "media": [] } } }),
        );
        fake.push_for(&format!("search/shows?q={query}"), 200, "[]");
    }
    let http = Arc::new(Renames {
        inner: fake.clone(),
        film: OnceLock::new(),
    });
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
    let _ = http.film.set((core.store().clone(), film));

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
