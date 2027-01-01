//! Several people on one tailnet (#562, #631): the host answers each device as the
//! profile of the Tailscale user it belongs to. The owner's devices see the owner's
//! progress, a friend's tablet sees the friend's own, and a device the host cannot tie to
//! anyone gets nothing. The asking address is set per server with `MockConnectInfo`, as
//! in `host_trust.rs`.

mod common;
mod fixtures;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::*;
use axum::extract::connect_info::MockConnectInfo;

/// The owner (user 100) has this machine and a phone; a friend (user 200) has a tablet;
/// the laptop names no user.
const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.70.1.2"]},
        "nodekey:bb": {"ID": "nTablet", "HostName": "tab", "UserID": 200, "TailscaleIPs": ["100.70.1.3"]},
        "nodekey:cc": {"ID": "nLaptop", "HostName": "lap", "TailscaleIPs": ["100.70.1.4"]}
    },
    "User": {
        "100": {"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"},
        "200": {"ID": 200, "LoginName": "friend@example.com", "DisplayName": "Friend"}
    }
}"#;

const PHONE: &str = "100.70.1.2";
const TABLET: &str = "100.70.1.3";
const LAPTOP: &str = "100.70.1.4";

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

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap()
}

fn get(rt: &tokio::runtime::Runtime, url: &str) -> (u16, serde_json::Value) {
    rt.block_on(async {
        let r = client().get(url).send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or_default())
    })
}

fn call(rt: &tokio::runtime::Runtime, base: &str, call: &Call) -> (u16, serde_json::Value) {
    let body = serde_json::to_vec(call).unwrap();
    rt.block_on(async {
        let r = client()
            .post(format!("{base}{}", anibeam_host_api::CALL))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or_default())
    })
}

/// The episode keys a snapshot says are watched.
fn watched(rt: &tokio::runtime::Runtime, base: &str) -> Vec<String> {
    let (status, body) = get(rt, &format!("{base}{}", anibeam_host_api::SNAPSHOT));
    assert_eq!(status, 200, "{body}");
    let mut keys: Vec<String> = body["series"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["episodes"].as_array().cloned().unwrap_or_default())
        .filter(|e| e["watched"].as_bool() == Some(true))
        .map(|e| e["key"].as_str().unwrap().to_string())
        .collect();
    keys.sort();
    keys
}

/// Opens a file and plays it to the end over the host, as a phone's player does.
fn play_through(rt: &tokio::runtime::Runtime, base: &str, file: u64) -> u64 {
    let (status, reply) = call(rt, base, &Call::OpenPlayback { file });
    assert_eq!(status, 200, "{reply}");
    let session = reply["Playback"]["session"]["session"].as_u64().unwrap();
    let (status, reply) = call(
        rt,
        base,
        &Call::ClosePlayback {
            session,
            position: 1400.0,
            reason: CloseReason::Ended,
        },
    );
    assert_eq!(status, 200, "{reply}");
    session
}

