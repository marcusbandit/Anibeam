//! Two Anibeam computers merge their watch history, resume points and
//! matches (#561): two cores with the same show in different folders, one
//! serving its real router on loopback and the other pulling from it. Only
//! computers of one person do so, by what the tailnet says of each.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;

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

fn exec(core: &Core, sql: &str) {
    let sql = sql.to_string();
    core.store()
        .write(move |c| {
            c.execute_batch(&sql)?;
            Ok(())
        })
        .unwrap();
}

/// (episode key, at) rows of one history table for the show.
fn rows(core: &Core, sql: &'static str) -> Vec<(String, i64)> {
    core.store()
        .read(move |c| {
            let mut stmt = c.prepare(sql)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap()
}

fn completed(core: &Core) -> Vec<(String, i64)> {
    rows(
        core,
        "SELECT episode_key, at FROM completed ORDER BY episode_key",
    )
}

fn views(core: &Core) -> Vec<(String, i64)> {
    rows(core, "SELECT episode_key, at FROM views")
}

fn resume(core: &Core) -> Vec<(String, i64)> {
    rows(
        core,
        "SELECT episode_key, CAST(position AS INTEGER) FROM resume_points",
    )
}

fn the_match(core: &Core) -> (Option<i64>, i64) {
    core.store()
        .read(|c| {
            Ok(
                c.query_row("SELECT tvmaze_id, confirmed FROM series", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?,
            )
        })
        .unwrap()
}

fn pull(
    rt: &tokio::runtime::Runtime,
    core: &Arc<Core>,
    base: &str,
) -> anibeam_core::host::history::Merged {
    rt.block_on(anibeam_core::host::history::pull(core.services(), base))
        .unwrap()
}

#[test]
fn history_from_another_computer_lands_on_the_same_show_here() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    // On the other computer: episode 1 done, episode 2 half watched.
    exec(
        &b,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100);
         INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 1700000200);
         INSERT INTO resume_points (series_id, episode_key, position, duration, at)
             VALUES (1, '2', 600, 1400, 1700000200);",
    );
    let base = serve(&rt, &b);

    let merged = pull(&rt, &a, &base);
    assert_eq!(
        (merged.views, merged.completed, merged.resume_points),
        (1, 1, 1)
    );
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);
    assert_eq!(views(&a), [("2".to_string(), 1700000200)]);
    assert_eq!(resume(&a), [("2".to_string(), 600)]);

    // The same history again changes nothing.
    assert!(!pull(&rt, &a, &base).any());
}

#[test]
fn what_this_computer_watched_later_stays() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    exec(
        &a,
        "INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 1700000900);
         INSERT INTO resume_points (series_id, episode_key, position, duration, at)
             VALUES (1, '2', 900, 1400, 1700000900);",
    );
    exec(
        &b,
        "INSERT INTO views (series_id, episode_key, at) VALUES (1, '1', 1700000200);
         INSERT INTO resume_points (series_id, episode_key, position, duration, at)
             VALUES (1, '2', 300, 1400, 1700000200);",
    );
    let base = serve(&rt, &b);
    pull(&rt, &a, &base);
    assert_eq!(views(&a), [("2".to_string(), 1700000900)]);
    assert_eq!(resume(&a), [("2".to_string(), 900)]);
}

#[test]
fn a_match_comes_over_only_onto_a_show_with_none_confirmed() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    exec(
        &b,
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 21, confirmed = 1;
         INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100);",
    );
    let base = serve(&rt, &b);
    let merged = pull(&rt, &a, &base);
    assert_eq!(merged.matches, 1);
    assert_eq!(the_match(&a), (Some(21), 1));
    assert_eq!(completed(&a).len(), 1);

    // A show here the person matched to something else is another show:
    // its match stays and nothing of the other one's history lands on it.
    let (c_dir, c, c_c) = common::open_core();
    common::library_show(c_dir.path(), &c, &c_c);
    exec(
        &c,
        "UPDATE series SET provider = 'tvmaze', tvmaze_id = 99, confirmed = 1;",
    );
    let merged = pull(&rt, &c, &base);
    assert!(!merged.any(), "{merged:?}");
    assert_eq!(the_match(&c), (Some(99), 1));
    assert!(completed(&c).is_empty());
}

