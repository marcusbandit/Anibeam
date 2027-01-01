//! A download aimed at the host, and an episode sent there (#1779): two cores, one
//! serving its real router on loopback and the other reading it as its host.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anibeam_core::*;
use axum::extract::connect_info::MockConnectInfo;

fn serve(rt: &tokio::runtime::Runtime, core: &Arc<Core>) -> String {
    let me: SocketAddr = "127.0.0.1:40000".parse().unwrap();
    let app = core.host_router().layer(MockConnectInfo(me));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

/// Two episodes of each show in the library folder under `dir`, scanned in.
fn shows(dir: &std::path::Path, core: &Core, c: &anibeam_core::events::Collector, names: &[&str]) {
    for name in names {
        let folder = dir.join("lib").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=2 {
            std::fs::write(
                folder.join(format!("[Group] {name} - {n:02} (1080p).mkv")),
                format!("{name} {n}").repeat(64),
            )
            .unwrap();
        }
    }
    core.call(Call::AddSource {
        path: dir.join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
}

/// The target a host is picked as.
fn aimed(host: &HostTarget) -> Target {
    Target::host(&host.id, &host.device)
}

/// The host as this device reads it.
fn the_host(core: &Core) -> HostTarget {
    let Reply::Targets { hosts } = core.call(Call::ListTargets).unwrap() else {
        panic!()
    };
    assert_eq!(hosts.len(), 1, "{hosts:#?}");
    hosts.into_iter().next().unwrap()
}

fn episodes(core: &Core, title: &str) -> Vec<Episode> {
    let card = common::cards(core, Tab::All, false)
        .into_iter()
        .find(|c| c.title == title)
        .unwrap_or_else(|| panic!("no {title}"));
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series: card.id }).unwrap()
    else {
        panic!()
    };
    detail.episodes
}

fn exec(core: &Core, sql: &'static str) {
    core.store()
        .write(move |c| {
            c.execute_batch(sql)?;
            Ok(())
        })
        .unwrap();
}

fn rows(core: &Core, sql: &'static str) -> Vec<(String, i64)> {
    core.store()
        .read(move |c| {
            let mut st = c.prepare(sql)?;
            let out = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(out)
        })
        .unwrap()
}

fn failed(c: &anibeam_core::events::Collector, job: u64) -> Option<CoreError> {
    let event = common::wait_job(c, job);
    match event.body {
        EventBody::JobFailed { error } => Some(error),
        _ => None,
    }
}

#[test]
fn an_episode_goes_to_the_host_with_its_progress_and_its_file() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    shows(a_dir.path(), &a, &a_c, &["Show"]);
    shows(b_dir.path(), &b, &b_c, &["Other"]);
    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base]);
    let host = the_host(&a);
    assert!(host.receives && host.downloads, "{host:?}");

    let ours = episodes(&a, "Show");
    let (first, second) = (ours[0].file, ours[1].file);
    // Episode 1 half watched here; the show is series 1 on this device.
    exec(
        &a,
        "INSERT INTO views (series_id, episode_key, at) VALUES (1, '1', 1800000100);
         INSERT INTO resume_points (series_id, episode_key, position, duration, at)
             VALUES (1, '1', 300, 1400, 1800000100);",
    );

    // Without its file, a show the host does not hold has nowhere to land.
    let job = common::started(
        &a,
        Call::SendToHost {
            file: second,
            to: aimed(&host),
            copy: false,
        },
    );
    assert!(failed(&a_c, job).is_some(), "the history went to no show");

    // A friend's device, or the owner's phone, never sends through this one.
    for profile in [1, 7] {
        let call = Call::SendToHost {
            file: first,
            to: aimed(&host),
            copy: true,
        };
        assert!(a.call_as(profile, call).is_err(), "profile {profile} sent");
    }

    // With its file: it lands beside the host's own shows, and its progress with it.
    let job = common::started(
        &a,
        Call::SendToHost {
            file: first,
            to: aimed(&host),
            copy: true,
        },
    );
    assert!(failed(&a_c, job).is_none(), "{:#?}", a_c.events());
    let sent = common::wait_for(
        &a_c,
        |e| matches!(e.body, EventBody::SentToHost { .. }),
        Duration::from_secs(5),
    );
    let EventBody::SentToHost { copied, merged, .. } = sent.body else {
        unreachable!()
    };
    assert!(copied);
    assert!(merged > 0, "nothing merged");

    let landed = b_dir.path().join("lib/Show/[Group] Show - 01 (1080p).mkv");
    let mine = a_dir.path().join("lib/Show/[Group] Show - 01 (1080p).mkv");
    assert_eq!(
        std::fs::read(&landed).unwrap(),
        std::fs::read(&mine).unwrap()
    );

    assert_eq!(
        episodes(&b, "Show").len(),
        1,
        "only the episode that was sent"
    );
    assert_eq!(
        rows(
            &b,
            "SELECT episode_key, CAST(position AS INTEGER) FROM resume_points"
        ),
        [("1".to_string(), 300)]
    );

    // This device keeps its own file and rows.
    assert!(mine.exists());
    assert_eq!(episodes(&a, "Show").len(), 2);

    // Now the host holds the show, so the history alone can follow.
    exec(
        &a,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '2', 1800000200);",
    );
    let job = common::started(
        &a,
        Call::SendToHost {
            file: second,
            to: aimed(&host),
            copy: false,
        },
    );
    assert!(failed(&a_c, job).is_none(), "{:#?}", a_c.events());
    assert_eq!(
        rows(&b, "SELECT episode_key, at FROM completed"),
        [("2".to_string(), 1800000200)]
    );
}

#[test]
fn a_download_aimed_at_the_host_is_answered_there() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    shows(a_dir.path(), &a, &a_c, &["Show"]);
    shows(b_dir.path(), &b, &b_c, &["Other"]);
    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base]);
    let host = the_host(&a);

    let release: Release = serde_json::from_value(serde_json::json!({
        "title": "[Group] Show - 03 (1080p).mkv",
        "link": "magnet:?xt=urn:btih:0000000000000000000000000000000000000000",
    }))
    .unwrap();
    let to = |target: Target| DownloadOptions {
        to: vec![target],
        ..DownloadOptions::default()
    };

    // A host is found by its id: a name alone, even the right one, reaches nothing.
    let job = common::started(
        &a,
        Call::DownloadReleasesWith {
            items: vec![release.clone()],
            name: Some("Show".into()),
            options: to(Target::host("elsewhere", &host.device)),
        },
    );
    let Some(CoreError::Service { code, .. }) = failed(&a_c, job) else {
        panic!("sent by its name")
    };
    assert_eq!(code, "away");

    // The host's core runs the download as its own: its job starts there, not here.
    let job = common::started(
        &a,
        Call::DownloadReleasesWith {
            items: vec![release],
            name: Some("Show".into()),
            options: to(aimed(&host)),
        },
    );
    // The sandbox has no torrent client: the host says so, and the words name the host.
    let there = |e: Option<CoreError>| {
        let Some(CoreError::Service { service, code, .. }) = e else {
            panic!("{e:?}");
        };
        assert_eq!((&*service, &*code), ("host", "failed-there"));
    };
    there(failed(&a_c, job));
    let jobs_there = || {
        b_c.events()
            .iter()
            .filter_map(|e| e.job.as_ref().filter(|j| j.kind == JobKind::Download))
            .map(|j| j.id)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    assert_eq!(jobs_there(), 1);

    // A film goes there the same way.
    let job = common::started(
        &a,
        Call::DownloadMovie {
            link: "magnet:?xt=urn:btih:0000000000000000000000000000000000000001".into(),
            needs_video: false,
            provider: String::new(),
            to: vec![aimed(&host)],
        },
    );
    there(failed(&a_c, job));
    assert_eq!(jobs_there(), 2);
}