#[test]
fn each_person_on_the_tailnet_sees_their_own_progress() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    let now = anibeam_core::time::now_secs();
    let files: Vec<u64> = (1..=3)
        .map(|n| {
            fixtures::insert_episode_file(
                &core,
                series,
                &format!("/lib/Show/Episode {n}.mkv"),
                f64::from(n),
                now,
            )
        })
        .collect();
    // The owner watched episode 1 here, on this machine's own player.
    fixtures::insert_completed(&core, series, "1", now - 60);

    let phone = serve_as(&rt, &core, PHONE);
    let tablet = serve_as(&rt, &core, TABLET);
    assert_eq!(
        watched(&rt, &phone),
        vec!["1"],
        "the owner's phone is the owner"
    );
    assert!(
        watched(&rt, &tablet).is_empty(),
        "the friend starts with nothing"
    );

    // The friend plays episode 2 to the end on the tablet: it is theirs alone.
    play_through(&rt, &tablet, files[1]);
    // A snapshot is kept for thirty seconds, so a fresh server reads it anew.
    let tablet_later = serve_as(&rt, &core, TABLET);
    assert_eq!(watched(&rt, &tablet_later), vec!["2"]);
    assert_eq!(
        watched(&rt, &serve_as(&rt, &core, PHONE)),
        vec!["1"],
        "the owner's phone does not see the friend's episode"
    );
    let owner = match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => detail,
        other => panic!("{other:?}"),
    };
    let mine: Vec<f64> = owner
        .episodes
        .iter()
        .filter(|e| e.watched)
        .map(|e| e.number)
        .collect();
    assert_eq!(mine, vec![1.0], "the desktop still shows the owner's own");
    let profiles: Vec<(i64, String)> = core
        .store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT p.id, p.name FROM completed c JOIN profiles p ON p.id = c.profile_id
                 WHERE c.episode_key = '2'",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap();
    assert_eq!(profiles, vec![(2, "Friend".to_string())]);

    // The friend has no tracker account here, so a mark has nowhere to go and never
    // reaches the owner's; and an owner's session is not the friend's to move.
    let (status, _) = call(
        &rt,
        &tablet,
        &Call::MarkEpisode {
            series,
            episode: 2.0,
            season: None,
        },
    );
    assert_eq!(status, 422);
    let mine = play_open(&rt, &phone, files[2]);
    let (status, _) = call(
        &rt,
        &tablet,
        &Call::Tick {
            session: mine,
            position: 10.0,
            paused: false,
        },
    );
    assert_eq!(
        status, 422,
        "a session the tablet did not open is not found"
    );

    // A second close of the tablet's own session is quiet, as it is for the owner.
    let theirs = play_through(&rt, &tablet, files[0]);
    let (status, _) = call(
        &rt,
        &tablet,
        &Call::ClosePlayback {
            session: theirs,
            position: 1400.0,
            reason: CloseReason::Ended,
        },
    );
    assert_eq!(status, 200);
    // Not interested is the owner's list.
    let (status, _) = call(
        &rt,
        &tablet,
        &Call::SetNotInterested {
            anilist_id: 1,
            not_interested: true,
        },
    );
    assert_eq!(status, 422);
}

fn play_open(rt: &tokio::runtime::Runtime, base: &str, file: u64) -> u64 {
    let (status, reply) = call(rt, base, &Call::OpenPlayback { file });
    assert_eq!(status, 200, "{reply}");
    reply["Playback"]["session"]["session"].as_u64().unwrap()
}

#[test]
fn a_device_the_host_cannot_tie_to_a_person_gets_nothing() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let laptop = serve_as(&rt, &core, LAPTOP);
    let (status, body) = get(&rt, &format!("{laptop}{}", anibeam_host_api::SNAPSHOT));
    assert_eq!(status, 403);
    assert_eq!(
        body["error"].as_str(),
        Some(
            "That computer cannot tell whose device this is on the tailnet, so it does not answer."
        )
    );
}

/// Downloads fill the host's disk, so only the owner's devices may send them (#733): a
/// friend's tablet is refused at the door, and the owner's phone reaches the core, which
/// answers for itself. The owner's call carries no releases, so nothing is ever handed
/// to a torrent client here.
#[test]
fn only_the_owners_devices_download_to_the_host() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let release: Release = serde_json::from_value(serde_json::json!({
        "title": "[Group] Show - 01 (1080p).mkv",
        "link": "magnet:?xt=urn:btih:0000000000000000000000000000000000000000",
    }))
    .unwrap();
    let download = |items: Vec<Release>| Call::DownloadReleasesWith {
        items,
        name: Some("Show".into()),
        options: DownloadOptions::default(),
    };

    let features = |base: &str| -> Vec<String> {
        let (_, hello) = get(&rt, &format!("{base}{}", anibeam_host_api::HELLO));
        serde_json::from_value(hello["features"].clone()).unwrap()
    };
    let tablet = serve_as(&rt, &core, TABLET);
    assert!(
        !features(&tablet)
            .iter()
            .any(|f| f == anibeam_host_api::FEATURE_DOWNLOADS),
        "a friend's device is not offered downloads"
    );
    let (status, body) = call(&rt, &tablet, &download(vec![release]));
    assert_eq!(status, 403, "{body}");
    assert_eq!(
        body["error"].as_str(),
        Some(anibeam_core::host::stream::DOWNLOADS_OWNER_ONLY)
    );
    let follow = Call::Subscribe {
        query: "Show".into(),
        endpoint: "feed".into(),
        items: Vec::new(),
        name: None,
        wire_query: None,
        series: None,
        to: Vec::new(),
    };
    assert_eq!(call(&rt, &tablet, &follow).0, 403);

    let phone = serve_as(&rt, &core, PHONE);
    assert!(
        features(&phone)
            .iter()
            .any(|f| f == anibeam_host_api::FEATURE_DOWNLOADS)
    );
    let (status, body) = call(&rt, &phone, &download(Vec::new()));
    assert_eq!(status, 422, "the core's own answer, not the door's: {body}");
    assert_eq!(
        body["core"]["Invalid"]["field"].as_str(),
        Some("items"),
        "{body}"
    );
}