#[test]
fn a_show_only_the_other_computer_has_is_left_there() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    exec(
        &b,
        "UPDATE series SET path = path || ' Elsewhere';
         INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100);",
    );
    let base = serve(&rt, &b);
    assert!(!pull(&rt, &a, &base).any());
    let count: i64 = a
        .store()
        .read(|c| Ok(c.query_row("SELECT COUNT(*) FROM series", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(count, 1, "nothing is created here");
    assert!(completed(&a).is_empty());
}

#[test]
fn the_history_document_carries_nothing_that_belongs_to_one_machine() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(b_dir.path(), &b, &b_c);
    let base = serve(&rt, &b);
    let doc: serde_json::Value = rt.block_on(async {
        reqwest::get(format!("{base}{}", anibeam_host_api::HISTORY))
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert_eq!(doc["format"], "anibeam-export");
    assert_eq!(doc["series"].as_array().unwrap().len(), 1);
    assert!(doc["history"].is_object(), "{}", doc["history"]);
    for gone in ["accounts", "keys", "preferences"] {
        assert!(doc[gone].is_null(), "{gone}: {}", doc[gone]);
    }
    assert!(doc["sources"].as_array().is_none_or(|s| s.is_empty()));
}

#[test]
fn a_resume_point_for_an_episode_finished_here_later_stays_gone() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    // Half watched there at 200; finished here at 900, which took the resume point.
    exec(
        &b,
        "INSERT INTO resume_points (series_id, episode_key, position, duration, at)
             VALUES (1, '2', 600, 1400, 1700000200);",
    );
    exec(
        &a,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '2', 1700000900);",
    );
    let base = serve(&rt, &b);
    pull(&rt, &a, &base);
    assert!(resume(&a).is_empty(), "{:?}", resume(&a));
}

fn removed(core: &Core) -> Vec<(String, i64)> {
    rows(
        core,
        "SELECT episode_key, at FROM history_removed ORDER BY episode_key",
    )
}

/// #651: progress lowered on one computer stays lowered after both pull, and
/// the episode comes back only once someone watches it again.
#[test]
fn lowered_progress_stays_lowered_after_both_pull() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    // Both computers have both episodes done.
    let both = "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100), (1, '2', 1700000200);
                INSERT INTO watch_log (series_id, episode_key, at, how) VALUES (1, '2', 1700000200, 'imported');";
    exec(&a, both);
    exec(&b, both);

    // Here, the count goes back to 1.
    assert_eq!(
        a.call(Call::SetProgress {
            series: 1,
            progress: 1,
            season: None,
        })
        .unwrap(),
        Reply::Ok
    );
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);
    assert_eq!(removed(&a).len(), 1);
    assert_eq!(removed(&a)[0].0, "2");

    // This one pulls from that one first: episode 2 does not come back.
    let base_b = serve(&rt, &b);
    let base_a = serve(&rt, &a);
    pull(&rt, &a, &base_b);
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);

    // That one pulls from this one: episode 2 goes there too, with its
    // imported finish, and the take-back stays there for the next computer.
    let merged = pull(&rt, &b, &base_a);
    assert_eq!(merged.removed, 1, "{merged:?}");
    assert_eq!(completed(&b), [("1".to_string(), 1700000100)]);
    assert_eq!(removed(&b), removed(&a));
    let log: i64 = b
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM watch_log WHERE episode_key = '2'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(log, 0);

    // Both pull again and nothing moves.
    assert!(!pull(&rt, &a, &base_b).any());
    assert!(!pull(&rt, &b, &base_a).any());

    // Watched again there, later: the finish comes back here and clears the take-back.
    let later = anibeam_core::time::now_secs() + 60;
    exec(
        &b,
        &format!("INSERT INTO completed (series_id, episode_key, at) VALUES (1, '2', {later});"),
    );
    assert!(removed(&b).is_empty());
    pull(&rt, &a, &base_b);
    assert_eq!(
        completed(&a),
        [("1".to_string(), 1700000100), ("2".to_string(), later)]
    );
    assert!(removed(&a).is_empty());
}

