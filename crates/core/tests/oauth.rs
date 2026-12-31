//! The two loopback OAuth flows, driven end to end: the core binds the
//! port, the test plays the browser coming back to it, and the provider
//! answers off `FakeHttp`.

mod common;
use common::started;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use anibeam_core::trackers::accounts;
use anibeam_core::*;

/// The browser's half of the flow: one request to the core's listener,
/// read to EOF, since every reply closes the connection.
fn http_get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

/// The authorize url a flow announced, and the port its listener got. Every
/// test asks for port 0, so the system hands out a free one: a fixed port in
/// the ephemeral range can be held, now and then, by the client end of some
/// other loopback connection, and the bind then fails (#410).
fn ready_url(c: &anibeam_core::events::Collector, job: u64) -> (String, u16) {
    let ready = common::wait_for(
        c,
        |e| {
            matches!(e.body, EventBody::AuthUrlReady { .. })
                && e.job.as_ref().is_some_and(|j| j.id == job)
        },
        Duration::from_secs(5),
    );
    match ready.body {
        EventBody::AuthUrlReady {
            open_url,
            redirect_url,
            ..
        } => (open_url, port_of(&redirect_url)),
        other => panic!("{other:?}"),
    }
}

/// The port of a loopback redirect url.
fn port_of(redirect_url: &str) -> u16 {
    redirect_url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split('/').next())
        .and_then(|p| p.parse().ok())
        .filter(|&p| p != 0)
        .unwrap_or_else(|| panic!("no port in {redirect_url}"))
}

/// The value of one query parameter of an authorize url.
fn param(url: &str, name: &str) -> String {
    let needle = format!("{name}=");
    url.split(&needle)
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string()
}