/// #663: the host runs on a computer tagged in the tailnet's ACLs, which reports no
/// person as its own. Until the person names their Tailscale user, every device is the
/// owner's, as before profiles; once they do, profile 1 takes that user and a friend's
/// tablet gets its own progress, as on an untagged computer.
#[test]
fn on_a_tagged_computer_the_person_picks_which_user_is_theirs() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    let tagged = String::from_utf8(STATUS.to_vec()).unwrap().replace(
        r#""UserID": 100, "TailscaleIPs": ["100.64.0.1"]"#,
        r#""UserID": 900, "Tags": ["tag:server"], "TailscaleIPs": ["100.64.0.1"]"#,
    );
    core.set_tailscale_status(Some(tagged.into_bytes()));
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    let now = anibeam_core::time::now_secs();
    fixtures::insert_episode_file(&core, series, "/lib/Show/Episode 1.mkv", 1.0, now);
    fixtures::insert_completed(&core, series, "1", now - 60);

    assert_eq!(
        watched(&rt, &serve_as(&rt, &core, TABLET)),
        vec!["1"],
        "nobody picked: the tablet is answered as the owner"
    );
    // A pick the page saved from a stale copy of the preferences never undoes it.
    let Reply::Preferences { preferences: stale } = core.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    core.call(Call::SetTailnetOwner { user: "100".into() })
        .unwrap();
    core.call(Call::SetPreferences { preferences: stale })
        .unwrap();

    assert_eq!(watched(&rt, &serve_as(&rt, &core, PHONE)), vec!["1"]);
    assert!(
        watched(&rt, &serve_as(&rt, &core, TABLET)).is_empty(),
        "the friend's tablet now has its own profile"
    );
    let owner: (String, String) = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT tailnet_user, name FROM profiles WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap();
    assert_eq!(owner, ("100".to_string(), "Owner".to_string()));
}

/// #632: a friend's tablet hands over the AniList sign-in it made itself. It is checked
/// with AniList, kept as the friend's, and the friend's marks go to it; the owner's
/// accounts stay as they were, and the owner cannot be signed out from the tablet.
#[test]
fn a_person_on_the_tailnet_connects_their_own_tracker() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let http = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    fixtures::media(77, "Show").insert(&core);
    fixtures::match_series(&core, series, Some(77), None);
    let tablet = serve_as(&rt, &core, TABLET);
    let phone = serve_as(&rt, &core, PHONE);
    // Who the tablet becomes known as, before anything else.
    assert_eq!(
        get(&rt, &format!("{tablet}{}", anibeam_host_api::HELLO)).0,
        200
    );

    http.push_json(
        200,
        serde_json::json!({ "data": { "Viewer": { "id": 9, "name": "friend" } } }),
    );
    let (status, reply) = call(
        &rt,
        &tablet,
        &Call::HandOverTracker {
            tracker: Tracker::Anilist,
            access_token: "friend-token".into(),
            refresh_token: None,
            expires_at: None,
            client_id: Some("123".into()),
        },
    );
    assert_eq!(status, 200, "{reply}");
    assert_eq!(reply["Trackers"]["state"]["anilist"]["username"], "friend");
    assert_eq!(reply["Trackers"]["state"]["anilist"]["connected"], true);

    // The owner's own state is untouched, and the owner's phone sees the owner's.
    let mine = match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => state,
        other => panic!("{other:?}"),
    };
    assert!(!mine.anilist.connected);
    let (status, reply) = call(&rt, &phone, &Call::GetTrackers);
    assert_eq!(status, 200, "{reply}");
    assert_eq!(reply["Trackers"]["state"]["anilist"]["connected"], false);
    let (status, reply) = call(&rt, &tablet, &Call::GetTrackers);
    assert_eq!(status, 200, "{reply}");
    assert_eq!(reply["Trackers"]["state"]["anilist"]["username"], "friend");

    // The friend's mark reads the friend's list and writes it with the friend's token.
    http.push_json(
        200,
        serde_json::json!({ "data": { "MediaList": { "progress": 1, "status": "CURRENT" } } }),
    );
    http.push_json(
        200,
        serde_json::json!({ "data": { "SaveMediaListEntry": { "progress": 2, "status": "CURRENT", "updatedAt": 1900000000 } } }),
    );
    let (status, reply) = call(
        &rt,
        &tablet,
        &Call::MarkEpisode {
            series,
            episode: 2.0,
            season: None,
        },
    );
    assert_eq!(status, 200, "{reply}");
    let job = reply["Started"]["job"].as_u64().unwrap();
    common::wait_job(&c, job);
    let entries: Vec<(i64, i64)> = core
        .store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT profile_id, progress FROM tracker_entries WHERE media_id = 77 ORDER BY profile_id",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap();
    assert_eq!(entries, vec![(2, 2)], "only the friend's list moved");
    let tokens: Vec<String> = http
        .requests()
        .iter()
        .filter_map(|r| {
            r.headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
        })
        .map(|(_, v)| v.clone())
        .collect();
    assert!(!tokens.is_empty());
    assert!(
        tokens.iter().all(|t| t.contains("friend-token")),
        "{tokens:?}"
    );

    // Signing out from the tablet signs the friend out, never the owner.
    let (status, _) = call(
        &rt,
        &tablet,
        &Call::DisconnectTracker {
            tracker: Tracker::Anilist,
        },
    );
    assert_eq!(status, 200);
    let (_, reply) = call(&rt, &tablet, &Call::GetTrackers);
    assert_eq!(reply["Trackers"]["state"]["anilist"]["connected"], false);
}

