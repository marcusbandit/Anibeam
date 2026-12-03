//! Get media (#889) end to end: the native relay runs in this process, and a host
//! and a member each have a core with a torrent client faked over `FakeHttp`. The
//! member's library lacks the room's episode; it asks, the host's app answers
//! sealed, and the member downloads either the host's own torrent or, when the host
//! only has the file, the same release from the member's own source. The host sees
//! the progress, and the member ends with the episode found in its library.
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

fn ben_in(room: &RoomInfo, you: u32) -> Option<&RoomMember> {
    room.members.iter().find(|m| m.id == you)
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

/// Ben's download runs: Ann sees it at 40 percent with two minutes left.
fn ann_sees_progress(ann: &Person, ben_id: u32) {
    common::wait_for(
        &ann.c,
        |e| match &e.body {
            EventBody::RoomChanged { room: Some(r) } => ben_in(r, ben_id).is_some_and(|m| {
                m.ready == RoomReady::Downloading && m.progress == Some(40.0) && m.eta == Some(120)
            }),
            _ => false,
        },
        WAIT,
    );
}

/// The files of a batch torrent as qBittorrent lists them, episode 5 this far.
fn batch_files(done: f64) -> String {
    let file = |n: u32, progress: f64| {
        json!({
            "name": format!("Cowboy Bebop (01-26)/[Lantern] Cowboy Bebop - {n:02} (1080p).mkv"),
            "size": 1000, "progress": progress, "priority": 1,
        })
    };
    json!([file(4, 0.0), file(5, done), file(6, 0.0)]).to_string()
}

/// The download finishes and the library takes the file in: Ben's core finds it,
/// says so, and Ben's player attaching makes him ready for Ann too. A batch
/// finishes when episode 5's file does.
fn ben_gets_it(ann: &Person, ben: &Person, ben_id: u32, hash: &str, batch: bool) {
    // The file is in the library by the time the client says it is done
    let file = fixtures::insert_episode_file(
        &ben.core,
        ben.series,
        &file_path(5.0),
        5.0,
        anibeam_core::time::now_secs(),
    );
    for _ in 0..3 {
        if batch {
            ben.http.push_for(
                &format!("torrents/files?hash={hash}"),
                200,
                batch_files(1.0),
            );
        }
        ben.http.push_for(
            &format!("torrents/info?hashes={hash}"),
            200,
            torrent(hash, NAME, if batch { 0.04 } else { 1.0 }, 0),
        );
    }
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomEpisode { file: Some(f), .. } if *f == file),
        WAIT,
    );
    common::wait_for(
        &ben.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-here")
        },
        WAIT,
    );
    let ben_s = open(ben, file);
    let attached = room(ben.core.call(Call::RoomAttach { session: ben_s })).unwrap();
    assert_eq!(attached.fetch, RoomFetch::Idle);
    common::wait_for(
        &ann.c,
        |e| match &e.body {
            EventBody::RoomChanged { room: Some(r) } => ben_in(r, ben_id)
                .is_some_and(|m| m.ready == RoomReady::Ready && m.progress.is_none()),
            _ => false,
        },
        WAIT,
    );
}