#[test]
fn anilist_implicit_grant_through_the_forwarder_connects() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_oauth_port(0);
    core.call(Call::SetTrackerCredentials {
        tracker: Tracker::Anilist,
        client_id: "123".into(),
        client_secret: None,
    })
    .unwrap();
    http.push_json(
        200,
        serde_json::json!({ "data": { "Viewer": { "id": 42, "name": "bandit" } } }),
    );
    // The list the connection just gave access to: a finished connect
    // starts a forced refresh of its own, and this is what it reads.
    http.push_json(
        200,
        serde_json::json!({ "data": { "MediaListCollection": { "lists": [
            { "entries": [{ "progress": 5, "status": "CURRENT", "score": 8.5, "repeat": 0, "media": { "id": 154587 } }] }
        ] } } }),
    );
    let job = started(
        &core,
        Call::ConnectTracker {
            tracker: Tracker::Anilist,
        },
    );
    let (open_url, port) = ready_url(&c, job);
    assert_eq!(
        open_url,
        "https://anilist.co/api/v2/oauth/authorize?client_id=123&response_type=token"
    );

    // The authorize url never reaches the events table: MAL's carries the
    // PKCE verifier, and secrets never enter the database. What the log
    // keeps is the notice that the flow is waiting for the browser.
    match core.call(Call::RecentEvents { limit: 50 }).unwrap() {
        Reply::Events { events } => {
            for event in &events {
                let json = serde_json::to_string(event).unwrap();
                assert!(
                    !json.contains("response_type"),
                    "an authorize url was persisted: {json}"
                );
            }
            assert!(
                events
                    .iter()
                    .any(|e| e.message == "AniList sign-in: waiting for the browser"),
                "{events:#?}"
            );
        }
        other => panic!("{other:?}"),
    }

    assert!(http_get(port, "/nope").starts_with("HTTP/1.1 404"));
    // The token is in the fragment, which the listener never sees, so the
    // first hit is answered with the page that re-issues it as a query.
    let first = http_get(port, "/callback");
    assert!(first.contains("window.location.hash"), "{first}");
    let second = http_get(
        port,
        "/callback?access_token=tok&expires_in=3600&token_type=Bearer",
    );
    assert!(
        second.contains("AniList and Anibeam are linked up"),
        "{second}"
    );

    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::TrackerConnected { tracker: Tracker::Anilist, ref username } if username == "bandit"),
        "{done:?}"
    );
    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => {
            assert!(state.anilist.connected);
            assert_eq!(state.anilist.username.as_deref(), Some("bandit"));
            assert_eq!(state.anilist.user_id, Some(42));
            assert_eq!(state.anilist.client_id, "123");
            assert!(state.anilist.expires_at.is_some());
        }
        other => panic!("{other:?}"),
    }
    let viewer = &http.requests()[0];
    assert!(
        viewer
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer tok"),
        "{viewer:?}"
    );

    assert!(matches!(
        core.call(Call::DisconnectTracker {
            tracker: Tracker::Anilist
        })
        .unwrap(),
        Reply::Ok
    ));
    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => {
            assert!(!state.anilist.connected);
            assert_eq!(state.anilist.username, None);
            // The credentials survive a disconnect; only the account and
            // its tokens go.
            assert_eq!(state.anilist.client_id, "123");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn mal_pkce_flow_checks_state_and_exchanges_the_code() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_oauth_port(0);
    // As a launch leaves it that signed 2.5.0's app out and could not delete
    // its tokens (#1416): this sign-in is the one the notice asks for.
    let tokens = [
        accounts::access_key(Tracker::Mal),
        accounts::refresh_key(Tracker::Mal),
    ];
    let left = tokens
        .clone()
        .map(|key| serde_json::json!({ "key": key, "replaced": false }));
    let again = serde_json::json!({ "user": 7 });
    core.services()
        .store
        .write(move |c| {
            store::settings::set(c, store::settings::MAL_SIGN_IN_AGAIN, &again)?;
            store::settings::set(c, store::settings::MAL_RETIRED_SECRETS, &left)
        })
        .unwrap();
    core.call(Call::SetTrackerCredentials {
        tracker: Tracker::Mal,
        client_id: "mid".into(),
        client_secret: Some("sec".into()),
    })
    .unwrap();
    http.push_for(
        "oauth2/token",
        200,
        serde_json::json!({ "access_token": "mtok", "refresh_token": "mref", "expires_in": 2_415_600 }).to_string(),
    );
    http.push_for(
        "users/@me",
        200,
        serde_json::json!({ "id": 7, "name": "bandit" }).to_string(),
    );
    // The forced refresh the connect ends with. Matched on the list path,
    // since `myanimelist.net` carries `animelist` in the host itself.
    http.push_for(
        "users/@me/animelist",
        200,
        serde_json::json!({ "data": [{ "node": { "id": 52991 }, "list_status": { "status": "watching", "num_episodes_watched": 5 } }], "paging": {} })
            .to_string(),
    );

    let job = started(
        &core,
        Call::ConnectTracker {
            tracker: Tracker::Mal,
        },
    );
    let (open_url, port) = ready_url(&c, job);
    assert!(
        open_url.starts_with(&format!(
            "https://myanimelist.net/v1/oauth2/authorize?response_type=code&client_id=mid&redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fcallback&state="
        )),
        "{open_url}"
    );
    assert!(
        open_url.contains("&code_challenge_method=plain"),
        "{open_url}"
    );

    // A state that is not the one sent is a CSRF attempt, not a callback.
    let bad = http_get(port, "/callback?code=abc&state=wrong");
    assert!(bad.contains("state mismatch"), "{bad}");
    let failed = common::wait_job(&c, job);
    assert!(
        matches!(failed.body, EventBody::JobFailed { .. }),
        "{failed:?}"
    );

    let job = started(
        &core,
        Call::ConnectTracker {
            tracker: Tracker::Mal,
        },
    );
    let (open_url, port) = ready_url(&c, job);
    let state = param(&open_url, "state");
    let verifier = param(&open_url, "code_challenge");
    let ok = http_get(port, &format!("/callback?code=abc&state={state}"));
    assert!(ok.contains("MyAnimeList and Anibeam are linked up"), "{ok}");
    let done = common::wait_job(&c, job);
    assert!(
        matches!(
            done.body,
            EventBody::TrackerConnected {
                tracker: Tracker::Mal,
                ..
            }
        ),
        "{done:?}"
    );

    let exchange = http
        .requests()
        .into_iter()
        .find(|r| r.url.contains("oauth2/token"))
        .unwrap();
    match exchange.body {
        Some(anibeam_core::net::Body::Form(f)) => {
            assert!(f.contains(&("code_verifier".into(), verifier)), "{f:?}");
            assert!(f.contains(&("code".into(), "abc".into())), "{f:?}");
            assert!(
                f.contains(&("grant_type".into(), "authorization_code".into())),
                "{f:?}"
            );
            assert!(f.contains(&("client_secret".into(), "sec".into())), "{f:?}");
            assert!(
                f.contains(&(
                    "redirect_uri".into(),
                    format!("http://127.0.0.1:{port}/callback")
                )),
                "{f:?}"
            );
        }
        other => panic!("{other:?}"),
    }
    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => {
            assert!(state.mal.connected);
            assert_eq!(state.mal.username.as_deref(), Some("bandit"));
            assert!(state.mal.has_client_secret);
        }
        other => panic!("{other:?}"),
    }
    accounts::forget_retired_secrets(core.services()).unwrap();
    let secrets = core.services().secrets();
    let kept = tokens.map(|key| secrets.get(&key, None).unwrap().map(|(token, _)| token));
    assert_eq!(kept, [Some("mtok".into()), Some("mref".into())]);
    core.services()
        .store
        .write(|c| {
            c.execute("UPDATE tracker_accounts SET connected_at = NULL", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        core.call(Call::GetTrackerNotice).unwrap(),
        Reply::TrackerNotice { message: None }
    );
}

/// A token AniList will not accept fails the job, and the tab that
/// brought it is told so instead of being shown a success.
#[test]
fn an_anilist_token_that_fails_validation_gets_the_error_page() {
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_oauth_port(0);
    core.call(Call::SetTrackerCredentials {
        tracker: Tracker::Anilist,
        client_id: "123".into(),
        client_secret: None,
    })
    .unwrap();
    http.push_json(
        400,
        serde_json::json!({ "errors": [{ "message": "Invalid token", "status": 400 }], "data": null }),
    );
    let job = started(
        &core,
        Call::ConnectTracker {
            tracker: Tracker::Anilist,
        },
    );
    let (_, port) = ready_url(&c, job);
    let page = http_get(port, "/callback?access_token=bogus&expires_in=60");
    assert!(page.starts_with("HTTP/1.1 400"), "{page}");
    assert!(!page.contains("are linked up"), "{page}");
    assert!(page.contains("try again"), "{page}");
    let failed = common::wait_job(&c, job);
    assert!(
        matches!(failed.body, EventBody::JobFailed { .. }),
        "{failed:?}"
    );
    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => assert!(!state.anilist.connected),
        other => panic!("{other:?}"),
    }
}

/// The secret's three answers: absent keeps it, so re-saving the id does
/// not mean pasting it again; empty removes it; a value replaces it.
#[test]
fn an_absent_secret_keeps_and_an_empty_one_removes() {
    // A bundled secret would still report as present after the removal.
    if accounts::bundled_client_secret(Tracker::Mal).is_some() {
        return;
    }
    let (_dir, core, _c) = common::open_core();
    let save = |secret: Option<&str>| {
        core.call(Call::SetTrackerCredentials {
            tracker: Tracker::Mal,
            client_id: "mid".into(),
            client_secret: secret.map(str::to_string),
        })
        .unwrap();
        match core.call(Call::GetTrackers).unwrap() {
            Reply::Trackers { state } => state.mal.has_client_secret,
            other => panic!("{other:?}"),
        }
    };
    assert!(save(Some("sec")));
    assert!(save(None), "re-saving the id dropped the secret");
    assert!(!save(Some("")), "an empty secret did not remove it");
    assert!(!save(None));
    assert!(save(Some("  again  ")));
    assert!(!save(Some("   ")));
}