/// Sends the file at `path` from this device, and what became of it.
fn send(
    a: &Core,
    a_c: &anibeam_core::events::Collector,
    path: &std::path::Path,
    host: &HostTarget,
    copy: bool,
) -> Result<(), CoreError> {
    // As the scan wrote it: `join("a/b")` keeps its `/` on Windows.
    let path = path
        .components()
        .collect::<std::path::PathBuf>()
        .to_string_lossy()
        .into_owned();
    let file = a
        .store()
        .read(move |c| {
            Ok(
                c.query_row("SELECT id FROM files WHERE path = ?1", [&path], |r| {
                    r.get::<_, i64>(0)
                })?,
            )
        })
        .unwrap();
    let job = a.call(Call::SendToHost {
        file: file as u64,
        to: aimed(host),
        copy,
    })?;
    let Reply::Started { job } = job else {
        panic!("{job:?}")
    };
    failed(a_c, job).map_or(Ok(()), Err)
}

fn said(e: Result<(), CoreError>) -> String {
    match e {
        Err(CoreError::Service {
            service,
            code,
            message,
        }) if service == "host" => {
            format!("{code}: {message}")
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_season_folder_lands_under_its_own_show_and_only_a_reachable_one() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    let seasons = |dir: &std::path::Path, show: &str, seasons: &[u32]| {
        for season in seasons {
            let folder = dir.join("lib").join(show).join(format!("Season {season}"));
            std::fs::create_dir_all(&folder).unwrap();
            for n in 1..=2 {
                std::fs::write(
                    folder.join(format!("{show} S{season:02}E{n:02}.mkv")),
                    format!("{show} {season} {n}").repeat(64),
                )
                .unwrap();
            }
        }
    };
    // One season on disk, so each series is the show's own folder.
    seasons(a_dir.path(), "Moon Garden", &[2]);
    seasons(a_dir.path(), "Quiet Harbor", &[1, 2]);
    seasons(b_dir.path(), "Paper Lanterns", &[2]);
    shows(a_dir.path(), &a, &a_c, &[]);
    shows(b_dir.path(), &b, &b_c, &[]);
    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base]);
    let host = the_host(&a);

    let mine = a_dir
        .path()
        .join("lib/Moon Garden/Season 2/Moon Garden S02E01.mkv");
    // The other show's second season is not this one's: nothing to put progress on.
    assert!(said(send(&a, &a_c, &mine, &host, false)).starts_with("conflict: "));
    send(&a, &a_c, &mine, &host, true).unwrap();
    let there = b_dir.path().join("lib");
    assert!(
        there
            .join("Moon Garden/Season 2/Moon Garden S02E01.mkv")
            .exists()
    );
    assert_eq!(
        std::fs::read_dir(there.join("Paper Lanterns/Season 2"))
            .unwrap()
            .count(),
        2,
        "the other show is as it was"
    );
    // Held now, so it takes the progress, and this device's own drive may be away for it.
    let second = mine.with_file_name("Moon Garden S02E02.mkv");
    std::fs::rename(&second, a_dir.path().join("away.mkv")).unwrap();
    send(&a, &a_c, &second, &host, false).unwrap();
    std::fs::rename(a_dir.path().join("away.mkv"), &second).unwrap();

    // A show of two seasons here is one of a single season there: its own folder, and its
    // progress on its own episode.
    let first = a_dir
        .path()
        .join("lib/Quiet Harbor/Season 2/Quiet Harbor S02E01.mkv");
    exec(
        &a,
        "INSERT INTO completed (series_id, episode_key, at)
             SELECT series_id, episode_key, 1800000300 FROM files
             WHERE path LIKE '%Quiet Harbor S02%'",
    );
    send(&a, &a_c, &first, &host, true).unwrap();
    let next = first.with_file_name("Quiet Harbor S02E02.mkv");
    send(&a, &a_c, &next, &host, true).unwrap();
    assert_eq!(
        std::fs::read_dir(there.join("Quiet Harbor/Season 2"))
            .unwrap()
            .count(),
        2
    );
    assert_eq!(
        rows(
            &b,
            "SELECT f.path, c.at FROM completed c
             JOIN files f ON f.series_id = c.series_id AND f.episode_key = c.episode_key
             ORDER BY f.path"
        )
        .len(),
        2
    );

    // The host's drive is not plugged in: nothing is written where it would hide.
    exec(&b, "UPDATE sources SET available = 0");
    assert!(said(send(&a, &a_c, &second, &host, true)).starts_with("conflict: "));
    assert!(
        !there
            .join("Moon Garden/Season 2/Moon Garden S02E02.mkv")
            .exists()
    );
}

#[test]
fn an_offer_is_taken_only_from_the_tailnet_and_a_given_up_copy_leaves_nothing() {
    use anibeam_host_api as wire;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    shows(dir.path(), &core, &c, &["Other"]);
    core.set_tailscale_status(Some(
        br#"{"BackendState": "Running",
            "Self": {"ID": "nSelf", "HostName": "desk", "Online": true, "TailscaleIPs": ["100.64.0.1"]},
            "Peer": {}}"#
            .to_vec(),
    ));
    let near = serve(&rt, &core);
    let far = common::serve_host(&rt, &core, "198.51.100.9", false);
    let far_at: SocketAddr = far.trim_start_matches("http://").parse().unwrap();
    let offer = wire::Offer {
        document: serde_json::json!({
            "format": "anibeam-export", "version": 2,
            "series": [{"kind": "series", "path": "D:\\Anime\\Quiet Harbor"}],
        })
        .to_string(),
        name: "Quiet Harbor".into(),
        folder: "Quiet Harbor".into(),
        guessed: false,
        spans: false,
        number: Some(1.0),
        season: None,
        extra: false,
        file: "Quiet Harbor - 01.mkv".into(),
        size: 8,
        copy: true,
    };
    let http = reqwest::Client::new();
    let phone = wire::proof::DeviceKey::from_seed([7; 32]);
    let hello: wire::Hello = rt.block_on(async {
        http.get(format!("{near}{}", wire::HELLO))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert!(hello.features.iter().any(|f| f == wire::FEATURE_RECEIVE));
    anibeam_core::host::keys::pair(
        core.host(),
        &phone.public(),
        "pixel",
        Some(Default::default()),
    )
    .unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    rt.block_on(async {
        // A paired device off the tailnet is answered, but neither offered this nor given it.
        let path = wire::proof::with_address(wire::HELLO, &far_at);
        let proof = phone.sign(&hello.key, now, "n1", "GET", &path);
        let there: wire::Hello = http
            .get(format!("{far}{path}"))
            .header(wire::proof::HEADER, proof)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        // Answered in full, yet away from home it is offered neither downloads (#558) nor
        // this.
        assert!(!there.limited);
        assert!(!there.features.iter().any(|f| f == wire::FEATURE_HISTORY));
        assert!(!there.features.iter().any(|f| f == wire::FEATURE_DOWNLOADS));
        assert!(!there.features.iter().any(|f| f == wire::FEATURE_RECEIVE));
        // Signed for this address and these very bytes, so nothing but the receive rule
        // turns it away.
        let body = serde_json::to_vec(&offer).unwrap();
        let path = wire::proof::with_address(wire::RECEIVE, &far_at);
        let path = wire::proof::with_body(&path, &body);
        let proof = phone.sign(&hello.key, now, "n2", "POST", &path);
        let refused = http
            .post(format!("{far}{path}"))
            .header(wire::proof::HEADER, proof)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), 403);
        let why: serde_json::Value = refused.json().await.unwrap();
        let words = anibeam_core::i18n::tr("core-send-tailnet-only", &[]);
        assert_eq!(why["core"]["Service"]["message"], words, "{why}");

        // From the tailnet it is taken. A name that would climb or hold a separator is not.
        let post = |offer: wire::Offer| {
            http.post(format!("{near}{}", wire::RECEIVE))
                .json(&offer)
                .send()
        };
        for folder in ["../out", "D:\\Anime\\Quiet Harbor", ""] {
            let bad = wire::Offer {
                folder: folder.into(),
                ..offer.clone()
            };
            assert_eq!(post(bad).await.unwrap().status(), 409, "{folder}");
        }
        let took: wire::Received = post(offer.clone()).await.unwrap().json().await.unwrap();
        let path = format!("{near}{}", wire::receive_path(&took.token.unwrap()));
        let half = http
            .put(format!("{path}?at=0"))
            .body("1234")
            .send()
            .await
            .unwrap();
        assert!(half.status().is_success());
        let folder = dir.path().join("lib/Quiet Harbor");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert!(
            http.delete(&path)
                .send()
                .await
                .unwrap()
                .status()
                .is_success()
        );
        assert!(!folder.exists(), "the part and the folder made for it");
        let late = http.put(format!("{path}?at=4")).body("5678").send().await;
        assert_eq!(late.unwrap().status(), 409);
    });
}

