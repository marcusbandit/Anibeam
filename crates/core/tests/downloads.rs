//! The downloads domain end to end, against `FakeHttp`: the settings and
//! their secrets, the saved torrent clients, a refine, the feed reads,
//! subscribing, removing and the torrent client's list read, all on the
//! core's own engine and qBittorrent's Web API. The fake qbittorrent-nox is
//! a shell script, so the file is Unix only.
#![cfg(unix)]

mod common;
use common::started;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anibeam_core::net::FakeHttp;
use anibeam_core::*;
use serde_json::{Value, json};

/// The settings every case saves: qBittorrent at localhost:9090.
fn settings() -> DownloadSettings {
    DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: "http://localhost:9090".to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
    }
}

fn downloads_status(core: &Core) -> DownloadsStatus {
    match core.call(Call::GetDownloads).unwrap() {
        Reply::Downloads { status } => status,
        other => panic!("{other:?}"),
    }
}

fn save(core: &Core, settings: DownloadSettings, password: Option<&str>) {
    let reply = core
        .call(Call::SetDownloadSettings {
            settings,
            torrent_password: password.map(str::to_string),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
}

/// One release as a feed read gives it. A `null` count is a feed
/// that did not carry it.
fn release_json(n: u32, seeders: Value) -> Value {
    json!({
        "title": format!("[Lumen] Sousou no Frieren - {n:02} (1080p)"),
        "link": format!("magnet:?xt=urn:btih:{n:040}"),
        "seeders": seeders,
        "source": "tracker",
        "resolution": "1080p"
    })
}

fn release(n: u32, seeders: Value) -> Release {
    serde_json::from_value(release_json(n, seeders)).unwrap()
}

/// What a fake wrote into `capture`, once it has written it. The fake is a
/// child process, and FakeHttp answers for it without the script having run,
/// so the file may not exist yet when the job finishes.
fn captured(capture: &Path, name: &str) -> String {
    let path = capture.join(name);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match std::fs::read_to_string(&path) {
            Ok(text) if !text.is_empty() => return text,
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "the fake never wrote {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_fresh_core_reports_no_torrent_password() {
    let (_dir, core, _c) = common::open_core();

    let status = downloads_status(&core);
    assert!(!status.settings.has_torrent_password);
    assert!(!status.torrent.connected);
}

#[test]
fn saving_the_settings_keeps_the_torrent_password_until_it_is_cleared() {
    let (_dir, core, c) = common::open_core();

    let mut s = settings();
    s.torrent_url = "http://localhost:9090/".to_string();
    save(&core, s.clone(), Some("pw"));
    common::wait_for(
        &c,
        |e| {
            matches!(&e.body, EventBody::DownloadsStatusChanged { status }
                if status.settings.has_torrent_password)
        },
        Duration::from_secs(10),
    );
    let status = downloads_status(&core);
    assert!(status.settings.has_torrent_password);
    // The trailing slash is trimmed on the way in.
    assert_eq!(status.settings.torrent_url, "http://localhost:9090");

    // `None` keeps what is stored.
    save(&core, s.clone(), None);
    assert!(downloads_status(&core).settings.has_torrent_password);

    // `Some("")` removes it.
    save(&core, s, Some(""));
    assert!(!downloads_status(&core).settings.has_torrent_password);
}

#[test]
fn a_torrent_url_without_a_scheme_is_refused_as_invalid() {
    let (_dir, core, _c) = common::open_core();

    let mut s = settings();
    s.torrent_url = "localhost:9090".to_string();
    let err = core
        .call(Call::SetDownloadSettings {
            settings: s,
            torrent_password: None,
        })
        .unwrap_err();
    assert!(
        matches!(&err, CoreError::Invalid { field, .. } if field == "torrent_url"),
        "{err:?}"
    );
    // Refused before anything is written.
    assert_ne!(
        downloads_status(&core).settings.torrent_url,
        "localhost:9090"
    );
}

/// A source added by hand under `name`, searching `url`.
fn add_endpoint(core: &Core, name: &str, url: &str) {
    core.call(Call::AddCustomEndpoint {
        name: name.into(),
        url: url.into(),
        credentials: vec![],
    })
    .unwrap();
}

/// Installs a source of `kind` named `id` from a repo this test signs.
fn install_source(core: &Core, dir: &Path, id: &str, kind: &str, url: &str) {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD as B64;
    use ed25519_dalek::{Signer, SigningKey};
    let k = SigningKey::from_bytes(&[7; 32]);
    let key = format!("ed25519:{}", B64.encode(k.verifying_key().to_bytes()));
    let index = json!({"name": "Signed here", "key": key, "serial": 1, "endpoints": [
        {"id": id, "name": id, "version": 1, "kind": kind, "url": url}
    ]});
    let payload = serde_json::to_vec(&index).unwrap();
    let path = dir.join("repo.json");
    let file = json!({
        "format": "anibeam-endpoint-repo",
        "version": 1,
        "payload": B64.encode(&payload),
        "signature": B64.encode(k.sign(&payload).to_bytes()),
    });
    std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
    let repo = path.to_string_lossy().into_owned();
    let Reply::EndpointRepoPreview { preview } = core
        .call(Call::AddEndpointRepo { url: repo.clone() })
        .unwrap()
    else {
        panic!()
    };
    core.call(Call::TrustEndpointRepo {
        url: repo.clone(),
        key: preview.key,
    })
    .unwrap();
    core.call(Call::InstallEndpoint {
        repo,
        id: id.into(),
        credentials: vec![],
    })
    .unwrap();
}

/// The feed of a search answering with these releases.
fn feed_of(items: &[(String, String)]) -> String {
    let items: String = items
        .iter()
        .map(|(t, l)| {
            format!(
                "<item><title>{t}</title><link>{}</link></item>",
                l.replace('&', "&amp;")
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>f</title>{items}</channel></rss>"
    )
}

fn saved(id: &str, name: &str, url: &str, username: &str) -> SavedTorrentClient {
    SavedTorrentClient {
        id: id.to_string(),
        name: name.to_string(),
        url: url.to_string(),
        username: username.to_string(),
        has_password: false,
    }
}

fn use_client(core: &Core, id: Option<&str>) -> Result<Reply, CoreError> {
    core.call(Call::UseTorrentClient {
        id: id.map(str::to_string),
    })
}

#[test]
fn saved_clients_switch_and_keep_their_own_passwords() {
    let (_dir, core, _c) = common::open_core();

    // The one client a settings save names becomes the first saved one, and
    // its password goes where a single-client install always kept it.
    let mut s = settings();
    s.torrent_url = "http://192.0.2.10:8080".to_string();
    s.torrent_username = "me".to_string();
    save(&core, s, Some("seedbox-pw"));
    let st = downloads_status(&core).settings;
    assert_eq!(st.active_client, "default");
    assert_eq!(st.saved_clients.len(), 1);
    assert_eq!(st.saved_clients[0].name, "192.0.2.10:8080");
    assert!(st.saved_clients[0].has_password && st.has_torrent_password);

    // A second one saves beside it, with no password yet.
    let mut s = st.clone();
    s.saved_clients
        .push(saved("", "This Mac", "http://localhost:8080", "admin"));
    save(&core, s, None);
    let st = downloads_status(&core).settings;
    assert_eq!(st.saved_clients[1].id, "c2");
    assert!(!st.saved_clients[1].has_password);

    // Using it moves the address, the user and the password flag with it.
    assert_eq!(use_client(&core, Some("c2")).unwrap(), Reply::Ok);
    let st = downloads_status(&core).settings;
    assert_eq!(st.torrent_mode, TorrentMode::Existing);
    assert_eq!(st.active_client, "c2");
    assert_eq!(st.torrent_url, "http://localhost:8080");
    assert_eq!(st.torrent_username, "admin");
    assert!(!st.has_torrent_password);

    // Its own password, saved while it is in use, leaves the other's alone.
    save(&core, st, Some("local-pw"));
    let st = downloads_status(&core).settings;
    assert!(st.saved_clients.iter().all(|c| c.has_password));
    assert_eq!(use_client(&core, Some("default")).unwrap(), Reply::Ok);
    let st = downloads_status(&core).settings;
    assert_eq!(st.torrent_url, "http://192.0.2.10:8080");
    assert_eq!(st.torrent_username, "me");
    assert!(st.has_torrent_password);

    // Taking one off the list takes its password: added back under the same
    // id, it has none.
    let mut s = st.clone();
    s.saved_clients.retain(|c| c.id != "c2");
    save(&core, s, None);
    let mut s = downloads_status(&core).settings;
    assert_eq!(s.saved_clients.len(), 1);
    s.saved_clients
        .push(saved("c2", "This Mac", "http://localhost:8080", "admin"));
    save(&core, s, None);
    let st = downloads_status(&core).settings;
    assert!(!st.saved_clients[1].has_password);
    assert!(st.saved_clients[0].has_password);

    // An unknown id changes nothing.
    assert!(matches!(
        use_client(&core, Some("nas")),
        Err(CoreError::Invalid { .. })
    ));
    assert_eq!(downloads_status(&core).settings.active_client, "default");

    // Two clients by one name is refused.
    let mut s = st.clone();
    s.saved_clients[1].name = "192.0.2.10:8080".to_string();
    let refused = core.call(Call::SetDownloadSettings {
        settings: s,
        torrent_password: None,
    });
    assert!(matches!(refused, Err(CoreError::Invalid { field, .. }) if field == "saved_clients"));
}

#[test]
fn a_removed_clients_password_never_passes_to_a_new_one() {
    let (_dir, core, _c) = common::open_core();
    let mut s = settings();
    s.torrent_url = "http://192.0.2.10:8080".to_string();
    save(&core, s, Some("seedbox-pw"));
    let mut s = downloads_status(&core).settings;
    s.saved_clients
        .push(saved("c2", "NAS", "http://192.0.2.20:8080", "admin"));
    s.active_client = "c2".to_string();
    s.torrent_url = "http://192.0.2.20:8080".to_string();
    save(&core, s, Some("nas-pw"));

    // One save that takes c2 off and adds a client without an id: the new
    // one is not c2 again, so it has no password of its own yet.
    let mut s = downloads_status(&core).settings;
    s.saved_clients.retain(|c| c.id != "c2");
    s.saved_clients
        .push(saved("", "Other", "http://192.0.2.30:8080", "admin"));
    s.active_client = "default".to_string();
    s.torrent_url = "http://192.0.2.10:8080".to_string();
    save(&core, s, None);
    let st = downloads_status(&core).settings;
    let other = st.saved_clients.iter().find(|c| c.name == "Other").unwrap();
    assert_ne!(other.id, "c2");
    assert!(!other.has_password);
}

#[test]
fn anibeams_own_never_starts_at_a_local_clients_port() {
    let (_dir, core, _c) = common::open_core();
    let mut s = settings();
    s.torrent_url = "http://localhost:8080".to_string();
    save(&core, s, None);

    // Picking Anibeam's own in Settings while the address is still the
    // user's own qBittorrent on this machine moves it off that port.
    let mut s = downloads_status(&core).settings;
    s.torrent_mode = TorrentMode::Managed;
    save(&core, s, None);
    let st = downloads_status(&core).settings;
    assert_eq!(st.torrent_mode, TorrentMode::Managed);
    assert!(
        st.torrent_url.starts_with("http://127.0.0.1:") && !st.torrent_url.ends_with(":8080"),
        "{}",
        st.torrent_url
    );
    assert_eq!(st.saved_clients[0].url, "http://localhost:8080");
}

#[test]
fn picking_the_client_in_use_keeps_it() {
    let (_dir, core, _c) = common::open_core();
    let mut s = settings();
    s.torrent_url = "http://192.0.2.10:8080".to_string();
    save(&core, s, Some("seedbox-pw"));
    let before = downloads_status(&core).settings;
    assert_eq!(use_client(&core, Some("default")).unwrap(), Reply::Ok);
    assert_eq!(downloads_status(&core).settings, before);
}

#[test]
fn anibeams_own_never_starts_at_a_remote_clients_address() {
    let (_dir, core, _c) = common::open_core();
    let mut s = settings();
    s.torrent_url = "http://192.0.2.10:8080".to_string();
    save(&core, s, Some("seedbox-pw"));

    // Switching to Anibeam's own from a client elsewhere gives it an address
    // on this machine, and its user; the saved client stays on the list.
    assert_eq!(use_client(&core, None).unwrap(), Reply::Ok);
    let st = downloads_status(&core).settings;
    assert_eq!(st.torrent_mode, TorrentMode::Managed);
    assert!(
        st.torrent_url.starts_with("http://127.0.0.1:"),
        "{}",
        st.torrent_url
    );
    assert_eq!(st.torrent_username, "anibeam");
    assert!(!st.has_torrent_password);
    assert_eq!(st.saved_clients.len(), 1);
    let own = st.torrent_url.clone();

    // Back to the saved one, and its password is still there.
    assert_eq!(use_client(&core, Some("default")).unwrap(), Reply::Ok);
    let st = downloads_status(&core).settings;
    assert_eq!(st.torrent_url, "http://192.0.2.10:8080");
    assert!(st.has_torrent_password);

    // A settings save that picks Anibeam's own with the remote address still
    // in the field gets the same treatment; a loopback one is kept.
    let mut s = st.clone();
    s.torrent_mode = TorrentMode::Managed;
    save(&core, s, None);
    let st = downloads_status(&core).settings;
    assert!(
        st.torrent_url.starts_with("http://127.0.0.1:"),
        "{}",
        st.torrent_url
    );
    let mut s = st.clone();
    s.torrent_url = own.clone();
    save(&core, s, None);
    assert_eq!(downloads_status(&core).settings.torrent_url, own);
}

#[test]
fn list_torrents_emits_the_torrents_and_the_transfer_totals() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    // The user's own client: a fresh install would probe for one first.
    save(&core, settings(), None);

    http.push_for(
        "torrents/info",
        200,
        json!([{
            "hash": "a1b2c3",
            "name": "[Lumen] Sousou no Frieren - 01",
            "state": "downloading",
            "progress": 0.25,
            "size": 1500000000u64,
            "dlspeed": 1200000,
            "upspeed": 0,
            "eta": 600,
            "num_seeds": 12,
            "num_leechs": 3,
            "ratio": 0.0,
            "save_path": "/downloads/frieren",
            "content_path": "/downloads/frieren/01.mkv",
            "added_on": 1700000000,
            "completion_on": -1,
            "tags": "anime",
            "category": ""
        }])
        .to_string(),
    );
    http.push_for(
        "transfer/info",
        200,
        json!({"dl_info_speed": 1200, "up_info_speed": 0, "connection_status": "connected", "dht_nodes": 10}).to_string(),
    );

    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    let event = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { .. }),
        Duration::from_secs(10),
    );
    let EventBody::TorrentsRead {
        torrents, transfer, ..
    } = &event.body
    else {
        panic!("{:?}", event.body)
    };
    assert_eq!(torrents.len(), 1);
    assert_eq!(torrents[0].hash, "a1b2c3");
    assert_eq!(torrents[0].state, "downloading");
    assert_eq!(torrents[0].progress, 0.25);
    assert_eq!(torrents[0].dlspeed, 1_200_000);
    assert_eq!(transfer.dl_speed, 1200);
    assert_eq!(transfer.connection_status, "connected");
    assert_eq!(transfer.dht_nodes, 10);
    assert!(downloads_status(&core).torrent.connected);
}

#[test]
fn a_refine_that_changes_nothing_ends_with_applied_false() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), None);
    // A plain RSS source: its refine filters the releases in hand, asking nobody
    add_endpoint(&core, "tracker", "https://tracker.example/rss?q={query}");

    let job = started(
        &core,
        Call::RefineReleases {
            query: "Frieren 1080p".to_string(),
            endpoint: "tracker".to_string(),
            items: vec![release(1, json!(42))],
            op: RefineOp::Tokens {
                tokens: vec!["[Lumen]".to_string()],
            },
        },
    );
    let done = common::wait_job(&c, job);
    let EventBody::ReleasesRefined { refinement } = &done.body else {
        panic!("{:?}", done.body)
    };
    assert!(!refinement.applied);
    assert_eq!(refinement.reason.as_deref(), Some("noop"));
    assert_eq!(refinement.items.len(), 1);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// A refetch reads the endpoint's feed again for its dates. The refetch has
