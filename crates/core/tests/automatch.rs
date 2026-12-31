mod common;
use common::started;
mod fixtures;
use anibeam_core::events::Collector;
use anibeam_core::net::{BoxFuture, FakeHttp, Http, HttpError, HttpRequest, HttpResponse};
use anibeam_core::*;
use rusqlite::params;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};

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

type Act = Box<dyn Fn(&Core, u64) + Send + Sync>;

/// Whether it is time, by how many requests have gone out and where the next one goes.
type When = Box<dyn Fn(usize, &str) -> bool + Send + Sync>;

/// Does something to the series once it is time, as a scan or the user may at any moment.
struct Meanwhile {
    inner: Arc<FakeHttp>,
    when: When,
    act: Act,
    done: AtomicBool,
    series: OnceLock<(Weak<Core>, u64)>,
}

const RENAMED: &str = "UPDATE series SET folder_name = 'Some Film' WHERE id = ?1";

fn sql(sql: &'static str) -> Act {
    Box::new(move |core, series| {
        core.store()
            .tx(move |tx| {
                tx.execute(sql, params![series as i64])?;
                Ok(())
            })
            .unwrap();
    })
}

fn call(call: impl Fn(u64) -> Call + Send + Sync + 'static) -> Act {
    Box::new(move |core, series| {
        core.call(call(series)).unwrap();
    })
}

fn pick(id: u64) -> Act {
    call(move |series| Call::ApplyMatch {
        series,
        target: MatchTarget::Tvmaze { id },
    })
}

impl Meanwhile {
    fn new(inner: &Arc<FakeHttp>, after: usize, act: Act) -> Arc<Meanwhile> {
        Self::when(inner, Box::new(move |sent, _| sent == after), act)
    }

    fn when(inner: &Arc<FakeHttp>, when: When, act: Act) -> Arc<Meanwhile> {
        Arc::new(Meanwhile {
            inner: inner.clone(),
            when,
            act,
            done: AtomicBool::new(false),
            series: OnceLock::new(),
        })
    }
}

