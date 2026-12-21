//! A download aimed at the host, and an episode sent there (#1779): two cores, one
//! serving its real router on loopback and the other reading it as its host.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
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

/// The host's name as this device reads it.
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
            device: host.device.clone(),
            copy: false,
        },
    );
    assert!(failed(&a_c, job).is_some(), "the history went to no show");

    // A friend's device, or the owner's phone, never sends through this one.
    for profile in [1, 7] {
        let call = Call::SendToHost {
            file: first,
            device: host.device.clone(),
            copy: true,
        };
        assert!(a.call_as(profile, call).is_err(), "profile {profile} sent");
    }

    // With its file: it lands beside the host's own shows, and its progress with it.
    let job = common::started(
        &a,
        Call::SendToHost {
            file: first,
            device: host.device.clone(),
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
            device: host.device.clone(),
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
    let to = |device: &str| DownloadOptions {
        to: vec![Target::host(device)],
        ..DownloadOptions::default()
    };

    // A host this device does not read is refused at once.
    assert!(
        a.call(Call::DownloadReleasesWith {
            items: vec![release.clone()],
            name: Some("Show".into()),
            options: to("elsewhere"),
        })
        .is_err()
    );

    // The host's core runs the download as its own: its job starts there, not here.
    let job = common::started(
        &a,
        Call::DownloadReleasesWith {
            items: vec![release],
            name: Some("Show".into()),
            options: to(&host.device),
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
            to: vec![Target::host(&host.device)],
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
    device: &str,
    copy: bool,
) -> Result<(), CoreError> {
    let path = path.to_string_lossy().into_owned();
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
        device: device.to_string(),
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
    // One season on disk, so the series is that folder: "Season 2" on both devices.
    seasons(a_dir.path(), "Moon Garden", &[2]);
    seasons(a_dir.path(), "Quiet Harbor", &[1, 2]);
    seasons(b_dir.path(), "Paper Lanterns", &[2]);
    shows(a_dir.path(), &a, &a_c, &[]);
    shows(b_dir.path(), &b, &b_c, &[]);
    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base]);
    let device = the_host(&a).device;

    let mine = a_dir
        .path()
        .join("lib/Moon Garden/Season 2/Moon Garden S02E01.mkv");
    // The other show's "Season 2" is not this one: there is no show to put progress on.
    assert!(said(send(&a, &a_c, &mine, &device, false)).starts_with("conflict: "));
    send(&a, &a_c, &mine, &device, true).unwrap();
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
    send(&a, &a_c, &second, &device, false).unwrap();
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
    send(&a, &a_c, &first, &device, true).unwrap();
    let next = first.with_file_name("Quiet Harbor S02E02.mkv");
    send(&a, &a_c, &next, &device, true).unwrap();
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
    assert!(said(send(&a, &a_c, &second, &device, true)).starts_with("conflict: "));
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
    let far = {
        let from: SocketAddr = "198.51.100.9:40000".parse().unwrap();
        let app = core.host_router().layer(MockConnectInfo(from));
        rt.block_on(async {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = l.local_addr().unwrap();
            tokio::spawn(async move { axum::serve(l, app).await });
            format!("http://{at}")
        })
    };
    let offer = wire::Offer {
        document: serde_json::json!({
            "format": "anibeam-export", "version": 2,
            "series": [{"kind": "series", "path": "D:\\Anime\\Quiet Harbor"}],
        })
        .to_string(),
        folder: "Quiet Harbor".into(),
        guessed: false,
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
    anibeam_core::host::keys::pair(core.host(), &phone.public(), "pixel").unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    rt.block_on(async {
        // A paired device off the tailnet is answered, but neither offered this nor given it:
        // its proof does not cover the bytes.
        let proof = phone.sign(&hello.key, now, "n1", "GET", wire::HELLO);
        let there: wire::Hello = http
            .get(format!("{far}{}", wire::HELLO))
            .header(wire::proof::HEADER, proof)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert!(there.features.iter().any(|f| f == wire::FEATURE_DOWNLOADS));
        assert!(!there.features.iter().any(|f| f == wire::FEATURE_RECEIVE));
        let proof = phone.sign(&hello.key, now, "n2", "POST", wire::RECEIVE);
        let refused = http
            .post(format!("{far}{}", wire::RECEIVE))
            .header(wire::proof::HEADER, proof)
            .json(&offer)
            .send()
            .await
            .unwrap();
        assert_eq!(refused.status(), 403);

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
