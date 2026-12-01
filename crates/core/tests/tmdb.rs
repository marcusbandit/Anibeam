//! TMDB end to end (#1625): a pasted IMDb link TVmaze has nothing behind
//! falling through to TMDB, a themoviedb.org link, the search, the match of a
//! film and of a series with its episodes, what each draws, the refresh, and
//! a build without the key behaving as it did before.
//!
//! The replies are TMDB's own, captured with curl on 2026-11-30 with the key
//! taken out: film 278 and series 94605. Every test sets the project key
//! itself, so the outcome never depends on whether this build bundles one.

mod common;
use common::started;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;
use rusqlite::params;

const FIND_FILM: &str = include_str!("../../net/tests/fixtures/tmdb/find-tt0111161.json");
const FILM: &str = include_str!("../../net/tests/fixtures/tmdb/movie-278.json");
const SERIES: &str = include_str!("../../net/tests/fixtures/tmdb/tv-94605.json");
const SEASONS: &str = include_str!("../../net/tests/fixtures/tmdb/tv-94605-seasons.json");
const SEARCH: &str = include_str!("../../net/tests/fixtures/tmdb/search-multi-arcane.json");

const FILM_POSTER: &str = "9cqNxx0GxF0bflZmeSMuL5tnGzr.jpg";
const FILM_BACKDROP: &str = "v8xVDqt8uCul3c3mgx4VpGCwxJC.jpg";
const SERIES_POSTER: &str = "87C0wecB8bHb1PsrKBI4kJiEkgV.jpg";
const SERIES_BACKDROP: &str = "5cvnxEHT3e39DvT6ARw4GNCFrB0.jpg";

fn tmdb_key(core: &Core, key: Option<&str>) {
    core.metadata().net.tmdb.set_project_key(key);
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

fn providers(core: &Core) -> Vec<Provider> {
    match core.call(Call::GetMatchProviders).unwrap() {
        Reply::MatchProviders { providers } => providers,
        other => panic!("{other:?}"),
    }
}

fn match_row(core: &Core, series: u64) -> (Option<String>, Option<i64>, Option<String>, i64) {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT provider, tmdb_id, tmdb_kind, confirmed FROM series WHERE id = ?1",
                params![series as i64],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?)
        })
        .unwrap()
}

fn push_images(http: &FakeHttp, poster: &str, backdrop: &str) {
    http.push_for(poster, 200, vec![0xFF, 0xD8, 0xFF, 0xE0]);
    http.push_for(backdrop, 200, vec![0xFF, 0xD8, 0xFF, 0xE1]);
}

fn push_series(http: &FakeHttp) {
    http.push_for("tv/94605?append_to_response=external_ids", 200, SERIES);
    http.push_for(
        "tv/94605?append_to_response=season/1,season/2",
        200,
        SEASONS,
    );
    push_images(http, SERIES_POSTER, SERIES_BACKDROP);
}

/// A film folder with its one file.
fn film(core: &Core) -> u64 {
    let src = fixtures::insert_source(core, "/films");
    let series = fixtures::insert_series(
        core,
        src,
        SeriesKind::Movie,
        "/films/Some Film (1994)",
        "Some Film (1994)",
    );
    fixtures::insert_file(
        core,
        series,
        "/films/Some Film (1994)/Some.Film.1994.mkv",
        1.0,
        None,
        "episode",
        1,
    );
    series
}

/// A series folder with the first three episodes of season 1.
fn series(core: &Core) -> u64 {
    let src = fixtures::insert_source(core, "/tv");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/tv/Some Show", "Some Show");
    for n in 1..=3 {
        fixtures::insert_file(
            core,
            series,
            &format!("/tv/Some Show/Some.Show.S01E0{n}.mkv"),
            f64::from(n),
            Some(1),
            "episode",
            1,
        );
    }
    series
}

