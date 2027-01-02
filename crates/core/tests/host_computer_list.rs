//! The computers added by hand (#2353): added, listed, forgotten and kept in their file,
//! tested once at an address, paired through the way to the computers, refused to any other
//! device, and started from one sweep of the tailnet on a desktop that had no list.

mod common;
mod stand;

use std::time::Duration;

use anibeam_core::*;
use stand::{NOBODY, NOT_ANIBEAM, PAIR_FIRST, REFUSES, Stand};

fn use_computers(core: &Core, dir: &std::path::Path) -> std::path::PathBuf {
    let file = dir.join("computers.json");
    core.use_computers(file.clone(), &dir.join("computers"), None)
        .unwrap();
    file
}

fn saved(file: &std::path::Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

fn test(core: &Core, address: &str) -> ComputerTest {
    match core
        .call(Call::TestComputer {
            address: address.into(),
        })
        .unwrap()
    {
        Reply::ComputerTested { result } => result,
        other => panic!("{other:?}"),
    }
}

fn libraries_changed(c: &anibeam_core::events::Collector) -> usize {
    c.events()
        .iter()
        .filter(|e| matches!(e.body, EventBody::LibrariesChanged))
        .count()
}

#[test]
fn a_computer_is_added_listed_kept_and_forgotten() {
    let (dir, core, c) = common::open_core();
    let file = use_computers(&core, dir.path());

    // This computer is always the first row.
    let rows = stand::computers(&core);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].here && rows[0].shown && rows[0].by_default);
    assert!(rows[0].address.is_empty());

    let Reply::Computers { computers } = core
        .call(Call::AddComputer {
            address: "http://198.51.100.7:8790/".into(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(computers.len(), 2);
    let desk = &computers[1];
    assert_eq!(desk.address, "198.51.100.7:8790");
    assert!(!desk.here && !desk.paired && desk.shown && desk.by_default);
    assert_eq!(desk.state, SourceState::Unread);
    assert_eq!(saved(&file)["computers"][0]["address"], "198.51.100.7:8790");
    assert_eq!(libraries_changed(&c), 1);

    // The same again stays one row; an address that does not read is refused.
    core.call(Call::AddComputer {
        address: "198.51.100.7:8790".into(),
    })
    .unwrap();
    assert_eq!(stand::computers(&core).len(), 2);
    let https = core.call(Call::AddComputer {
        address: "https://desk".into(),
    });
    assert!(matches!(https, Err(CoreError::Invalid { .. })), "{https:?}");

    // Another core over the same file reads the same list.
    let (other_dir, other, _) = common::open_core();
    other
        .use_computers(file.clone(), &other_dir.path().join("computers"), None)
        .unwrap();
    assert_eq!(stand::computers(&other)[1].address, "198.51.100.7:8790");

    let Reply::Computers { computers } = core
        .call(Call::ForgetComputer {
            address: "198.51.100.7:8790".into(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(computers.len(), 1);
    assert_eq!(saved(&file)["computers"], serde_json::json!([]));
}

#[test]
fn a_list_that_does_not_read_is_set_aside() {
    let (dir, core, _c) = common::open_core();
    let file = dir.path().join("computers.json");
    std::fs::write(&file, b"{ not json").unwrap();
    use_computers(&core, dir.path());
    assert_eq!(stand::computers(&core).len(), 1);
    assert!(dir.path().join("computers.json.unread").exists());
}

#[test]
fn a_test_says_what_answered_there() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    stand::show(b_dir.path(), &b, &b_c, &["Show"]);
    let address = stand::serve(&rt, &b);
    use_computers(&core, dir.path());
    core.set_host_reach(Stand::new(&rt));

    // Tested before it is added: nothing is kept of it.
    match test(&core, &address) {
        ComputerTest::Serving {
            name,
            series,
            episodes,
            paired,
            ..
        } => {
            assert!(!name.is_empty());
            assert_eq!((series, episodes), (1, 2));
            assert!(!paired);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(stand::computers(&core).len(), 1);

    // Added, its row says what the test found.
    core.call(Call::AddComputer {
        address: address.clone(),
    })
    .unwrap();
    test(&core, &address);
    let row = &stand::computers(&core)[1];
    assert_eq!(row.state, SourceState::Online, "{row:?}");
    assert_eq!((row.series, row.episodes), (1, 2));
    assert!(row.checked_at > 0 && row.answered_at > 0);

    assert_eq!(test(&core, PAIR_FIRST), ComputerTest::NeedsPairing);
    assert!(matches!(
        test(&core, NOT_ANIBEAM),
        ComputerTest::NotAnibeam { .. }
    ));
    assert!(matches!(test(&core, REFUSES), ComputerTest::Refused { .. }));
    match test(&core, NOBODY) {
        ComputerTest::Unreachable { reason } => assert!(!reason.is_empty()),
        other => panic!("{other:?}"),
    }
    let https = core.call(Call::TestComputer {
        address: "https://desk".into(),
    });
    assert!(matches!(https, Err(CoreError::Invalid { .. })), "{https:?}");
    drop(c);
}

#[test]
fn a_computer_is_paired_through_the_way_to_the_computers() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, _c) = common::open_core();
    let file = use_computers(&core, dir.path());
    let stand = Stand::new(&rt);
    core.set_host_reach(stand.clone());

    let Reply::ComputerPairing { offer } = core
        .call(Call::PairComputer {
            address: "198.51.100.7:8790".into(),
            name: String::new(),
        })
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(offer.code, "123 456");
    assert_eq!((offer.host.as_str(), offer.lasts), ("desk", 120));
    // Asked as this computer's name, and added before the code came back.
    let asked = stand.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert!(!asked[0].ends_with(" as "), "{asked:?}");
    assert!(!stand::computers(&core)[1].paired);

    let reply = core.call(Call::TrustComputer { trust: true }).unwrap();
    assert_eq!(reply, Reply::ComputerPaired { paired: true });
    assert!(stand::computers(&core)[1].paired);
    assert_eq!(saved(&file)["computers"][0]["key"], "ab12");

    // No pairing is under way any more.
    assert!(core.call(Call::TrustComputer { trust: true }).is_err());

    // One the person did not trust stays unpaired.
    core.call(Call::PairComputer {
        address: "198.51.100.9:8790".into(),
        name: "Laptop".into(),
    })
    .unwrap();
    let reply = core.call(Call::TrustComputer { trust: false }).unwrap();
    assert_eq!(reply, Reply::ComputerPaired { paired: false });
    assert!(!stand::computers(&core)[2].paired);
}

/// The owner (user 100) has this machine and a phone.
const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.70.1.2"]}
    },
    "User": {"100": {"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"}}
}"#;

#[test]
fn no_other_device_changes_which_computers_are_read() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, _c) = common::open_core();
    use_computers(&core, dir.path());
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let phone = common::serve_host(&rt, &core, "100.70.1.2", false);
    let calls = [
        Call::ListComputers,
        Call::AddComputer {
            address: "198.51.100.7:8790".into(),
        },
        Call::ForgetComputer {
            address: "198.51.100.7:8790".into(),
        },
        Call::TestComputer {
            address: "198.51.100.7:8790".into(),
        },
        Call::PairComputer {
            address: "198.51.100.7:8790".into(),
            name: String::new(),
        },
        Call::TrustComputer { trust: true },
        Call::RetryComputers,
        Call::SetShownLibraries {
            here: true,
            computers: Vec::new(),
        },
    ];
    let http = reqwest::Client::new();
    for call in &calls {
        let body = serde_json::to_vec(call).unwrap();
        let status = rt.block_on(async {
            http.post(format!("{phone}{}", anibeam_host_api::CALL))
                .header("content-type", "application/json")
                .body(body)
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16()
        });
        assert_eq!(status, 403, "{call:?}");
        // Nor does the core take one from another device that did reach it.
        let reply = core.call_as(anibeam_core::profiles::OWNER, call.clone());
        assert!(
            matches!(reply, Err(CoreError::Invalid { .. })),
            "{call:?}: {reply:?}"
        );
    }
    assert_eq!(stand::computers(&core).len(), 1, "nothing was added");
}