/// just searched that host, so the core's read waits the endpoint floor after
/// it instead of going back to back (#247).
#[test]
fn the_feed_read_after_a_refetch_waits_the_endpoint_floor() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), None);
    // A filtered-rss source asks the endpoint again for a narrower query
    install_source(
        &core,
        dir.path(),
        "tracker",
        "filtered-rss",
        "https://enrich-pace.example/",
    );
    let lumen = vec![(
        "[Lumen] Sousou no Frieren - 01 (1080p)".to_string(),
        "https://enrich-pace.example/download/1.torrent".to_string(),
    )];
    for _ in 0..2 {
        http.push_for("enrich-pace.example", 200, feed_of(&lumen));
    }
    let asked = Instant::now();
    started(
        &core,
        Call::RefineReleases {
            query: "Frieren 1080p".to_string(),
            endpoint: "tracker".to_string(),
            items: vec![release(1, json!(42)), release(2, json!(7))],
            op: RefineOp::Tokens {
                tokens: vec!["[Lumen]".to_string()],
            },
        },
    );
    let event = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::ReleasesEnriched { .. }),
        Duration::from_secs(10),
    );
    let EventBody::ReleasesEnriched { entries, .. } = &event.body else {
        panic!("{:?}", event.body)
    };
    assert_eq!(entries.len(), 1);
    assert!(
        asked.elapsed() >= anibeam_core::repos::FLOOR,
        "the feed was read {:?} after the refine",
        asked.elapsed()
    );
    let reads = http
        .requests()
        .iter()
        .filter(|r| r.url.starts_with("https://enrich-pace.example/"))
        .count();
    assert_eq!(reads, 2, "the refetch, then the read for dates");
}