/// The film's IMDb link: TVmaze has no show for it, TMDB has the film, and
/// the match draws its title, poster, backdrop and synopsis.
#[test]
fn an_imdb_film_tvmaze_lacks_is_found_and_matched_through_tmdb() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, Some("test-key"));
    assert_eq!(
        providers(&core),
        vec![Provider::Anilist, Provider::Tvmaze, Provider::Tmdb]
    );
    let series = film(&core);

    http.push_for("lookup/shows?imdb=tt0111161", 404, "");
    http.push_for("find/tt0111161?external_source=imdb_id", 200, FIND_FILM);
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://www.imdb.com/title/tt0111161/".into(),
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(
        done.body,
        EventBody::LinkResolved {
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Movie,
                id: 278
            }
        }
    );
    assert_eq!(done.message, "Link resolved to TMDB movie 278");
    let urls: Vec<String> = http.requests().into_iter().map(|r| r.url).collect();
    assert!(urls[0].contains("api.tvmaze.com/lookup/shows?imdb=tt0111161"));
    assert!(urls[1].contains("api.themoviedb.org/3/find/tt0111161"));

    http.push_for("movie/278?append_to_response=external_ids", 200, FILM);
    push_images(&http, FILM_POSTER, FILM_BACKDROP);
    let job = started(
        &core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Movie,
                id: 278,
            },
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(done.body, EventBody::MatchApplied { series });
    assert_eq!(
        match_row(&core, series),
        (Some("tmdb".into()), Some(278), Some("movie".into()), 1)
    );

    let d = detail(&core, series);
    let card = &d.card;
    assert_eq!(card.title, "The Shawshank Redemption");
    assert_eq!(
        card.match_info
            .as_ref()
            .map(|m| (m.provider, m.tmdb_id, m.tmdb_kind, m.anilist_id)),
        Some((Provider::Tmdb, Some(278), Some(TmdbKind::Movie), None))
    );
    assert!(card.poster.is_some(), "{card:?}");
    assert_eq!(card.format.as_deref(), Some("MOVIE"));
    assert_eq!(card.status, Some(AiringStatus::Finished));
    assert!(d.banner.is_some(), "{d:?}");
    assert!(
        d.synopsis.starts_with("Imprisoned in the 1940s"),
        "{}",
        d.synopsis
    );
    assert_eq!(d.year, Some(1994));
    assert_eq!(d.episode_minutes, Some(142));
    assert_eq!(d.genres, vec!["Drama".to_string(), "Crime".to_string()]);
    assert_eq!(
        d.site_url.as_deref(),
        Some("https://www.themoviedb.org/movie/278")
    );
    // The IMDb rating row reads the title TMDB names.
    let imdb: Option<String> = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT imdb FROM tmdb_titles WHERE kind = 'movie' AND id = 278",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(imdb.as_deref(), Some("tt0111161"));
    core.shutdown();
}

/// A themoviedb.org series link needs no request; the match writes every
/// numbered season's episodes, the card counts against them, and a
/// refresh asks TMDB again.
#[test]
fn a_tmdb_series_is_searched_linked_matched_and_refreshed() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, Some("test-key"));
    let series = series(&core);

    http.push_for("search/multi?query=arcane", 200, SEARCH);
    let job = started(
        &core,
        Call::SearchProvider {
            provider: Provider::Tmdb,
            query: "arcane".into(),
            limit: 3,
        },
    );
    let done = common::wait_job(&c, job);
    let EventBody::SearchFinished { results } = done.body else {
        panic!("{done:?}")
    };
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].provider, Provider::Tmdb);
    assert_eq!(results[0].id, 94605);
    assert_eq!(results[0].title, "Arcane");
    assert_eq!(results[0].format.as_deref(), Some("TV"));
    assert_eq!(results[0].year, Some(2021));

    let before = http.requests().len();
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://www.themoviedb.org/tv/94605-arcane".into(),
        },
    );
    assert_eq!(
        common::wait_job(&c, job).body,
        EventBody::LinkResolved {
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Tv,
                id: 94605
            }
        }
    );
    assert_eq!(http.requests().len(), before);

    push_series(&http);
    let job = started(
        &core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Tv,
                id: 94605,
            },
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(done.body, EventBody::MatchApplied { series });
    assert_eq!(done.message, "matched Some Show to TMDB tv 94605");
    assert_eq!(
        match_row(&core, series),
        (Some("tmdb".into()), Some(94605), Some("tv".into()), 1)
    );

    let d = detail(&core, series);
    assert_eq!(d.card.title, "Arcane");
    assert_eq!(d.card.format.as_deref(), Some("TV"));
    assert_eq!(d.card.status, Some(AiringStatus::Finished));
    // An ended series counts against the seasons on disk: season 1's nine.
    assert_eq!(d.card.total_episodes, Some(9));
    assert!(d.card.poster.is_some());
    assert_eq!(d.studio.as_deref(), Some("Netflix"));
    assert_eq!(d.episodes.len(), 3);
    assert!(
        d.episodes
            .iter()
            .all(|e| e.title.is_some() && e.air_date.is_some()),
        "{:?}",
        d.episodes
    );
    let stored: i64 = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM tmdb_episodes WHERE title_id = 94605",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stored, 18);

    push_series(&http);
    let job = started(&core, Call::RefreshSeries { series });
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::RefreshFinished {
                refreshed: 1,
                failed: 0
            }
        ),
        "{done:?}"
    );
    push_series(&http);
    let job = started(&core, Call::RefreshAll);
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::RefreshFinished {
                refreshed: 1,
                failed: 0
            }
        ),
        "{done:?}"
    );
    assert_eq!(match_row(&core, series).3, 1);
    core.shutdown();
}

