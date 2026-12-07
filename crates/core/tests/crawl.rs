//! The franchise crawl end to end: an outage ends the walk without marking
//! any node as edgeless.

mod common;
mod fixtures;

use anibeam_core::franchise::crawl;
use anibeam_core::net::FakeHttp;
use anibeam_core::*;

/// `relations_fetched_at` and `crawl_deferred_until` for one media row, or
/// nothing at all when the row does not exist.
fn crawl_state(core: &Core, id: u64) -> Option<(Option<i64>, Option<i64>)> {
    core.store()
        .read(|c| {
            let mut stmt = c.prepare("SELECT relations_fetched_at, crawl_deferred_until FROM anilist_media WHERE id = ?1")?;
            let mut rows = stmt.query([i64::try_from(id).unwrap_or(i64::MAX)])?;
            match rows.next()? {
                Some(row) => Ok(Some((row.get(0)?, row.get(1)?))),
                None => Ok(None),
            }
        })
        .unwrap()
}

/// AniList not answering at all is not the node having its turn. Stamping
/// it here would mark it edgeless for good on the strength of a dead
/// connection, so the crawl ends instead and the node keeps owing its
/// edges.
#[test]
fn a_transport_failure_ends_the_crawl_and_stamps_no_node() {
    let http = FakeHttp::new();
    http.fail_next("connection refused");

    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let s = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/A", "A");
    fixtures::insert_episode_file(&core, s, "/lib/A/01.mkv", 1.0, 1);
    fixtures::media(1, "T1")
        .episodes(12)
        .score(80)
        .insert(&core);
    fixtures::match_series(&core, s, Some(1), None);

    let job = crawl::start_gap_crawl(core.metadata());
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
    assert_eq!(
        crawl_state(&core, 1),
        Some((None, None)),
        "an outage stamped the node as edgeless"
    );
    core.shutdown();
}