/// A torrent saved under another mount than the library's still finds the
/// series its folder fills, by the folder's name, and the series travels
/// beside the list once.
#[test]
fn a_torrent_is_linked_to_the_library_series_its_folder_fills() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    // The user's own client: a fresh install would probe for one first.
    save(&core, settings(), None);
    let lib = dir.path().join("lib");
    let show = lib.join("Sousou no Frieren");
    std::fs::create_dir_all(&show).unwrap();
    for n in 1..=3 {
        std::fs::write(
            show.join(format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv")),
            b"x",
        )
        .unwrap();
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    let torrent = |hash: &str, save: &str| {
        json!({"hash": hash, "name": hash, "state": "uploading", "progress": 1.0, "size": 1,
               "save_path": save, "content_path": format!("{save}/{hash}.mkv")})
    };
    http.push_for(
        "torrents/info",
        200,
        json!([
            torrent("aa", "/srv/media/Anime/Sousou no Frieren"),
            torrent("bb", "/srv/media/Anime/Sousou no Frieren/"),
            torrent("cc", "/srv/media/Anime/Something Else"),
        ])
        .to_string(),
    );
    http.push_for("transfer/info", 200, json!({}).to_string());

    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    let event = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { .. }),
        Duration::from_secs(10),
    );
    let EventBody::TorrentsRead {
        torrents, shows, ..
    } = &event.body
    else {
        panic!("{:?}", event.body)
    };
    assert_eq!(shows.len(), 1, "one series, named once: {shows:?}");
    let s = &shows[0];
    assert_eq!(torrents[0].series_id, Some(s.series_id));
    assert_eq!(
        torrents[1].series_id,
        Some(s.series_id),
        "a trailing slash is the same folder"
    );
    assert_eq!(torrents[2].series_id, None);
    assert_eq!(s.episodes_on_disk, 3);
    assert!(s.path.ends_with("Sousou no Frieren"));
    assert!(
        !s.complete,
        "an unmatched series has no total, so it is never complete"
    );
}

/// The feed is the core's own read: entries arrive as `FeedRead` under the
/// URL asked for, a refusal as `DownloadsUnavailable` with what "feed".
#[test]
fn read_feed_answers_with_the_entries_or_says_the_feed_is_unavailable() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let url = "https://tracker.example/?page=rss&q=Frieren";
    http.push_for(
        "tracker.example",
        200,
        r#"<rss xmlns:tracker="https://tracker.example/xmlns/tracker"><channel><item>
             <title>[Lumen] Sousou no Frieren - 01 (1080p)</title>
             <link>https://tracker.example/download/1.torrent</link>
             <guid>https://tracker.example/view/1</guid>
             <tracker:seeders>9</tracker:seeders>
             <tracker:infoHash>ABCDEF0123456789ABCDEF0123456789ABCDEF01</tracker:infoHash>
           </item></channel></rss>"#,
    );
    assert_eq!(
        core.call(Call::ReadFeed {
            url: url.to_string(),
            tag: "7".to_string(),
        })
        .unwrap(),
        Reply::Ok
    );
    let event = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::FeedRead { .. }),
        Duration::from_secs(10),
    );
    let EventBody::FeedRead { tag, entries } = &event.body else {
        panic!("{:?}", event.body)
    };
    assert_eq!(tag, "7");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].seeders, Some(9));
    assert_eq!(
        entries[0].info_hash,
        "abcdef0123456789abcdef0123456789abcdef01"
    );
    assert_eq!(entries[0].page, "https://tracker.example/view/1");

    http.push_for("tracker.example", 502, "bad gateway");
    core.call(Call::ReadFeed {
        url: url.to_string(),
        tag: String::new(),
    })
    .unwrap();
    let event = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::DownloadsUnavailable { .. }),
        Duration::from_secs(10),
    );
    let EventBody::DownloadsUnavailable { what, error } = &event.body else {
        panic!("{:?}", event.body)
    };
    assert_eq!(what, "feed");
    assert!(
        matches!(error, CoreError::Service { code, .. } if code == "http_502"),
        "{error:?}"
    );

    assert!(matches!(
        core.call(Call::ReadFeed {
            url: "file:///etc/passwd".to_string(),
            tag: String::new(),
        }),
        Err(CoreError::Invalid { .. })
    ));
}

/// A feed's address can hold a login and an API key, and every event goes to every
/// shell listening and, from Info up, into the stored log. So no event body names the
/// feed: the shell already holds the address in the subscription it opened (#472).
#[test]
fn reading_or_repairing_a_feed_puts_no_login_or_key_in_an_event() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    let feed =
        "https://user:hunter2@t.example/rss?apikey=K0123abcd&t=search&q=Helluva+Boss+S03+TBK";
    let found = r#"<rss><channel>
        <item><title>Helluva.Boss.S03E01.1080p.WEB-DL-TBK</title><link>http://j/dl/1</link></item>
      </channel></rss>"#;
    let empty = r#"<rss><channel><title>t</title></channel></rss>"#;

    http.push_for("t.example", 200, found);
    core.call(Call::ReadFeed {
        url: feed.to_string(),
        tag: "1".to_string(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::FeedRead { .. }),
        Duration::from_secs(10),
    );

    http.push_for(
        "rss/rules",
        200,
        json!({"Helluva Boss": {"enabled": true, "mustContain": "", "mustNotContain": "", "affectedFeeds": [feed]}}).to_string(),
    );
    http.push_for("q=Helluva+Boss+S03+TBK", 200, empty);
    http.push_for("q=Helluva%20Boss%20S03", 200, found);
    http.push_for("rss/setRule", 200, "");
    http.push_for(
        "rss/items",
        200,
        json!({"Helluva Boss": {"uid": "u", "url": feed}}).to_string(),
    );
    http.push_for("rss/removeItem", 200, "");
    http.push_for("rss/addFeed", 200, "");
    let job = started(
        &core,
        Call::RepairSubscription {
            name: "Helluva Boss".to_string(),
        },
    );
    let event = common::wait_job(&c, job);
    assert!(
        matches!(
            &event.body,
            EventBody::SubscriptionRepaired { found: 1, .. }
        ),
        "{:?}",
        event.body
    );

    for e in c.events() {
        let text = serde_json::to_string(&e.body).unwrap();
        assert!(!text.contains("hunter2"), "a login in {text}");
        assert!(!text.contains("K0123abcd"), "an API key in {text}");
    }
}

/// A new subscription's feed can hold a login and an API key too, and `Subscribed` is an
/// Info event, so it goes into the stored log: it names the rule and where it saves, and
/// the shell reads the feed from the rule list (#478).
#[test]
fn subscribing_puts_no_login_or_key_in_an_event() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    add_endpoint(
        &core,
        "feed",
        "https://t.example/rss?apikey=K0123abcd&q={query}",
    );
    http.push_for("app/defaultSavePath", 200, "/media/Anime");
    http.push_for("rss/rules", 200, "{}");
    http.push_for("rss/addFeed", 200, "");
    http.push_for("rss/setRule", 200, "");

    let job = started(
        &core,
        Call::Subscribe {
            query: "Show".to_string(),
            endpoint: "feed".to_string(),
            items: vec![release(1, json!(5))],
            name: Some("Show".to_string()),
            wire_query: None,
            series: None,
        },
    );
    let event = common::wait_job(&c, job);
    let EventBody::Subscribed { result } = &event.body else {
        panic!("{:?}", event.body)
    };
    assert_eq!(result.name, "Show");
    assert_eq!(result.save_path, "/media/Anime/Show");
    // qBittorrent itself is given the key, or its feed could not be read
    let added = http
        .requests()
        .into_iter()
        .find(|r| r.url.ends_with("rss/addFeed"))
        .expect("the feed went in");
    assert!(
        form_of(&added).contains("apikey=K0123abcd"),
        "{}",
        form_of(&added)
    );

    for e in c.events() {
        let text = format!("{} {}", e.message, serde_json::to_string(&e.body).unwrap());
        assert!(!text.contains("K0123abcd"), "an API key in {text}");
    }
}

fn form_of(r: &anibeam_core::net::HttpRequest) -> String {
    match &r.body {
        Some(anibeam_core::net::Body::Form(pairs)) => pairs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&"),
        Some(anibeam_core::net::Body::Json(v)) => v.to_string(),
        Some(anibeam_core::net::Body::Multipart { .. }) => String::new(),
        None => String::new(),
    }
}

