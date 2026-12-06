//! Get media (#889) end to end: the native relay runs in this process, and a host
//! and a member each have a core with a torrent client faked over `FakeHttp`. A
//! private torrent is never offered, and a member with the episode gets the next
//! ones from its own sources.
#![cfg(unix)]

mod common;
mod fixtures;

use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::net::{Body, FakeHttp, HttpRequest};
use anibeam_core::*;
use rusqlite::params;
use serde_json::json;

const WAIT: Duration = Duration::from_secs(30);
const QBT: &str = "http://localhost:9090";
const FEED: &str = "https://feed.example/rss?q={query}";

/// An invented release of episode 5, and the torrent it came in.
const NAME: &str = "[Lantern] Cowboy Bebop - 05 (1080p)";
const HASH: &str = "4f1c0e5a6b7d8e9f00112233445566778899aabb";

struct Relay {
    _rt: tokio::runtime::Runtime,
    url: String,
}

fn relay() -> Relay {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(async move {
        let _ = anibeam_relay::serve(listener).await;
    });
    Relay {
        _rt: rt,
        url: format!("http://{addr}"),
    }
}

struct Person {
    _dir: common::Dir,
    core: Arc<Core>,
    c: Arc<Collector>,
    http: Arc<FakeHttp>,
    series: u64,
    files: Vec<u64>,
}

fn settings() -> DownloadSettings {
    DownloadSettings {
        anirss_mode: AnirssMode::Remote,
        anirss_command: "anirss".to_string(),
        jackett_command: String::new(),
        anirss_url: "http://anirss.test".to_string(),
        has_anirss_token: false,
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: QBT.to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
        engine: DownloadsEngine::Native,
    }
}

fn file_path(n: f64) -> String {
    format!("/lib/Bebop/[Lantern] Cowboy Bebop - {n:02} (1080p).mkv")
}

/// A core whose library has Cowboy Bebop with `episodes`, and whose downloads go
/// to a fake qBittorrent on the core's own engine, one source added by hand.
fn person(relay: &Relay, name: &str, episodes: &[f64]) -> Person {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let reply = core
        .call(Call::SetDownloadSettings {
            settings: settings(),
            anirss_token: None,
            torrent_password: Some("pw".to_string()),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
    core.call(Call::AddCustomEndpoint {
        name: "feed".into(),
        url: FEED.into(),
        credentials: vec![],
    })
    .unwrap();
    http.push_for("app/defaultSavePath", 200, "/srv/TV");
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, "/lib");
    let series =
        fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    let files = episodes
        .iter()
        .map(|n| fixtures::insert_episode_file(&core, series, &file_path(*n), *n, now))
        .collect();
    fixtures::media(1, "Cowboy Bebop")
        .episodes(26)
        .insert(&core);
    fixtures::match_series(&core, series, Some(1), Some(21));
    let mut p = match core.call(Call::GetPreferences).unwrap() {
        Reply::Preferences { preferences } => preferences,
        other => panic!("{other:?}"),
    };
    p.room_name = name.into();
    p.room_relay = relay.url.clone();
    core.call(Call::SetPreferences { preferences: p }).unwrap();
    Person {
        _dir: dir,
        core,
        c,
        http,
        series,
        files,
    }
}

fn open(p: &Person, file: u64) -> u64 {
    match p.core.call(Call::OpenPlayback { file }).unwrap() {
        Reply::Playback { session } => session.session,
        other => panic!("{other:?}"),
    }
}

fn room(reply: Result<Reply, CoreError>) -> Option<RoomInfo> {
    match reply.unwrap() {
        Reply::Room { room } => room,
        other => panic!("{other:?}"),
    }
}

/// The torrent client's view of one torrent, as qBittorrent writes it.
fn torrent(hash: &str, name: &str, progress: f64, eta: i64) -> String {
    json!([{
        "hash": hash, "name": name, "state": "downloading", "progress": progress, "eta": eta,
        "save_path": "/lib/Bebop", "content_path": file_path(5.0), "private": false,
        "magnet_uri": format!(
            "magnet:?xt=urn:btih:{hash}&dn=x&tr=udp%3A%2F%2Ftracker.example%3A1337\
             &tr=https%3A%2F%2Fprivate.example%2F0a1b2c3d4e5f6a7b%2Fannounce"
        ),
    }])
    .to_string()
}

fn form(r: &HttpRequest) -> Vec<(String, String)> {
    match &r.body {
        Some(Body::Form(pairs)) => pairs.clone(),
        other => panic!("not a form: {other:?}"),
    }
}

/// The urls the member's client was handed.
fn added_urls(p: &Person) -> Vec<String> {
    p.http
        .requests()
        .iter()
        .filter(|r| r.url.ends_with("api/v2/torrents/add"))
        .flat_map(form)
        .filter(|(k, _)| k == "urls")
        .map(|(_, v)| v)
        .collect()
}

/// Ann hosts episode 5, Ben joins without it and asks for it. Returns Ben's id.
fn room_with_ben_missing(ann: &Person, ben: &Person) -> u32 {
    let ann_s = open(ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    let joined = room(ben.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }))
    .unwrap();
    common::wait_for(
        &ben.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { series, file: None, .. }
                if *series == Some(ben.series))
        },
        WAIT,
    );
    // The host's key has reached Ben's member list, and Ben lacks the episode
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.can_fetch),
        WAIT,
    );
    joined.you
}