impl Http for Meanwhile {
    fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        if (self.when)(self.inner.requests().len(), &req.url)
            && !self.done.swap(true, Ordering::SeqCst)
        {
            let (core, id) = self.series.get().unwrap();
            (self.act)(&core.upgrade().unwrap(), *id);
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
    let http = Meanwhile::new(&fake, 0, sql(RENAMED));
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
    let _ = http.series.set((Arc::downgrade(&core), film));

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
        let http = Meanwhile::new(&fake, after, sql(RENAMED));
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let src = fixtures::insert_source(&core, "/lib");
        let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Wing", "Wing");
        fixtures::insert_episode_file(&core, series, "/lib/Wing/01.mkv", 1.0, 1);
        let _ = http.series.set((Arc::downgrade(&core), series));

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

/// A show called Wing, and what happens to it once `after` requests have gone out.
fn wing(
    fake: &Arc<FakeHttp>,
    after: usize,
    act: Act,
) -> (common::Dir, Arc<Core>, Arc<Collector>, u64) {
    wing_with(Meanwhile::new(fake, after, act))
}

fn wing_with(http: Arc<Meanwhile>) -> (common::Dir, Arc<Core>, Arc<Collector>, u64) {
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Wing", "Wing");
    fixtures::insert_episode_file(&core, series, "/lib/Wing/01.mkv", 1.0, 1);
    let _ = http.series.set((Arc::downgrade(&core), series));
    (dir, core, c, series)
}

/// The user's own pick stands when the automatic match it overtook comes in (#2238).
#[test]
fn a_match_the_user_picks_during_the_search_stands() {
    const PICKED: &str =
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 9, confirmed = 1 WHERE id = ?1";
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    let (_dir, core, c, series) = wing(&fake, 2, sql(PICKED));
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
    let fake = FakeHttp::new();
    let record = serde_json::json!({ "data": { "Media": { "id": 7 } } }).to_string();
    for _ in 0..4 {
        fake.push_for("graphql.anilist.co", 200, record.clone());
    }
    let (_dir, core, c, series) = wing(&fake, 1, call(|series| Call::ClearMatch { series }));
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

/// A TVmaze pick is written once its record is in, over an automatic match that lands
/// meanwhile, and when one they pick after it fails. A later one stands over it, the one the
/// show had or a new one, whichever record comes in first, and so does clearing the match,
/// whoever made that (#2238).
#[test]
fn the_last_thing_the_user_says_of_a_match_stands() {
    const HAD: &str =
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 5, confirmed = ?2 WHERE id = ?1";
    const FOUND: &str = "UPDATE series SET provider = 'tvmaze', tvmaze_id = 9 WHERE id = ?1";
    let clear = || call(|series| Call::ClearMatch { series });
    for (confirmed, act, left) in [
        (false, sql(FOUND), Some(7)),
        (false, pick(404), Some(7)),
        (false, pick(9), Some(9)),
        (true, pick(9), Some(9)),
        (true, pick(5), Some(5)),
        (false, clear(), None),
        (true, clear(), None),
    ] {
        let fake = FakeHttp::new();
        for id in [5, 7, 9] {
            push_tvmaze(&fake, "Wing", id, "Wing");
        }
        fake.push_for("api.tvmaze.com/shows/404?embed", 404, "{}");
        let (_dir, core, c, series) = wing(&fake, 0, act);
        core.store()
            .write(move |c| {
                c.execute(HAD, params![series as i64, confirmed])?;
                Ok(())
            })
            .unwrap();
        let target = MatchTarget::Tvmaze { id: 7 };
        let job = started(&core, Call::ApplyMatch { series, target });
        let done = common::wait_job(&c, job);
        // One that comes in before a later pick is written until then
        if left == Some(7) || left.is_none() {
            assert_eq!(
                matches!(done.body, EventBody::MatchApplied { .. }),
                left.is_some(),
                "{done:?}"
            );
        }
        // A later pick ends after it
        c.wait_for(
            |_| tvmaze_match(&core, series).0 == left.map(|id| id as i64),
            std::time::Duration::from_secs(20),
        );
        assert_eq!(
            tvmaze_match(&core, series),
            (left.map(|id| id as i64), left.is_some())
        );
        core.shutdown();
    }
}

/// A match the user picks during an automatic search and clears again leaves the show with
/// none, and it is not searched again (#2238).
#[test]
fn an_automatic_match_does_not_follow_one_the_user_cleared() {
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    let act: Act = Box::new(|core, series| {
        pick(9)(core, series);
        core.call(Call::ClearMatch { series }).unwrap();
    });
    let (_dir, core, c, series) = wing(&fake, 2, act);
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
    assert_eq!(tvmaze_match(&core, series), (None, false));
    let version: Option<i64> = core
        .store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT attempt_version FROM series WHERE id = ?1",
                params![series as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(version, None);
    core.shutdown();
}

/// A show the user picks a match for while Find a match searches it is no miss (#2238).
#[test]
fn find_a_match_leaves_a_show_to_the_users_pick() {
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    push_tvmaze(&fake, "Wing", 9, "Wing");
    let (_dir, core, c, series) = wing(&fake, 2, pick(9));
    let action = SeriesAction::FindMatch;
    let job = started(
        &core,
        Call::ActOnSeries {
            series: vec![series],
            action,
        },
    );
    let done = common::wait_job(&c, job);
    assert!(done.message.contains(" 0 unmatched"), "{done:?}");
    c.wait_for(
        |_| tvmaze_match(&core, series) == (Some(9), true),
        std::time::Duration::from_secs(20),
    );
    assert_eq!(tvmaze_match(&core, series), (Some(9), true));
    core.shutdown();
}

/// A MyAnimeList pick cleared while its poster loads leaves nothing of it, the id it was
/// picked by included (#2238).
#[test]
fn a_mal_pick_cleared_while_its_images_load_leaves_no_id() {
    let fake = FakeHttp::new();
    let record = serde_json::json!({ "data": { "Media": {
        "id": 7, "coverImage": { "large": "https://img/7.jpg" }
    } } })
    .to_string();
    for _ in 0..4 {
        fake.push_for("graphql.anilist.co", 200, record.clone());
    }
    let http = Meanwhile::when(
        &fake,
        Box::new(|_, url| url == "https://img/7.jpg"),
        call(|series| Call::ClearMatch { series }),
    );
    let (_dir, core, c, series) = wing_with(http.clone());
    let target = MatchTarget::Mal { id: 52 };
    let job = started(&core, Call::ApplyMatch { series, target });
    let done = common::wait_job(&c, job);
    assert!(http.done.load(Ordering::SeqCst), "the poster was asked for");
    assert_eq!(done.body, EventBody::Notice, "{done:?}");
    let ids: (Option<i64>, Option<i64>) = core
        .store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT anilist_id, mal_id FROM series WHERE id = ?1",
                params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap();
    assert_eq!(ids, (None, None));
    core.shutdown();
}

/// An imported show found under another folder's name, and matched there by the user, is that
/// folder's from then on: it goes down to it when the next season arrives (#2238).
#[test]
fn a_match_picked_for_an_imported_show_goes_down_with_its_files() {
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Show", 7, "Show");
    let (dir, core, c) = common::open_core_with_http(fake);
    let lib = dir.path().join("anime");
    let show = lib.join("Show");
    let scan = |folder: &str, file: &str| {
        std::fs::create_dir_all(show.join(folder)).unwrap();
        std::fs::write(show.join(folder).join(file), file).unwrap();
        let job = started(&core, Call::Scan { source: None });
        common::wait_job(&c, job);
    };
    std::fs::create_dir_all(&lib).unwrap();
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let season = show.join("Season 1").to_string_lossy().into_owned();
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, &season, "Show");
    sql(
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 5, confirmed = 1, awaits_files = 1,
                missing_since = added_at WHERE id = ?1",
    )(&core, series);
    scan("Show S01 1080p", "Show S01E01.mkv");
    let target = MatchTarget::Tvmaze { id: 7 };
    let job = started(&core, Call::ApplyMatch { series, target });
    common::wait_job(&c, job);
    scan("Season 2", "Show S02E01 longer.mkv");
    let (path, missing): (String, bool) = core
        .store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT path, missing_since IS NOT NULL FROM series WHERE id = ?1",
                params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap();
    assert!(path.ends_with("Show/Show S01 1080p"), "{path}");
    assert!(!missing);
    assert_eq!(tvmaze_match(&core, series), (Some(7), true));
    core.shutdown();
}

/// Find a match searches a show a scan names anew meanwhile by its new name (#2238).
#[test]
fn find_a_match_goes_on_with_the_new_name() {
    let fake = FakeHttp::new();
    push_tvmaze(&fake, "Wing", 7, "Wing");
    push_tvmaze(&fake, "Some%20Film", 8, "Some Film");
    let (_dir, core, c, series) = wing(&fake, 2, sql(RENAMED));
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
    for (change, kept) in [(RENAMED, true), (TAKEN, false)] {
        let fake = FakeHttp::new();
        push_tvmaze(&fake, "Wing", 7, "Wing");
        let (_dir, core, c, series) = wing(&fake, 0, sql(change));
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
        let expected = if kept {
            EventBody::RefreshFinished {
                refreshed: 1,
                failed: 0,
            }
        } else {
            EventBody::Notice
        };
        assert_eq!(done.body, expected, "{done:?}");
        assert_eq!(tvmaze_match(&core, series), (kept.then_some(7), false));
        core.shutdown();
    }
}