/// Whose computer the host is decides who may send to it. A tagged one with no owner picked
/// counts every device as the owner's elsewhere, and so does one whose tailnet cannot be
/// read; neither takes an episode.
#[test]
fn an_episode_is_taken_only_while_the_host_knows_its_owner() {
    use anibeam_host_api as wire;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    shows(dir.path(), &core, &c, &["Other"]);
    let reached_from = |ip: &str| {
        let from: SocketAddr = format!("{ip}:40000").parse().unwrap();
        let app = core.host_router().layer(MockConnectInfo(from));
        rt.block_on(async {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = l.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(l, app).await });
            format!("http://{at}")
        })
    };
    let status = |tags: &str| {
        format!(
            r#"{{"BackendState": "Running",
                "Self": {{"ID": "nSelf", "UserID": 100, {tags} "TailscaleIPs": ["100.64.0.1"]}},
                "Peer": {{
                    "nodekey:aa": {{"ID": "nPhone", "HostName": "phone", "UserID": 100, "TailscaleIPs": ["100.64.0.2"]}},
                    "nodekey:bb": {{"ID": "nTab", "HostName": "tab", "UserID": 200, "TailscaleIPs": ["100.64.0.3"]}}
                }},
                "User": {{
                    "100": {{"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"}},
                    "200": {{"ID": 200, "LoginName": "friend@example.com", "DisplayName": "Friend"}}
                }}}}"#
        )
        .into_bytes()
    };
    let http = reqwest::Client::new();
    let offer = wire::Offer {
        document: serde_json::json!({
            "format": "anibeam-export", "version": 2,
            "series": [{"kind": "series", "path": "/anime/Quiet Harbor"}],
        })
        .to_string(),
        name: "Quiet Harbor".into(),
        folder: "Quiet Harbor".into(),
        guessed: false,
        spans: false,
        number: Some(1.0),
        season: None,
        extra: false,
        file: "Quiet Harbor - 01.mkv".into(),
        size: 8,
        copy: true,
    };
    // Whether the hello offers it, and each of the three routes' answer.
    let ask = |ip: &str| {
        let at = reached_from(ip);
        rt.block_on(async {
            let hello: wire::Hello = http
                .get(format!("{at}{}", wire::HELLO))
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            let posted = http
                .post(format!("{at}{}", wire::RECEIVE))
                .json(&offer)
                .send()
                .await
                .unwrap();
            let status = posted.status();
            let said: serde_json::Value = posted.json().await.unwrap();
            let token = format!("{at}{}", wire::receive_path("none"));
            let put = http.put(format!("{token}?at=0")).body("1234").send().await;
            let gone = http.delete(&token).send().await;
            for (route, reply) in [("put", put), ("delete", gone)] {
                assert_eq!(
                    reply.unwrap().status() == 403,
                    status == 403,
                    "{route} from {ip} answers as the offer does"
                );
            }
            let offered = hello.features.iter().any(|f| f == wire::FEATURE_RECEIVE);
            assert_eq!(offered, status.is_success(), "the hello from {ip}");
            (status.is_success(), said)
        })
    };
    let refused = |ip: &str, why: &str| {
        let (taken, said) = ask(ip);
        assert!(!taken, "taken from {ip}");
        let words = anibeam_core::i18n::tr(why, &[]);
        assert_ne!(words, why, "no such message");
        assert_eq!(said["core"]["Service"]["message"], words, "{ip}");
    };

    core.set_tailscale_status(Some(status("")));
    assert!(ask("100.64.0.2").0, "the owner's own device");
    refused("100.64.0.3", "core-send-owner-only");

    core.set_tailscale_status(Some(status(r#""Tags": ["tag:server"],"#)));
    refused("100.64.0.2", "core-send-no-owner");
    refused("100.64.0.3", "core-send-no-owner");
    assert!(ask("127.0.0.1").0, "this computer itself");
    core.call(Call::SetTailnetOwner { user: "200".into() })
        .unwrap();
    assert!(ask("100.64.0.3").0, "the picked owner's device");
    refused("100.64.0.2", "core-send-owner-only");

    core.set_tailscale_status(Some(b"not a status".to_vec()));
    refused("100.64.0.2", "core-send-tailnet-unread");
    refused("100.64.0.3", "core-send-tailnet-unread");
    assert!(ask("127.0.0.1").0, "this computer itself");
    assert_eq!(
        std::fs::read_dir(dir.path().join("lib")).unwrap().count(),
        1,
        "nothing was written for any of them"
    );
}

/// A name as long as a file system takes still has room to be copied under.
#[test]
fn an_episode_with_the_longest_name_goes_too() {
    let name = format!("Moon Garden - 01 {}.mkv", "x".repeat(255 - 21));
    assert_eq!(name.len(), 255);
    let file = format!("Moon Garden/{name}");
    let p = pair(&[&file], &["Quiet Harbor/Quiet Harbor - 01.mkv"]);
    p.send(&file, true).unwrap();
    assert!(p.b_dir.path().join("lib").join(&file).exists());
}

/// A download for a show the host does not have goes into a folder named for the show,
/// never for the season folder it is kept in here: two shows' second seasons would
/// otherwise share one `Season 2` folder there.
#[test]
fn a_download_for_a_season_the_host_lacks_is_named_for_its_show() {
    let p = pair(
        &[
            "Moon Garden/Season 1/Moon Garden - 01.mkv",
            "Moon Garden/Season 2/Moon Garden - 13.mkv",
            "Paper Lanterns/Season 1/Paper Lanterns - 01.mkv",
            "Paper Lanterns/Season 2/Paper Lanterns - 13.mkv",
            "Quiet Harbor/Quiet Harbor - 02.mkv",
        ],
        &["Quiet Harbor/Quiet Harbor - 01.mkv"],
    );
    let host = p.a.host();
    let to = aimed(&p.host);
    let ids: Vec<u64> =
        p.a.store()
            .read(|c| {
                let mut st =
                    c.prepare("SELECT id FROM series WHERE path LIKE '%Season 2' ORDER BY path")?;
                let out = st
                    .query_map([], |r| r.get::<_, i64>(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(out)
            })
            .unwrap()
            .into_iter()
            .map(|id| id as u64)
            .collect();
    assert_eq!(ids.len(), 2, "two second seasons");
    let names: Vec<String> = ids
        .iter()
        .map(|id| {
            let (series, name) = anibeam_core::host::targets::handed_on(
                host,
                &to,
                Some(*id),
                Some("Season 2".into()),
            );
            assert_eq!(series, None, "the host has neither");
            name.unwrap()
        })
        .collect();
    assert!(names[0].contains("Moon Garden"), "{names:?}");
    assert!(names[1].contains("Paper Lanterns"), "{names:?}");
    assert_ne!(names[0], names[1]);

    // A show the host has goes to its own series there, under the name it was given.
    let theirs = common::cards(&p.a, Tab::All, false)
        .into_iter()
        .find(|c| c.title == "Quiet Harbor")
        .unwrap();
    let (series, name) = anibeam_core::host::targets::handed_on(
        host,
        &to,
        Some(theirs.id),
        Some("Quiet Harbor".into()),
    );
    assert!(series.is_some());
    assert_eq!(name.as_deref(), Some("Quiet Harbor"));
}

/// Two devices, this one holding `ours` and the host `theirs`: files under the library
/// folder, each scanned in. The second reads the first as the host picked.
struct Pair {
    _rt: tokio::runtime::Runtime,
    a_dir: common::Dir,
    a: Arc<Core>,
    a_c: Arc<anibeam_core::events::Collector>,
    b_dir: common::Dir,
    b: Arc<Core>,
    b_c: Arc<anibeam_core::events::Collector>,
    host: HostTarget,
}

fn lay(dir: &std::path::Path, files: &[&str]) {
    for file in files {
        let path = file
            .split('/')
            .fold(dir.join("lib"), |at, name| at.join(name));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, file.repeat(32)).unwrap();
    }
}

fn pair(ours: &[&str], theirs: &[&str]) -> Pair {
    let rt = tokio::runtime::Runtime::new().unwrap();
    // No provider answers: nothing here is looked up on the real network.
    let net = anibeam_core::net::FakeHttp::new;
    let (a_dir, a, a_c) = common::open_core_with_http(net());
    let (b_dir, b, b_c) = common::open_core_with_http(net());
    lay(a_dir.path(), ours);
    lay(b_dir.path(), theirs);
    shows(a_dir.path(), &a, &a_c, &[]);
    shows(b_dir.path(), &b, &b_c, &[]);
    a.read_host_libraries(vec![serve(&rt, &b)]);
    let host = the_host(&a);
    Pair {
        _rt: rt,
        a_dir,
        a,
        a_c,
        b_dir,
        b,
        b_c,
        host,
    }
}

impl Pair {
    fn send(&self, file: &str, copy: bool) -> Result<(), CoreError> {
        let path = self.a_dir.path().join("lib").join(file);
        send(&self.a, &self.a_c, &path, &self.host, copy)
    }

    /// Finishes one episode on the device that sends it.
    fn finish(&self, file: &str) {
        self.on_file(
            &self.a,
            file,
            "INSERT INTO completed (series_id, episode_key, at)
             SELECT series_id, episode_key, 1800000400 FROM files WHERE path LIKE ?1",
        );
    }

    /// Matches a file's series to an AniList id on one device, as its person chose.
    fn matched(&self, core: &Core, file: &str, anilist: i64) {
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT OR IGNORE INTO anilist_media (id, fetched_at) VALUES (?1, 1)",
                    [anilist],
                )?;
                Ok(())
            })
            .unwrap();
        let like = like(file);
        core.store()
            .write(move |c| {
                c.execute(
                    "UPDATE series SET provider = 'anilist', anilist_id = ?2, confirmed = 1
                     WHERE id = (SELECT series_id FROM files WHERE path LIKE ?1)",
                    rusqlite::params![like, anilist],
                )?;
                Ok(())
            })
            .unwrap();
    }

    fn on_file(&self, core: &Core, file: &str, sql: &'static str) {
        let like = like(file);
        let n = core
            .store()
            .write(move |c| Ok(c.execute(sql, [like])?))
            .unwrap();
        assert_eq!(n, 1, "{file}");
    }

    /// The files of the host's library folder that are not `theirs`.
    fn there(&self, file: &str) -> bool {
        self.b_dir.path().join("lib").join(file).exists()
    }

    /// The files whose episode the host has as finished.
    fn finished_there(&self) -> Vec<String> {
        let lib = self.b_dir.path().join("lib");
        rows(
            &self.b,
            "SELECT f.path, c.at FROM completed c
             JOIN files f ON f.series_id = c.series_id AND f.episode_key = c.episode_key
             ORDER BY f.path",
        )
        .into_iter()
        .map(|(path, _)| {
            std::path::Path::new(&path)
                .strip_prefix(&lib)
                .unwrap()
                .iter()
                .map(|s| s.to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
    }

    /// The host's series: its folder's name, its AniList id, and how many files it lists.
    fn series_there(&self) -> Vec<(String, Option<i64>, i64)> {
        self.b
            .store()
            .read(|c| {
                let mut st = c.prepare(
                    "SELECT folder_name, anilist_id, (SELECT COUNT(*) FROM files f WHERE f.series_id = s.id)
                     FROM series s WHERE missing_since IS NULL ORDER BY path",
                )?;
                Ok(st
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<Result<_, _>>()?)
            })
            .unwrap()
    }
}

/// A file's path for LIKE, whatever the system puts between folders.
fn like(file: &str) -> String {
    format!("%{}", file.replace('/', "_"))
}

/// One season folder is the show itself there, and a second would make it two series, with
/// the show's match and history left on neither.
#[test]
fn a_season_that_would_split_the_hosts_show_is_refused() {
    let p = pair(
        &[
            "Moon Garden/Season 2/Moon Garden - 01.mkv",
            "Moon Garden/Season 2/Moon Garden - 02.mkv",
        ],
        &[
            "Moon Garden/Season 1/Moon Garden - 01.mkv",
            "Moon Garden/Season 1/Moon Garden - 02.mkv",
        ],
    );
    let theirs = "Moon Garden/Season 1/Moon Garden - 02.mkv";
    p.matched(&p.b, theirs, 901);
    p.on_file(
        &p.b,
        theirs,
        "INSERT INTO completed (series_id, episode_key, at)
         SELECT series_id, episode_key, 1800000100 FROM files WHERE path LIKE ?1",
    );
    let file = "Moon Garden/Season 2/Moon Garden - 01.mkv";
    p.finish(file);
    let before = p.series_there();
    for copy in [false, true] {
        assert!(said(p.send(file, copy)).starts_with("conflict: "));
    }
    assert!(!p.there("Moon Garden/Season 2"));
    assert_eq!(p.series_there(), before);
    assert_eq!(p.finished_there(), [theirs]);
}

/// Two offers of one new show are both fine until the first lands.
#[test]
fn a_season_offered_before_the_first_landed_still_never_splits_the_show() {
    use anibeam_host_api as wire;
    let first = "Moon Garden/Season 1/Moon Garden - 01.mkv";
    let p = pair(
        &[first, "Moon Garden/Season 2/Moon Garden - 01.mkv"],
        &["Quiet Harbor/Quiet Harbor - 01.mkv"],
    );
    let offer = wire::Offer {
        document: serde_json::json!({
            "format": "anibeam-export", "version": 2,
            "series": [{"kind": "series", "path": "/lib/Moon Garden/Season 2"}],
        })
        .to_string(),
        name: "Moon Garden Season 2".into(),
        folder: "Moon Garden/Season 2".into(),
        guessed: false,
        spans: false,
        number: Some(1.0),
        season: Some(2),
        extra: false,
        file: "Moon Garden - 01.mkv".into(),
        size: 8,
        copy: true,
    };
    let http = reqwest::Client::new();
    let base = &p.host.id;
    let took: wire::Received = p._rt.block_on(async {
        let post = http.post(format!("{base}{}", wire::RECEIVE)).json(&offer);
        post.send().await.unwrap().json().await.unwrap()
    });
    p.send(first, true).unwrap();
    let path = wire::receive_path(&took.token.unwrap());
    let last = p._rt.block_on(async {
        let put = http.put(format!("{base}{path}?at=0")).body("12345678");
        put.send().await.unwrap().status()
    });
    assert_eq!(last, 409);
    assert!(p.there(first));
    assert!(!p.there("Moon Garden/Season 2"), "nothing of it is left");
    assert_eq!(p.series_there().len(), 2);
}

#[test]
fn an_episode_with_a_quick_fix_is_read_the_same_there() {
    let file = "Moon Garden/Moon Garden - 13.mkv";
    let p = pair(
        &[file, "Moon Garden/Moon Garden - 01.mkv"],
        &["Quiet Harbor/Quiet Harbor - 01.mkv"],
    );
    let (id, series) = {
        let like = like(file);
        p.a.store()
            .read(move |c| {
                Ok(c.query_row(
                    "SELECT id, series_id FROM files WHERE path LIKE ?1",
                    [&like],
                    |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
                )?)
            })
            .unwrap()
    };
    p.a.call(Call::FixFiles {
        series,
        fixes: vec![FileFix {
            file: id,
            reading: Some(FileReading::Episode {
                number: 1.0,
                season: Some(2),
            }),
        }],
    })
    .unwrap();
    p.finish(file);
    p.send(file, true).unwrap();
    assert_eq!(p.finished_there().len(), 1);
    let read = rows(
        &p.b,
        "SELECT 'season ' || season, CAST(number AS INTEGER) FROM files WHERE path LIKE '%13.mkv'",
    );
    assert_eq!(read, [("season 2".to_string(), 1)]);
}

/// The host has only the id of a match that came along, and asks for the show behind it.
#[test]
fn a_match_that_came_along_is_looked_up_there() {
    let file = "Moon Garden/Moon Garden - 01.mkv";
    let p = pair(&[file], &["Quiet Harbor/Quiet Harbor - 01.mkv"]);
    p.matched(&p.a, file, 901);
    p.send(file, true).unwrap();
    let asked = |e: &Event| e.job.as_ref().is_some_and(|j| j.kind == JobKind::Refresh);
    common::wait_for(&p.b_c, asked, Duration::from_secs(10));
}

#[test]
fn a_guessed_match_never_puts_a_later_season_among_the_first() {
    let p = pair(
        &["Moon Garden/Season 2/Moon Garden - 03.mkv"],
        &[
            "Moon Garden/Moon Garden - 01.mkv",
            "Moon Garden/Moon Garden - 02.mkv",
            "Moon Garden/Moon Garden - 03.mkv",
        ],
    );
    let file = "Moon Garden/Season 2/Moon Garden - 03.mkv";
    p.matched(&p.a, file, 901);
    p.on_file(
        &p.a,
        file,
        "UPDATE series SET confirmed = 0
         WHERE id = (SELECT series_id FROM files WHERE path LIKE ?1)",
    );
    p.matched(&p.b, "Moon Garden/Moon Garden - 01.mkv", 901);
    p.finish(file);
    assert!(said(p.send(file, false)).starts_with("conflict: "));
    assert_eq!(p.finished_there(), Vec::<String>::new());
    p.send(file, true).unwrap();
    assert!(p.there(file));
    assert_eq!(p.finished_there(), [file]);
}

#[test]
fn a_film_or_a_file_outside_any_show_is_not_sent() {
    let p = pair(
        &[
            "Movies/Paper Lanterns.mkv",
            "[Group] Moon Garden - 05.mkv",
            "Quiet Harbor/Quiet Harbor - 01.mkv",
        ],
        &[
            "Moon Garden/Moon Garden - 01.mkv",
            "Moon Garden/Moon Garden - 02.mkv",
        ],
    );
    let before = p.series_there();
    for file in ["Movies/Paper Lanterns.mkv", "[Group] Moon Garden - 05.mkv"] {
        for copy in [false, true] {
            assert!(matches!(p.send(file, copy), Err(CoreError::Invalid { .. })));
        }
    }
    assert_eq!(p.series_there(), before);
    assert!(!p.there("Movies"));
}

#[test]
fn an_episode_finds_its_season_whatever_either_device_calls_it() {
    // Loose here, in season folders there; and a season under another name.
    let p = pair(
        &[
            "Quiet Harbor/Quiet Harbor - 01.mkv",
            "Quiet Harbor/Quiet Harbor - 03.mkv",
            "Paper Lanterns/2nd Season/Paper Lanterns - 02.mkv",
            "Paper Lanterns/2nd Season/Paper Lanterns - 03.mkv",
        ],
        &[
            "Quiet Harbor/Season 1/Quiet Harbor - 01.mkv",
            "Quiet Harbor/Season 1/Quiet Harbor - 02.mkv",
            "Quiet Harbor/Season 2/Quiet Harbor - 01.mkv",
            "Quiet Harbor/Season 2/Quiet Harbor - 02.mkv",
            "Paper Lanterns/Season 1/Paper Lanterns - 02.mkv",
            "Paper Lanterns/Season 2/Paper Lanterns S02E01.mkv",
            "Paper Lanterns/Season 2/Paper Lanterns S02E02.mkv",
        ],
    );
    for file in [
        "Quiet Harbor/Quiet Harbor - 01.mkv",
        "Paper Lanterns/2nd Season/Paper Lanterns - 02.mkv",
    ] {
        p.finish(file);
        p.send(file, false).unwrap();
    }
    assert_eq!(
        p.finished_there(),
        [
            "Paper Lanterns/Season 2/Paper Lanterns S02E02.mkv",
            "Quiet Harbor/Season 1/Quiet Harbor - 01.mkv"
        ]
    );
    p.send("Quiet Harbor/Quiet Harbor - 03.mkv", true).unwrap();
    assert!(p.there("Quiet Harbor/Season 1/Quiet Harbor - 03.mkv"));
    p.send("Paper Lanterns/2nd Season/Paper Lanterns - 03.mkv", true)
        .unwrap();
    assert!(p.there("Paper Lanterns/Season 2/Paper Lanterns - 03.mkv"));
}

#[test]
fn one_series_of_two_seasons_gives_each_its_own_place() {
    // Loose files of both seasons are one series here, matched as the first.
    let p = pair(
        &[
            "Moon Garden/Moon Garden S01E01.mkv",
            "Moon Garden/Moon Garden S01E02.mkv",
            "Moon Garden/Moon Garden S02E01.mkv",
        ],
        &[
            "Moon Garden/Season 1/Moon Garden S01E01.mkv",
            "Moon Garden/Season 1/Moon Garden S01E02.mkv",
            "Moon Garden/Season 2/Moon Garden S02E02.mkv",
            "Moon Garden/Season 2/Moon Garden S02E03.mkv",
        ],
    );
    p.matched(&p.a, "Moon Garden/Moon Garden S01E01.mkv", 901);
    p.matched(&p.b, "Moon Garden/Season 1/Moon Garden S01E01.mkv", 901);
    p.finish("Moon Garden/Moon Garden S02E01.mkv");
    p.send("Moon Garden/Moon Garden S02E01.mkv", true).unwrap();
    assert!(p.there("Moon Garden/Season 2/Moon Garden S02E01.mkv"));
    assert_eq!(
        p.finished_there(),
        ["Moon Garden/Season 2/Moon Garden S02E01.mkv"]
    );
    let ids: Vec<Option<i64>> = p.series_there().into_iter().map(|s| s.1).collect();
    assert_eq!(
        ids,
        [Some(901), None],
        "the first season's match stays the first's"
    );
}

#[test]
fn a_show_of_the_same_name_that_is_another_one_takes_nothing() {
    let files = [
        "Moon Garden/Moon Garden - 01.mkv",
        "Moon Garden/Moon Garden - 02.mkv",
    ];
    let p = pair(&files, &files[1..]);
    lay(p.b_dir.path(), &["Moon Garden/Moon Garden - 03.mkv"]);
    p.matched(&p.a, files[0], 901);
    p.matched(&p.b, files[1], 555);
    p.finish(files[1]);
    for copy in [false, true] {
        assert!(said(p.send(files[1], copy)).starts_with("conflict: "));
    }
    assert!(said(p.send(files[0], true)).starts_with("conflict: "));
    assert!(!p.there(files[0]));
    assert_eq!(p.finished_there(), Vec::<String>::new());
}

#[test]
fn a_season_beside_one_loose_episode_is_refused() {
    let p = pair(
        &[
            "Moon Garden/Season 2/Moon Garden - 01.mkv",
            "Moon Garden/Season 2/Moon Garden - 02.mkv",
        ],
        &[
            "Moon Garden/Moon Garden - 01.mkv",
            "Quiet Harbor/Quiet Harbor - 01.mkv",
        ],
    );
    let before = p.series_there();
    assert!(
        said(p.send("Moon Garden/Season 2/Moon Garden - 01.mkv", true)).starts_with("conflict: ")
    );
    assert!(!p.there("Moon Garden/Season 2"));
    assert_eq!(p.series_there(), before);
}

#[test]
fn a_host_that_woke_since_the_last_read_is_found_by_its_id() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    shows(a_dir.path(), &a, &a_c, &["Show"]);
    shows(b_dir.path(), &b, &b_c, &["Show"]);
    let base = serve(&rt, &b);
    // Asleep for the read: nothing answers where it will be.
    a.read_host_libraries(vec!["http://127.0.0.1:1".into()]);
    assert_eq!(
        a.call(Call::ListTargets).unwrap(),
        Reply::Targets { hosts: Vec::new() }
    );
    a.host().libraries.set_bases(Some(vec![base.clone()]));
    let host = HostTarget {
        id: base,
        device: "desk".into(),
        downloads: true,
        receives: true,
    };
    let path = a_dir.path().join("lib/Show/[Group] Show - 01 (1080p).mkv");
    send(&a, &a_c, &path, &host, false).unwrap();
}

/// A host that takes a call and answers that its job is still going, as one with a slow
/// torrent client does, with what it was sent.
/// It takes no film until `films` is set, as a host from before films could be handed on.
fn slow_host(
    rt: &tokio::runtime::Runtime,
    films: Arc<std::sync::atomic::AtomicBool>,
) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
    use anibeam_host_api as wire;
    let calls: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let seen = calls.clone();
    let hello = move || {
        let mut features = vec![wire::FEATURE_DOWNLOADS];
        if films.load(std::sync::atomic::Ordering::SeqCst) {
            features.push(wire::FEATURE_FILMS);
        }
        serde_json::json!({
            "app": wire::APP, "api": wire::API_VERSION, "version": "0", "host": "desk", "now": 0,
            "features": features,
        })
    };
    let snapshot = serde_json::json!({
        "api": wire::API_VERSION, "host": "desk", "version": "0", "generated_at": 0, "series": [],
    });
    // A torrent of one file, as an indexer on this machine would serve it.
    let torrent = b"d8:announce22:http://example.com/ann4:infod6:lengthi1e4:name1:aee".to_vec();
    let private =
        b"d8:announce22:http://example.com/ann4:infod6:lengthi1e4:name1:a7:privatei1eee".to_vec();
    let app = axum::Router::new()
        .route(
            wire::HELLO,
            axum::routing::get(move || async move { hello().to_string() }),
        )
        .route(
            wire::SNAPSHOT,
            axum::routing::get(move || async move { snapshot.to_string() }),
        )
        .route(
            wire::CALL,
            axum::routing::post(move |call: String| async move {
                seen.lock().unwrap().push(call);
                serde_json::to_string(&Reply::Started { job: 9 }).unwrap()
            }),
        )
        .route("/dl", axum::routing::get(move || async move { torrent }))
        .route(
            "/private",
            axum::routing::get(move || async move { private }),
        )
        .route(
            "/magnet",
            axum::routing::get(|| async {
                (
                    axum::http::StatusCode::FOUND,
                    [(
                        "location",
                        "magnet:?xt=urn:btih:0000000000000000000000000000000000000009",
                    )],
                )
            }),
        );
    let at = rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        at
    });
    (format!("http://{at}"), calls)
}

