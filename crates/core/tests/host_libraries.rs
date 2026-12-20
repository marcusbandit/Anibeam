//! Another Anibeam's library beside this one (#1778): two cores, one serving its real
//! router on loopback and the other reading it. A show both hold is one card with two
//! places, a show only the host holds is a card of its own, and its episode plays from
//! the host, its playback calls answered there.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::*;
use anibeam_host_api as wire;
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

/// Two episodes of `name` in the library folder under `dir`, scanned in.
fn show(dir: &std::path::Path, core: &Core, c: &anibeam_core::events::Collector, names: &[&str]) {
    for name in names {
        let folder = dir.join("lib").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=2 {
            std::fs::write(
                folder.join(format!("[Group] {name} - {n:02} (1080p).mkv")),
                b"x",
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

fn holders(card: &SeriesCard) -> Vec<(Holder, u32)> {
    card.places.iter().map(|p| (p.holder, p.episodes)).collect()
}

#[test]
fn a_hosts_library_shows_beside_this_one_and_plays_from_there() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    show(a_dir.path(), &a, &a_c, &["Show"]);
    show(b_dir.path(), &b, &b_c, &["Show", "Other"]);

    // Before any host is read, nothing says where it lives.
    let before = common::cards(&a, Tab::All, false);
    assert_eq!(before.len(), 1);
    assert!(before[0].places.is_empty());

    let base = serve(&rt, &b);
    a.read_host_libraries(vec![base.clone()]);
    let cards = common::cards(&a, Tab::All, false);
    assert_eq!(cards.len(), 2, "{cards:#?}");

    let shared = cards.iter().find(|c| c.title == "Show").unwrap();
    assert!(shared.id < anibeam_core::library::overlay::REMOTE);
    assert_eq!(holders(shared), [(Holder::Here, 2), (Holder::Host, 2)]);

    let other = cards.iter().find(|c| c.title == "Other").unwrap();
    assert!(anibeam_core::library::overlay::split(other.id).is_some());
    assert_eq!(holders(other), [(Holder::Host, 2)]);

    // The host's show has a page, every row on the host.
    let Reply::SeriesDetail { detail } = a.call(Call::GetSeries { series: other.id }).unwrap()
    else {
        panic!()
    };
    assert_eq!(detail.episodes.len(), 2);
    assert!(detail.episodes.iter().all(|e| {
        e.places.len() == 1 && e.places[0].holder == Holder::Host && e.path.is_empty()
    }));

    // Playing one opens it on the host and streams its file from there.
    let file = detail.episodes[0].file;
    let Reply::Playback { session } = a.call(Call::OpenPlayback { file }).unwrap() else {
        panic!()
    };
    let (_, theirs) = anibeam_core::library::overlay::split(file).unwrap();
    assert_eq!(session.path, format!("{base}{}", wire::file_path(theirs)));
    assert_eq!(session.file, file);
    assert_eq!(session.series, other.id);
    assert!(anibeam_core::library::overlay::split(session.session).is_some());

    // A call from another device never reaches through this one to the host: not a
    // guest's, not the owner's own phone's.
    for profile in [1, 7] {
        assert!(
            a.call_as(
                profile,
                Call::ClosePlayback {
                    session: session.session,
                    position: 1400.0,
                    reason: CloseReason::Ended,
                },
            )
            .is_err(),
            "profile {profile} reached the host"
        );
    }

    // Its ticks and its close go to the host's session.
    a.call(Call::Tick {
        session: session.session,
        position: 30.0,
        paused: false,
    })
    .unwrap();
    a.call(Call::ClosePlayback {
        session: session.session,
        position: 30.0,
        reason: CloseReason::Stopped,
    })
    .unwrap();

    // Nothing of the host's went into this device's own tables.
    let files: i64 = a
        .store()
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(files, 2);

    // Select all takes in the host's card too; the action goes on with this device's own.
    a.call(Call::ActOnSeries {
        series: vec![shared.id, other.id],
        action: SeriesAction::Rescan,
    })
    .unwrap();
}

#[test]
fn a_host_that_does_not_answer_leaves_the_library_as_it_was() {
    let (a_dir, a, a_c) = common::open_core();
    show(a_dir.path(), &a, &a_c, &["Show"]);
    // A port nothing listens on.
    a.read_host_libraries(vec!["http://127.0.0.1:9".to_string()]);
    let cards = common::cards(&a, Tab::All, false);
    assert_eq!(cards.len(), 1);
    assert!(cards[0].places.is_empty());
}
