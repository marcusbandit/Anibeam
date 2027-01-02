//! Which libraries Library and Home show (#2353): this computer's own and each computer
//! added by hand, picked for the run or by default in the preferences. Three cores, two of
//! them serving on loopback and the third reading both through a stand-in for the host
//! client.

mod common;
mod stand;

use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::trackers::Secrets;
use anibeam_core::*;
use stand::Stand;

struct Three {
    rt: tokio::runtime::Runtime,
    dir: common::Dir,
    core: Arc<Core>,
    c: Arc<Collector>,
    bee: String,
    sea: String,
    _others: Vec<(common::Dir, Arc<Core>)>,
}

/// This computer holds "Mine", one added computer "Bee" and the other "Sea".
fn three() -> Three {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    let (s_dir, s, s_c) = common::open_core();
    stand::show(dir.path(), &core, &c, &["Mine"]);
    stand::show(b_dir.path(), &b, &b_c, &["Bee"]);
    stand::show(s_dir.path(), &s, &s_c, &["Sea"]);
    let bee = stand::serve(&rt, &b);
    let sea = stand::serve(&rt, &s);
    reads(&core, &c, dir.path(), &rt);
    for address in [&bee, &sea] {
        core.call(Call::AddComputer {
            address: address.clone(),
        })
        .unwrap();
    }
    stand::read(&core, &c);
    Three {
        rt,
        dir,
        core,
        c,
        bee,
        sea,
        _others: vec![(b_dir, b), (s_dir, s)],
    }
}

/// Reads the computers in `dir`'s list through a stand-in for the host client.
fn reads(core: &Core, _c: &Collector, dir: &std::path::Path, rt: &tokio::runtime::Runtime) {
    core.set_tailscale_status(Some(stand::ALONE.to_vec()));
    core.use_computers(dir.join("computers.json"), &dir.join("computers"), None)
        .unwrap();
    core.set_host_reach(Stand::new(rt));
    core.set_host_libraries(true);
}

fn pick(core: &Core, here: bool, computers: &[&String]) -> Result<Reply, CoreError> {
    core.call(Call::SetShownLibraries {
        here,
        computers: computers.iter().map(|a| a.to_string()).collect(),
    })
}

fn shown(core: &Core) -> Vec<(String, bool)> {
    stand::computers(core)
        .into_iter()
        .map(|r| (r.address, r.shown))
        .collect()
}

fn titles(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn the_libraries_picked_are_the_ones_shown() {
    let t = three();
    let core = &t.core;
    assert_eq!(stand::titles(core), titles(&["Bee", "Mine", "Sea"]));

    // One computer, and not this one.
    let before = t.c.events().len();
    let reply = pick(core, false, &[&t.bee]).unwrap();
    let Reply::Computers { computers } = reply else {
        panic!()
    };
    assert!(!computers[0].shown && computers[1].shown && !computers[2].shown);
    // Only for the run: the default still shows every one.
    assert!(computers.iter().all(|r| r.by_default));
    assert!(
        t.c.events()[before..]
            .iter()
            .any(|e| matches!(e.body, EventBody::LibrariesChanged))
    );
    let cards = stand::library(core);
    assert_eq!(
        cards.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        ["Bee"]
    );
    assert!(cards[0].places.iter().all(|p| p.holder == Holder::Host));

    // Its page opens as its card does, through the computer that holds it.
    let bee_id = cards[0].id;
    assert!(core.call(Call::GetSeries { series: bee_id }).is_ok());

    // This one alone.
    pick(core, true, &[]).unwrap();
    assert_eq!(stand::titles(core), titles(&["Mine"]));
    // A computer left out is not on the airing rail either.
    let Reply::Series { series } = core
        .call(Call::ListAiring {
            offset: 0,
            limit: 50,
        })
        .unwrap()
    else {
        panic!()
    };
    assert!(series.iter().all(|c| c.id != bee_id));

    // Both computers and this one.
    pick(core, true, &[&t.bee, &t.sea]).unwrap();
    assert_eq!(stand::titles(core), titles(&["Bee", "Mine", "Sea"]));
    assert!(shown(core).iter().all(|(_, shown)| *shown));

    // Nothing at all is refused, and the pick stays as it was.
    let none = pick(core, false, &[]);
    assert!(matches!(none, Err(CoreError::Invalid { .. })), "{none:?}");
    assert_eq!(stand::titles(core), titles(&["Bee", "Mine", "Sea"]));
}

#[test]
fn a_computer_away_with_nothing_kept_falls_back_to_this_one() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    stand::show(dir.path(), &core, &c, &["Mine"]);
    reads(&core, &c, dir.path(), &rt);
    let away = stand::NOBODY.to_string();
    core.call(Call::AddComputer {
        address: away.clone(),
    })
    .unwrap();
    stand::read(&core, &c);
    pick(&core, false, &[&away]).unwrap();
    // Nothing picked holds anything, so this computer's own shows rather than nothing.
    assert_eq!(stand::titles(&core), titles(&["Mine"]));
    let rows = stand::computers(&core);
    assert_eq!(rows[1].state, SourceState::Offline);
    // The row says this computer's shows, and that it is only for want of another.
    assert!(rows[0].shown && rows[0].fallback, "{:?}", rows[0]);
    assert!(!rows[1].fallback);
    // Picked, it is shown for its own sake.
    pick(&core, true, &[&away]).unwrap();
    let rows = stand::computers(&core);
    assert!(rows[0].shown && !rows[0].fallback, "{:?}", rows[0]);
}