/// A member who has the room's episode gets the next two later (#1619), from its
/// own sources, without asking the host, and the host cannot ask at all.
#[test]
fn a_member_with_the_episode_gets_the_next_two_later() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[5.0]);
    let item = |title: &str, n: u32| {
        format!("<item><title>{title}</title><link>magnet:?xt=urn:btih:{n:040x}</link></item>")
    };
    let feed = format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>f</title>{}</channel></rss>",
        [
            item("[Lantern] Cowboy Bebop - 04 (1080p)", 4),
            item("[Lantern] Cowboy Bebop - 06 (1080p)", 6),
            item("[Other] Cowboy Bebop - 07 (720p)", 7),
            item("[Lantern] Cowboy Bebop - 08 (1080p)", 8),
        ]
        .concat()
    );
    for _ in 0..4 {
        ben.http.push_for("feed.example", 200, feed.clone());
    }
    for _ in 0..2 {
        ben.http.push_for("torrents/add", 200, "Ok.");
    }

    let ann_s = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    assert!(!made.can_get_more, "the host has the show already");
    room(ben.core.call(Call::RoomJoin { code: made.code })).unwrap();
    // Ben's episode opens, which is what makes more of the show his to ask for
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomEpisode { file: Some(_), .. }),
        WAIT,
    );
    let gotten = ben.core.call(Call::RoomStatus);
    assert!(
        !room(gotten).is_some_and(|r| r.can_get_more),
        "not before it is open"
    );
    let ben_s = open(&ben, ben.files[0]);
    room(ben.core.call(Call::RoomAttach { session: ben_s })).unwrap();
    let ready = common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.can_get_more),
        WAIT,
    );
    assert!(matches!(ready.body, EventBody::RoomChanged { room: Some(r) } if !r.can_fetch));
    room(ben.core.call(Call::RoomGetMore {
        more: RoomMore::Next { count: 2 },
    }))
    .unwrap();
    common::wait_for(
        &ben.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-more-found")
        },
        WAIT,
    );
    // The downloads engine hands them to the client a moment after it starts
    let lines = || -> Vec<String> {
        added_urls(&ben)
            .iter()
            .flat_map(|u| u.lines().map(str::to_string).collect::<Vec<_>>())
            .collect()
    };
    assert!(
        ben.c.wait_for(|_| lines().len() >= 2, WAIT),
        "{:?}",
        lines()
    );
    assert_eq!(
        lines(),
        vec![
            format!("magnet:?xt=urn:btih:{:040x}", 6),
            format!("magnet:?xt=urn:btih:{:040x}", 7)
        ]
    );
    // Ann's app was never asked
    assert!(
        !ann.http
            .requests()
            .iter()
            .any(|r| r.url.contains("torrents/info"))
    );
    match ann.core.call(Call::RoomGetMore {
        more: RoomMore::Whole,
    }) {
        Err(CoreError::Service { code, .. }) => assert_eq!(code, "cannot_fetch"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_private_torrent_is_never_offered() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    let path = file_path(5.0);
    ann.core
        .store()
        .write(move |c| {
            c.execute(
                "INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at) VALUES (?1, ?2, ?3, ?4)",
                params![path, HASH, NAME, anibeam_core::time::now_secs()],
            )?;
            Ok(())
        })
        .unwrap();
    let mut private: serde_json::Value =
        serde_json::from_str(&torrent(HASH, NAME, 1.0, 0)).unwrap();
    private[0]["private"] = json!(true);
    ann.http.push_for(
        &format!("torrents/info?hashes={HASH}"),
        200,
        private.to_string(),
    );
    let empty =
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>f</title></channel></rss>";
    for _ in 0..6 {
        ben.http.push_for("feed.example", 200, empty);
    }
    room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    // Ann's app offers the release's name alone, and Ben searches for it
    common::wait_for(
        &ann.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-sent-name")
        },
        WAIT,
    );
    common::wait_for(
        &ben.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-not-found")
        },
        WAIT,
    );
    assert!(added_urls(&ben).is_empty());
}
