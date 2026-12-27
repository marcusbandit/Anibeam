//! A show only a host holds, changed from here (#1979): two cores, one serving its real
//! router on loopback and the other reading it as one of the owner's devices. The page here
//! is the host's own page, every change is carried out there, and the page shows it.

mod common;

use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::*;

/// The host's show as this device lists it: its card, by the id this device gives it.
fn host_card(core: &Core) -> SeriesCard {
    common::cards(core, Tab::All, true)
        .into_iter()
        .find(|c| c.places.iter().any(|p| p.holder == Holder::Host))
        .expect("the host's show")
}

fn page(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeriesPage { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// Waits for the page here to say it changed after the events seen so far, then reads it.
fn page_after(core: &Core, c: &Collector, seen: usize, series: u64) -> SeriesDetail {
    let arrived = c.wait_for(
        |events| {
            events.iter().skip(seen).any(|e| {
                matches!(&e.body, EventBody::SeriesChanged { series: cards }
                    if cards.iter().any(|card| card.id == series))
            })
        },
        Duration::from_secs(10),
    );
    assert!(arrived, "no change said after {seen}: {:#?}", c.events());
    page(core, series)
}

/// Reads the page here until it shows what `done` looks for, as its reads come in.
fn page_until(
    core: &Core,
    c: &Collector,
    series: u64,
    done: impl Fn(&SeriesDetail) -> bool,
) -> SeriesDetail {
    let until = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let p = page(core, series);
        if done(&p) {
            return p;
        }
        assert!(std::time::Instant::now() < until, "never shown: {p:#?}");
        let seen = c.events().len();
        c.wait_for(|events| events.len() > seen, Duration::from_millis(500));
    }
}

/// The host's show as the host itself reads it, by the id this device gives it.
fn host_show(b: &Core, ours: u64) -> SeriesCard {
    let (_, theirs) = anibeam_library::overlay::split(ours).expect("a host's id");
    page(b, theirs).card
}

struct Two {
    _rt: tokio::runtime::Runtime,
    a_dir: common::Dir,
    b_dir: common::Dir,
    a: Arc<Core>,
    a_c: Arc<Collector>,
    b: Arc<Core>,
}

fn two() -> Two {
    two_with(|_| {})
}

/// [`two`], with `before` run on the host's folder before its library is read.
fn two_with(before: impl Fn(&std::path::Path)) -> Two {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    before(b_dir.path());
    common::library_show(b_dir.path(), &b, &b_c);
    let base = common::serve_host(&rt, &b, "127.0.0.1", false);
    a.read_host_libraries(vec![base]);
    Two {
        _rt: rt,
        a_dir,
        b_dir,
        a,
        a_c,
        b,
    }
}

#[test]
fn the_page_of_a_hosts_show_is_its_own_page_and_takes_changes() {
    let t = two();
    let card = host_card(&t.a);
    assert!(
        card.places
            .iter()
            .any(|p| p.holder == Holder::Host && p.edits && p.tracks),
        "the owner's host takes changes: {:?}",
        card.places
    );

    // The first read is the host's library; the host's own page follows.
    let seen = t.a_c.events().len();
    let thin = page(&t.a, card.id);
    assert!(thin.episodes.iter().all(|e| e.path.is_empty()));
    let full = page_after(&t.a, &t.a_c, seen, card.id);
    assert_eq!(full.card.id, card.id);
    assert_eq!(full.episodes.len(), 2);
    assert!(
        full.episodes.iter().all(|e| e.path.ends_with(".mkv")
            && !e.path.contains('/')
            && anibeam_library::overlay::split(e.file).is_some()),
        "{:#?}",
        full.episodes
    );

    // A change the host answers at once is a job here, so the window never waits on the
    // network: carried out there, and the page here shows it.
    let job = common::started(
        &t.a,
        Call::SetEpisodeCount {
            series: card.id,
            count: Some(24),
        },
    );
    common::wait_job(&t.a_c, job);
    assert_eq!(host_show(&t.b, card.id).episodes_set, Some(24));
    let after = page_until(&t.a, &t.a_c, card.id, |p| p.card.episodes_set == Some(24));
    assert_eq!(after.card.episodes_set, Some(24));

    let job = common::started(
        &t.a,
        Call::SetHidden {
            series: card.id,
            hidden: true,
        },
    );
    common::wait_job(&t.a_c, job);
    assert!(host_show(&t.b, card.id).hidden);
    assert!(
        page_until(&t.a, &t.a_c, card.id, |p| p.card.hidden)
            .card
            .hidden
    );
    let job = common::started(
        &t.a,
        Call::SetHidden {
            series: card.id,
            hidden: false,
        },
    );
    common::wait_job(&t.a_c, job);

    // A job there is a job here, which ends when the host's does.
    let job = common::started(&t.a, Call::RescanSeries { series: card.id });
    let end = common::wait_job(&t.a_c, job);
    assert!(
        !matches!(end.body, EventBody::JobFailed { .. }),
        "{:?}",
        end.body
    );

    // A delete trashes the host's file, and the page here loses its row.
    let gone = full.episodes[1].file;
    t.a.call(Call::DeleteEpisodes {
        series: card.id,
        files: vec![gone],
        stop_following: false,
        stop_downloading: Vec::new(),
    })
    .unwrap();
    let there = t
        .b_dir
        .path()
        .join("lib")
        .join("Show")
        .join("[Group] Show - 02 (1080p).mkv");
    assert!(!there.exists(), "the host's file is still there");
    let after = page_until(&t.a, &t.a_c, card.id, |p| p.episodes.len() == 1);
    assert!(after.episodes.iter().all(|e| e.file != gone));
}

#[test]
fn an_error_there_reaches_this_device() {
    let t = two();
    let card = host_card(&t.a);
    let file = page(&t.a, card.id).episodes[0].file;
    // The host no longer holds the show: its library folder is gone.
    let Reply::Sources { sources } = t.b.call(Call::ListSources).unwrap() else {
        panic!()
    };
    for s in sources {
        t.b.call(Call::RemoveSource { source: s.id }).unwrap();
    }

    // A call waited on fails with the host's error, naming the device.
    let e =
        t.a.call(Call::DeleteEpisodes {
            series: card.id,
            files: vec![file],
            stop_following: false,
            stop_downloading: Vec::new(),
        })
        .unwrap_err();
    assert!(matches!(e, CoreError::Service { .. }), "{e:?}");

    // A quick change fails as its job.
    let job = common::started(
        &t.a,
        Call::SetEpisodeCount {
            series: card.id,
            count: Some(3),
        },
    );
    let end = common::wait_job(&t.a_c, job);
    assert!(
        matches!(end.body, EventBody::JobFailed { .. }),
        "{:?}",
        end.body
    );

    // A job fails here with it too.
    let job = common::started(&t.a, Call::RescanSeries { series: card.id });
    let end = common::wait_job(&t.a_c, job);
    assert!(
        matches!(end.body, EventBody::JobFailed { .. }),
        "{:?}",
        end.body
    );
}

#[test]
fn a_call_from_another_device_is_never_handed_on() {
    let t = two();
    let card = host_card(&t.a);
    let calls = [
        Call::SetHidden {
            series: card.id,
            hidden: true,
        },
        Call::RescanSeries { series: card.id },
        Call::GetSeriesPage { series: card.id },
    ];
    // Not a guest's device, and not the owner's either: whatever comes over the host API
    // stays on this device.
    for profile in [1, 7] {
        for call in calls.clone() {
            assert!(
                t.a.call_as(profile, call.clone()).is_err(),
                "{profile}: {call:?} went on"
            );
        }
    }
    assert!(!host_show(&t.b, card.id).hidden);
}

/// Puts a frame of the show's episode `n` in the cache of the core in `dir`, as its worker
/// would have, and returns the file's name.
fn frame(dir: &std::path::Path, n: u32, bytes: &[u8]) -> String {
    frame_of(dir, &format!("[Group] Show - {n:02} (1080p).mkv"), bytes)
}

/// [`frame`], of the file `name` in the show's folder.
fn frame_of(dir: &std::path::Path, name: &str, bytes: &[u8]) -> String {
    let file = dir.join("lib").join("Show").join(name);
    let meta = std::fs::metadata(&file).unwrap();
    let at = meta.modified().unwrap();
    let at = at.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let frames = dir.join("cache/frames");
    std::fs::create_dir_all(&frames).unwrap();
    let out = anibeam_library::frames::file_for(
        &frames,
        &file.to_string_lossy(),
        meta.len(),
        i64::try_from(at).unwrap(),
    );
    std::fs::write(&out, bytes).unwrap();
    out.file_name().unwrap().to_string_lossy().into_owned()
}

/// The episode's frame, read from the copy this device keeps.
fn copy_of(detail: &SeriesDetail, number: f64) -> Option<Vec<u8>> {
    let e = detail.episodes.iter().find(|e| e.number == number)?;
    let path = e.frame.as_deref()?;
    assert!(path.contains("host-pictures"), "{path}");
    Some(std::fs::read(path).unwrap())
}

fn home(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// Reads as Home does until `done`, as the page and its pictures come in.
fn home_until(t: &Two, series: u64, done: impl Fn(&SeriesDetail) -> bool) -> SeriesDetail {
    let until = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        let d = home(&t.a, series);
        if done(&d) {
            return d;
        }
        assert!(std::time::Instant::now() < until, "never shown: {d:#?}");
        let seen = t.a_c.events().len();
        t.a_c
            .wait_for(|events| events.len() > seen, Duration::from_millis(500));
    }
}

#[test]
fn the_pictures_of_a_hosts_show_are_copied_here() {
    let t = two();
    frame(t.b_dir.path(), 1, b"\xFF\xD8\xFFone");
    let second = frame(t.b_dir.path(), 2, b"\xFF\xD8\xFFtwo");
    let card = host_card(&t.a);

    // Home fetches the picture of the episode it shows, and no other.
    let d = home_until(&t, card.id, |d| copy_of(d, 1.0).is_some());
    assert_eq!(copy_of(&d, 1.0).unwrap(), b"\xFF\xD8\xFFone");
    assert_eq!(copy_of(&d, 2.0), None);
    let copies = t.a_dir.path().join("cache/host-pictures");
    assert!(!copies.join(&second).exists());

    // The show's page fetches the rest.
    let full = page_until(&t.a, &t.a_c, card.id, |p| copy_of(p, 2.0).is_some());
    assert_eq!(copy_of(&full, 2.0).unwrap(), b"\xFF\xD8\xFFtwo");
}

#[test]
fn what_is_no_picture_is_not_kept() {
    let t = two();
    let bad = frame(t.b_dir.path(), 1, b"<html>gone</html>");
    let good = frame(t.b_dir.path(), 2, b"\xFF\xD8\xFFtwo");
    let card = host_card(&t.a);
    page_until(&t.a, &t.a_c, card.id, |p| copy_of(p, 2.0).is_some());
    let copies = t.a_dir.path().join("cache/host-pictures");
    assert!(copies.join(good).is_file());
    // Both are asked for in one batch, which is over once it is said.
    assert!(!copies.join(bad).exists());
}

#[test]
fn a_frame_the_host_takes_later_reaches_an_open_page() {
    let t = two();
    let card = host_card(&t.a);
    let seen = t.a_c.events().len();
    page(&t.a, card.id);
    page_after(&t.a, &t.a_c, seen, card.id);
    // Nothing more is asked here: the page hears of it by itself.
    let seen = t.a_c.events().len();
    frame(t.b_dir.path(), 1, b"\xFF\xD8\xFFone");
    page_after(&t.a, &t.a_c, seen, card.id);
    let d = page_until(&t.a, &t.a_c, card.id, |p| copy_of(p, 1.0).is_some());
    assert_eq!(copy_of(&d, 1.0).unwrap(), b"\xFF\xD8\xFFone");
}

#[test]
fn a_show_held_here_too_borrows_the_picture_of_a_hosts_episode() {
    let t = two();
    frame(t.b_dir.path(), 2, b"\xFF\xD8\xFFtwo");
    // The same show here, with its first episode alone.
    let show = t.a_dir.path().join("lib").join("Show");
    std::fs::create_dir_all(&show).unwrap();
    std::fs::write(show.join("[Group] Show - 01 (1080p).mkv"), b"x").unwrap();
    t.a.call(Call::AddSource {
        path: t.a_dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &t.a_c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let card = host_card(&t.a);
    assert!(
        anibeam_library::overlay::split(card.id).is_none(),
        "one card, its own"
    );
    let d = page_until(&t.a, &t.a_c, card.id, |p| copy_of(p, 2.0).is_some());
    assert_eq!(copy_of(&d, 2.0).unwrap(), b"\xFF\xD8\xFFtwo");
    assert_eq!(d.card.id, card.id);

    // Another device that reads this page is not lent it.
    let read = Call::GetSeriesPage { series: card.id };
    let Reply::SeriesDetail { detail } = t.a.call_as(profiles::OWNER, read).unwrap() else {
        panic!()
    };
    assert!(copy_of(&detail, 2.0).is_none());

    // With the show here gone, a change to the host's is said of the host's own card.
    let Reply::Sources { sources } = t.a.call(Call::ListSources).unwrap() else {
        panic!()
    };
    let source = sources[0].id;
    t.a.call(Call::RemoveSource { source }).unwrap();
    let theirs = host_card(&t.a).id;
    assert!(anibeam_library::overlay::split(theirs).is_some());
    let seen = t.a_c.events().len();
    t.a.call(Call::SetHidden {
        series: theirs,
        hidden: true,
    })
    .unwrap();
    assert!(page_after(&t.a, &t.a_c, seen, theirs).card.hidden);
}

/// The host takes a frame of one version of an episode, and the row here may name another.
#[test]
fn a_picture_of_another_version_of_the_episode_is_borrowed() {
    let t = two_with(|dir| {
        let show = dir.join("lib").join("Show");
        std::fs::create_dir_all(&show).unwrap();
        std::fs::write(show.join("[Other] Show - 02 (720p).mkv"), b"xy").unwrap();
    });
    let show = t.a_dir.path().join("lib").join("Show");
    std::fs::create_dir_all(&show).unwrap();
    std::fs::write(show.join("[Group] Show - 01 (1080p).mkv"), b"x").unwrap();
    t.a.call(Call::AddSource {
        path: t.a_dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &t.a_c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let ours = host_card(&t.a).id;
    let row = page(&t.a, ours)
        .episodes
        .into_iter()
        .find(|e| e.number == 2.0)
        .unwrap();
    let (_, named) = anibeam_library::overlay::split(row.file).expect("a host's file");

    // The host plays the version the row here does not name, so it takes a frame of that one.
    let theirs = common::cards(&t.b, Tab::All, true)[0].id;
    let other = page(&t.b, theirs)
        .episodes
        .into_iter()
        .find(|e| e.number == 2.0 && e.file != named)
        .expect("a second version");
    let Reply::Playback { session } = t.b.call(Call::OpenPlayback { file: other.file }).unwrap()
    else {
        panic!()
    };
    let session = session.session;
    t.b.call(Call::ReportChapters {
        session,
        chapters: Vec::new(),
        duration: 1400.0,
    })
    .unwrap();
    for second in 0..=60 {
        t.b.call(Call::Tick {
            session,
            position: f64::from(second),
            paused: false,
        })
        .unwrap();
    }
    t.b.call(Call::ClosePlayback {
        session,
        position: 60.0,
        reason: CloseReason::Stopped,
    })
    .unwrap();
    let name = std::path::Path::new(&other.path).file_name().unwrap();
    frame_of(t.b_dir.path(), &name.to_string_lossy(), b"\xFF\xD8\xFFtwo");
    let there = page(&t.b, theirs).episodes;
    let framed = |file| there.iter().any(|e| e.file == file && e.frame.is_some());
    assert!(framed(other.file) && !framed(named), "{there:#?}");

    let d = page_until(&t.a, &t.a_c, ours, |p| copy_of(p, 2.0).is_some());
    assert_eq!(copy_of(&d, 2.0).unwrap(), b"\xFF\xD8\xFFtwo");
}

#[test]
fn a_picture_is_served_by_name_to_the_owner_alone() {
    let t = two();
    let name = frame(t.b_dir.path(), 1, b"\xFF\xD8\xFFone");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let base = common::serve_host(&rt, &t.b, "127.0.0.1", false);
    let status = |path: &str| {
        let url = format!("{base}{path}");
        rt.block_on(async { reqwest::get(url).await.unwrap().status().as_u16() })
    };
    assert_eq!(status(&format!("/api/v1/pictures/{name}")), 200);
    for bad in ["..%2Flibrary.db", "library.db", "0000000000000000.jpg"] {
        assert_eq!(status(&format!("/api/v1/pictures/{bad}")), 404, "{bad}");
    }
}