/// Review of #651: a count takes back only the finishes this computer has, a file here
/// or not. Episode 3 came from another computer with no file here, and goes; episode 2
/// was never watched here, so the count names no take-back for it, and a finish of it
/// another computer has stays there.
#[test]
fn a_count_takes_back_only_finishes_this_computer_has() {
    let (dir, a, c) = common::open_core();
    common::library_show(dir.path(), &a, &c);
    exec(
        &a,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100), (1, '3', 1700000300);",
    );
    a.call(Call::SetProgress {
        series: 1,
        progress: 1,
        season: None,
    })
    .unwrap();
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);
    let keys: Vec<String> = removed(&a).into_iter().map(|r| r.0).collect();
    assert_eq!(keys, ["3"]);
}

/// The owner (user 100) has this computer, a laptop and a phone. Sam (user 200) has a
/// computer and a phone on the same tailnet. The server is tagged, and the box names no
/// user.
const STATUS: &str = r#"{
    "BackendState": "Running",
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "a": {"ID": "nLaptop", "HostName": "laptop", "UserID": 100, "Online": true, "TailscaleIPs": ["100.64.0.2"]},
        "b": {"ID": "nPhone", "HostName": "phone", "UserID": 100, "Online": true, "TailscaleIPs": ["100.64.0.3"]},
        "c": {"ID": "nSamsDesk", "HostName": "sams-desk", "UserID": 200, "Online": true, "TailscaleIPs": ["100.64.0.4"]},
        "d": {"ID": "nSamsPhone", "HostName": "sams-phone", "UserID": 200, "Online": true, "TailscaleIPs": ["100.64.0.5"]},
        "e": {"ID": "nServer", "HostName": "server", "UserID": 900, "Tags": ["tag:server"], "Online": true, "TailscaleIPs": ["100.64.0.6"]},
        "f": {"ID": "nBox", "HostName": "box", "Online": true, "TailscaleIPs": ["100.64.0.7"]}
    },
    "User": {
        "100": {"ID": 100, "LoginName": "alex@example.com", "DisplayName": "Alex"},
        "200": {"ID": 200, "LoginName": "sam@example.com", "DisplayName": "Sam"}
    }
}"#;

const LAPTOP: &str = "100.64.0.2";
const PHONE: &str = "100.64.0.3";
const SAMS_DESK: &str = "100.64.0.4";
const SAMS_PHONE: &str = "100.64.0.5";
const SERVER: &str = "100.64.0.6";
const BOX: &str = "100.64.0.7";

/// The status of the same computer when it is tagged, so it names nobody as its owner.
fn tagged_here() -> String {
    STATUS.replace(
        r#""UserID": 100, "TailscaleIPs": ["100.64.0.1"]"#,
        r#""UserID": 900, "Tags": ["tag:desk"], "TailscaleIPs": ["100.64.0.1"]"#,
    )
}

/// Whether the device at `from` is offered the history of `core`, and how its ask for it
/// is answered.
fn asks(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> (bool, u16) {
    use anibeam_host_api as wire;
    let base = common::serve_host(rt, core, from, false);
    rt.block_on(async {
        let hello = reqwest::get(format!("{base}{}", wire::HELLO))
            .await
            .unwrap();
        // A device the host ties to nobody gets no hello either.
        let offered = match hello.json::<wire::Hello>().await {
            Ok(hello) => hello.features.iter().any(|f| f == wire::FEATURE_HISTORY),
            Err(_) => false,
        };
        let answer = reqwest::get(format!("{base}{}", wire::HISTORY)).await;
        (offered, answer.unwrap().status().as_u16())
    })
}

/// The names of the devices `core` would pull from.
fn pulls_from(core: &Core) -> Option<Vec<String>> {
    let found = anibeam_core::host::history::owners_devices(core.host())?;
    Some(found.into_iter().map(|(name, _)| name).collect())
}

fn takes_from(core: &Core, ip: &str) -> bool {
    anibeam_core::host::history::takes_from(core.host(), &format!("http://{ip}:8790"))
}

#[test]
fn history_is_given_only_to_the_owners_devices() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.into()));
    for from in ["127.0.0.1", "100.64.0.1", LAPTOP, PHONE] {
        assert_eq!(asks(&rt, &core, from), (true, 200), "{from}");
    }
    for from in [SAMS_DESK, SAMS_PHONE, SERVER, BOX] {
        assert_eq!(asks(&rt, &core, from), (false, 403), "{from}");
    }
}