fn id_of(cards: &[SeriesCard], title: &str) -> u64 {
    cards.iter().find(|c| c.title == title).unwrap().id
}

/// The ids every `SeriesChanged` and every `SeriesRemoved` since event `from` named.
fn told(c: &Collector, from: usize) -> (Vec<u64>, Vec<u64>) {
    let (mut changed, mut removed) = (Vec::new(), Vec::new());
    for e in &c.events()[from..] {
        match &e.body {
            EventBody::SeriesChanged { series } => changed.extend(series.iter().map(|s| s.id)),
            EventBody::SeriesRemoved { ids } => removed.extend(ids.iter().copied()),
            _ => {}
        }
    }
    (changed, removed)
}

#[test]
fn a_change_here_is_left_out_while_this_computer_is_not_shown() {
    let t = three();
    let core = &t.core;
    let mine = id_of(&stand::library(core), "Mine");
    let change = || {
        core.call(Call::SetHidden {
            series: mine,
            hidden: false,
        })
        .unwrap()
    };

    pick(core, false, &[&t.bee]).unwrap();
    let from = t.c.events().len();
    change();
    let (changed, removed) = told(&t.c, from);
    assert!(!changed.contains(&mine), "sent as changed: {changed:?}");
    assert!(removed.contains(&mine), "not sent as gone: {removed:?}");
    assert_eq!(stand::titles(core), titles(&["Bee"]));

    pick(core, true, &[&t.bee]).unwrap();
    let from = t.c.events().len();
    change();
    let (changed, removed) = told(&t.c, from);
    assert!(changed.contains(&mine), "not sent as changed: {changed:?}");
    assert!(!removed.contains(&mine), "sent as gone: {removed:?}");
}

#[test]
fn a_page_opens_whichever_library_holds_it() {
    let t = three();
    let core = &t.core;
    let cards = stand::library(core);
    let (mine, sea) = (id_of(&cards, "Mine"), id_of(&cards, "Sea"));

    // Neither is in the lists, and both pages open all the same: from history, a page put
    // back at launch, or a link.
    pick(core, false, &[&t.bee]).unwrap();
    assert_eq!(stand::titles(core), titles(&["Bee"]));
    for (id, title) in [(mine, "Mine"), (sea, "Sea")] {
        match core.call(Call::GetSeries { series: id }) {
            Ok(Reply::SeriesDetail { detail }) => assert_eq!(detail.card.title, title),
            other => panic!("{title}: {other:?}"),
        }
    }
}

#[test]
fn the_default_is_kept_and_a_forgotten_computer_leaves_it() {
    let t = three();
    let core = &t.core;
    pick(core, false, &[&t.bee]).unwrap();

    // A new default takes the place of the run's pick.
    let Reply::Preferences { mut preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    preferences.library_off_computers = vec![t.sea.clone()];
    core.call(Call::SetPreferences {
        preferences: preferences.clone(),
    })
    .unwrap();
    assert_eq!(stand::titles(core), titles(&["Bee", "Mine"]));
    let rows = stand::computers(core);
    assert!(rows[0].shown && rows[1].shown && !rows[2].shown);
    assert!(rows[0].by_default && rows[1].by_default && !rows[2].by_default);

    // Opened again, the default is read back.
    core.shutdown();
    let paths = CorePaths::under(t.dir.path());
    let secrets = Secrets::file_only(paths.secrets_path());
    let again = Core::open_with_secrets(paths, secrets).unwrap();
    let c = Arc::new(Collector::default());
    let _sub = again.subscribe(c.clone());
    reads(&again, &c, t.dir.path(), &t.rt);
    stand::read(&again, &c);
    assert_eq!(stand::titles(&again), titles(&["Bee", "Mine"]));

    // Forgotten, it goes from the default too, and its cards with it.
    again
        .call(Call::ForgetComputer {
            address: t.sea.clone(),
        })
        .unwrap();
    let Reply::Preferences { preferences } = again.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    assert!(preferences.library_off_computers.is_empty());
    assert!(
        c.wait_for(
            |events| events
                .iter()
                .any(|e| matches!(e.body, EventBody::LibrariesChanged)),
            Duration::from_secs(5),
        ),
        "no LibrariesChanged"
    );
    assert_eq!(stand::computers(&again).len(), 2);
    assert_eq!(stand::titles(&again), titles(&["Bee", "Mine"]));
}