#[test]
fn a_host_still_at_it_is_not_said_to_be_done_and_a_local_link_goes_as_a_magnet() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, a, a_c) = common::open_core();
    let films = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (base, calls) = slow_host(&rt, films.clone());
    a.read_host_libraries(vec![base.clone()]);
    let host = the_host(&a);
    assert!(host.downloads && !host.receives);
    let release = |link: String| -> Release {
        serde_json::from_value(serde_json::json!({"title": "Moon Garden - 01", "link": link}))
            .unwrap()
    };
    let get = |link: String| {
        common::started(
            &a,
            Call::DownloadReleasesWith {
                items: vec![release(link)],
                name: Some("Moon Garden".into()),
                options: DownloadOptions {
                    to: vec![aimed(&host)],
                    ..DownloadOptions::default()
                },
            },
        )
    };
    let job = get(format!("{base}/dl"));
    assert!(failed(&a_c, job).is_none(), "{:#?}", a_c.events());
    let added =
        |e: &Event| matches!(&e.body, EventBody::TorrentsAdded { result } if result.pending);
    common::wait_for(&a_c, added, Duration::from_secs(5));
    let sent = calls.lock().unwrap().pop().unwrap();
    assert!(sent.contains("magnet:?xt=urn:btih:"), "{sent}");
    assert!(!sent.contains("127.0.0.1"), "{sent}");

    // One that leads to a magnet goes as that one.
    assert!(failed(&a_c, get(format!("{base}/magnet"))).is_none());
    let sent = calls.lock().unwrap().pop().unwrap();
    assert!(
        sent.contains("0000000000000000000000000000000000000009"),
        "{sent}"
    );

    // One that is not there is not passed on for the host to look for on itself, and a
    // magnet would not say that a torrent is private.
    for (link, why) in [("gone", "Could not get"), ("private", "private")] {
        let e = said(failed(&a_c, get(format!("{base}/{link}"))).map_or(Ok(()), Err));
        assert!(e.starts_with("local-link: ") && e.contains(why), "{e}");
    }
    assert!(calls.lock().unwrap().is_empty());

    // It answers as a host from before films could be handed on: one is refused here, in
    // words of its own, and never sent for it to refuse.
    let film = common::started(
        &a,
        Call::DownloadMovie {
            link: "magnet:?xt=urn:btih:0000000000000000000000000000000000000002".into(),
            needs_video: true,
            provider: String::new(),
            to: vec![aimed(&host)],
        },
    );
    let Some(CoreError::Service {
        service,
        code,
        message,
    }) = failed(&a_c, film)
    else {
        panic!("a film was handed on");
    };
    assert_eq!((&*service, &*code), ("host", "no-films"));
    let words = anibeam_core::i18n::tr("core-target-no-films", &[("device", "desk".into())]);
    assert_eq!(message, words);
    assert!(calls.lock().unwrap().is_empty());

    // Once it is updated it takes one, though this device read it before.
    films.store(true, std::sync::atomic::Ordering::SeqCst);
    let film = common::started(
        &a,
        Call::DownloadMovie {
            link: "magnet:?xt=urn:btih:0000000000000000000000000000000000000003".into(),
            needs_video: true,
            provider: String::new(),
            to: vec![aimed(&host)],
        },
    );
    assert!(failed(&a_c, film).is_none(), "{:#?}", a_c.events());
    let sent = calls.lock().unwrap().pop().unwrap();
    assert!(sent.contains("DownloadMovie"), "{sent}");

    let job = common::started(
        &a,
        Call::Subscribe {
            query: "Moon Garden".into(),
            endpoint: "feed".into(),
            items: Vec::new(),
            name: None,
            wire_query: None,
            series: None,
            to: vec![aimed(&host)],
        },
    );
    assert!(failed(&a_c, job).is_none());
    let asked = |e: &Event| matches!(&e.body, EventBody::Subscribed { result } if result.pending);
    common::wait_for(&a_c, asked, Duration::from_secs(5));
}

