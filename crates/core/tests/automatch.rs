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