/// Unsubscribing with the torrents ticked: the rule and its feed go from
/// qBittorrent with neither torrents nor files (the core takes the torrents
/// itself), and the torrents go from the client with their data kept.
#[test]
fn remove_show_unsubscribes_and_takes_the_torrents_keeping_the_files() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    let feed = "https://tracker.example/rss?q=Frieren";
    http.push_for("app/defaultSavePath", 200, "/srv/TV");
    http.push_for(
        "rss/rules",
        200,
        json!({"Frieren": {"affectedFeeds": [feed], "savePath": "/srv/TV/Frieren"}}).to_string(),
    );
    http.push_for(
        "rss/items",
        200,
        json!({"Frieren": {"uid": "u", "url": feed}}).to_string(),
    );
    http.push_for("rss/removeItem", 200, "");
    http.push_for("rss/removeRule", 200, "");
    http.push_for("torrents/delete", 200, "");

    let job = started(
        &core,
        Call::RemoveShow {
            title: "Frieren".to_string(),
            rule: Some("Frieren".to_string()),
            hashes: vec!["AA".to_string(), " bb ".to_string()],
            torrents: true,
            files: false,
            series: None,
        },
    );
    let event = common::wait_job(&c, job);
    let EventBody::ShowRemoved {
        rule,
        hashes,
        trashed,
        ..
    } = &event.body
    else {
        panic!("{:?}", event.body)
    };
    assert_eq!(rule.as_deref(), Some("Frieren"));
    assert_eq!(hashes, &vec!["aa".to_string(), "bb".to_string()]);
    assert!(trashed.is_empty());

    let requests = http.requests();
    let remove = requests
        .iter()
        .find(|r| r.url.contains("rss/removeRule"))
        .expect("the rule went");
    assert_eq!(form_of(remove), "ruleName=Frieren");
    let item = requests
        .iter()
        .find(|r| r.url.contains("rss/removeItem"))
        .expect("the feed went");
    assert_eq!(form_of(item), "path=Frieren");
    // The rule's removal took no torrents of its own: the one delete is the core's
    let deletes: Vec<_> = requests
        .iter()
        .filter(|r| r.url.contains("torrents/delete"))
        .collect();
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    assert_eq!(form_of(deletes[0]), "hashes=aa|bb&deleteFiles=false");
}

/// A client on another machine: its files are its own, so the core trashes
/// nothing here and has the client delete them with the torrents.
#[test]
fn remove_show_leaves_a_remote_clients_files_to_the_client() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(
        &core,
        DownloadSettings {
            torrent_url: "http://192.0.2.10:8080".to_string(),
            ..settings()
        },
        Some("pw"),
    );
    http.push_for("torrents/delete", 200, "");

    let job = started(
        &core,
        Call::RemoveShow {
            title: "Frieren".to_string(),
            rule: None,
            hashes: vec!["aa".to_string()],
            torrents: true,
            files: true,
            series: None,
        },
    );
    let event = common::wait_job(&c, job);
    let EventBody::ShowRemoved { trashed, .. } = &event.body else {
        panic!("{:?}", event.body)
    };
    assert!(trashed.is_empty());
    let requests = http.requests();
    assert!(!requests.iter().any(|r| r.url.contains("torrents/info")));
    let delete = requests
        .iter()
        .find(|r| r.url.contains("torrents/delete"))
        .expect("the torrents went");
    assert_eq!(form_of(delete), "hashes=aa&deleteFiles=true");
}

/// A file target that holds a library folder refuses the whole removal:
/// the rule and the torrents stay, nothing is moved.
#[test]
fn remove_show_refuses_a_library_root_and_removes_nothing() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    let lib = dir.path().join("lib");
    std::fs::create_dir_all(lib.join("Frieren")).unwrap();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    // A torrent saved into the base with no folder of its own reports the
    // base itself as its content
    http.push_for(
        "torrents/info",
        200,
        json!([{"hash": "cc", "name": "x", "state": "uploading", "progress": 1.0,
                "save_path": dir.path().to_string_lossy(), "content_path": lib.to_string_lossy()}])
        .to_string(),
    );
    let job = started(
        &core,
        Call::RemoveShow {
            title: "Frieren".to_string(),
            rule: Some("Frieren".to_string()),
            hashes: vec!["cc".to_string()],
            torrents: true,
            files: true,
            series: None,
        },
    );
    let failed = common::wait_for(
        &c,
        |e| {
            e.job.as_ref().is_some_and(|j| j.id == job)
                && matches!(e.body, EventBody::JobFailed { .. })
        },
        Duration::from_secs(10),
    );
    let EventBody::JobFailed { error } = &failed.body else {
        panic!("{:?}", failed.body)
    };
    assert!(matches!(error, CoreError::Invalid { .. }), "{error:?}");
    let requests = http.requests();
    assert!(
        !requests.iter().any(|r| r.url.contains("rss/removeRule")),
        "the rule stays"
    );
    assert!(
        !requests.iter().any(|r| r.url.contains("torrents/delete")),
        "the torrents stay"
    );
    assert!(lib.join("Frieren").exists());

    assert!(matches!(
        core.call(Call::RemoveShow {
            title: String::new(),
            rule: None,
            hashes: vec![],
            torrents: true,
            files: false,
            series: None,
        }),
        Err(CoreError::Invalid { .. })
    ));
}

/// The words the endpoint can answer go back into the feed's search: the
/// feed holds what was picked, not every release of the show. A word stays
/// only when the feed still holds every picked release and gets smaller;
/// one that loses a picked release is left to the rule.
#[test]
fn a_locally_narrowed_subscription_probes_the_words_the_endpoint_answers() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    // A plain RSS source behind a search proxy: it answers the query, not the narrowing
    add_endpoint(&core, "proxied", "http://127.0.0.1:9117/x?q={query}");
    http.push_for("app/defaultSavePath", 200, "/media/TV");

    let tbk4 = "Helluva.Boss.S03E04.A.Trial.of.Errors.1080p.AMZN.WEB-DL.H264-TBK";
    let tbk5 = "Helluva.Boss.S03E05.The.Auction.1080p.AMZN.WEB-DL.H264-TBK";
    let item =
        |t: &str, n: u32| format!("<item><title>{t}</title><link>http://j/dl/{n}</link></item>");
    let channel = |items: &[String]| format!("<rss><channel>{}</channel></rss>", items.join(""));
    let narrow = "http://127.0.0.1:9117/x?q=Helluva+Boss+S03+TBK+1080p";
    let wide = "http://127.0.0.1:9117/x?q=Helluva+Boss+S03";
    let tight = "http://127.0.0.1:9117/x?q=Helluva%20Boss%20S03%20TBK";
    // The subscription first goes in as asked, reading the narrow feed
    http.push_for("rss/rules", 200, "{}");
    http.push_for("rss/addFeed", 200, "");
    http.push_for("rss/setRule", 200, "");
    http.push_for(
        "q=Helluva+Boss+S03",
        200,
        channel(&[
            item(tbk4, 1),
            item(tbk5, 2),
            item("Helluva.Boss.S03E04.1080p.HEVC.x265-MeGusta", 3),
            item("Hazbin Hotel Season 1 [1080p]", 4),
        ]),
    );
    http.push_for("S03%20TBK%201080p", 200, channel(&[item(tbk4, 1)]));
    http.push_for("S03%20TBK", 200, channel(&[item(tbk4, 1), item(tbk5, 2)]));
    http.push_for(
        "rss/rules",
        200,
        json!({"Helluva Boss": {"enabled": true, "mustContain": "", "mustNotContain": "", "affectedFeeds": [narrow],
                                "savePath": "/media/TV/Helluva Boss"}}).to_string(),
    );
    http.push_for("rss/setRule", 200, "");
    http.push_for(
        "rss/items",
        200,
        json!({"Helluva Boss": {"uid": "u", "url": narrow}}).to_string(),
    );
    http.push_for("rss/removeItem", 200, "");
    http.push_for("rss/addFeed", 200, "");

    let picked: Vec<Release> = [tbk4, tbk5]
        .iter()
        .map(|t| serde_json::from_value(json!({"title": t, "link": "http://j/dl/x"})).unwrap())
        .collect();
    let job = started(
        &core,
        Call::Subscribe {
            query: "Helluva Boss S03 TBK 1080p".to_string(),
            endpoint: "proxied".to_string(),
            items: picked,
            name: Some("Helluva Boss".to_string()),
            wire_query: Some("Helluva Boss S03".to_string()),
            series: None,
        },
    );
    let event = common::wait_job(&c, job);
    let EventBody::Subscribed { result } = &event.body else {
        panic!("{:?}", event.body)
    };
    // The event names no feed (#478); the rule reads `tight`, as the requests below show.
    assert_eq!(result.feed_url, "");
    assert_eq!(result.must_contain, "TBK 1080p");
    let added = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("rss/addFeed"))
        .last()
        .unwrap();
    assert_eq!(form_of(&added), format!("url={tight}&path=Helluva Boss"));
    let _ = wide;
}

