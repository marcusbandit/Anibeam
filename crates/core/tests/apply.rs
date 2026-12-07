mod common;
use anibeam_core::*;
use common::started;

fn not_found() -> serde_json::Value {
    serde_json::json!({ "data": null, "errors": [ { "message": "Not Found.", "status": 404 } ] })
}

/// The `perPage` the search actually asked AniList for.
fn per_page(req: &anibeam_core::net::HttpRequest) -> u64 {
    match &req.body {
        Some(anibeam_core::net::Body::Json(v)) => v["variables"]["perPage"].as_u64().unwrap(),
        other => panic!("expected a json body, got {other:?}"),
    }
}

/// AniList and TVmaze are the providers every build can search: TMDB only
/// in a build with its key, which this one is made not to have (`tmdb.rs`
/// has that half), and MAL is a tracker rather than a matching provider.
/// TVmaze's half has a test of its own in `tvmaze.rs`.
#[test]
fn a_search_answers_from_anilist_and_refuses_every_non_matching_provider() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.metadata().net.tmdb.set_project_key(None);

    let err = core
        .call(Call::SearchProvider {
            provider: Provider::Tmdb,
            query: "Frieren".into(),
            limit: 12,
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Unsupported { what } if what == "search on tmdb"),
        "{err:?}"
    );
    let err = core
        .call(Call::SearchProvider {
            provider: Provider::Mal,
            query: "Frieren".into(),
            limit: 12,
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Unsupported { what } if what == "search on mal"),
        "{err:?}"
    );

    // A query too short to be worth a request never becomes a job.
    let err = core
        .call(Call::SearchProvider {
            provider: Provider::Anilist,
            query: " a ".into(),
            limit: 12,
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Invalid { field, .. } if field == "query"),
        "{err:?}"
    );
    assert!(http.requests().is_empty());

    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "media": [
            {
                "id": 1,
                "title": { "romaji": "Sousou no Frieren", "english": "Frieren: Beyond Journey's End", "native": "\u{846c}\u{9001}\u{306e}\u{30d5}\u{30ea}\u{30fc}\u{30ec}\u{30f3}" },
                "format": "TV",
                "seasonYear": 2023,
                "episodes": 28,
                "coverImage": { "large": "https://img/1-l.jpg", "extraLarge": "https://img/1-xl.jpg" }
            },
            {
                "id": 2,
                "title": { "romaji": null, "english": null, "native": "\u{30ca}\u{30cb}\u{30ab}" },
                "format": "MOVIE",
                "seasonYear": null,
                "startDate": { "year": 2019 },
                "episodes": null,
                "coverImage": { "large": "https://img/2-l.jpg", "extraLarge": null }
            }
        ] } } }),
    );
    let job = started(
        &core,
        Call::SearchProvider {
            provider: Provider::Anilist,
            query: "Frieren".into(),
            limit: 12,
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(done.message, "Search: 2 AniList results for \"Frieren\"");
    assert_eq!(done.level, Level::Debug);
    let EventBody::SearchFinished { results } = done.body else {
        panic!("{done:?}")
    };
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].provider, Provider::Anilist);
    assert_eq!(results[0].id, 1);
    assert_eq!(results[0].title, "Sousou no Frieren");
    assert_eq!(
        results[0].alt_title.as_deref(),
        Some("Frieren: Beyond Journey's End")
    );
    assert_eq!(results[0].format.as_deref(), Some("TV"));
    assert_eq!(results[0].year, Some(2023));
    assert_eq!(results[0].episodes, Some(28));
    assert_eq!(
        results[0].cover_url.as_deref(),
        Some("https://img/1-xl.jpg")
    );
    // No romaji and no english: the native title is the fallback, the year
    // comes off the start date, and the large cover stands in for the
    // extra large one.
    assert_eq!(results[1].title, "\u{30ca}\u{30cb}\u{30ab}");
    assert_eq!(results[1].alt_title, None);
    assert_eq!(results[1].year, Some(2019));
    assert_eq!(results[1].episodes, None);
    assert_eq!(results[1].cover_url.as_deref(), Some("https://img/2-l.jpg"));
    assert_eq!(per_page(&http.requests()[0]), 12);

    // The shell asks for what it wants, inside the provider's bounds.
    http.push_json(
        200,
        serde_json::json!({ "data": { "Page": { "media": [] } } }),
    );
    let job = started(
        &core,
        Call::SearchProvider {
            provider: Provider::Anilist,
            query: "Frieren".into(),
            limit: 0,
        },
    );
    common::wait_job(&c, job);
    assert_eq!(per_page(&http.requests()[1]), 1);

    core.shutdown();
}

/// A MyAnimeList link is resolved through AniList, because a MAL id is not
/// something the core can draw a series page from. AniList never having
/// heard of it is the one case the modal has to say out loud.
#[test]
fn a_mal_link_anilist_cannot_resolve_fails_the_job_with_a_message() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    // A build without TMDB's key reads a themoviedb.org link as unreadable.
    core.metadata().net.tmdb.set_project_key(None);

    // Not a link at all, and a link with nothing behind it.
    let err = core
        .call(Call::ResolveLink {
            url: "Frieren".into(),
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Invalid { field, message } if field == "url" && message == "not a link"),
        "{err:?}"
    );
    let err = core
        .call(Call::ResolveLink {
            url: "https://www.themoviedb.org/movie/550".into(),
        })
        .err()
        .unwrap();
    assert!(
        matches!(&err, CoreError::Invalid { field, message }
            if field == "url" && message == "Couldn't read that link. Paste an AniList, MyAnimeList, TVmaze or IMDb page URL."),
        "{err:?}"
    );

    // An AniList link needs no request at all.
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://anilist.co/anime/21/One-Piece".into(),
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(
        done.body,
        EventBody::LinkResolved {
            target: MatchTarget::Anilist {
                id: 21,
                season: None
            }
        }
    );
    assert!(http.requests().is_empty());

    http.push_json(200, not_found());
    let job = started(
        &core,
        Call::ResolveLink {
            url: "https://myanimelist.net/anime/9999/Nothing".into(),
        },
    );
    let done = common::wait_job(&c, job);
    let EventBody::JobFailed { error } = done.body else {
        panic!("{done:?}")
    };
    assert!(
        matches!(&error, CoreError::Provider { message, .. } if message == "AniList has no entry for that MyAnimeList id."),
        "{error:?}"
    );

    core.shutdown();
}
