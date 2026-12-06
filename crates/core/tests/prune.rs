//! Unsubscribing from finished shows, end to end against `FakeHttp`: a
//! subscription read prunes the rule of a show that finished 16 days ago,
//! and its feed, in qBittorrent through the same calls a user's removal
//! makes, once a day, and never while the setting is off, the torrent client
//! is down or the shell turned it off.

mod common;
mod fixtures;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anibeam_core::events::Collector;
use anibeam_core::net::{Body, FakeHttp, HttpRequest};
use anibeam_core::*;
use serde_json::json;

const DAY: i64 = 86_400;

fn settings(prune: bool) -> DownloadSettings {
    DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: "http://localhost:9090".to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: prune,
        rolling: Default::default(),
    }
}

fn save(core: &Core, settings: DownloadSettings) {
    let reply = core
        .call(Call::SetDownloadSettings {
            settings,
            torrent_password: Some("pw".to_string()),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
}

/// A show in the library: matched to an AniList media of the given status
/// whose last episode aired `last_aired_days_ago` days ago, or never.
fn series(core: &Core, source: u64, id: u64, status: &str, last_aired_days_ago: Option<i64>) {
    let name = format!("Show {id}");
    let s = fixtures::insert_series(
        core,
        source,
        SeriesKind::Show,
        &format!("/lib/{name}"),
        &name,
    );
    fixtures::media(id, &name)
        .episodes(2)
        .status(status)
        .score(80)
        .insert(core);
    fixtures::match_series(core, s, Some(id), Some(1000 + id));
    if let Some(days) = last_aired_days_ago {
        let now = time::now_secs();
        fixtures::insert_airing(core, id, 1, now - (days + 7) * DAY);
        fixtures::insert_airing(core, id, 2, now - days * DAY);
    }
}

const NAMES: [&str; 6] = ["Show 1", "Show 2", "Show 3", "Show 4", "Show 5", "Unlinked"];

fn feed_of(name: &str) -> String {
    format!(
        "https://tracker.example/?page=rss&q={}",
        name.replace(' ', "+")
    )
}

/// The rules as qBittorrent lists them, each saving into its show's folder.
fn rules_json() -> String {
    let rules: serde_json::Map<String, serde_json::Value> = NAMES
        .iter()
        .map(|n| {
            (
                n.to_string(),
                json!({"affectedFeeds": [feed_of(n)], "savePath": format!("/lib/{n}")}),
            )
        })
        .collect();
    serde_json::Value::Object(rules).to_string()
}

/// The feeds as qBittorrent lists them, one per rule.
fn feeds_json() -> String {
    let feeds: serde_json::Map<String, serde_json::Value> = NAMES
        .iter()
        .map(|n| (n.to_string(), json!({"uid": n, "url": feed_of(n)})))
        .collect();
    serde_json::Value::Object(feeds).to_string()
}

/// The library, its torrent client's save folder and the settings.
fn setup(prune: bool) -> (common::Dir, Arc<Core>, Arc<Collector>, Arc<FakeHttp>) {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings(prune));
    let src = fixtures::insert_source(&core, "/lib");
    series(&core, src, 1, "FINISHED", Some(16));
    series(&core, src, 2, "FINISHED", Some(15));
    series(&core, src, 3, "RELEASING", Some(40));
    series(&core, src, 4, "FINISHED", None);
    series(&core, src, 5, "CANCELLED", Some(16));
    for _ in 0..8 {
        http.push_for("app/defaultSavePath", 200, "/lib");
    }
    (dir, core, c, http)
}

/// Two torrents saved into each rule's folder: only a rule that has taken
/// something is a show's subscription.
fn torrents_json() -> String {
    let torrents: Vec<serde_json::Value> = NAMES
        .iter()
        .flat_map(|n| {
            (1..=2).map(move |e| {
                json!({"hash": format!("{n}-{e}"), "name": format!("{n} - {e:02}"),
                       "save_path": format!("/lib/{n}")})
            })
        })
        .collect();
    serde_json::Value::Array(torrents).to_string()
}

/// What one subscription read asks qBittorrent: its rules and its torrents.
fn push_read(http: &FakeHttp) {
    http.push_for("rss/rules", 200, rules_json());
    http.push_for("torrents/info", 200, torrents_json());
}

/// What `n` removals ask and write: the rules and the feeds again, then the feed and the
/// rule out.
fn push_removals(http: &FakeHttp, n: usize) {
    for _ in 0..n {
        http.push_for("rss/rules", 200, rules_json());
        http.push_for("rss/items", 200, feeds_json());
        http.push_for("rss/removeItem", 200, "");
        http.push_for("rss/removeRule", 200, "");
    }
}

fn body_of(r: &HttpRequest) -> String {
    match &r.body {
        Some(Body::Json(v)) => v.to_string(),
        Some(Body::Form(pairs)) => pairs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&"),
        Some(Body::Multipart { .. }) => String::new(),
        None => String::new(),
    }
}

fn removals(http: &FakeHttp) -> Vec<HttpRequest> {
    http.requests()
        .into_iter()
        .filter(|r| r.url.contains("rss/removeRule"))
        .collect()
}

fn feed_removals(http: &FakeHttp) -> Vec<HttpRequest> {
    http.requests()
        .into_iter()
        .filter(|r| r.url.contains("rss/removeItem"))
        .collect()
}

fn read(core: &Core, c: &Collector) {
    let seen = c.events().iter().map(|e| e.seq).max().unwrap_or(0);
    assert_eq!(core.call(Call::ListSubscriptionRules).unwrap(), Reply::Ok);
    common::wait_for(
        c,
        move |e| e.seq > seen && matches!(e.body, EventBody::SubscriptionsRead { .. }),
        Duration::from_secs(10),
    );
}

/// Waits until a request whose url contains `part` has gone out, then a
/// beat longer so a removal that would follow it has had its chance.
fn settle(http: &FakeHttp, part: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !http.requests().iter().any(|r| r.url.contains(part)) {
        assert!(Instant::now() < deadline, "no request for {part}");
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
}

#[test]
fn a_show_finished_for_sixteen_days_loses_its_feed_and_only_its_feed() {
    let (_dir, core, c, http) = setup(true);
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 2);

    assert_eq!(core.call(Call::ListSubscriptionRules).unwrap(), Reply::Ok);
    let removed = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SubscriptionRemoved { name } if name == "Show 1"),
        Duration::from_secs(10),
    );
    assert_eq!(removed.level, Level::Info);
    assert_eq!(removed.stage, Stage::Downloads);
    assert_eq!(
        removed.message,
        "Unsubscribed from Show 1: finished airing 16 days ago"
    );
    // The cancelled show past its 16 days goes too, the 15 day one,
    // the airing one, the dateless one and the unlinked rule stay
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SubscriptionRemoved { name } if name == "Show 5"),
        Duration::from_secs(10),
    );
    let sent = removals(&http);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(body_of(&sent[0]), "ruleName=Show 1");
    assert_eq!(body_of(&sent[1]), "ruleName=Show 5");
    // Each rule's feed goes with it
    let feeds = feed_removals(&http);
    assert_eq!(feeds.len(), 2, "{feeds:?}");
    assert_eq!(body_of(&feeds[0]), "path=Show 1");
    assert_eq!(body_of(&feeds[1]), "path=Show 5");

    // The user's own removal of the subscription, files and torrents kept,
    // is the same call
    push_removals(&http, 1);
    let job = match core
        .call(Call::RemoveShow {
            title: "Show 1".to_string(),
            rule: Some("Show 1".to_string()),
            hashes: Vec::new(),
            torrents: false,
            files: false,
            series: None,
        })
        .unwrap()
    {
        Reply::Started { job } => job,
        other => panic!("{other:?}"),
    };
    common::wait_job(&c, job);
    let sent = removals(&http);
    assert_eq!(body_of(&sent[0]), body_of(&sent[2]));
    assert_eq!(sent[0].url, sent[2].url);
    let feeds = feed_removals(&http);
    assert_eq!(body_of(&feeds[0]), body_of(&feeds[2]));

    // Nothing else was asked of the client but the reads, the version probe
    // and these removals: no torrent was touched
    let touched: Vec<String> = http
        .requests()
        .into_iter()
        .map(|r| r.url)
        .filter(|u| u.contains("torrents/") && !u.contains("torrents/info"))
        .collect();
    assert!(touched.is_empty(), "{touched:?}");
    // The library series are all still there
    let count: i64 = core
        .store()
        .read(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM series", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(count, 5);
}