/// A rule whose feed finds nothing: the core shortens the feed's search
/// word by word until the endpoint answers, keeps the dropped words in the
/// rule, and swaps the feed in the order a fresh subscription does.
#[test]
fn repair_shortens_an_empty_feed_until_it_answers_and_keeps_the_words() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));
    let broken = "http://127.0.0.1:9117/x?apikey=K&t=search&q=Helluva.Boss.+S03+TBK";
    let empty = r#"<rss><channel><title>proxied</title></channel></rss>"#;
    let six = r#"<rss><channel>
        <item><title>Helluva.Boss.S03E01.1080p.WEB-DL-TBK</title><link>http://j/dl/1</link></item>
        <item><title>Helluva.Boss.S03E01.1080p.HEVC.x265-MeGusta</title><link>http://j/dl/2</link></item>
      </channel></rss>"#;
    http.push_for(
        "rss/rules",
        200,
        json!({"Helluva.Boss.": {"enabled": true, "mustContain": "", "mustNotContain": "", "affectedFeeds": [broken]}}).to_string(),
    );
    http.push_for("q=Helluva.Boss.+S03+TBK", 200, empty);
    http.push_for("q=Helluva.Boss.%20S03", 200, six);
    http.push_for("rss/setRule", 200, "");
    http.push_for(
        "rss/items",
        200,
        json!({"Helluva.Boss.": {"uid": "u", "url": broken}}).to_string(),
    );
    http.push_for("rss/removeItem", 200, "");
    http.push_for("rss/addFeed", 200, "");

    let job = started(
        &core,
        Call::RepairSubscription {
            name: "Helluva.Boss.".to_string(),
        },
    );
    let event = common::wait_job(&c, job);
    let EventBody::SubscriptionRepaired {
        must_contain,
        found,
        ..
    } = &event.body
    else {
        panic!("{:?}", event.body)
    };
    assert_eq!(must_contain, "TBK");
    assert_eq!(*found, 2);
    let added = http
        .requests()
        .into_iter()
        .find(|r| r.url.contains("rss/addFeed"))
        .unwrap();
    assert!(
        form_of(&added)
            .starts_with("url=http://127.0.0.1:9117/x?apikey=K&t=search&q=Helluva.Boss.%20S03&"),
        "{}",
        form_of(&added)
    );
    let rss: Vec<String> = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("/rss/"))
        .map(|r| r.url.rsplit('/').next().unwrap_or("").to_string())
        .collect();
    assert_eq!(
        rss,
        vec!["rules", "setRule", "items", "removeItem", "addFeed"]
    );
}

/// A fresh install settles the torrent client on first use: a qBittorrent
/// that answers at the address is the user's, and with none Anibeam starts
/// its own (a fake qbittorrent-nox here) and points the settings at it.
/// Both cases live in one test because the bundled binary is named through
/// a process-wide variable.
#[test]
fn a_fresh_install_uses_the_qbittorrent_it_finds_or_starts_its_own() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.let_sandbox_find_torrent_clients();
    http.push_for("app/version", 200, "v5.1.2");
    http.push_for("app/version", 200, "v5.1.2");
    let job = started(&core, Call::TestTorrentClient);
    common::wait_job(&c, job);
    let status = downloads_status(&core);
    assert_eq!(status.settings.torrent_mode, TorrentMode::Existing);
    assert!(status.torrent.connected);
    core.shutdown();

    let bin = tempfile::tempdir().unwrap();
    let nox = bin.path().join("qbittorrent-nox");
    std::fs::write(
        &nox,
        format!(
            "#!/bin/sh\necho \"$*\" > '{}'\nexec sleep 5\n",
            bin.path().join("args").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&nox, std::fs::Permissions::from_mode(0o755)).unwrap();
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    core.use_own_qbittorrent(Some(nox));
    core.let_sandbox_find_torrent_clients();
    // Nothing at the stock address, nothing on the new port until it starts
    http.fail_next("connection refused");
    http.fail_next("connection refused");
    http.push_for("app/version", 200, "v5.1.2");
    http.push_for("app/version", 200, "v5.1.2");
    let job = started(&core, Call::TestTorrentClient);
    common::wait_job(&c, job);
    let status = downloads_status(&core);
    assert_eq!(status.settings.torrent_mode, TorrentMode::Managed);
    assert_eq!(status.settings.torrent_username, "anibeam");
    assert!(status.torrent.connected, "{}", status.torrent.message);
    let port = status
        .settings
        .torrent_url
        .strip_prefix("http://127.0.0.1:")
        .expect("a loopback address")
        .to_string();
    let args = captured(bin.path(), "args");
    assert!(args.contains(&format!("--webui-port={port}")), "{args}");
    let profile = dir.path().join("data").join("qbittorrent");
    assert!(
        args.contains(&format!("--profile={}", profile.display())),
        "{args}"
    );
    // qBittorrent's own name for a custom profile's settings file
    let name = if cfg!(any(windows, target_os = "macos")) {
        "qBittorrent.ini"
    } else {
        "qBittorrent.conf"
    };
    let conf = std::fs::read_to_string(profile.join("qBittorrent/config").join(name)).unwrap();
    assert!(conf.contains(&format!("WebUI\\Port={port}\n")), "{conf}");
    assert!(conf.contains("WebUI\\LocalHostAuth=false\n"), "{conf}");

    // Asked to pick again while its own runs, it keeps its own on the same
    // port rather than taking it for the user's client.
    let mut again = status.settings.clone();
    again.torrent_mode = TorrentMode::Auto;
    save(&core, again, None);
    for _ in 0..4 {
        http.push_for("app/version", 200, "v5.1.2");
    }
    let job = started(&core, Call::TestTorrentClient);
    common::wait_job(&c, job);
    let settled = downloads_status(&core).settings;
    assert_eq!(settled.torrent_mode, TorrentMode::Managed);
    assert_eq!(settled.torrent_url, status.settings.torrent_url);
    core.shutdown();
}

/// A download that asks for download in order and to replace episode 2:
/// the order is set once the client lists the torrent, and the old episode
/// 2 goes to the trash only after the new file has finished; episodes 1
/// and 3 are never touched. The trash lands in the test's own data home.
#[test]
fn a_replacing_download_is_set_in_order_and_trashes_the_old_file_only_when_the_new_one_is_done() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.path().join("share")) };
    save(&core, settings(), Some("pw"));

    let lib = dir.path().join("lib");
    let show = lib.join("Sousou no Frieren");
    std::fs::create_dir_all(&show).unwrap();
    let old = |n: u32| show.join(format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv"));
    for n in 1..=3 {
        std::fs::write(old(n), b"x").unwrap();
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    let mut item = release(2, Value::Null);
    item.title = "[Kumo-Subs] Sousou no Frieren - 02 [1080p]".to_string();
    let hash = format!("{:040}", 2);
    http.push_for("app/defaultSavePath", 200, "/dl");
    http.push_for("torrents/add", 200, "Ok.");
    let job = started(
        &core,
        Call::DownloadReleasesWith {
            items: vec![item.clone()],
            name: Some("Sousou no Frieren".to_string()),
            options: DownloadOptions {
                sequential: true,
                provider: "keyed".to_string(),
                series: Some(1),
                replace: vec![ReplaceItem {
                    item: 0,
                    episodes: vec![2],
                }],
                cancel: Vec::new(),
                rolling: None,
                needs_video: false,
            },
        },
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(&done.body, EventBody::TorrentsAdded { .. }),
        "{:?}",
        done.body
    );

    let new_torrent = |progress: f64| {
        json!([{"hash": hash, "name": "[Kumo-Subs] Sousou no Frieren - 02 [1080p]", "state": "downloading",
                "progress": progress, "size": 100, "save_path": "/dl/Frieren",
                "content_path": "/dl/Frieren/[Kumo-Subs] Sousou no Frieren - 02 [1080p].mkv",
                "added_on": 1, "completion_on": -1, "seq_dl": false}])
        .to_string()
    };
    let new_file = |progress: f64| {
        json!([{"name": "[Kumo-Subs] Sousou no Frieren - 02 [1080p].mkv", "size": 100,
                "progress": progress, "priority": 1}])
        .to_string()
    };

    // Round one: half done. In order gets switched on; nothing is trashed.
    http.push_for("torrents/info", 200, new_torrent(0.5));
    http.push_for("torrents/info", 200, new_torrent(0.5));
    http.push_for("torrents/files", 200, new_file(0.5));
    http.push_for("torrents/files", 200, new_file(0.5));
    http.push_for("torrents/toggleSequentialDownload", 200, "");
    http.push_for("transfer/info", 200, json!({}).to_string());
    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { torrents, .. } if torrents.len() == 1 && torrents[0].progress < 1.0),
        Duration::from_secs(10),
    );
    let toggles: Vec<_> = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("toggleSequentialDownload"))
        .collect();
    assert_eq!(toggles.len(), 1, "switched on once");
    assert_eq!(form_of(&toggles[0]), format!("hashes={hash}"));
    for n in 1..=3 {
        assert!(
            old(n).exists(),
            "episode {n} stays while the new one downloads"
        );
    }

    // Round two: finished. Only the old episode 2 goes; order is not asked again.
    http.push_for("torrents/info", 200, new_torrent(1.0));
    http.push_for("torrents/files", 200, new_file(1.0));
    http.push_for("transfer/info", 200, json!({}).to_string());
    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { torrents, .. } if torrents.len() == 1 && torrents[0].progress >= 1.0),
        Duration::from_secs(10),
    );
    assert!(!old(2).exists(), "the replaced episode went to the trash");
    assert!(
        old(1).exists() && old(3).exists(),
        "no other episode is touched"
    );
    let toggles = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("toggleSequentialDownload"))
        .count();
    assert_eq!(toggles, 1, "still the one toggle");
}