#[test]
fn a_member_downloads_the_host_s_torrent() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    // Ann's file came from a torrent her client still holds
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
    ann.http.push_for(
        &format!("torrents/info?hashes={HASH}"),
        200,
        torrent(HASH, NAME, 1.0, 0),
    );
    // Ben's client does not hold it yet, then lists it as a batch of three files
    // of which only episode 5 downloads: 40 percent of that file is 13 of the whole
    ben.http
        .push_for(&format!("torrents/info?hashes={HASH}"), 200, "[]");
    ben.http.push_for("torrents/add", 200, "Ok.");
    ben.http.push_for("torrents/filePrio", 200, "");
    for _ in 0..3 {
        ben.http.push_for(
            &format!("torrents/info?hashes={HASH}"),
            200,
            torrent(HASH, NAME, 0.13, 120),
        );
        ben.http.push_for(
            &format!("torrents/files?hash={HASH}"),
            200,
            batch_files(0.4),
        );
    }

    let ben_id = room_with_ben_missing(&ann, &ben);
    let asked = room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    assert_eq!(asked.fetch, RoomFetch::Asking);
    assert!(!asked.can_fetch);

    // Ann's app answers with the torrent, and Ben's client is handed its magnet
    common::wait_for(
        &ann.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-sent")
        },
        WAIT,
    );
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.fetch == RoomFetch::Downloading),
        WAIT,
    );
    ann_sees_progress(&ann, ben_id);
    // and how it comes: the host's torrent, from its swarm (#1637)
    common::wait_for(
        &ann.c,
        |e| match &e.body {
            EventBody::RoomChanged { room: Some(r) } => {
                ben_in(r, ben_id).is_some_and(|m| m.route == Some(RoomRoute::Swarm))
            }
            _ => false,
        },
        WAIT,
    );
    let urls = added_urls(&ben);
    assert_eq!(urls.len(), 1, "{urls:?}");
    assert!(urls[0].starts_with(&format!("magnet:?xt=urn:btih:{HASH}")));
    assert!(
        urls[0].contains("tracker.example"),
        "public trackers come along"
    );
    assert!(
        !urls[0].contains("private.example"),
        "a tracker with a passkey in its path stays with the host"
    );
    // The relay never saw the hash or the release: only Ann's and Ben's apps did
    assert!(
        ben.http
            .requests()
            .iter()
            .all(|r| !r.url.contains("feed.example")),
        "the torrent route searches nothing"
    );
    // Every file but episode 5's is skipped
    let skipped: Vec<Vec<(String, String)>> = ben
        .http
        .requests()
        .iter()
        .filter(|r| r.url.ends_with("api/v2/torrents/filePrio"))
        .map(form)
        .collect();
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(skipped[0].contains(&("id".to_string(), "0|2".to_string())));
    assert!(skipped[0].contains(&("priority".to_string(), "0".to_string())));

    ben_gets_it(&ann, &ben, ben_id, HASH, true);
}

/// #1640: the last torrent read was made while the download still ran, and no
/// read came after it. The episode still opens once the client says it is done:
/// Play does not refuse it as still downloading, so the member's player opens
/// and the member is ready.
#[test]
fn a_finished_download_opens_though_the_last_torrent_read_had_it_unfinished() {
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
    ann.http.push_for(
        &format!("torrents/info?hashes={HASH}"),
        200,
        torrent(HASH, NAME, 1.0, 0),
    );

    // Ben's app reads the torrents once, with the episode at 40 percent, as the
    // shell does after a scan; nothing reads them again before it finishes
    ben.http
        .push_for("torrents/info", 200, torrent(HASH, NAME, 0.4, 120));
    ben.http.push_for(
        "transfer/info",
        200,
        json!({ "dl_info_speed": 0, "up_info_speed": 0, "connection_status": "connected" })
            .to_string(),
    );
    ben.core.call(Call::ListTorrents).unwrap();
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::TorrentsRead { torrents, .. } if !torrents.is_empty()),
        WAIT,
    );

    ben.http
        .push_for(&format!("torrents/info?hashes={HASH}"), 200, "[]");
    ben.http.push_for("torrents/add", 200, "Ok.");
    for _ in 0..3 {
        ben.http.push_for(
            &format!("torrents/info?hashes={HASH}"),
            200,
            torrent(HASH, NAME, 0.4, 120),
        );
    }
    let ben_id = room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    ann_sees_progress(&ann, ben_id);

    ben_gets_it(&ann, &ben, ben_id, HASH, false);
}

#[test]
fn a_member_finds_the_host_s_release_by_its_name() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    // Ann's file has no torrent on record: she offers its name. Ben's source has
    // another group's copy, the same group at another resolution, a batch, and the
    // one release that is Ann's.
    let same = "1111111111111111111111111111111111111111";
    let item = |title: &str, hash: &str| {
        format!("<item><title>{title}</title><link>magnet:?xt=urn:btih:{hash}</link></item>")
    };
    let feed = format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>f</title>{}{}{}{}</channel></rss>",
        item(
            "[Other] Cowboy Bebop - 05 (1080p)",
            "2222222222222222222222222222222222222222"
        ),
        item(
            "[Lantern] Cowboy Bebop - 05 (720p)",
            "3333333333333333333333333333333333333333"
        ),
        item(
            "[Lantern] Cowboy Bebop (01-26) (1080p) [Batch]",
            "4444444444444444444444444444444444444444"
        ),
        item(NAME, same),
    );
    for _ in 0..4 {
        ben.http.push_for("feed.example", 200, feed.clone());
    }
    ben.http
        .push_for(&format!("torrents/info?hashes={same}"), 200, "[]");
    ben.http.push_for("torrents/add", 200, "Ok.");
    for _ in 0..3 {
        ben.http.push_for(
            &format!("torrents/info?hashes={same}"),
            200,
            torrent(same, NAME, 0.4, 120),
        );
    }

    let ben_id = room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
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
                .is_some_and(|w| w.id == "core-room-media-searching")
        },
        WAIT,
    );
    ann_sees_progress(&ann, ben_id);
    let urls = added_urls(&ben);
    assert_eq!(urls, vec![format!("magnet:?xt=urn:btih:{same}")]);
    let searched = ben
        .http
        .requests()
        .iter()
        .find(|r| r.url.contains("feed.example"))
        .map(|r| r.url.clone())
        .unwrap();
    assert!(searched.contains("Lantern"), "{searched}");

    ben_gets_it(&ann, &ben, ben_id, same, false);
}