#[test]
fn a_desktop_with_no_list_starts_it_from_one_sweep_of_the_tailnet() {
    let swept = |c: &anibeam_core::events::Collector| {
        assert!(
            c.wait_for(
                |events| events
                    .iter()
                    .any(|e| matches!(e.body, EventBody::LibrariesChanged)),
                Duration::from_secs(10),
            ),
            "the sweep did not end"
        );
    };
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(stand::ALONE.to_vec()));
    let file = use_computers(&core, dir.path());
    assert!(!file.exists());
    core.seed_computers_from_tailnet();
    swept(&c);
    // Nobody answered (Tailscale not up yet, say): no list is written, so the next start
    // sweeps again rather than leaving the computers out for good.
    assert!(!file.exists(), "an empty sweep wrote the list");
    // Once a run.
    core.seed_computers_from_tailnet();
    assert_eq!(libraries_changed(&c), 1);

    // The next start, with still no list, sweeps again.
    let (next_dir, next, next_c) = common::open_core();
    next.set_tailscale_status(Some(stand::ALONE.to_vec()));
    next.use_computers(file.clone(), &next_dir.path().join("computers"), None)
        .unwrap();
    next.seed_computers_from_tailnet();
    swept(&next_c);
    assert!(!file.exists());

    // A computer added by hand writes the list, which ends the sweeps, and no later start
    // writes over it.
    next.call(Call::AddComputer {
        address: stand::NOBODY.into(),
    })
    .unwrap();
    assert_eq!(saved(&file)["computers"].as_array().unwrap().len(), 1);
    let (other_dir, other, other_c) = common::open_core();
    other.set_tailscale_status(Some(stand::ALONE.to_vec()));
    other
        .use_computers(file.clone(), &other_dir.path().join("computers"), None)
        .unwrap();
    other.seed_computers_from_tailnet();
    // It returns at once with a list already there: nothing was started to wait for.
    assert_eq!(libraries_changed(&other_c), 0);
    assert_eq!(saved(&file)["computers"].as_array().unwrap().len(), 1);
}