const REPLACING_HASH: &str = "0123456789abcdef0123456789abcdef01234567";

/// Asks for episode 2 of a library show again, from a magnet link that replaces the file it
/// has. Returns that file and the one of episode 1.
fn replace_from_magnet(
    http: &FakeHttp,
    dir: &Path,
    core: &Core,
    c: &anibeam_core::events::Collector,
    needs_video: bool,
) -> [PathBuf; 2] {
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("share")) };
    save(core, settings(), Some("pw"));
    let lib = dir.join("lib");
    let show = lib.join("Example Show");
    std::fs::create_dir_all(&show).unwrap();
    let old = [2, 1].map(|n| show.join(format!("[Old] Example Show - {n:02} (1080p).mkv")));
    for path in &old {
        std::fs::write(path, b"x").unwrap();
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    http.push_for("app/defaultSavePath", 200, "/dl");
    http.push_for("torrents/add", 200, "Ok.");
    let job = started(
        core,
        Call::DownloadReleasesWith {
            items: vec![Release {
                title: "[New] Example Show - 02 [1080p]".to_string(),
                link: format!("magnet:?xt=urn:btih:{REPLACING_HASH}"),
                ..release(2, Value::Null)
            }],
            name: Some("Example Show".to_string()),
            options: DownloadOptions {
                series: Some(1),
                replace: vec![ReplaceItem {
                    item: 0,
                    episodes: vec![2],
                }],
                rolling: Some(false),
                needs_video,
                ..Default::default()
            },
        },
    );
    common::wait_job(c, job);
    old
}

/// The client's list with the replacing torrent in it.
fn replacing_torrent(state: &str, progress: f64) -> String {
    json!([{"hash": REPLACING_HASH, "name": "[New] Example Show - 02 [1080p]", "state": state,
            "progress": progress, "size": 100, "save_path": "/dl/Example Show",
            "content_path": "/dl/Example Show/[New] Example Show - 02 [1080p].mkv",
            "added_on": 1, "completion_on": -1, "seq_dl": false}])
    .to_string()
}

fn replacing_file() -> String {
    json!([{"name": "[New] Example Show - 02 [1080p].mkv", "size": 100, "progress": 1.0,
            "priority": 1}])
    .to_string()
}

/// A magnet's torrent the client lists only on a later read (#1240): the reads after the add
/// go on until it shows, and the old file goes to the trash.
#[test]
fn a_magnet_the_client_lists_late_still_replaces_the_old_file() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    http.push_for("torrents/info", 200, "[]");
    http.push_for("torrents/info", 200, replacing_torrent("uploading", 1.0));
    http.push_for("torrents/files", 200, replacing_file());
    let [old, other] = replace_from_magnet(&http, dir.path(), &core, &c, false);
    common::wait_for(
        &c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-downloads-replaced")
        },
        Duration::from_secs(20),
    );
    assert!(!old.exists(), "the replaced episode went to the trash");
    assert!(other.exists(), "no other episode is touched");
    core.shutdown();
}

/// A list read before the torrent showed up, but handled after another read bound it, is no
/// sign that the person removed it.
#[test]
fn a_bound_magnet_missing_from_an_older_list_still_replaces_the_old_file() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    http.push_for("torrents/info", 200, replacing_torrent("metaDL", 0.0));
    http.push_for("torrents/info", 200, "[]");
    // Asked for by its hash, it is there
    http.push_for("torrents/info", 200, replacing_torrent("metaDL", 0.0));
    http.push_for("torrents/info", 200, replacing_torrent("uploading", 1.0));
    http.push_for("torrents/files", 200, "[]");
    for _ in 0..3 {
        http.push_for("torrents/files", 200, replacing_file());
    }
    let [old, _] = replace_from_magnet(&http, dir.path(), &core, &c, true);
    common::wait_for(
        &c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-downloads-replaced")
        },
        Duration::from_secs(20),
    );
    assert!(!old.exists(), "the replaced episode went to the trash");
    core.shutdown();
}

/// A magnet's torrent the client listed and the person then removed (#1240) replaces nothing,
/// not even when the same magnet is added again.
#[test]
fn a_magnet_removed_after_it_was_listed_replaces_nothing() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    http.push_for("torrents/info", 200, replacing_torrent("metaDL", 0.0));
    // Gone from the list, and still gone when asked for by its hash
    http.push_for("torrents/info", 200, "[]");
    http.push_for("torrents/info", 200, "[]");
    let [old, _] = replace_from_magnet(&http, dir.path(), &core, &c, true);
    let reads = || {
        http.requests()
            .iter()
            .filter(|r| r.url.contains("torrents/info"))
            .count()
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while reads() < 3 {
        assert!(Instant::now() < deadline, "the client was not asked again");
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(500));

    http.push_for("torrents/info", 200, replacing_torrent("uploading", 1.0));
    for _ in 0..3 {
        http.push_for("torrents/files", 200, replacing_file());
    }
    http.push_for("transfer/info", 200, json!({}).to_string());
    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { torrents, .. } if torrents.len() == 1),
        Duration::from_secs(10),
    );
    assert!(old.exists(), "the old file stays");
    core.shutdown();
}

/// Getting episodes for a show already in the library saves them straight
/// into its folder, wherever it is; a download for no show, or to a client
/// on another machine, goes under the client's save folder.
#[test]
fn episodes_for_a_library_show_are_saved_into_its_folder() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));

    let lib = dir.path().join("TV");
    let show = lib.join("Avatar Seven Havens");
    std::fs::create_dir_all(&show).unwrap();
    std::fs::write(show.join("Avatar.Seven.Havens.S01E01.1080p.mkv"), b"x").unwrap();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    let mut item = release(11, Value::Null);
    item.title = "Avatar.Seven.Havens.S01E11.1080p.x265-ELiTE".to_string();
    let get = |series: Option<u64>| {
        http.push_for("app/defaultSavePath", 200, "/srv/TV");
        http.push_for("torrents/add", 200, "Ok.");
        let job = started(
            &core,
            Call::DownloadReleasesWith {
                items: vec![item.clone()],
                name: Some("Avatar Seven Havens".to_string()),
                options: DownloadOptions {
                    series,
                    rolling: Some(false),
                    ..Default::default()
                },
            },
        );
        common::wait_job(&c, job);
        let adds: Vec<_> = http
            .requests()
            .into_iter()
            .filter(|r| r.url.ends_with("torrents/add"))
            .collect();
        form_of(adds.last().unwrap())
            .split('&')
            .find_map(|kv| kv.strip_prefix("savepath="))
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(get(Some(1)), show.to_string_lossy());
    assert_eq!(get(None), "/srv/TV/Avatar Seven Havens");
    // A client on another machine names its paths its own way
    save(
        &core,
        DownloadSettings {
            torrent_url: "http://seedbox.example:8080".to_string(),
            ..settings()
        },
        Some("pw"),
    );
    assert_eq!(get(Some(1)), "/srv/TV/Avatar Seven Havens");
    core.shutdown();
}

/// Deleting an episode takes the torrent that held it out of the client (#266), so the same
/// release can be got again: a season pack whose folder held it goes, its data kept; a
/// torrent saved straight into the library folder goes only when its own file list names
/// the file; one still downloading, or of another show, stays.
#[test]
fn deleting_an_episode_removes_the_torrent_that_held_it() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.path().join("share")) };
    save(&core, settings(), None);
    let lib = std::fs::canonicalize(dir.path()).unwrap().join("lib");
    let show = lib.join("Sousou no Frieren");
    std::fs::create_dir_all(&show).unwrap();
    let ep = |n: u32| show.join(format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv"));
    for n in 1..=2 {
        std::fs::write(ep(n), b"x").unwrap();
    }
    std::fs::write(lib.join("Other.mkv"), b"x").unwrap();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let series = common::cards(&core, Tab::All, true)
        .into_iter()
        .find(|s| s.path.ends_with("Sousou no Frieren"))
        .expect("the show is in the library");
    let file = match core.call(Call::GetSeries { series: series.id }).unwrap() {
        Reply::SeriesDetail { detail } => {
            detail
                .episodes
                .into_iter()
                .find(|e| e.number == 1.0)
                .expect("episode 1")
                .file
        }
        other => panic!("{other:?}"),
    };

    let lib_s = lib.to_string_lossy().into_owned();
    let show_s = show.to_string_lossy().into_owned();
    let torrent = |hash: &str, progress: f64, save: &str, content: &str| {
        json!({"hash": hash, "name": hash, "state": "uploading", "progress": progress, "size": 1,
               "save_path": save, "content_path": content})
    };
    http.push_for(
        "torrents/info",
        200,
        json!([
            torrent("aa", 1.0, &lib_s, &show_s),
            torrent("bb", 0.5, &lib_s, &show_s),
            torrent("cc", 1.0, &lib_s, &lib_s),
            torrent("dd", 1.0, &lib_s, &format!("{lib_s}/Something Else")),
        ])
        .to_string(),
    );
    http.push_for(
        "torrents/files?hash=cc",
        200,
        json!([{"name": "Other.mkv", "size": 1, "progress": 1.0, "priority": 1}]).to_string(),
    );
    http.push_for(
        "torrents/files?hash=aa",
        200,
        json!([{"name": "Sousou no Frieren/[Lumen] Sousou no Frieren - 01 (1080p).mkv",
                "size": 1, "progress": 1.0, "priority": 1}])
        .to_string(),
    );
    http.push_for("torrents/delete", 200, "");

    core.call(Call::DeleteEpisodes {
        series: series.id,
        files: vec![file],
        stop_following: false,
        stop_downloading: Vec::new(),
    })
    .unwrap();
    assert!(!ep(1).exists() && ep(2).exists());

    let started = Instant::now();
    let delete = loop {
        if let Some(r) = http
            .requests()
            .into_iter()
            .find(|r| r.url.contains("torrents/delete"))
        {
            break r;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "no torrent was removed"
        );
        std::thread::sleep(Duration::from_millis(25));
    };
    assert_eq!(form_of(&delete), "hashes=aa&deleteFiles=false");
    core.shutdown();
}