#[test]
fn nothing_found_fails_and_get_media_can_be_tried_again() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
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
    common::wait_for(
        &ben.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-not-found")
        },
        WAIT,
    );
    let now = room(ben.core.call(Call::RoomStatus)).unwrap();
    assert_eq!(now.fetch, RoomFetch::Failed);
    assert_eq!(
        now.fetch_error.map(|w| w.id).as_deref(),
        Some("core-room-media-not-found"),
        "the room says why, for the panel to show"
    );
    assert!(now.can_fetch, "Get media can be pressed again");
    assert!(added_urls(&ben).is_empty());
}

#[test]
fn every_source_off_says_so_rather_than_that_none_has_it() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    let Reply::EndpointCatalog { catalog } = ben.core.call(Call::ListRepoEndpoints).unwrap() else {
        panic!("no catalog");
    };
    for e in catalog.installed {
        ben.core
            .call(Call::SetEndpointEnabled {
                install: e.install_id,
                enabled: false,
            })
            .unwrap();
    }
    room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    common::wait_for(
        &ben.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-no-sources")
        },
        WAIT,
    );
    let now = room(ben.core.call(Call::RoomStatus)).unwrap();
    assert_eq!(now.fetch, RoomFetch::Failed);
    assert!(
        !ben.http
            .requests()
            .iter()
            .any(|r| r.url.contains("feed.example"))
    );
}

#[test]
fn the_host_cannot_ask_itself_and_a_member_with_the_file_cannot_ask() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[5.0]);
    let ann_s = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    assert!(!made.can_fetch);
    room(ben.core.call(Call::RoomJoin { code: made.code })).unwrap();
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomEpisode { file: Some(_), .. }),
        WAIT,
    );
    for p in [&ann, &ben] {
        match p.core.call(Call::RoomGetMedia {
            more: RoomMore::None,
        }) {
            Err(CoreError::Service { code, .. }) => assert_eq!(code, "cannot_fetch"),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_member_gets_the_whole_show_of_the_host_s_release() {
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
    ann.http.push_for(
        &format!("torrents/info?hashes={HASH}"),
        200,
        torrent(HASH, NAME, 1.0, 0),
    );
    // Ben's source has more of Ann's release, and other things beside it
    let hash = |n: u32| format!("{n:040x}");
    let item = |title: &str, n: u32| {
        format!(
            "<item><title>{title}</title><link>magnet:?xt=urn:btih:{}</link></item>",
            hash(n)
        )
    };
    let feed = format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>f</title>{}</channel></rss>",
        [
            item("[Lantern] Cowboy Bebop - 01 (1080p)", 1),
            item("[Lantern] Cowboy Bebop - 02 (1080p)", 2),
            item("[Lantern] Cowboy Bebop - 04 (1080p)", 4),
            item("[Lantern] Cowboy Bebop - 05 (1080p)", 5),
            item("[Lantern] Cowboy Bebop - 06 (720p)", 6),
            item("[Other] Cowboy Bebop - 07 (1080p)", 7),
            item("[Lantern] Cowboy Bebop (01-26) (1080p) [Batch]", 9),
            item("[Lantern] Cowboy Bebop - 08 (1080p)", 8),
        ]
        .concat()
    );
    for _ in 0..4 {
        ben.http.push_for("feed.example", 200, feed.clone());
    }
    // Ben's client does not hold the episode's torrent yet
    ben.http
        .push_for(&format!("torrents/info?hashes={HASH}"), 200, "[]");
    // The rest of the show is a second download, which reads the save path again
    ben.http.push_for("app/defaultSavePath", 200, "/srv/TV");
    for _ in 0..3 {
        ben.http.push_for("torrents/add", 200, "Ok.");
    }
    for _ in 0..3 {
        ben.http.push_for(
            &format!("torrents/info?hashes={HASH}"),
            200,
            torrent(HASH, NAME, 0.4, 120),
        );
    }

    let ben_id = room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::Whole,
    }))
    .unwrap();
    ann_sees_progress(&ann, ben_id);
    // The room's episode first, from Ann's torrent; then the rest of the show Ben
    // lacks: 1, 2 and 8 of Ann's release, 6 and 7 from other releases of the same
    // show since hers has none (#1619), not 4, which he has, nor a batch.
    let lines = || -> Vec<String> {
        added_urls(&ben)
            .iter()
            .flat_map(|u| u.lines().map(str::to_string).collect::<Vec<_>>())
            .collect()
    };
    assert!(
        ben.c.wait_for(|_| lines().len() >= 4, WAIT),
        "{:?} after {:#?}",
        lines(),
        ben.http
            .requests()
            .iter()
            .map(|r| r.url.clone())
            .collect::<Vec<_>>()
    );
    let urls = lines();
    assert!(
        urls[0].starts_with(&format!("magnet:?xt=urn:btih:{HASH}")),
        "{urls:?}"
    );
    let rest = urls[1..].to_vec();
    let want: Vec<String> = [1, 2, 6, 7, 8]
        .iter()
        .map(|n| format!("magnet:?xt=urn:btih:{}", hash(*n)))
        .collect();
    assert_eq!(rest, want);
    let searched = ben
        .http
        .requests()
        .iter()
        .find(|r| r.url.contains("feed.example"))
        .map(|r| r.url.clone())
        .unwrap();
    assert!(searched.contains("Lantern"), "{searched}");
    assert!(
        !searched.contains("05"),
        "the whole show is searched: {searched}"
    );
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