/// What a tagged computer answers, and no more than that: nobody but itself until its
/// owner is picked, then the devices of that person. Between computers on this version or
/// later history does not merge with it either way, since none of them can tell whose it
/// is (`SERVER` in the tests above and below, which a computer neither gives its history
/// to nor takes one from).
#[test]
fn a_tagged_computer_answers_only_the_devices_of_its_picked_owner() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(tagged_here().into()));
    for from in [LAPTOP, SAMS_DESK, SERVER] {
        assert_eq!(asks(&rt, &core, from), (false, 403), "{from}");
    }
    core.call(Call::SetTailnetOwner { user: "100".into() })
        .unwrap();
    assert_eq!(asks(&rt, &core, LAPTOP), (true, 200));
    assert_eq!(asks(&rt, &core, SAMS_DESK), (false, 403));
}

#[test]
fn history_is_taken_only_from_the_owners_devices() {
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.into()));
    let both = vec!["laptop".to_string(), "phone".to_string()];
    assert_eq!(pulls_from(&core), Some(both));
    for ip in [LAPTOP, PHONE] {
        assert!(takes_from(&core, ip), "{ip}");
    }
    for ip in [
        SAMS_DESK,
        SAMS_PHONE,
        SERVER,
        BOX,
        "100.64.0.99",
        "198.51.100.9",
    ] {
        assert!(!takes_from(&core, ip), "{ip}");
    }

    // One the person switched off is not asked.
    core.host().set_switched_off(vec!["nPhone".into()]);
    assert_eq!(pulls_from(&core), Some(vec!["laptop".to_string()]));

    // Tagged here with nobody picked: known, and nobody's.
    core.set_tailscale_status(Some(tagged_here().into()));
    assert_eq!(pulls_from(&core), Some(vec![]));
    assert!(!takes_from(&core, LAPTOP));
}

/// Before Tailscale has answered nobody is known to be the owner, so nothing is given or
/// taken, and the pull is still owed rather than done.
#[test]
fn a_tailnet_that_cannot_be_read_exchanges_nothing_until_it_can() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    let starting = r#"{"BackendState": "Starting", "Self": {"UserID": 0}}"#;
    for unread in ["not json", starting] {
        core.set_tailscale_status(Some(unread.into()));
        assert_eq!(asks(&rt, &core, LAPTOP), (false, 403), "{unread}");
        assert_eq!(pulls_from(&core), None, "{unread}");
        assert!(!takes_from(&core, LAPTOP), "{unread}");
    }

    core.set_tailscale_status(Some(STATUS.into()));
    assert!(pulls_from(&core).is_some());
    assert!(takes_from(&core, LAPTOP));
    assert_eq!(asks(&rt, &core, LAPTOP), (true, 200));
}

/// The whole pull, as the owner's laptop and as Sam's computer make it.
#[test]
fn the_owners_second_computer_merges_and_another_persons_does_not() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    exec(
        &b,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100);",
    );
    b.set_tailscale_status(Some(STATUS.into()));

    let sams = common::serve_host(&rt, &b, SAMS_DESK, false);
    let refused = rt.block_on(anibeam_core::host::history::pull(a.services(), &sams));
    assert!(refused.is_err(), "still due, not merged: {refused:?}");
    assert!(completed(&a).is_empty());

    let laptop = common::serve_host(&rt, &b, LAPTOP, false);
    assert_eq!(pull(&rt, &a, &laptop).completed, 1);
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);
}

