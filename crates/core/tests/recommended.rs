//! Recommended for you (#779): a list with nothing rated says so without
//! asking AniList anything.

mod common;
mod fixtures;

use anibeam_core::events::Collector;
use anibeam_core::net::{FakeHttp, Method};
use anibeam_core::*;

fn listed(core: &Core, scope: RecommendedScope) -> Recommended {
    match core.call(Call::ListRecommended { scope }).unwrap() {
        Reply::Recommended { recommended, .. } => recommended,
        other => panic!("{other:?}"),
    }
}

fn anilist_posts(http: &FakeHttp) -> usize {
    http.requests()
        .iter()
        .filter(|r| r.method == Method::Post && r.url.contains("graphql.anilist.co"))
        .count()
}

fn run(core: &Core, c: &Collector, force: bool) {
    let job = match core.call(Call::RefreshRecommended { force }).unwrap() {
        Reply::Started { job } => job,
        other => panic!("{other:?}"),
    };
    let done = common::wait_job(c, job);
    assert_eq!(done.body, EventBody::RecommendedRefreshed, "{done:?}");
}

#[test]
fn a_list_with_nothing_rated_says_so() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fixtures::connect_tracker(&core, Tracker::Anilist, 42, "tok");
    fixtures::insert_tracker_entry(&core, "anilist", 1, 0, "planning", None);
    run(&core, &c, false);
    assert_eq!(
        listed(&core, RecommendedScope::All).state,
        RecommendedState::NoScores
    );
    assert_eq!(anilist_posts(&http), 0);
}