/// Neither TVmaze nor TMDB knowing the title is said in one line.
#[test]
fn an_imdb_title_neither_provider_has_says_so() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, Some("test-key"));
    http.push_for("lookup/shows?imdb=tt0000002", 404, "");
    http.push_for(
        "find/tt0000002",
        200,
        r#"{"movie_results":[],"tv_results":[]}"#,
    );
    let job = started(
        &core,
        Call::ResolveLink {
            url: "imdb.com/title/tt0000002".into(),
        },
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(&done.body, EventBody::JobFailed { error: CoreError::Provider { provider: Provider::Tmdb, status: Some(404), message, .. } }
            if message == "Neither TVmaze nor TMDB has that IMDb title."),
        "{done:?}"
    );
    core.shutdown();
}

/// TVmaze failing an IMDb lookup is its answer, not a "not found": a show
/// TVmaze carries never lands on TMDB because TVmaze was down, so TMDB is
/// never asked.
#[test]
fn a_tvmaze_error_on_an_imdb_link_is_not_handed_to_tmdb() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, Some("test-key"));
    http.push_for("lookup/shows?imdb=tt0944947", 503, "busy");
    http.push_for("find/tt0944947", 200, FIND_FILM);
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://www.imdb.com/title/tt0944947/".into(),
        },
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            &done.body,
            EventBody::JobFailed {
                error: CoreError::Provider {
                    provider: Provider::Tvmaze,
                    status: Some(503),
                    ..
                }
            }
        ),
        "{done:?}"
    );
    let urls: Vec<String> = http.requests().into_iter().map(|r| r.url).collect();
    assert_eq!(urls.len(), 1, "{urls:?}");
    assert!(urls[0].contains("api.tvmaze.com/lookup/shows?imdb=tt0944947"));
    core.shutdown();
}

/// With the key, a link the core cannot follow names TMDB among the pages
/// that work; without it, the hint leaves TMDB out.
#[test]
fn the_unreadable_link_hint_names_tmdb_only_with_the_key() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let hint = |core: &Core| match core.call(Call::ResolveLink {
        url: "https://www.themoviedb.org/person/287".into(),
    }) {
        Err(CoreError::Invalid { field, message }) if field == "url" => message,
        other => panic!("{other:?}"),
    };
    tmdb_key(&core, Some("test-key"));
    assert_eq!(
        hint(&core),
        "Couldn't read that link. Paste an AniList, MyAnimeList, TVmaze, TMDB or IMDb page URL."
    );
    tmdb_key(&core, None);
    assert_eq!(
        hint(&core),
        "Couldn't read that link. Paste an AniList, MyAnimeList, TVmaze or IMDb page URL."
    );
    core.shutdown();
}

