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
    common::wait_job(&a_c, job);
    common::wait_for(
        &b_c,
        |e| e.job.as_ref().is_some_and(|j| j.kind == JobKind::Download),
        Duration::from_secs(5),
    );
}
