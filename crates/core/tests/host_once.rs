//! A close or a mark a phone sends again after an answer that never came counts once
//! (#1919): the host keeps the id the call carried in its query (`call_once_path`), and the
//! same id again answers Ok and does nothing, the open a close sent later comes after
//! included. The asking address is set with `MockConnectInfo`, as in `host_profiles.rs`.

mod common;
mod fixtures;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anibeam_core::net::{Body, FakeHttp};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;

/// The owner (user 100) has this machine and a phone.
const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.64.0.2"]}
    },
    "User": {
        "100": {"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"}
    }
}"#;

const PHONE: &str = "100.64.0.2";

fn serve_as(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    let from: SocketAddr = format!("{from}:40000").parse().unwrap();
    let app = core.host_router().layer(MockConnectInfo(from));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

/// One call to the host's call route at `path`, and its status and reply.
fn call(
    rt: &tokio::runtime::Runtime,
    base: &str,
    path: &str,
    call: &Call,
) -> (u16, serde_json::Value) {
    let body = serde_json::to_vec(call).unwrap();
    rt.block_on(async {
        let r = reqwest::Client::new()
            .post(format!("{base}{path}"))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or_default())
    })
}

/// One matched show with one episode, on the owner's AniList.
fn library(core: &Core, http: &FakeHttp) -> (u64, u64) {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(
        core,
        src,
        SeriesKind::Show,
        "/lib/Paper Comet",
        "Paper Comet",
    );
    let file = fixtures::insert_episode_file(core, series, "/lib/Paper Comet/01.mkv", 1.0, now);
    fixtures::media(77, "Paper Comet").episodes(12).insert(core);
    fixtures::match_series(core, series, Some(77), None);
    fixtures::connect_tracker(core, Tracker::Anilist, 42, "atok");
    // Whichever the job asks, the list or the write, more than it will ever need
    for _ in 0..8 {
        http.push_for(
            "anilist",
            200,
            serde_json::json!({ "data": {
                "MediaList": { "progress": 0, "status": "CURRENT" },
                "SaveMediaListEntry": { "id": 9, "progress": 1, "status": "CURRENT", "updatedAt": 1900000000 }
            } })
            .to_string(),
        );
    }
    (series, file)
}

/// The AniList list writes made so far.
fn writes(http: &FakeHttp) -> usize {
    http.requests()
        .into_iter()
        .filter(|r| {
            matches!(&r.body, Some(Body::Json(v))
                if v["query"].as_str().is_some_and(|q| q.contains("SaveMediaListEntry")))
        })
        .count()
}

fn finishes(core: &Core, series: u64) -> i64 {
    core.store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT count(*) FROM watch_log WHERE series_id = ?1",
                [series as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

fn until(limit: Duration, ok: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn the_same_close_sent_twice_counts_one_finish_and_one_tracker_write() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http.clone());
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let (series, file) = library(&core, &http);
    let phone = serve_as(&rt, &core, PHONE);
    let once = wire::call_once_path("close-0123456789");

    // Played through on the phone: half a minute watched, then to its end.
    let (status, reply) = call(&rt, &phone, wire::CALL, &Call::OpenPlayback { file });
    assert_eq!(status, 200, "{reply}");
    let session = reply["Playback"]["session"]["session"].as_u64().unwrap();
    let chapters = Call::ReportChapters {
        session,
        chapters: Vec::new(),
        duration: 100.0,
    };
    assert_eq!(call(&rt, &phone, wire::CALL, &chapters).0, 200);
    for second in 0..=32 {
        let tick = Call::Tick {
            session,
            position: f64::from(second),
            paused: false,
        };
        assert_eq!(call(&rt, &phone, wire::CALL, &tick).0, 200);
    }
    let close = Call::ClosePlayback {
        session,
        position: 99.0,
        reason: CloseReason::Ended,
    };
    let (status, reply) = call(&rt, &phone, &once, &close);
    assert_eq!(status, 200, "{reply}");
    assert!(
        until(Duration::from_secs(10), || writes(&http) == 1),
        "no tracker write"
    );
    assert_eq!(finishes(&core, series), 1);

    // The answer never reached the phone, which sends the close again later as it does a
    // kept one: an open, then the close, both under the same id. The open opens nothing.
    let (status, reply) = call(&rt, &phone, &once, &Call::OpenPlayback { file });
    assert_eq!(
        (status, reply.clone()),
        (200, serde_json::json!("Ok")),
        "{reply}"
    );
    let (status, reply) = call(&rt, &phone, &once, &close);
    assert_eq!(
        (status, reply.clone()),
        (200, serde_json::json!("Ok")),
        "{reply}"
    );
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(writes(&http), 1, "a second tracker write");
    assert_eq!(finishes(&core, series), 1, "a second finish");

    // A new play under its own id counts again.
    let (_, reply) = call(
        &rt,
        &phone,
        &wire::call_once_path("close-9876543210"),
        &Call::OpenPlayback { file },
    );
    assert!(
        reply["Playback"]["session"]["session"].as_u64().is_some(),
        "{reply}"
    );
}

#[test]
fn the_same_mark_sent_twice_writes_the_tracker_once() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let (series, _) = library(&core, &http);
    let phone = serve_as(&rt, &core, PHONE);
    let once = wire::call_once_path("mark-0123456789");
    let mark = Call::MarkEpisode {
        series,
        episode: 1.0,
        season: None,
    };

    let (status, reply) = call(&rt, &phone, &once, &mark);
    assert_eq!(status, 200, "{reply}");
    common::wait_job(&c, reply["Started"]["job"].as_u64().unwrap());
    assert_eq!(writes(&http), 1);

    let (status, reply) = call(&rt, &phone, &once, &mark);
    assert_eq!(
        (status, reply.clone()),
        (200, serde_json::json!("Ok")),
        "{reply}"
    );
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(writes(&http), 1, "a second tracker write");
}