#[test]
fn what_the_host_holds_of_a_show_is_told_by_its_own_library() {
    let p = pair(
        &[
            "Moon Garden/Moon Garden - 01.mkv",
            "Moon Garden/Moon Garden - 02.mkv",
        ],
        &[
            "Moon Garden/Moon Garden - 02.mkv",
            "Moon Garden/Moon Garden - 04.mkv",
            "Quiet Harbor/Quiet Harbor - 01.mkv",
            "Quiet Harbor/Quiet Harbor - 02.mkv",
        ],
    );
    let card = common::cards(&p.a, Tab::All, false)
        .into_iter()
        .find(|c| c.title == "Moon Garden")
        .unwrap();
    let ask = |series: Option<u64>, names: &[&str]| {
        let Reply::TargetShow {
            read,
            series,
            episodes,
            ..
        } =
            p.a.call(Call::TargetHas {
                to: aimed(&p.host),
                series,
                anilist: None,
                names: names.iter().map(|n| n.to_string()).collect(),
                total: None,
                format: None,
                seasoned: false,
            })
            .unwrap()
        else {
            panic!()
        };
        (read, series.is_some(), episodes)
    };
    assert_eq!(ask(Some(card.id), &[]), (true, true, vec![2, 4]));
    assert_eq!(ask(None, &["quiet harbor"]), (true, true, vec![1, 2]));
    assert_eq!(ask(None, &["Paper Lanterns"]), (true, false, vec![]));
    let _ = &p.b_c;
}