/// A clock a little ahead is fine. What is dated later than that is left out, a
/// take-back as much as a finish, and changes nothing here.
#[test]
fn what_is_dated_in_the_future_is_not_merged() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    common::library_show(a_dir.path(), &a, &a_c);
    common::library_show(b_dir.path(), &b, &b_c);
    exec(
        &a,
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 1700000100);",
    );
    let now = anibeam_core::time::now_secs();
    let day = now + 24 * 60 * 60;
    exec(
        &b,
        &format!(
            "INSERT INTO completed (series_id, episode_key, at) VALUES (1, '2', {day});
             INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', {day});
             INSERT INTO resume_points (series_id, episode_key, position, duration, at)
                 VALUES (1, '2', 600, 1400, {day});
             INSERT INTO history_removed (series_id, episode_key, at) VALUES (1, '1', {day});"
        ),
    );
    let base = serve(&rt, &b);
    let merged = pull(&rt, &a, &base);
    assert!(!merged.any(), "{merged:?}");
    assert_eq!(completed(&a), [("1".to_string(), 1700000100)]);
    assert!(views(&a).is_empty() && resume(&a).is_empty() && removed(&a).is_empty());

    let soon = now + 60;
    exec(&b, &format!("UPDATE completed SET at = {soon};"));
    assert_eq!(pull(&rt, &a, &base).completed, 1);
    assert_eq!(completed(&a)[1], ("2".to_string(), soon));
}

/// A library with two episodes in each of these folders, scanned in.
fn library(folders: &[&str]) -> (common::Dir, Arc<Core>) {
    let (dir, core, c) = common::open_core();
    for folder in folders {
        let folder = dir.path().join("lib").join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=2 {
            std::fs::write(folder.join(format!("Episode - {n:02}.mkv")), b"x").unwrap();
        }
    }
    core.call(Call::AddSource {
        path: dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        std::time::Duration::from_secs(10),
    );
    (dir, core)
}

/// The id of the series in this folder of the library.
fn series(core: &Core, folder: &str) -> u64 {
    let end = std::path::Path::new("lib").join(folder);
    core.store()
        .read(|c| {
            let mut stmt = c.prepare("SELECT id, path FROM series")?;
            let all = stmt
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(all)
        })
        .unwrap()
        .into_iter()
        .find(|(_, path)| std::path::Path::new(path).ends_with(&end))
        .map(|(id, _)| id as u64)
        .unwrap_or_else(|| panic!("no series in {folder}"))
}

fn finish(core: &Core, folder: &str, key: &str, at: i64) {
    let id = series(core, folder);
    exec(
        core,
        &format!(
            "INSERT INTO completed (series_id, episode_key, at) VALUES ({id}, '{key}', {at});"
        ),
    );
}

/// The finished episodes of the series in this folder.
fn finished(core: &Core, folder: &str) -> Vec<String> {
    let id = series(core, folder) as i64;
    core.store()
        .read(move |c| {
            let mut stmt = c.prepare(
                "SELECT episode_key FROM completed WHERE series_id = ?1 ORDER BY episode_key",
            )?;
            let keys = stmt
                .query_map([id], |r| r.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(keys)
        })
        .unwrap()
}

/// #2172: each computer has one show in season folders, and not the same one. Nothing of
/// one lands on the other: no finish, no last viewed episode, no resume point, no match,
/// and an episode taken back on one stays finished on the other.
#[test]
fn a_season_folder_is_never_taken_for_another_shows() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_a_dir, a) = library(&["Moon Garden/Season 1", "Moon Garden/Season 2"]);
    let (_b_dir, b) = library(&["Paper Comet/Season 1", "Paper Comet/Season 2"]);
    finish(&a, "Moon Garden/Season 2", "S02E01", 1700000100);
    finish(&b, "Paper Comet/Season 2", "S02E02", 1700000100);
    let id = series(&b, "Paper Comet/Season 2");
    exec(
        &b,
        &format!(
            "UPDATE series SET provider = 'tvmaze', tvmaze_id = 21, confirmed = 1 WHERE id = {id};
             INSERT INTO views (series_id, episode_key, at) VALUES ({id}, 'S02E02', 1700000200);
             INSERT INTO resume_points (series_id, episode_key, position, duration, at)
                 VALUES ({id}, 'S02E02', 600, 1400, 1700000200);
             INSERT INTO history_removed (series_id, episode_key, at) VALUES ({id}, 'S02E01', 1700000300);"
        ),
    );
    let (base_a, base_b) = (serve(&rt, &a), serve(&rt, &b));
    for (core, base) in [(&a, &base_b), (&b, &base_a)] {
        let merged = pull(&rt, core, base);
        assert!(!merged.any(), "{merged:?}");
    }
    assert_eq!(finished(&a, "Moon Garden/Season 2"), ["S02E01"]);
    assert_eq!(finished(&b, "Paper Comet/Season 2"), ["S02E02"]);
}