/// A library with one followed show, two episodes on disk, and qBittorrent holding two rules:
/// the show's own and another's. The show's id and its files.
fn followed_show(
    dir: &Path,
    core: &Core,
    c: &anibeam_core::events::Collector,
    http: &FakeHttp,
) -> (u64, Vec<u64>) {
    save(core, settings(), Some("pw"));
    let lib = std::fs::canonicalize(dir).unwrap().join("lib");
    let show = lib.join("Sousou no Frieren");
    std::fs::create_dir_all(&show).unwrap();
    for n in 1..=2 {
        std::fs::write(
            show.join(format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv")),
            b"x",
        )
        .unwrap();
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let series = common::cards(core, Tab::All, true)
        .into_iter()
        .find(|s| s.path.ends_with("Sousou no Frieren"))
        .expect("the show is in the library");
    let files = match core.call(Call::GetSeries { series: series.id }).unwrap() {
        Reply::SeriesDetail { detail } => detail.episodes.into_iter().map(|e| e.file).collect(),
        other => panic!("{other:?}"),
    };
    let rules = json!({
        "Frieren": {"affectedFeeds": ["http://feeds.example/rss?q=frieren"],
                    "savePath": show.to_string_lossy()},
        "Other Show": {"affectedFeeds": ["http://feeds.example/rss?q=other"],
                       "savePath": "/downloads/Other Show"},
    })
    .to_string();
    // Read to find the show's rules, then again by the removal
    for _ in 0..2 {
        http.push_for("rss/rules", 200, rules.clone());
        http.push_for("torrents/info", 200, "[]");
    }
    http.push_for("app/defaultSavePath", 200, "/downloads");
    http.push_for(
        "rss/items",
        200,
        json!({
            "Frieren": {"uid": "f", "url": "http://feeds.example/rss?q=frieren"},
            "Other Show": {"uid": "o", "url": "http://feeds.example/rss?q=other"},
        })
        .to_string(),
    );
    http.push_for("rss/removeItem", 200, "");
    http.push_for("rss/removeRule", 200, "");
    (series.id, files)
}

/// Delete all stops following the show (#1483): its rule leaves qBittorrent with the files,
/// and another show's rule stays.
#[test]
fn delete_all_stops_following_the_show() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let (series, files) = followed_show(dir.path(), &core, &c, &http);

    core.call(Call::DeleteEpisodes {
        series,
        files,
        stop_following: true,
        stop_downloading: Vec::new(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SubscriptionRemoved { name } if name == "Frieren"),
        Duration::from_secs(10),
    );
    let requests = http.requests();
    let removes: Vec<String> = requests
        .iter()
        .filter(|r| r.url.contains("rss/removeRule"))
        .map(form_of)
        .collect();
    assert_eq!(removes, ["ruleName=Frieren"]);
    assert!(
        !requests.iter().any(|r| r.url.contains("torrents/delete")),
        "the files stay"
    );
    core.shutdown();
}

/// Delete watched, or any delete that is not Delete all, leaves the follow alone (#1483).
#[test]
fn deleting_episodes_keeps_the_follow() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let (series, files) = followed_show(dir.path(), &core, &c, &http);

    let job = started(
        &core,
        Call::DeleteEpisodes {
            series,
            files: files[..1].to_vec(),
            stop_following: false,
            stop_downloading: Vec::new(),
        },
    );
    common::wait_job(&c, job);
    // An unfollow runs off the call: time for one to have asked, were it started
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        !http.requests().iter().any(|r| r.url.contains("rss/")),
        "the rules were not touched"
    );
    core.shutdown();
}