/// The host's torrent is gone from its client and nobody else seeds it (#1615): the
/// host seeds its own file to the asking member alone. Ben's client is told the
/// seed's addresses, and a client at one of them gets the episode from it, while
/// the host's library stays as it was.
#[test]
fn a_member_gets_the_episode_from_the_host_s_own_seed() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    let (rt, hash, bytes, real) = seeding_host(&ann);
    waiting_member(&ben, &hash);
    room_with_ben_missing(&ann, &ben);
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    common::wait_for(
        &ann.c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-room-media-sent-seed")
        },
        WAIT,
    );
    // Ben's status says the route, and Ann's room shows it (#1637)
    common::wait_for(
        &ann.c,
        |e| {
            matches!(&e.body, EventBody::RoomChanged { room: Some(r) }
                if r.members.iter().any(|m| m.route == Some(RoomRoute::Seed)))
        },
        WAIT,
    );
    // Ben's client is pointed at Ann's seed
    let peers = told_peers(&ben);
    assert!(!peers.is_empty());
    // The magnet is Ann's own torrent, from what her core kept
    assert_eq!(
        added_urls(&ben),
        vec![format!("magnet:?xt=urn:btih:{hash}&dn={}", encoded(NAME))]
    );

    // A client at Ben's address gets the episode from the seed, metadata and all
    let member = ben._dir.path().join("member");
    let got = rt.block_on(async {
        let session = librqbit::Session::new_with_opts(
            member.clone(),
            librqbit::SessionOptions {
                dht: None,
                disable_trackers: true,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let added = session
            .add_torrent(
                librqbit::AddTorrent::from_url(format!("magnet:?xt=urn:btih:{hash}")),
                Some(librqbit::AddTorrentOptions {
                    initial_peers: Some(peers.clone()),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
        let handle = added.into_handle().unwrap();
        tokio::time::timeout(WAIT, handle.wait_until_completed())
            .await
            .expect("the seed hands the episode over")
            .unwrap();
        std::fs::read(member.join("[Lantern] Cowboy Bebop - 05 (1080p).mkv")).unwrap()
    });
    assert_eq!(got, bytes);
    assert_eq!(std::fs::read(&real).unwrap(), bytes);
}

/// The torrent `hash` as qBittorrent lists it, named for Ann's release.
fn torrent_of(hash: &str, progress: f64, eta: i64) -> String {
    let mut t: serde_json::Value =
        serde_json::from_str(&torrent(hash, NAME, progress, eta)).unwrap();
    t[0]["dlspeed"] = json!(0);
    t.to_string()
}

fn encoded(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// Ann's episode as a real file whose torrent her client let go: only the kept
/// .torrent is left, with no tracker to find anyone on. The runtime the
/// torrent was made on, its hash, the file's bytes and its path.
fn seeding_host(ann: &Person) -> (tokio::runtime::Runtime, String, Vec<u8>, std::path::PathBuf) {
    // Ann's episode is a real file now, and her torrent client let its torrent go:
    // only the kept .torrent is left, with no tracker to find anyone on
    let lib = ann._dir.path().join("lib").join("Bebop");
    std::fs::create_dir_all(&lib).unwrap();
    let real = lib.join("[Lantern] Cowboy Bebop - 05 (1080p).mkv");
    let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&real, &bytes).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let made = rt
        .block_on(async {
            librqbit::create_torrent(
                &real,
                librqbit::CreateTorrentOptions {
                    name: None,
                    trackers: Vec::new(),
                    piece_length: Some(16_384),
                },
                &librqbit::spawn_utils::BlockingSpawner::new(1),
            )
            .await
        })
        .unwrap();
    let torrent = made.as_bytes().unwrap().to_vec();
    let hash = made.info_hash().as_string();
    let kept = ann._dir.path().join("data").join("torrents");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join(format!("{hash}.torrent")), &torrent).unwrap();
    let (file, real_path) = (ann.files[0], real.to_string_lossy().into_owned());
    let h = hash.clone();
    ann.core
        .store()
        .write(move |c| {
            c.execute(
                "UPDATE files SET path = ?1 WHERE id = ?2",
                params![real_path, file as i64],
            )?;
            c.execute(
                "INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at) VALUES (?1, ?2, ?3, ?4)",
                params![real_path, h, NAME, anibeam_core::time::now_secs()],
            )?;
            Ok(())
        })
        .unwrap();
    ann.http
        .push_for(&format!("torrents/info?hashes={hash}"), 200, "[]");
    (rt, hash, bytes, real)
}

/// A member's client that takes the magnet and finds nothing on its own.
fn waiting_member(ben: &Person, hash: &str) {
    // Ben's client takes the magnet and finds nothing on its own
    ben.http
        .push_for(&format!("torrents/info?hashes={hash}"), 200, "[]");
    ben.http.push_for("torrents/add", 200, "Ok.");
    let mut waiting: serde_json::Value =
        serde_json::from_str(&torrent_of(hash, 0.0, 8_640_000)).unwrap();
    waiting[0]["state"] = json!("metaDL");
    for _ in 0..20 {
        ben.http.push_for(
            &format!("torrents/info?hashes={hash}"),
            200,
            waiting.to_string(),
        );
    }
    for _ in 0..3 {
        ben.http.push_for("torrents/addPeers", 200, "");
    }
}

/// The peers a member's client was told to connect to, once it is.
fn told_peers(ben: &Person) -> Vec<std::net::SocketAddr> {
    let deadline = std::time::Instant::now() + WAIT;
    let peers = loop {
        let told = ben
            .http
            .requests()
            .iter()
            .filter(|r| r.url.ends_with("api/v2/torrents/addPeers"))
            .flat_map(form)
            .find(|(k, _)| k == "peers")
            .map(|(_, v)| v);
        if let Some(told) = told {
            break told;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Ben's client was never told"
        );
        std::thread::park_timeout(Duration::from_millis(100));
    };
    let peers: Vec<std::net::SocketAddr> = peers.split('|').map(|p| p.parse().unwrap()).collect();
    peers
}

/// Two members who lack the episode share one seed of Ann's (#1621): the
/// second is told the port the first was.
#[test]
fn two_members_share_one_seed() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[5.0]);
    let ben = person(&relay, "Ben", &[4.0]);
    let cleo = person(&relay, "Cleo", &[4.0]);
    let (_rt, hash, _bytes, _real) = seeding_host(&ann);
    waiting_member(&ben, &hash);
    waiting_member(&cleo, &hash);
    ann.http
        .push_for(&format!("torrents/info?hashes={hash}"), 200, "[]");
    let ann_s = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    for p in [&ben, &cleo] {
        room(p.core.call(Call::RoomJoin {
            code: made.code.clone(),
        }))
        .unwrap();
        common::wait_for(
            &p.c,
            |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.can_fetch),
            WAIT,
        );
    }
    room(ben.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    let ben_peers = told_peers(&ben);
    room(cleo.core.call(Call::RoomGetMedia {
        more: RoomMore::None,
    }))
    .unwrap();
    let cleo_peers = told_peers(&cleo);
    let ports = |p: &[std::net::SocketAddr]| p.iter().map(|a| a.port()).collect::<Vec<_>>();
    assert_eq!(ports(&ben_peers)[0], ports(&cleo_peers)[0]);
    assert!(
        ports(&cleo_peers)
            .iter()
            .all(|p| *p == ports(&ben_peers)[0])
    );
}
