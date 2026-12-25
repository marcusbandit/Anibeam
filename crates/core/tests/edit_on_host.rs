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
    _a_dir: common::Dir,
    b_dir: common::Dir,
    a: Arc<Core>,
    a_c: Arc<Collector>,
    b: Arc<Core>,
}

fn two() -> Two {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(b_dir.path(), &b, &b_c);
    let base = common::serve_host(&rt, &b, "127.0.0.1", false);
    a.read_host_libraries(vec![base]);
    Two {
        _rt: rt,
        _a_dir: a_dir,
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
        .join("lib/Show/[Group] Show - 02 (1080p).mkv");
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