/// Delete all stops the downloads of the episodes its sheet named as still downloading
/// (#1495), so none finishes and brings the show back: a torrent of one such episode goes
/// with its file, as does one that finished since the sheet opened. A batch goes without its
/// data and loses only the named episode's file, so an extra in it stays. A torrent on an
/// episode the sheet did not name, or of another show, stays.
#[test]
fn delete_all_stops_the_downloads_it_named() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.path().join("share")) };
    save(&core, settings(), None);
    let lib = std::fs::canonicalize(dir.path()).unwrap().join("lib");
    let show = lib.join("Sousou no Frieren");
    std::fs::create_dir_all(&show).unwrap();
    let ep = |n: u32| show.join(format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv"));
    for n in 1..=2 {
        std::fs::write(ep(n), b"x").unwrap();
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let series = common::cards(&core, Tab::All, true)
        .into_iter()
        .find(|s| s.path.ends_with("Sousou no Frieren"))
        .expect("the show is in the library");
    let file = match core.call(Call::GetSeries { series: series.id }).unwrap() {
        Reply::SeriesDetail { detail } => {
            detail
                .episodes
                .into_iter()
                .find(|e| e.number == 1.0)
                .expect("episode 1")
                .file
        }
        other => panic!("{other:?}"),
    };
    // A batch the client is still writing: episode 5, and a creditless opening already whole
    let batch = show.join("Batch");
    std::fs::create_dir_all(&batch).unwrap();
    let ep5 = batch.join("[Lumen] Sousou no Frieren - 05 (1080p).mkv");
    let ncop = batch.join("[Lumen] Sousou no Frieren - NCOP (1080p).mkv");
    std::fs::write(&ep5, b"x").unwrap();
    std::fs::write(&ncop, b"x").unwrap();

    let show_s = show.to_string_lossy().into_owned();
    let torrent = |hash: &str, name: &str, progress: f64, save: &str, content: &str| {
        json!({"hash": hash, "name": name, "state": "downloading", "progress": progress,
               "size": 1, "save_path": save, "content_path": content})
    };
    let single = |hash: &str, n: u32, progress: f64| {
        torrent(
            hash,
            &format!("[Lumen] Sousou no Frieren - {n:02} (1080p).mkv"),
            progress,
            &show_s,
            &ep(n).to_string_lossy(),
        )
    };
    let list = json!([
        single("bb", 2, 0.4),
        // Finished between the sheet opening and the confirm
        single("ee", 4, 1.0),
        // Started since the sheet opened: not named
        single("cc", 3, 0.4),
        torrent(
            "ff",
            "[Lumen] Sousou no Frieren (Batch)",
            0.5,
            &show_s,
            &batch.to_string_lossy()
        ),
        torrent(
            "dd",
            "[Lumen] Other Show - 02 (1080p).mkv",
            0.4,
            "/downloads/Other Show",
            "/downloads/Other Show/[Lumen] Other Show - 02 (1080p).mkv"
        ),
    ])
    .to_string();
    // One read for the torrents of the trashed files, one for the downloads to stop
    http.push_for("torrents/info", 200, list.clone());
    http.push_for("torrents/info", 200, list);
    http.push_for(
        "torrents/files?hash=ff",
        200,
        json!([
            {"name": "Batch/[Lumen] Sousou no Frieren - 05 (1080p).mkv",
             "size": 1, "progress": 0.3, "priority": 1},
            {"name": "Batch/[Lumen] Sousou no Frieren - NCOP (1080p).mkv",
             "size": 1, "progress": 1.0, "priority": 1},
        ])
        .to_string(),
    );
    http.push_for("torrents/delete", 200, "");
    http.push_for("torrents/delete", 200, "");

    core.call(Call::DeleteEpisodes {
        series: series.id,
        files: vec![file],
        stop_following: false,
        stop_downloading: vec![2, 4, 5],
    })
    .unwrap();
    assert!(!ep(1).exists());

    let deletes = || -> Vec<String> {
        http.requests()
            .iter()
            .filter(|r| r.url.contains("torrents/delete"))
            .map(form_of)
            .collect()
    };
    let started = Instant::now();
    while deletes().len() < 2 {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the downloads were not stopped: {:?}",
            deletes()
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        deletes(),
        vec![
            "hashes=bb|ee&deleteFiles=true".to_string(),
            "hashes=ff&deleteFiles=false".to_string(),
        ]
    );
    assert!(!ep5.exists(), "the named episode of the batch is deleted");
    assert!(ncop.exists(), "the extra the sheet did not name stays");
    core.shutdown();
}

/// A film still downloading counts as the film it carries (#1500): its card and its one
/// episode show the download, whatever number the file's name reads as, and Delete all
/// stops that torrent and deletes its data. Another film's torrent stays. A film in a folder
/// torrent goes like a batch: the torrent without its data, and only the film's video, so
/// the booklet beside it stays.
#[test]
fn delete_all_stops_a_films_download() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.path().join("share")) };
    save(&core, settings(), None);
    let lib = std::fs::canonicalize(dir.path()).unwrap().join("lib");
    let movies = lib.join("Movies");
    std::fs::create_dir_all(&movies).unwrap();
    let film = movies.join("[Lumen] Hoshizora no Tegami (2019) (1080p).mkv");
    let other = movies.join("[Lumen] Kaze no Tayori (2021) (1080p).mkv");
    std::fs::write(&film, b"x").unwrap();
    std::fs::write(&other, b"x").unwrap();
    let folder = movies.join("Ame no Shirabe (2020)");
    std::fs::create_dir_all(&folder).unwrap();
    let boxed = folder.join("Ame no Shirabe (2020).mkv");
    let booklet = folder.join("Booklet.pdf");
    std::fs::write(&boxed, b"x").unwrap();
    std::fs::write(&booklet, b"x").unwrap();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let series = common::cards(&core, Tab::All, true)
        .into_iter()
        .find(|s| s.path == film.to_string_lossy())
        .expect("the film is in the library");
    assert_eq!(series.kind, SeriesKind::Movie);
    let boxed_series = common::cards(&core, Tab::All, true)
        .into_iter()
        .find(|s| s.path == boxed.to_string_lossy())
        .expect("the boxed film is in the library");

    let movies_s = movies.to_string_lossy().into_owned();
    let torrent = |hash: &str, path: &std::path::Path| {
        json!({"hash": hash, "name": path.file_name().unwrap().to_string_lossy(),
               "state": "downloading", "progress": 0.4, "size": 1,
               "save_path": movies_s, "content_path": path.to_string_lossy()})
    };
    let list = json!([
        torrent("aa", &film),
        torrent("bb", &other),
        torrent("ff", &folder)
    ])
    .to_string();
    let files = json!([
        {"name": "Ame no Shirabe (2020)/Ame no Shirabe (2020).mkv",
         "size": 1, "progress": 0.3, "priority": 1},
        {"name": "Ame no Shirabe (2020)/Booklet.pdf",
         "size": 1, "progress": 1.0, "priority": 1},
    ])
    .to_string();
    for _ in 0..3 {
        http.push_for("torrents/files?hash=ff", 200, files.clone());
    }
    http.push_for("torrents/info", 200, list.clone());
    http.push_for("transfer/info", 200, json!({}).to_string());
    assert_eq!(core.call(Call::ListTorrents).unwrap(), Reply::Ok);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::TorrentsRead { .. }),
        Duration::from_secs(10),
    );
    let detail = match core.call(Call::GetSeries { series: series.id }).unwrap() {
        Reply::SeriesDetail { detail } => detail,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        detail.card.downloading,
        vec![EpisodeDownload {
            number: 1,
            progress: 0.4
        }],
        "the film is downloading"
    );
    assert_eq!(
        detail
            .episodes
            .iter()
            .map(|e| e.downloading)
            .collect::<Vec<_>>(),
        vec![Some(0.4)],
        "its file is not playable yet"
    );
    let boxed_detail = match core
        .call(Call::GetSeries {
            series: boxed_series.id,
        })
        .unwrap()
    {
        Reply::SeriesDetail { detail } => detail,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        boxed_detail.card.downloading,
        vec![EpisodeDownload {
            number: 1,
            progress: 0.3
        }],
        "a boxed film downloads at its video's progress"
    );

    http.push_for("torrents/info", 200, list.clone());
    http.push_for("torrents/delete", 200, "");
    core.call(Call::DeleteEpisodes {
        series: series.id,
        files: Vec::new(),
        stop_following: false,
        stop_downloading: vec![1],
    })
    .unwrap();
    let deletes = || -> Vec<String> {
        http.requests()
            .iter()
            .filter(|r| r.url.contains("torrents/delete"))
            .map(form_of)
            .collect()
    };
    let started = Instant::now();
    while deletes().is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the film's download was not stopped"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(deletes(), vec!["hashes=aa&deleteFiles=true".to_string()]);

    http.push_for("torrents/info", 200, list);
    http.push_for("torrents/delete", 200, "");
    core.call(Call::DeleteEpisodes {
        series: boxed_series.id,
        files: Vec::new(),
        stop_following: false,
        stop_downloading: vec![1],
    })
    .unwrap();
    let started = Instant::now();
    while deletes().len() < 2 {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the boxed film's download was not stopped"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(deletes()[1], "hashes=ff&deleteFiles=false");
    assert!(!boxed.exists(), "the film's video is deleted");
    assert!(booklet.exists(), "the booklet the sheet did not name stays");
    core.shutdown();
}

/// A pasted magnet that turns out to hold no video (#1391): once the client knows its files a
/// notice says Anibeam cannot play it, and it moves to the Downloads folder, the sandbox's own
/// here. A film that holds one stays where it went, with nothing said.
#[test]
fn a_download_with_no_video_is_said_and_moved_to_the_downloads_folder() {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(), Some("pw"));

    let hash = "0123456789abcdef0123456789abcdef01234567";
    let link = format!("magnet:?xt=urn:btih:{hash}&dn=Example%20Album%20%5BFLAC%5D");
    let listed = |name: &str| {
        json!([{"hash": hash, "name": name, "state": "downloading", "progress": 0.1, "size": 100,
                "save_path": "/dl/Example Show", "content_path": format!("/dl/Example Show/{name}"),
                "added_on": 1, "completion_on": -1, "seq_dl": false}])
        .to_string()
    };
    http.push_for("app/defaultSavePath", 200, "/dl");
    http.push_for("torrents/add", 200, "Ok.");
    http.push_for("torrents/info", 200, listed("Example Album [FLAC]"));
    http.push_for(
        "torrents/files",
        200,
        json!([{"name": "Example Album [FLAC]/01 Opening.flac", "size": 90, "progress": 0.1, "priority": 1},
               {"name": "Example Album [FLAC]/cover.jpg", "size": 10, "progress": 0.1, "priority": 1}])
        .to_string(),
    );
    http.push_for("torrents/setLocation", 200, "");
    let job = started(
        &core,
        Call::DownloadReleasesWith {
            items: vec![Release {
                title: "Example Album [FLAC]".to_string(),
                link: link.clone(),
                ..release(1, Value::Null)
            }],
            name: Some("Example Show".to_string()),
            options: DownloadOptions {
                needs_video: true,
                rolling: Some(false),
                ..Default::default()
            },
        },
    );
    common::wait_job(&c, job);
    let said = common::wait_for(
        &c,
        |e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id == "core-downloads-no-video-moved")
        },
        Duration::from_secs(20),
    );
    assert_eq!(said.level, Level::Warn);
    let downloads = dir.path().join("state").join("home").join("Downloads");
    let moves: Vec<_> = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("torrents/setLocation"))
        .collect();
    assert_eq!(moves.len(), 1);
    assert_eq!(
        form_of(&moves[0]),
        format!("hashes={hash}&location={}", downloads.display())
    );
    assert!(downloads.is_dir(), "the folder is made for it");

    // A film with a video in it is left where it went
    let film = "fedcba9876543210fedcba9876543210fedcba98";
    http.push_for("app/defaultSavePath", 200, "/films");
    http.push_for("torrents/add", 200, "Ok.");
    http.push_for(
        "torrents/info",
        200,
        json!([{"hash": film, "name": "Example Film (2001)", "state": "downloading", "progress": 0.1,
                "size": 100, "save_path": "/films", "content_path": "/films/Example Film (2001)",
                "added_on": 1, "completion_on": -1, "seq_dl": false}])
        .to_string(),
    );
    http.push_for(
        "torrents/files",
        200,
        json!([{"name": "Example Film (2001)/Example Film (2001).mkv", "size": 100, "progress": 0.1, "priority": 1}])
            .to_string(),
    );
    let job = started(
        &core,
        Call::DownloadMovie {
            link: format!("magnet:?xt=urn:btih:{film}&dn=Example%20Film%20(2001)"),
            needs_video: true,
        },
    );
    common::wait_job(&c, job);
    let deadline = Instant::now() + Duration::from_secs(20);
    while http
        .requests()
        .iter()
        .filter(|r| r.url.contains("torrents/files"))
        .count()
        < 2
    {
        assert!(
            Instant::now() < deadline,
            "the film's files were never read"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    core.shutdown();
    let moves = http
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("torrents/setLocation"))
        .count();
    assert_eq!(moves, 1, "the film stays");
    let notices = c
        .events()
        .into_iter()
        .filter(|e| {
            e.plain_words
                .as_ref()
                .is_some_and(|w| w.id.starts_with("core-downloads-no-video"))
        })
        .count();
    assert_eq!(notices, 1);
}