/// A build without the key lists no TMDB, searches none, reads a
/// themoviedb.org link as unreadable, asks TVmaze alone for an IMDb title,
/// and leaves a TMDB match it already has alone on a refresh.
#[test]
fn without_the_key_tmdb_is_neither_listed_nor_asked() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, None);
    assert_eq!(providers(&core), vec![Provider::Anilist, Provider::Tvmaze]);

    let err = core
        .call(Call::SearchProvider {
            provider: Provider::Tmdb,
            query: "arcane".into(),
            limit: 3,
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Unsupported { what } if what == "search on tmdb"),
        "{err:?}"
    );
    let err = core
        .call(Call::ResolveLink {
            url: "https://www.themoviedb.org/movie/278".into(),
        })
        .err()
        .unwrap();
    assert!(matches!(&err, CoreError::Invalid { .. }), "{err:?}");

    http.push_for("lookup/shows?imdb=tt0111161", 404, "");
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://www.imdb.com/title/tt0111161/".into(),
        },
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(&done.body, EventBody::JobFailed { error: CoreError::Provider { provider: Provider::Tvmaze, status: Some(404), message, .. } }
            if message == "TVmaze has no show for that IMDb title."),
        "{done:?}"
    );

    let series = film(&core);
    let err = core
        .call(Call::ApplyMatch {
            series,
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Movie,
                id: 278,
            },
        })
        .err()
        .unwrap();
    // A TMDB target kept from before says it cannot be applied, not searched.
    assert!(
        matches!(&err, CoreError::Unsupported { what } if what == "a TMDB match in this build"),
        "{err:?}"
    );

    // A TMDB match carried in by an import, as every build before #1625 kept it.
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE series SET provider = 'tmdb', tmdb_id = 278, tmdb_kind = 'movie', confirmed = 1 WHERE id = ?1",
                params![series as i64],
            )?;
            Ok(())
        })
        .unwrap();
    let err = core.call(Call::RefreshSeries { series }).err().unwrap();
    assert!(matches!(&err, CoreError::Unsupported { .. }), "{err:?}");
    assert!(
        http.requests()
            .iter()
            .all(|r| !r.url.contains("themoviedb.org")),
        "{:?}",
        http.requests()
    );
    core.shutdown();
}

/// Schedule notes belong to the TMDB title they were written against: a
/// move to another title, or to the other kind, and a cleared match drop them.
#[test]
fn schedule_notes_follow_a_tmdb_match() {
    let (_dir, core, _c) = common::open_core_with_http(FakeHttp::new());
    let series = series(&core);
    let notes = |sql: &'static str| {
        core.store()
            .write(move |c| {
                c.execute(sql, params![series as i64])?;
                c.execute(
                    "INSERT INTO schedule_notes (series_id, season, first, last, set_at)
                     VALUES (?1, 1, 4, 4, 0)",
                    params![series as i64],
                )?;
                Ok(())
            })
            .unwrap();
        core.store()
            .read(move |c| {
                Ok(c.query_row(
                    "SELECT count(*) FROM schedule_notes WHERE series_id = ?1",
                    params![series as i64],
                    |r| r.get::<_, i64>(0),
                )?)
            })
            .unwrap()
    };
    // Each step runs its change, then writes one note: a note that survives
    // the change shows up as a second one.
    assert_eq!(
        notes("UPDATE series SET provider = 'tmdb', tmdb_id = 1, tmdb_kind = 'tv' WHERE id = ?1"),
        1
    );
    assert_eq!(notes("UPDATE series SET tmdb_id = 2 WHERE id = ?1"), 1);
    assert_eq!(
        notes("UPDATE series SET tmdb_kind = 'movie' WHERE id = ?1"),
        1
    );
    assert_eq!(
        notes("UPDATE series SET provider = NULL, tmdb_id = NULL, tmdb_kind = NULL WHERE id = ?1"),
        1
    );
    assert_eq!(notes("UPDATE series SET confirmed = 1 WHERE id = ?1"), 2);
    core.shutdown();
}