/// #2172: season folders with common names, two shows of them on both computers, and no
/// match anybody confirmed. Each season gets its own history, a take-back included.
#[test]
fn shows_in_season_folders_of_common_names_sync() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let folders = [
        "Moon Garden/Season 1",
        "Moon Garden/Season 2",
        "Paper Comet/Season 1",
        "Paper Comet/Season 2",
    ];
    let (_a_dir, a) = library(&folders);
    let (_b_dir, b) = library(&folders);
    finish(&b, "Moon Garden/Season 1", "1", 1700000100);
    finish(&b, "Moon Garden/Season 2", "S02E01", 1700000200);
    finish(&b, "Paper Comet/Season 2", "S02E02", 1700000300);
    let (base_a, base_b) = (serve(&rt, &a), serve(&rt, &b));
    assert_eq!(pull(&rt, &a, &base_b).completed, 3);
    assert_eq!(finished(&a, "Moon Garden/Season 1"), ["1"]);
    assert_eq!(finished(&a, "Moon Garden/Season 2"), ["S02E01"]);
    assert!(finished(&a, "Paper Comet/Season 1").is_empty());
    assert_eq!(finished(&a, "Paper Comet/Season 2"), ["S02E02"]);

    a.call(Call::SetProgress {
        series: series(&a, "Moon Garden/Season 2"),
        progress: 0,
        season: Some(2),
    })
    .unwrap();
    assert!(finished(&a, "Moon Garden/Season 2").is_empty());
    assert_eq!(pull(&rt, &b, &base_a).removed, 1);
    assert!(finished(&b, "Moon Garden/Season 2").is_empty());
    assert_eq!(finished(&b, "Moon Garden/Season 1"), ["1"]);
    assert_eq!(finished(&b, "Paper Comet/Season 2"), ["S02E02"]);
}

/// #2172: one season folder on disk is the series `Show`, two are a series each. The one
/// meets its season in both directions, and leaves the other season alone.
#[test]
fn a_lone_season_folder_meets_its_season_of_two() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_a_dir, a) = library(&["Moon Garden/Season 2"]);
    let (_b_dir, b) = library(&["Moon Garden/Season 1", "Moon Garden/Season 2"]);
    finish(&a, "Moon Garden", "S02E01", 1700000100);
    finish(&b, "Moon Garden/Season 1", "1", 1700000200);
    finish(&b, "Moon Garden/Season 2", "S02E02", 1700000300);
    let (base_a, base_b) = (serve(&rt, &a), serve(&rt, &b));
    pull(&rt, &b, &base_a);
    assert_eq!(finished(&b, "Moon Garden/Season 1"), ["1"]);
    assert_eq!(finished(&b, "Moon Garden/Season 2"), ["S02E01", "S02E02"]);
    pull(&rt, &a, &base_b);
    assert_eq!(finished(&a, "Moon Garden"), ["S02E01", "S02E02"]);
}