#[test]
fn the_check_runs_once_a_day() {
    let (_dir, core, c, http) = setup(true);
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 2);
    read(&core, &c);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SubscriptionRemoved { name } if name == "Show 5"),
        Duration::from_secs(10),
    );
    assert_eq!(removals(&http).len(), 2);

    // qBittorrent still lists both (a stale read): the second read is the same day
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 1);
    read(&core, &c);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(removals(&http).len(), 2, "no second check within the day");
}

#[test]
fn nothing_is_removed_with_the_setting_off() {
    let (_dir, core, c, http) = setup(false);
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 2);
    read(&core, &c);
    std::thread::sleep(Duration::from_millis(400));
    assert!(removals(&http).is_empty());
}

#[test]
fn nothing_is_removed_in_a_shell_that_turned_it_off() {
    let (_dir, core, c, http) = setup(true);
    core.disable_unattended_changes();
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 2);
    read(&core, &c);
    std::thread::sleep(Duration::from_millis(400));
    assert!(removals(&http).is_empty());
}

#[test]
fn nothing_is_removed_while_the_torrent_client_is_down() {
    let (_dir, core, c, http) = setup(true);
    push_read(&http);
    push_removals(&http, 2);
    // No answer queued for the client: the probe gets a 500
    read(&core, &c);
    settle(&http, "app/version");
    assert!(removals(&http).is_empty());

    // The client comes back and the next read, not yet a day on, tries again
    push_read(&http);
    http.push_for("app/version", 200, "v5.0.0");
    push_removals(&http, 2);
    read(&core, &c);
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SubscriptionRemoved { name } if name == "Show 1"),
        Duration::from_secs(10),
    );
}