/// Points a core at a torrent client that its stand-in network answers for.
fn with_client(core: &Core) {
    let settings = DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: "http://localhost:9090".into(),
        torrent_username: "me".into(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
        seed_rooms: false,
    };
    core.call(Call::SetDownloadSettings {
        settings,
        torrent_password: Some("pw".into()),
    })
    .unwrap();
}

/// What `core` says when it asks `to` for its torrents, with nothing said before counted.
fn progress(core: &Core, c: &anibeam_core::events::Collector, to: Target) -> Option<TorrentsNow> {
    let read = |e: &Event| matches!(e.body, EventBody::TargetTorrentsRead { .. });
    let before = c.events().iter().filter(|e| read(e)).count();
    let id = to.id.clone();
    assert_eq!(
        core.call(Call::ListTargetTorrents { to }).unwrap(),
        Reply::Ok
    );
    let until = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let told = c.events().into_iter().filter(|e| read(e)).nth(before);
        if let Some(EventBody::TargetTorrentsRead { target, now, .. }) = told.map(|e| e.body) {
            assert_eq!(target, id);
            return now;
        }
        assert!(std::time::Instant::now() < until, "nothing was said");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The device that sent a download sees how far the host is with it (#1978).
#[test]
fn what_a_host_is_downloading_is_read_from_here() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let client = anibeam_core::net::FakeHttp::new();
    let (a_dir, a, a_c) = common::open_core_with_http(anibeam_core::net::FakeHttp::new());
    let (b_dir, b, b_c) = common::open_core_with_http(client.clone());
    shows(b_dir.path(), &b, &b_c, &["Moon Garden"]);
    with_client(&b);
    a.read_host_libraries(vec![serve(&rt, &b)]);
    let host = the_host(&a);

    let folder = b_dir.path().join("lib/Moon Garden");
    let folder = folder.to_string_lossy();
    let listed = serde_json::json!([{
        "hash": "aa", "name": "[Group] Moon Garden - 03", "state": "downloading",
        "progress": 0.25, "size": 400, "dlspeed": 10, "save_path": folder,
        "content_path": format!("{folder}/[Group] Moon Garden - 03.mkv"),
    }])
    .to_string();
    client.push_for("torrents/info", 200, listed.clone());
    client.push_for("torrents/files", 200, "[]");
    client.push_for("transfer/info", 200, r#"{"dl_info_speed": 10}"#);
    let now = progress(&a, &a_c, aimed(&host)).expect("the host answers");
    assert_eq!(now.torrents.len(), 1);
    assert_eq!(now.torrents[0].progress, 0.25);
    assert_eq!(now.transfer.dl_speed, 10);
    // Its show goes by this device's name for it, which opens here.
    let series = now.torrents[0].series_id.expect("linked to its show");
    assert_eq!(now.shows[0].series_id, series);
    let Reply::SeriesDetail { detail } = a.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    assert_eq!(detail.card.title, "Moon Garden");

    // Once this device holds the show too, it is the one card both are.
    shows(a_dir.path(), &a, &a_c, &["Moon Garden"]);
    client.push_for("torrents/info", 200, listed);
    client.push_for("torrents/files", 200, "[]");
    client.push_for("transfer/info", 200, "{}");
    let now = progress(&a, &a_c, aimed(&host)).expect("the host answers");
    let ours = episodes(&a, "Moon Garden")[0].file;
    let series = now.torrents[0].series_id.expect("linked to its show");
    assert_eq!(now.shows[0].series_id, series);
    assert!(series < anibeam_core::library::overlay::REMOTE, "{series}");
    let Reply::SeriesDetail { detail } = a.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    assert!(detail.episodes.iter().any(|e| e.file == ours));

    // One that is not there is said to be, so a page never waits for it.
    assert_eq!(progress(&a, &a_c, Target::host("gone", "gone")), None);
}

/// A torrent client that takes a moment to list its torrents.
struct SlowList(Arc<anibeam_core::net::FakeHttp>);

impl anibeam_core::net::Http for SlowList {
    fn send(
        &self,
        req: anibeam_core::net::HttpRequest,
    ) -> anibeam_core::net::BoxFuture<
        '_,
        Result<anibeam_core::net::HttpResponse, anibeam_core::net::HttpError>,
    > {
        Box::pin(async move {
            if req.url.contains("torrents/info") {
                tokio::time::sleep(Duration::from_millis(600)).await;
            }
            self.0.send(req).await
        })
    }
}

/// The read also moves rolling downloads and replacements on, so an asker that hangs up
/// halfway does not cut it short (#1978).
#[test]
fn a_read_of_the_torrents_ends_though_the_asker_hung_up() {
    use std::io::Write;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let client = anibeam_core::net::FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(Arc::new(SlowList(client.clone())));
    core.call(Call::SetDownloadSettings {
        settings: DownloadSettings {
            torrent_client: TorrentClient::Qbittorrent,
            torrent_mode: TorrentMode::Existing,
            torrent_url: "http://localhost:9090".into(),
            torrent_username: "me".into(),
            has_torrent_password: false,
            saved_clients: Vec::new(),
            active_client: String::new(),
            prune_finished_feeds: true,
            rolling: Default::default(),
            seed_rooms: false,
        },
        torrent_password: Some("pw".into()),
    })
    .unwrap();
    client.push_for("torrents/info", 200, "[]");
    client.push_for("transfer/info", 200, "{}");
    let read = |e: &Event| matches!(e.body, EventBody::TorrentsRead { .. });

    let at = serve(&rt, &core);
    let at = at.trim_start_matches("http://");
    let body = r#""ListTorrents""#;
    let mut asker = std::net::TcpStream::connect(at).unwrap();
    write!(
        asker,
        "POST {} HTTP/1.1\r\nHost: {at}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        anibeam_host_api::CALL,
        body.len()
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(250));
    assert!(!c.events().iter().any(read), "still at it");
    drop(asker);

    let until = std::time::Instant::now() + Duration::from_secs(5);
    while !c.events().iter().any(read) {
        assert!(std::time::Instant::now() < until, "the read was cut short");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The episodes a host is still downloading are on the way, not missing (#1829).
#[test]
fn what_a_host_is_downloading_of_a_show_is_told_with_what_it_holds() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let client = anibeam_core::net::FakeHttp::new();
    let (_a_dir, a, a_c) = common::open_core_with_http(anibeam_core::net::FakeHttp::new());
    let (b_dir, b, b_c) = common::open_core_with_http(client.clone());
    shows(b_dir.path(), &b, &b_c, &["Moon Garden"]);
    with_client(&b);
    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base.clone()]);
    let host = the_host(&a);
    type Told = (bool, Vec<u32>, Vec<(u32, f64)>);
    // Whether the host has said what it is downloading, so a page knows to wait for it.
    let said = std::cell::RefCell::new(false);
    let ask = |name: &str| -> Told {
        let Reply::TargetShow {
            read,
            series,
            episodes,
            downloading,
            asked,
        } = a
            .call(Call::TargetHas {
                to: aimed(&host),
                series: None,
                anilist: None,
                names: vec![name.into()],
                total: None,
                format: None,
                seasoned: false,
            })
            .unwrap()
        else {
            panic!()
        };
        assert!(read);
        assert_eq!(asked, *said.borrow());
        let downloading = downloading.iter().map(|e| (e.number, e.progress));
        (series.is_some(), episodes, downloading.collect())
    };
    assert_eq!(ask("Moon Garden"), (true, vec![1, 2], vec![]));

    let lib = b_dir.path().join("lib");
    let lib = lib.to_string_lossy();
    let torrent = |hash: &str, show: &str, name: &str, progress: f64, done: i64| {
        serde_json::json!({
            "hash": hash, "name": name, "progress": progress, "size": 400,
            "state": if progress < 1.0 { "downloading" } else { "uploading" },
            "completion_on": done, "save_path": format!("{lib}/{show}"),
            "content_path": format!("{lib}/{show}/{name}"),
        })
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let batch = |progress: f64, done: i64| {
        torrent(
            "aa",
            "Moon Garden",
            "[Group] Moon Garden - 03-05",
            progress,
            done,
        )
    };
    let single = torrent(
        "bb",
        "Moon Garden",
        "[Group] Moon Garden - 06.mkv",
        0.25,
        -1,
    );
    // Finished long ago and gone from the library since: nobody has it.
    let old = torrent("cc", "Moon Garden", "[Group] Moon Garden - 07.mkv", 1.0, 1);
    // A show the host's library does not have yet.
    let new = torrent(
        "dd",
        "Quiet Harbor",
        "[Group] Quiet Harbor - 01.mkv",
        0.5,
        -1,
    );
    let read = |listed: Vec<serde_json::Value>, files: &[&str]| {
        client.push_for("torrents/info", 200, serde_json::json!(listed).to_string());
        for f in files {
            client.push_for("torrents/files", 200, *f);
        }
        client.push_for("transfer/info", 200, "{}");
        let now = progress(&a, &a_c, aimed(&host)).expect("the host answers");
        said.replace(true);
        now
    };
    let inside = r#"[
        {"name": "[Group] Moon Garden - 03.mkv", "size": 1, "progress": 1, "priority": 1},
        {"name": "[Group] Moon Garden - 04.mkv", "size": 1, "progress": 0.5, "priority": 1},
        {"name": "[Group] Moon Garden - 05.mkv", "size": 1, "progress": 0, "priority": 0}
    ]"#;
    read(
        vec![batch(0.5, -1), single.clone(), old.clone(), new.clone()],
        &[inside, "[]", "[]"],
    );
    assert_eq!(
        ask("Moon Garden"),
        (true, vec![1, 2], vec![(3, 1.0), (4, 0.5), (6, 0.25)])
    );
    assert_eq!(ask("quiet harbor"), (false, vec![], vec![(1, 0.5)]));
    assert_eq!(ask("Paper Lanterns"), (false, vec![], vec![]));

    // The batch lands: its episodes stay had, though the client no longer tells its files
    // and the library here is from before.
    read(vec![batch(1.0, now), single, old, new], &["[]", "[]"]);
    assert_eq!(
        ask("Moon Garden").2,
        [(3, 1.0), (4, 1.0), (6, 0.25)],
        "what just landed is not a gap"
    );

    // It went away and came back: what it was doing before is not what it does now.
    a.read_host_libraries(vec!["http://127.0.0.1:1".into()]);
    assert_eq!(progress(&a, &a_c, aimed(&host)), None);
    a.read_host_libraries(vec![base]);
    said.replace(false);
    assert_eq!(ask("Moon Garden").2, []);
}

/// A host of its own making, which answers each ask for its torrents with what `answer`
/// makes of how many came before it.
fn stand_in<F>(rt: &tokio::runtime::Runtime, answer: fn(usize) -> F) -> (String, Arc<AtomicUsize>)
where
    F: std::future::Future<Output = (axum::http::StatusCode, String)> + Send + 'static,
{
    use anibeam_host_api as wire;
    let hello = serde_json::json!({
        "app": wire::APP, "api": wire::API_VERSION, "version": "0", "host": "desk", "now": 0,
        "features": [wire::FEATURE_DOWNLOADS, wire::FEATURE_TORRENTS],
    });
    let snapshot = serde_json::json!({
        "api": wire::API_VERSION, "host": "desk", "version": "0", "generated_at": 0, "series": [],
    });
    let asks = Arc::new(AtomicUsize::new(0));
    let seen = asks.clone();
    let call = move |_: String| answer(seen.fetch_add(1, Ordering::SeqCst));
    let app = axum::Router::new()
        .route(
            wire::HELLO,
            axum::routing::get(move || async move { hello.to_string() }),
        )
        .route(
            wire::SNAPSHOT,
            axum::routing::get(move || async move { snapshot.to_string() }),
        )
        .route(wire::CALL, axum::routing::post(call));
    let base = rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    });
    (base, asks)
}