fn profiles(core: &Arc<Core>) -> (Vec<ProfileEntry>, bool, Vec<TailnetPerson>, String) {
    match core.call(Call::ListProfiles).unwrap() {
        Reply::Profiles {
            profiles,
            tagged,
            users,
            owner_user,
        } => (profiles, tagged, users, owner_user),
        other => panic!("{other:?}"),
    }
}

/// #1785: Settings lists every profile, the owner's first, with the devices the host
/// serves each and the trackers they connected; on a tagged computer it also offers
/// the people who could own it, Tailscale's tagged-devices user left out.
#[test]
fn settings_lists_each_profile_with_its_devices() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    // The friend's tablet asks once, which makes their profile.
    watched(&rt, &serve_as(&rt, &core, TABLET));
    let (list, tagged, users, picked) = profiles(&core);
    let shown: Vec<(u64, &str, bool, u32, bool)> = list
        .iter()
        .map(|p| {
            (
                p.id,
                p.name.as_str(),
                p.owner,
                p.devices,
                p.anilist || p.mal,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [(1, "Owner", true, 1, false), (2, "Friend", false, 1, false)]
    );
    assert!(!tagged);
    assert_eq!(picked, "");
    let names: Vec<&str> = users.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["Friend", "Owner"]);

    let tagged_status = String::from_utf8(STATUS.to_vec()).unwrap().replace(
        r#""UserID": 100, "TailscaleIPs": ["100.64.0.1"]"#,
        r#""UserID": 900, "Tags": ["tag:server"], "TailscaleIPs": ["100.64.0.1"]"#,
    );
    let tagged_users = tagged_status.replace(
        r#""User": {"#,
        r#""User": {"900": {"ID": 900, "LoginName": "tagged-devices", "DisplayName": "Tagged Devices"},"#,
    );
    core.set_tailscale_status(Some(tagged_users.into_bytes()));
    core.call(Call::ListTailnetDevices).unwrap();
    // The read runs on a worker; the next list sees it.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !profiles(&core).1 {
        assert!(
            std::time::Instant::now() < deadline,
            "the tagged read never landed"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    core.call(Call::SetTailnetOwner { user: "100".into() })
        .unwrap();
    let (_, tagged, users, picked) = profiles(&core);
    assert!(tagged);
    assert_eq!(picked, "100");
    let names: Vec<(&str, bool)> = users.iter().map(|u| (u.name.as_str(), u.owner)).collect();
    assert_eq!(names, [("Friend", false), ("Owner", true)]);
}