/// The airing refresh covers a running TMDB series past its window, with
/// the title and its seasons asked once and the match left alone, and an
/// ended one never.
#[test]
fn the_airing_refresh_covers_a_running_tmdb_series() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    tmdb_key(&core, Some("test-key"));
    let series = series(&core);
    let running = SERIES.replace(r#""status": "Ended""#, r#""status": "Returning Series""#);
    assert_ne!(running, SERIES);
    let push_running = |seasons: &str| {
        http.push_for(
            "tv/94605?append_to_response=external_ids",
            200,
            running.clone(),
        );
        http.push_for(
            "tv/94605?append_to_response=season/1,season/2",
            200,
            seasons.to_string(),
        );
        push_images(&http, SERIES_POSTER, SERIES_BACKDROP);
    };
    push_running(SEASONS);
    let job = started(
        &core,
        Call::ApplyMatch {
            series,
            target: MatchTarget::Tmdb {
                kind: TmdbKind::Tv,
                id: 94605,
            },
        },
    );
    common::wait_job(&c, job);
    assert_eq!(
        detail(&core, series).card.status,
        Some(AiringStatus::Releasing)
    );
    let matched_at = |core: &Core| -> i64 {
        core.store()
            .read(move |c| {
                Ok(c.query_row(
                    "SELECT matched_at FROM series WHERE id = ?1",
                    params![series as i64],
                    |r| r.get(0),
                )?)
            })
            .unwrap()
    };
    let matched = matched_at(&core);

    // Just fetched, so inside the window: nothing to ask.
    let job = started(&core, Call::RefreshAiring { series });
    assert_eq!(
        common::wait_job(&c, job).body,
        EventBody::AiringRefreshed {
            series,
            updated: false
        }
    );
    let before = http.requests().len();

    // Seven hours on, with an episode renamed upstream: the title and its
    // seasons asked once, and the change reported.
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE tmdb_titles SET fetched_at = fetched_at - 7 * 3600",
                [],
            )?;
            c.execute(
                "UPDATE series SET matched_at = matched_at - 7 * 3600 WHERE id = ?1",
                params![series as i64],
            )?;
            Ok(())
        })
        .unwrap();
    push_running(&SEASONS.replace(
        r#""name": "Welcome to the Playground""#,
        r#""name": "Welcome to the Playground, Renamed""#,
    ));
    let job = started(&core, Call::RefreshAiring { series });
    assert_eq!(
        common::wait_job(&c, job).body,
        EventBody::AiringRefreshed {
            series,
            updated: true
        }
    );
    assert_eq!(
        http.requests()
            .iter()
            .skip(before)
            .filter(|r| r.url.contains("api.themoviedb.org"))
            .count(),
        2
    );
    let renamed: String = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT name FROM tmdb_episodes WHERE title_id = 94605 AND season = 1 AND number = 1",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(renamed, "Welcome to the Playground, Renamed");
    // The refresh wrote the title, not the match.
    assert_eq!(matched_at(&core), matched - 7 * 3600);
    assert_eq!(
        match_row(&core, series),
        (Some("tmdb".into()), Some(94605), Some("tv".into()), 1)
    );

    // Due again in a build without the key: neither the series' own
    // refresh nor the launch sweep asks TMDB, warns or stamps the title.
    tmdb_key(&core, None);
    core.store()
        .write(|c| {
            c.execute(
                "UPDATE tmdb_titles SET fetched_at = fetched_at - 7 * 3600",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let fetched_at = |core: &Core| -> i64 {
        core.store()
            .read(|c| Ok(c.query_row("SELECT fetched_at FROM tmdb_titles", [], |r| r.get(0))?))
            .unwrap()
    };
    let stale = fetched_at(&core);
    let before = http.requests().len();
    let job = started(&core, Call::RefreshAiring { series });
    assert_eq!(
        common::wait_job(&c, job).body,
        EventBody::AiringRefreshed {
            series,
            updated: false
        }
    );
    let job = anibeam_core::metadata::airing::start_refresh_library(core.metadata());
    let done = common::wait_job(&c, job);
    assert_eq!(done.message, "Airing refreshed for 0 series");
    assert_eq!(http.requests().len(), before);
    assert_eq!(fetched_at(&core), stale);
    tmdb_key(&core, Some("test-key"));

    // Ended, it is no candidate at all.
    core.store()
        .write(|c| {
            c.execute(
                "UPDATE tmdb_titles SET status = 'Ended', fetched_at = 0",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let now = time::now_secs();
    let work = core
        .store()
        .read(|conn| anibeam_core::metadata::airing::candidates(conn, now))
        .unwrap();
    assert!(work.is_empty(), "{work:?}");
    core.shutdown();
}