/// A host's answer: the third episode of Moon Garden, this far.
fn the_third_at(progress: f64) -> (axum::http::StatusCode, String) {
    let now = serde_json::json!({"Torrents": {"now": {"shows": [], "transfer": {
        "dl_speed": 0, "up_speed": 0, "connection_status": "", "dht_nodes": 0,
    }, "torrents": [{
        "hash": "aa", "name": "Moon Garden - 03", "state": "downloading",
        "progress": progress, "size": 1, "dlspeed": 0, "upspeed": 0, "eta": 0,
        "num_seeds": 0, "num_leechs": 0, "ratio": 0.0, "save_path": "/x/Moon Garden",
        "content_path": "", "added_on": 0, "completion_on": -1, "tags": "",
        "category": "", "episode": 3.0,
    }]}}});
    (axum::http::StatusCode::OK, now.to_string())
}

/// Asks for a host's torrents, and waits until the host has the ask.
fn ask_once(core: &Core, to: &Target, asks: &AtomicUsize) {
    let before = asks.load(Ordering::SeqCst);
    core.call(Call::ListTargetTorrents { to: to.clone() })
        .unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while asks.load(Ordering::SeqCst) == before {
        assert!(std::time::Instant::now() < until, "never asked");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// How far the third episode is each time a host's torrents were told, None when they were
/// not, and whether the host answered, once `n` asks have ended.
fn told(c: &anibeam_core::events::Collector, n: usize) -> Vec<(Option<f64>, bool)> {
    let until = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let now = |e: Event| match e.body {
            EventBody::TargetTorrentsRead { now, answered, .. } => {
                Some((now.map(|n| n.torrents[0].progress), answered))
            }
            _ => None,
        };
        let all: Vec<_> = c.events().into_iter().filter_map(now).collect();
        if all.len() >= n {
            return all;
        }
        assert!(std::time::Instant::now() < until, "{all:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether a host has said what it is downloading, and how far each episode of Moon Garden is.
fn garden(core: &Core, to: &Target) -> (bool, Vec<f64>) {
    let has = core.call(Call::TargetHas {
        to: to.clone(),
        series: None,
        anilist: None,
        names: vec!["Moon Garden".into()],
        total: None,
        format: None,
        seasoned: false,
    });
    let Ok(Reply::TargetShow {
        downloading, asked, ..
    }) = has
    else {
        panic!("{has:?}")
    };
    (asked, downloading.iter().map(|e| e.progress).collect())
}

/// A slow answer to an older ask does not undo a newer one (#1829).
#[test]
fn the_newest_ask_of_a_hosts_torrents_stands() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (base, asks) = stand_in(&rt, |nth| async move {
        if nth == 0 {
            tokio::time::sleep(Duration::from_millis(700)).await;
            return the_third_at(0.1);
        }
        the_third_at(0.9)
    });
    let (_dir, a, a_c) = common::open_core();
    a.read_host_libraries(vec![base]);
    let to = aimed(&the_host(&a));
    ask_once(&a, &to, &asks);
    ask_once(&a, &to, &asks);
    assert_eq!(told(&a_c, 2), [(Some(0.9), true), (Some(0.9), true)]);
    assert_eq!(garden(&a, &to), (true, vec![0.9]));
}

/// An ask that fails says nothing of what a host is downloading: it is still not known, and
/// an older ask that is answered later still counts (#1829).
#[test]
fn an_ask_a_host_did_not_answer_tells_nothing() {
    use axum::http::StatusCode;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (base, asks) = stand_in(&rt, |nth| async move {
        match nth {
            1 => {
                let down = CoreError::service("qBittorrent", "not_running", "why");
                let body = serde_json::json!({ "error": "why", "core": down });
                (StatusCode::BAD_GATEWAY, body.to_string())
            }
            2 => {
                tokio::time::sleep(Duration::from_millis(700)).await;
                the_third_at(0.4)
            }
            4 => (StatusCode::OK, "{\"Later\": {}}".into()),
            _ => panic!("hangs up"),
        }
    });
    let (_dir, a, a_c) = common::open_core();
    a.read_host_libraries(vec![base]);
    let to = aimed(&the_host(&a));
    ask_once(&a, &to, &asks);
    assert_eq!(told(&a_c, 1), [(None, false)]);
    assert_eq!(garden(&a, &to), (false, vec![]));
    // Its torrent client is down: it has answered, and a download may start the client.
    ask_once(&a, &to, &asks);
    assert_eq!(told(&a_c, 2)[1], (None, true));
    assert_eq!(garden(&a, &to), (true, vec![]));
    ask_once(&a, &to, &asks);
    ask_once(&a, &to, &asks);
    assert_eq!(told(&a_c, 4)[2..], [(None, false), (Some(0.4), true)]);
    assert_eq!(garden(&a, &to), (true, vec![0.4]));
    // Something this version cannot read is an answer all the same.
    ask_once(&a, &to, &asks);
    assert_eq!(told(&a_c, 5)[4], (None, true));
}
