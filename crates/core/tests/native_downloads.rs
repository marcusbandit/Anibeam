//! Subscribing, adding torrents and removing subscriptions on the core's
//! own engine (#119), against `FakeHttp`: every rule, feed and torrent goes
//! to qBittorrent directly, in the shape anirss gave them.
#![cfg(unix)]

mod common;
use common::started;

use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::net::{Body, FakeHttp, HttpRequest};
use anibeam_core::*;
use serde_json::{Value, json};

const QBT: &str = "http://localhost:9090";
const FEED: &str = "https://feed.example/rss?q={query}";
const SAVE_BASE: &str = "/srv/TV";
const WAIT: Duration = Duration::from_secs(10);

fn settings(torrent_url: &str) -> DownloadSettings {
    DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: torrent_url.to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
        seed_rooms: false,
    }
}

struct Rig {
    dir: common::Dir,
    core: Arc<Core>,
    c: Arc<Collector>,
    http: Arc<FakeHttp>,
}

/// The core's engine on one endpoint added by hand, its torrent client at
/// `torrent_url` with `save_base` as its default save folder.
fn rig_at(torrent_url: &str, save_base: &str) -> Rig {
    let r = rig_without_an_endpoint(torrent_url, save_base);
    add_feed(&r.core);
    r
}

fn add_feed(core: &Core) {
    core.call(Call::AddCustomEndpoint {
        name: "feed".into(),
        url: FEED.into(),
        credentials: vec![],
    })
    .unwrap();
}

fn rig_without_an_endpoint(torrent_url: &str, save_base: &str) -> Rig {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let reply = core
        .call(Call::SetDownloadSettings {
            settings: settings(torrent_url),
            torrent_password: Some("pw".to_string()),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
    http.push_for("app/defaultSavePath", 200, save_base.to_string());
    http.push_for("app/version", 200, "v5.2.4");
    Rig { dir, core, c, http }
}

fn rig() -> Rig {
    rig_at(QBT, SAVE_BASE)
}

fn release(title: &str, link: &str) -> Release {
    serde_json::from_value(json!({"title": title, "link": link, "source": "feed"})).unwrap()
}

fn episode(n: u32) -> Release {
    release(
        &format!("[Group] Show - {n:02} (1080p)"),
        &format!("magnet:?xt=urn:btih:{n:040x}"),
    )
}

fn form(r: &HttpRequest) -> Vec<(String, String)> {
    match &r.body {
        Some(Body::Form(pairs)) => pairs.clone(),
        other => panic!("not a form: {other:?}"),
    }
}

fn field(r: &HttpRequest, key: &str) -> Option<String> {
    form(r).into_iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// The requests to the torrent client's API, by the path after `api/v2/`.
fn qbt_calls(http: &FakeHttp) -> Vec<(String, HttpRequest)> {
    http.requests()
        .into_iter()
        .filter_map(|r| {
            let path = r.url.strip_prefix(&format!("{QBT}/api/v2/"))?.to_string();
            Some((path, r))
        })
        .collect()
}

fn paths_of(http: &FakeHttp) -> Vec<String> {
    qbt_calls(http).into_iter().map(|(p, _)| p).collect()
}

fn called<'a>(calls: &'a [(String, HttpRequest)], path: &str) -> &'a HttpRequest {
    &calls
        .iter()
        .find(|(p, _)| p == path)
        .unwrap_or_else(|| panic!("no {path} in {calls:?}"))
        .1
}

fn failed(event: &Event) -> &CoreError {
    match &event.body {
        EventBody::JobFailed { error } => error,
        other => panic!("expected a failure, got {other:?}"),
    }
}

fn subscribe(r: &Rig, query: &str, items: Vec<Release>, name: Option<&str>) -> Event {
    let job = started(
        &r.core,
        Call::Subscribe {
            query: query.to_string(),
            endpoint: "feed".to_string(),
            items,
            name: name.map(str::to_string),
            wire_query: None,
            series: None,
            to: Vec::new(),
        },
    );
    common::wait_job(&r.c, job)
}

fn subscribed(event: &Event) -> &Subscribed {
    match &event.body {
        EventBody::Subscribed { result } => result,
        other => panic!("{other:?}"),
    }
}

// Subscribing ----------------------------------------------------------------------

#[test]
fn subscribe_writes_the_rule_and_feed_through_qbittorrent() {
    let r = rig();
    r.http.push_for("rss/rules", 200, "{}");
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");

    let done = subscribe(&r, "Show -HEVC", vec![episode(1)], None);
    let feed_url = "https://feed.example/rss?q=Show";
    assert_eq!(
        subscribed(&done),
        &Subscribed {
            name: "Show".to_string(),
            // The event names no feed (#478); the requests below show the rule reads it.
            feed_url: String::new(),
            save_path: "/srv/TV/Show".to_string(),
            must_contain: String::new(),
            must_not_contain: "HEVC".to_string(),
            tags: vec!["Anime".to_string()],
            pending: false,
        }
    );

    let calls = qbt_calls(&r.http);
    let add = called(&calls, "rss/addFeed");
    assert_eq!(
        form(add),
        vec![
            ("url".to_string(), feed_url.to_string()),
            ("path".to_string(), "Show".to_string()),
        ]
    );
    let set = called(&calls, "rss/setRule");
    assert_eq!(field(set, "ruleName").as_deref(), Some("Show"));
    let def: Value = serde_json::from_str(&field(set, "ruleDef").unwrap()).unwrap();
    assert_eq!(
        def,
        json!({
            "enabled": true, "mustContain": "", "mustNotContain": "HEVC",
            "useRegex": false, "episodeFilter": "", "smartFilter": false,
            "previouslyMatchedEpisodes": [], "affectedFeeds": [feed_url],
            "ignoreDays": 0, "lastMatch": "", "addPaused": null, "assignedCategory": "",
            "savePath": "/srv/TV/Show",
            "torrentParams": {"save_path": "/srv/TV/Show", "use_auto_tmm": false, "tags": ["Anime"],
                              "ratio_limit": 0, "seeding_time_limit": -2,
                              "inactive_seeding_time_limit": -2, "min_seed_count_limit": -2,
                              "share_limits_mode": "MatchAny", "share_limit_action": "Stop"}
        })
    );
    // The feed goes in before the rule that reads it, as anirss does it
    let order = paths_of(&r.http);
    let feed_at = order.iter().position(|p| p == "rss/addFeed").unwrap();
    let rule_at = order.iter().position(|p| p == "rss/setRule").unwrap();
    assert!(feed_at < rule_at, "{order:?}");
}

/// qBittorrent reads an excluded word as a wildcard, where `[Group-raws]` is any title with
/// one of those letters, so the rule never took a release (#1341).
#[test]
fn an_excluded_group_in_brackets_excludes_only_that_group() {
    let r = rig();
    r.http.push_for("rss/rules", 200, "{}");
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");
    let done = subscribe(&r, "Show -[Group-raws] -HEVC", vec![episode(1)], None);
    assert_eq!(subscribed(&done).must_not_contain, "[Group-raws]|HEVC");
    assert_eq!(
        rules_set(&r.http),
        [("Show".into(), "[[]Group-raws]|HEVC".into())]
    );
}

/// Each `rss/setRule`: the rule and what it excludes.
fn rules_set(http: &FakeHttp) -> Vec<(String, String)> {
    http.requests()
        .iter()
        .filter(|req| req.url.ends_with("/rss/setRule"))
        .map(|req| {
            let def: Value = serde_json::from_str(&field(req, "ruleDef").unwrap()).unwrap();
            let not = def["mustNotContain"].as_str().unwrap().to_string();
            (field(req, "ruleName").unwrap(), not)
        })
        .collect()
}

/// Reads the subscriptions with the client holding `rules`, the `nth` read of this core.
/// Given twice when a rule is to be mended: the core reads again before it writes.
fn read_rules(r: &Rig, nth: usize, rules: &Value, times: usize) {
    for _ in 0..times {
        r.http.push_for("rss/rules", 200, rules.to_string());
    }
    r.http.push_for("torrents/info", 200, "[]");
    assert_eq!(r.core.call(Call::ListSubscriptionRules).unwrap(), Reply::Ok);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let reads = || {
        r.c.events()
            .iter()
            .filter(|e| matches!(e.body, EventBody::SubscriptionsRead { .. }))
            .count()
    };
    while reads() < nth {
        assert!(std::time::Instant::now() < deadline, "{:?}", r.c.events());
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn old_rule(feed: &str, not: &str) -> Value {
    json!({"mustNotContain": not, "affectedFeeds": [feed], "savePath": "/srv/TV/x"})
}

/// Subscriptions made before #1341 are mended the first time they are read, and only then:
/// a rule on a feed no endpoint here has is someone's own, and so is a set written later.
#[test]
fn old_bracketed_exclusions_are_escaped_once() {
    let r = rig();
    let rules = |ours: &str| {
        json!({
            "Show": old_rule("https://feed.example/rss?q=Show", ours),
            "By hand": old_rule("https://other.example/feed", "[0-9]v"),
        })
    };
    r.http.push_for("rss/setRule", 200, "");
    read_rules(&r, 1, &rules("HEVC|[Group-raws]"), 2);
    let mended = [("Show".to_string(), "HEVC|[[]Group-raws]".to_string())];
    assert_eq!(rules_set(&r.http), mended);

    read_rules(&r, 2, &rules("[0-9]v"), 1);
    assert_eq!(rules_set(&r.http), mended);

    // The same client under another spelling of its address is no new one
    r.core
        .call(Call::SetDownloadSettings {
            settings: settings("http://127.0.0.1:9090"),
            torrent_password: None,
        })
        .unwrap();
    read_rules(&r, 3, &rules("[0-9]v"), 2);
    assert_eq!(rules_set(&r.http), mended);
}

/// Downloads opened beside an existing client before any endpoint is added: its old rules
/// belong to nobody yet, and are mended once their endpoint is there.
#[test]
fn an_old_rule_waits_for_its_endpoint_to_be_installed() {
    let r = rig_without_an_endpoint(QBT, SAVE_BASE);
    let rules = |changed: &str| {
        json!({
            "Show": old_rule("https://feed.example/rss?q=Show", "[JP]"),
            "Changed": old_rule("https://feed.example/rss?q=Changed", changed),
        })
    };
    read_rules(&r, 1, &rules("[JP]"), 1);
    assert_eq!(rules_set(&r.http), []);

    // Someone put a set of their own in the place of an old word meanwhile
    add_feed(&r.core);
    r.http.push_for("rss/setRule", 200, "");
    read_rules(&r, 2, &rules("[0-9]v"), 2);
    let mended = [("Show".to_string(), "[[]JP]".to_string())];
    assert_eq!(rules_set(&r.http), mended);
}

/// While an endpoint lacks its credentials its feed cannot be told from a stranger's, so its
/// old rule waits. The others are done: a set written into one later stays.
#[test]
fn an_old_rule_waits_for_its_endpoints_credentials_alone() {
    let r = rig();
    let Reply::EndpointCatalog { catalog } = r
        .core
        .call(Call::AddCustomEndpoint {
            name: "keyed".into(),
            url: "https://keyed.example/rss?q={query}&u={user}".into(),
            credentials: vec![],
        })
        .unwrap()
    else {
        panic!("no catalog")
    };
    let keyed = catalog.installed.iter().find(|i| i.id == "keyed").unwrap();
    assert_eq!(keyed.missing, ["user"]);
    let rules = |ours: &str| {
        json!({
            "Show": old_rule("https://feed.example/rss?q=Show", ours),
            "Waits": old_rule("https://keyed.example/rss?q=Waits&u=me", "[JP]"),
        })
    };
    let show = ("Show".to_string(), "[[]Group-raws]".to_string());
    r.http.push_for("rss/setRule", 200, "");
    read_rules(&r, 1, &rules("[Group-raws]"), 2);
    assert_eq!(rules_set(&r.http), std::slice::from_ref(&show));

    read_rules(&r, 2, &rules("[0-9]v"), 1);
    assert_eq!(rules_set(&r.http), std::slice::from_ref(&show));

    r.core
        .call(Call::SetEndpointCredentials {
            install: keyed.install_id.clone(),
            credentials: vec![EndpointCredential {
                key: "user".into(),
                value: "me".into(),
            }],
        })
        .unwrap();
    r.http.push_for("rss/setRule", 200, "");
    read_rules(&r, 3, &rules("[0-9]v"), 2);
    let waited = ("Waits".to_string(), "[[]JP]".to_string());
    assert_eq!(rules_set(&r.http), [show, waited]);
}

/// A rule that saves into a library show's folder never takes its files
/// along when it goes: the folder holds episodes it did not download.
#[test]
fn removing_a_subscription_with_files_leaves_a_library_show_folder() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("lib").to_string_lossy().into_owned();
    let r = rig_at(QBT, &base);
    // The show sits inside the save base, where the old checks let its folder go.
    let home = common::library_show(dir.path(), &r.core, &r.c);
    queue_one_rule(&r.http, &home);
    let done = remove_call(&r, false, true, true);
    assert!(
        matches!(&done, Err(CoreError::Invalid { field, message })
            if field == "files" && message.contains("library folder")),
        "{done:?}"
    );
    assert!(writes(&r.http).is_empty());
    assert!(std::path::Path::new(&home).is_dir());
}

/// A library show followed again from another feed (another endpoint, group or quality)
/// had two rules filling its folder, and Following drew it twice (#1486). Now the new rule
/// replaces the old one: the old rule and its feed go, its episodes stay.
#[test]
fn following_a_library_show_again_replaces_its_rule() {
    let r = rig();
    let home = common::library_show(r.dir.path(), &r.core, &r.c);
    let old = json!({"affectedFeeds": ["https://other.example/rss?q=Show"], "savePath": home});
    let new = json!({"affectedFeeds": ["https://feed.example/rss?q=Show"], "savePath": home});
    // The engine names the new rule beside the old one
    r.http
        .push_for("rss/rules", 200, json!({ "Show": old }).to_string());
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");
    // Then reads both to find what the new one replaces
    r.http.push_for(
        "rss/rules",
        200,
        json!({ "Show": old, "Show @feed": new }).to_string(),
    );
    r.http.push_for(
        "rss/items",
        200,
        json!({
            "Show": {"uid": "a", "url": "https://other.example/rss?q=Show"},
            "Show @feed": {"uid": "b", "url": "https://feed.example/rss?q=Show"},
        })
        .to_string(),
    );
    r.http.push_for("rss/removeRule", 200, "");
    r.http.push_for("rss/removeItem", 200, "");

    let job = started(
        &r.core,
        Call::Subscribe {
            query: "Show".to_string(),
            endpoint: "feed".to_string(),
            items: vec![episode(1)],
            name: None,
            wire_query: None,
            series: Some(1),
            to: Vec::new(),
        },
    );
    let done = common::wait_job(&r.c, job);
    let result = subscribed(&done);
    assert_eq!(result.name, "Show @feed");
    assert_eq!(result.save_path, home);
    let calls = qbt_calls(&r.http);
    assert_eq!(
        field(called(&calls, "rss/removeRule"), "ruleName").as_deref(),
        Some("Show")
    );
    assert_eq!(
        field(called(&calls, "rss/removeItem"), "path").as_deref(),
        Some("Show")
    );
    // Nothing else is taken: no torrent and no file goes with the old rule
    assert!(
        !paths_of(&r.http)
            .iter()
            .any(|p| p.starts_with("torrents/delete"))
    );
    assert!(std::path::Path::new(&home).is_dir());
    let removed: Vec<String> = calls
        .iter()
        .filter(|(p, _)| p == "rss/removeRule")
        .filter_map(|(_, req)| field(req, "ruleName"))
        .collect();
    assert_eq!(removed, vec!["Show".to_string()]);
}

/// Followed again from a search, with no library show to save into, the new rule moves
/// into the folder the old one filled before the old one goes, so the show keeps one
/// folder as well as one rule (#1486).
#[test]
fn following_a_show_again_from_a_search_keeps_its_folder() {
    let r = rig();
    let old =
        json!({"affectedFeeds": ["https://other.example/rss?q=Show"], "savePath": "/srv/TV/Show"});
    let new = json!({"affectedFeeds": ["https://feed.example/rss?q=Show"], "savePath": "/srv/TV/Show @feed"});
    r.http
        .push_for("rss/rules", 200, json!({ "Show": old }).to_string());
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");
    r.http.push_for(
        "rss/rules",
        200,
        json!({ "Show": old, "Show @feed": new }).to_string(),
    );
    r.http.push_for("rss/setRule", 200, "");
    // qBittorrent lists no feed at the old address, so no feed goes
    r.http.push_for("rss/items", 200, "{}");
    r.http.push_for("rss/removeRule", 200, "");

    let done = subscribe(&r, "Show", vec![episode(1)], None);
    let result = subscribed(&done);
    assert_eq!(result.name, "Show @feed");
    assert_eq!(result.save_path, "/srv/TV/Show");
    let calls = qbt_calls(&r.http);
    let sets: Vec<&HttpRequest> = calls
        .iter()
        .filter(|(p, _)| p == "rss/setRule")
        .map(|(_, req)| req)
        .collect();
    assert_eq!(sets.len(), 2, "{calls:?}");
    assert_eq!(field(sets[1], "ruleName").as_deref(), Some("Show @feed"));
    let def: Value = serde_json::from_str(&field(sets[1], "ruleDef").unwrap()).unwrap();
    assert_eq!(def["savePath"], json!("/srv/TV/Show"));
    assert_eq!(
        field(called(&calls, "rss/removeRule"), "ruleName").as_deref(),
        Some("Show")
    );
}

/// A show that older builds followed three times keeps the rule the person picks (#1496).
/// The other two rules go; the feed only one of them read goes with it, the feed the kept
/// rule also reads stays, and no torrent or file is touched.
#[test]
fn keeping_one_of_a_shows_rules_removes_the_others_only() {
    let r = rig();
    let a = "https://other.example/rss?q=Show";
    let b = "https://feed.example/rss?q=Show";
    r.http.push_for(
        "rss/rules",
        200,
        json!({
            "Show": {"affectedFeeds": [a], "savePath": "/srv/TV/Show"},
            "Show @feed": {"affectedFeeds": [b], "savePath": "/srv/TV/Show @feed"},
            "Show @feed 2": {"affectedFeeds": [b], "savePath": "/srv/TV/Show @feed 2"},
            "Other": {"affectedFeeds": ["https://feed.example/rss?q=Other"]},
        })
        .to_string(),
    );
    r.http.push_for(
        "rss/items",
        200,
        json!({
            "Show": {"uid": "a", "url": a},
            "Show @feed": {"uid": "b", "url": b},
            "Other": {"uid": "c", "url": "https://feed.example/rss?q=Other"},
        })
        .to_string(),
    );
    r.http.push_for("rss/removeRule", 200, "");
    r.http.push_for("rss/removeRule", 200, "");
    r.http.push_for("rss/removeItem", 200, "");

    let job = started(
        &r.core,
        Call::KeepSubscription {
            title: "Show".to_string(),
            keep: "Show @feed".to_string(),
            others: vec!["Show".to_string(), "Show @feed 2".to_string()],
        },
    );
    let done = common::wait_job(&r.c, job);
    assert_eq!(
        done.body,
        EventBody::SubscriptionKept {
            title: "Show".to_string(),
            kept: "Show @feed".to_string(),
            removed: vec!["Show".to_string(), "Show @feed 2".to_string()],
        }
    );
    let calls = qbt_calls(&r.http);
    let removed: Vec<String> = calls
        .iter()
        .filter(|(p, _)| p == "rss/removeRule")
        .filter_map(|(_, req)| field(req, "ruleName"))
        .collect();
    assert_eq!(
        removed,
        vec!["Show".to_string(), "Show @feed 2".to_string()]
    );
    let feeds: Vec<String> = calls
        .iter()
        .filter(|(p, _)| p == "rss/removeItem")
        .filter_map(|(_, req)| field(req, "path"))
        .collect();
    assert_eq!(feeds, vec!["Show".to_string()]);
    assert!(
        !paths_of(&r.http)
            .iter()
            .any(|p| p.starts_with("torrents/") || p == "rss/setRule"),
        "{calls:?}"
    );
}

/// The rule to keep has gone in the meantime: nothing is removed, so the show is never left
/// with no rule at all.
#[test]
fn keeping_a_rule_that_is_gone_removes_nothing() {
    let r = rig();
    r.http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": ["https://other.example/rss?q=Show"]}}).to_string(),
    );
    let job = started(
        &r.core,
        Call::KeepSubscription {
            title: "Show".to_string(),
            keep: "Show @feed".to_string(),
            others: vec!["Show".to_string()],
        },
    );
    let done = common::wait_job(&r.c, job);
    failed(&done);
    assert!(writes(&r.http).is_empty(), "{:?}", writes(&r.http));
    // Asking to keep a rule and remove nothing else is refused before any job starts
    let none = r.core.call(Call::KeepSubscription {
        title: "Show".to_string(),
        keep: "Show".to_string(),
        others: vec!["Show".to_string(), " ".to_string()],
    });
    assert!(matches!(none, Err(CoreError::Invalid { .. })), "{none:?}");
}

#[test]
fn subscribe_name_defaults_to_the_show_name_and_refuses_a_path() {
    let r = rig();
    let done = subscribe(&r, "Show", vec![episode(1)], Some("TV/Show"));
    assert!(
        matches!(failed(&done), CoreError::Invalid { field, .. } if field == "name"),
        "{done:?}"
    );
    assert!(
        paths_of(&r.http).is_empty(),
        "a bad name writes nothing: {:?}",
        paths_of(&r.http)
    );

    r.http.push_for("rss/rules", 200, "{}");
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");
    let done = subscribe(&r, "Show", vec![episode(1)], Some("  My Show  "));
    assert_eq!(subscribed(&done).name, "My Show");
}

// Listing ----------------------------------------------------------------------------

#[test]
fn list_rules_lists_every_rule_with_counts() {
    let r = rig();
    let alpha = r.dir.path().join("dl").join("alpha");
    std::fs::create_dir_all(alpha.join("S1")).unwrap();
    std::fs::write(alpha.join("01.mkv"), b"x").unwrap();
    std::fs::write(alpha.join("S1").join("02.mkv"), b"x").unwrap();
    let alpha = alpha.to_string_lossy().into_owned();
    // A rule anirss or a person wrote is listed as well as one of Anibeam's
    r.http.push_for(
        "rss/rules",
        200,
        json!({
            "Beta": {"enabled": false, "affectedFeeds": ["https://other.example/feed?q=Beta%20Show"],
                     "savePath": "/srv/TV/Beta"},
            "alpha": {"affectedFeeds": ["https://feed.example/rss?q=Alpha"], "savePath": alpha},
        })
        .to_string(),
    );
    r.http.push_for(
        "torrents/info",
        200,
        json!([
            {"hash": "a1", "name": "one", "save_path": format!("{alpha}/")},
            {"hash": "a2", "name": "two", "save_path": alpha},
            {"hash": "b1", "name": "three", "save_path": "/srv/TV/Beta"},
            {"hash": "c1", "name": "four", "save_path": "/srv/TV/Other"},
        ])
        .to_string(),
    );
    assert_eq!(r.core.call(Call::ListSubscriptionRules).unwrap(), Reply::Ok);
    let read = common::wait_for(
        &r.c,
        |e| matches!(e.body, EventBody::SubscriptionsRead { .. }),
        Duration::from_secs(10),
    );
    let EventBody::SubscriptionsRead { rules } = read.body else {
        unreachable!()
    };
    let names: Vec<&str> = rules.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["alpha", "Beta"], "by name, case ignored");
    assert_eq!(rules[0].feed_url, "https://feed.example/rss?q=Alpha");
    assert_eq!(rules[0].save_path, alpha);
    assert!(rules[0].rule_enabled);
    assert_eq!(rules[0].torrent_count, 2);
    assert_eq!(rules[0].file_count, 2);
    assert_eq!(rules[0].query, "Alpha");
    assert!(!rules[1].rule_enabled);
    assert_eq!(rules[1].torrent_count, 1);
    assert_eq!(rules[1].file_count, 0, "a folder not on this disk");
    assert_eq!(rules[1].query, "Beta Show");
    // Both feeds answer RSS, or belong to no source the core has: either can follow.
    assert!(rules[0].followable && rules[1].followable);
}

// Removing --------------------------------------------------------------------------

/// One rule, its feed and one torrent saving into its folder.
fn queue_one_rule(http: &FakeHttp, save_path: &str) {
    http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": ["https://feed.example/rss?q=Show"], "savePath": save_path}})
            .to_string(),
    );
    http.push_for(
        "rss/items",
        200,
        json!({"TV": {"Show": {"uid": "u", "url": "https://feed.example/rss?q=Show"}}}).to_string(),
    );
    http.push_for(
        "torrents/info",
        200,
        json!([
            {"hash": "aa", "name": "[Group] Show - 01", "save_path": save_path},
            {"hash": "zz", "name": "Other", "save_path": "/srv/TV/Other"},
        ])
        .to_string(),
    );
}

const WRITES: [&str; 4] = [
    "torrents/delete",
    "rss/removeItem",
    "rss/removeRule",
    "torrents/add",
];

fn writes(http: &FakeHttp) -> Vec<String> {
    paths_of(http)
        .into_iter()
        .filter(|p| WRITES.contains(&p.as_str()))
        .collect()
}

/// Removes the subscription `Show` through the downloads backend, the way
/// `RemoveShow` and the prune reach it; with `dry_run` it only plans. No call
/// passes `torrents`, `files` or `dry_run` any more; #858 takes them out.
fn remove_call(
    r: &Rig,
    dry_run: bool,
    torrents: bool,
    files: bool,
) -> Result<Vec<RemovePlan>, CoreError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let backend =
            anibeam_core::downloads::backend::DownloadsBackend::open(r.core.downloads()).await?;
        backend
            .remove(&["Show".to_string()], torrents, files, dry_run)
            .await
    })
}

#[test]
fn remove_plan_matches_remove() {
    let r = rig();
    queue_one_rule(&r.http, "/srv/TV/Show");
    let planned = remove_call(&r, true, true, false);
    let plans = &planned.unwrap();
    assert_eq!(
        plans,
        &vec![RemovePlan {
            name: "Show".to_string(),
            feed_url: "https://feed.example/rss?q=Show".to_string(),
            save_path: "/srv/TV/Show".to_string(),
            torrent_count_in_qb: 1,
            size_bytes: 0,
            torrents: vec!["[Group] Show - 01".to_string()],
        }]
    );
    assert!(writes(&r.http).is_empty(), "a plan changes nothing");

    queue_one_rule(&r.http, "/srv/TV/Show");
    r.http.push_for("app/defaultSavePath", 200, SAVE_BASE);
    r.http.push_for("torrents/delete", 200, "");
    r.http.push_for("rss/removeItem", 200, "");
    r.http.push_for("rss/removeRule", 200, "");
    let done = remove_call(&r, false, true, false);
    assert!(
        matches!(&done, Ok(plans) if plans.first().is_some_and(|p| p.name == "Show")),
        "{done:?}"
    );
    assert_eq!(
        writes(&r.http),
        vec!["torrents/delete", "rss/removeItem", "rss/removeRule"]
    );
    let calls = qbt_calls(&r.http);
    let delete = called(&calls, "torrents/delete");
    assert_eq!(field(delete, "hashes").as_deref(), Some("aa"));
    assert_eq!(field(delete, "deleteFiles").as_deref(), Some("false"));
    assert_eq!(
        field(called(&calls, "rss/removeItem"), "path").as_deref(),
        Some("TV\\Show")
    );
    assert_eq!(
        field(called(&calls, "rss/removeRule"), "ruleName").as_deref(),
        Some("Show")
    );
}

#[test]
fn remove_with_files_refuses_outside_the_save_base() {
    let r = rig();
    queue_one_rule(&r.http, "/elsewhere/Show");
    let done = remove_call(&r, true, true, true);
    assert!(
        matches!(&done, Err(CoreError::Invalid { field, .. }) if field == "files"),
        "a dry run refuses too: {done:?}"
    );
    queue_one_rule(&r.http, "/elsewhere/Show");
    r.http.push_for("app/defaultSavePath", 200, SAVE_BASE);
    let done = remove_call(&r, false, true, true);
    assert!(
        matches!(&done, Err(CoreError::Invalid { field, .. }) if field == "files"),
        "{done:?}"
    );
    assert!(writes(&r.http).is_empty());
}

/// On this machine the torrents go without their files, and the folder
/// goes to the trash: nothing is deleted for good.
#[test]
fn remove_with_files_trashes_and_never_deletes() {
    let dir = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.path().join("share")) };
    let base = dir.path().join("dl");
    let show = base.join("Show");
    std::fs::create_dir_all(&show).unwrap();
    std::fs::write(show.join("01.mkv"), b"abcd").unwrap();
    let base = base.to_string_lossy().into_owned();
    let show_path = show.to_string_lossy().into_owned();
    let r = rig_at(QBT, &base);

    queue_one_rule(&r.http, &show_path);
    let planned = remove_call(&r, true, true, true);
    let plans = &planned.unwrap();
    assert_eq!(plans[0].size_bytes, 4);
    assert!(show.exists(), "a plan takes nothing");

    queue_one_rule(&r.http, &show_path);
    r.http.push_for("app/defaultSavePath", 200, base.clone());
    r.http.push_for("torrents/delete", 200, "");
    r.http.push_for("rss/removeItem", 200, "");
    r.http.push_for("rss/removeRule", 200, "");
    let done = remove_call(&r, false, true, true);
    assert!(done.is_ok(), "{done:?}");
    let calls = qbt_calls(&r.http);
    assert_eq!(
        field(called(&calls, "torrents/delete"), "deleteFiles").as_deref(),
        Some("false"),
        "never the client's own delete with files on this machine"
    );
    assert!(!show.exists(), "the folder went to the trash");
}

/// A client on another machine keeps its files out of the trash's reach:
/// its own delete takes them, and files without the torrents are refused.
#[test]
fn a_remote_client_deletes_the_files_with_its_torrents() {
    let remote = "http://192.0.2.1:9090";
    let r = rig_at(remote, SAVE_BASE);
    let on_remote = |http: &FakeHttp, path: &str| {
        http.requests()
            .into_iter()
            .find(|q| q.url == format!("{remote}/api/v2/{path}"))
    };
    let done = remove_call(&r, false, false, true);
    assert!(
        matches!(&done, Err(CoreError::Invalid { field, .. }) if field == "files"),
        "{done:?}"
    );

    queue_one_rule(&r.http, "/srv/TV/Show");
    r.http.push_for("torrents/delete", 200, "");
    r.http.push_for("rss/removeItem", 200, "");
    r.http.push_for("rss/removeRule", 200, "");
    let done = remove_call(&r, false, true, true);
    assert!(done.is_ok(), "{done:?}");
    let delete = on_remote(&r.http, "torrents/delete").expect("torrents deleted");
    assert_eq!(field(&delete, "deleteFiles").as_deref(), Some("true"));
}

// Adding torrents --------------------------------------------------------------------

fn added(event: &Event) -> &AddedTorrents {
    match &event.body {
        EventBody::TorrentsAdded { result } => result,
        other => panic!("{other:?}"),
    }
}

/// What tells qBittorrent to stop a torrent the moment it is done (#2286).
fn stops_when_done() -> Vec<(String, String)> {
    [
        ("ratioLimit", "0"),
        ("seedingTimeLimit", "-2"),
        ("inactiveSeedingTimeLimit", "-2"),
        ("minSeedCountLimit", "-2"),
        ("shareLimitsMode", "MatchAny"),
        ("shareLimitAction", "Stop"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec()
}

fn set_seeds(r: &Rig, seeds: bool) -> InstalledEndpoint {
    let installed = |reply| match reply {
        Reply::EndpointCatalog { catalog } => catalog.installed.into_iter().next().unwrap(),
        other => panic!("{other:?}"),
    };
    let install = installed(r.core.call(Call::ListRepoEndpoints).unwrap()).install_id;
    installed(
        r.core
            .call(Call::SetEndpointSeeds { install, seeds })
            .unwrap(),
    )
}

/// Nothing seeds until the person turns it on for a source; then what is found on that source
/// is left to the client's own limits, and a pasted link still stops when it is done.
#[test]
fn only_a_source_that_was_turned_on_seeds() {
    let r = rig();
    assert!(set_seeds(&r, true).seeds);
    let added_from = |provider: &str, n: u32| {
        r.http.push_for("torrents/add", 200, "Ok.");
        r.http.push_for("app/defaultSavePath", 200, SAVE_BASE);
        r.http.push_for("app/preferences", 200, "{}");
        let job = started(
            &r.core,
            Call::DownloadReleasesWith {
                items: vec![episode(n)],
                name: Some("Show".to_string()),
                options: DownloadOptions {
                    provider: provider.to_string(),
                    rolling: Some(false),
                    ..DownloadOptions::default()
                },
            },
        );
        added(&common::wait_job(&r.c, job));
        let calls = qbt_calls(&r.http);
        let add = calls.iter().rfind(|(p, _)| p == "torrents/add").unwrap();
        field(&add.1, "ratioLimit")
    };
    assert_eq!(added_from("feed", 1), None);
    assert_eq!(added_from("", 2).as_deref(), Some("0"));
    assert!(!set_seeds(&r, false).seeds);
    assert_eq!(added_from("feed", 3).as_deref(), Some("0"));

    // Taken out and added again, it is off as any new one is
    let install = set_seeds(&r, true).install_id;
    r.core.call(Call::RemoveEndpoint { install }).unwrap();
    let again = r.core.call(Call::AddCustomEndpoint {
        name: "feed".into(),
        url: FEED.into(),
        credentials: vec![],
    });
    let Ok(Reply::EndpointCatalog { catalog }) = again else {
        panic!("{again:?}")
    };
    assert!(!catalog.installed[0].seeds);
}

/// The rules in the client say how their torrents share, so a source's switch reaches the
/// subscriptions already on it, and a connect sees to the ones from before (#2286). A rule on
/// a feed no source owns is the person's own.
#[test]
fn a_subscription_seeds_only_while_its_source_does() {
    let r = rig();
    let rules = |ratio: i64| {
        let rule = |feed: &str| json!({"affectedFeeds": [feed], "savePath": "/srv/TV/Show", "torrentParams": {"ratio_limit": ratio}});
        json!({"Show": rule("https://feed.example/rss?q=Show"), "Mine": rule("https://other.example/feed")}).to_string()
    };
    let settled = |nth: usize| {
        let sets = || -> Vec<HttpRequest> {
            let calls = qbt_calls(&r.http).into_iter();
            calls
                .filter(|(p, _)| p == "rss/setRule")
                .map(|(_, r)| r)
                .collect()
        };
        // No event says a rule was set
        let start = std::time::Instant::now();
        while sets().len() < nth && start.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(sets().len(), nth, "{:?}", paths_of(&r.http));
        let set = &sets()[nth - 1];
        assert_eq!(field(set, "ruleName").as_deref(), Some("Show"));
        let def: Value = serde_json::from_str(&field(set, "ruleDef").unwrap()).unwrap();
        def["torrentParams"]["ratio_limit"].as_i64()
    };
    r.http.push_for("rss/rules", 200, rules(-2));
    r.http.push_for("rss/setRule", 200, "");
    common::wait_job(&r.c, started(&r.core, Call::ConnectDownloads));
    assert_eq!(settled(1), Some(0));

    r.http.push_for("app/preferences", 200, "{}");
    r.http.push_for("rss/rules", 200, rules(0));
    r.http.push_for("rss/setRule", 200, "");
    set_seeds(&r, true);
    assert_eq!(settled(2), Some(-2));

    // Off again reaches them in a shell that changes nothing by itself too: it was asked to
    r.core.disable_unattended_changes();
    r.http.push_for("rss/rules", 200, rules(-2));
    r.http.push_for("rss/setRule", 200, "");
    set_seeds(&r, false);
    assert_eq!(settled(3), Some(0));
}

/// Starting goes on with what is unfinished. Only Seed seeds what is done, with the limit that
/// stopped it taken off first.
#[test]
fn a_finished_torrent_seeds_only_when_it_is_told_to() {
    let r = rig();
    let torrent = |hash: &str, state: &str, progress: f64| json!({"hash": hash, "name": hash, "state": state, "progress": progress, "size": 1});
    let control = |hashes: &[&str], action| {
        let hashes = hashes.iter().map(|h| h.to_string()).collect();
        let job = started(&r.core, Call::ControlTorrents { hashes, action });
        common::wait_job(&r.c, job)
    };
    let last = |path: &str, key: &str| {
        let calls = qbt_calls(&r.http);
        let (_, req) = calls.iter().rfind(|(p, _)| p == path).unwrap();
        field(req, key)
    };
    r.http.push_for(
        "torrents/info",
        200,
        json!([
            torrent("aa", "stoppedUP", 1.0),
            torrent("bb", "stoppedDL", 0.4)
        ])
        .to_string(),
    );
    r.http.push_for("torrents/start", 200, "");
    let done = control(&["aa", "bb"], TorrentAction::Start);
    assert!(
        matches!(&done.body, EventBody::TorrentsControlled { hashes, .. } if *hashes == ["bb"]),
        "{done:?}"
    );
    assert_eq!(last("torrents/start", "hashes").as_deref(), Some("bb"));

    // Whatever the client's own limits are: the torrent may have passed them already
    r.http.push_for("torrents/setShareLimits", 200, "");
    r.http.push_for("torrents/start", 200, "");
    let done = control(&["aa"], TorrentAction::Seed);
    assert!(
        !matches!(done.body, EventBody::JobFailed { .. }),
        "{done:?}"
    );
    let limited = "torrents/setShareLimits";
    assert_eq!(last(limited, "hashes").as_deref(), Some("aa"));
    for limit in ["ratioLimit", "seedingTimeLimit", "inactiveSeedingTimeLimit"] {
        assert_eq!(last(limited, limit).as_deref(), Some("-1"), "{limit}");
    }
    // qBittorrent 5.3 refuses the call without it
    assert_eq!(last(limited, "shareLimitsMode").as_deref(), Some("Default"));
    assert_eq!(last("torrents/start", "hashes").as_deref(), Some("aa"));
    let order = paths_of(&r.http);
    let at = |path: &str| order.iter().rposition(|p| p == path).unwrap();
    assert!(at(limited) < at("torrents/start"), "{order:?}");
}

#[test]
fn download_adds_magnets_and_urls_with_savepath_and_tags() {
    let r = rig();
    r.http.push_for("torrents/add", 200, "Ok.");
    let items = vec![
        episode(1),
        release(
            "[Group] Show - 02 (1080p)",
            "https://dl.example/[Group] Show - 02.torrent",
        ),
    ];
    let job = started(&r.core, Call::DownloadReleases { items, name: None });
    let done = common::wait_job(&r.c, job);
    assert_eq!(
        added(&done),
        &AddedTorrents {
            count: 2,
            save_path: "/srv/TV/Show".to_string(),
            tags: vec!["Anime".to_string()],
            // A magnet's hash is known up front; a link qBittorrent fetches is not
            hashes: vec![format!("{:040x}", 1)],
            pending: false,
        }
    );
    let calls = qbt_calls(&r.http);
    let add = called(&calls, "torrents/add");
    assert_eq!(
        form(add),
        vec![
            (
                "urls".to_string(),
                format!(
                    "magnet:?xt=urn:btih:{:040x}\nhttps://dl.example/%5BGroup%5D%20Show%20-%2002.torrent",
                    1
                )
            ),
            ("savepath".to_string(), "/srv/TV/Show".to_string()),
            ("tags".to_string(), "Anime".to_string()),
        ]
        .into_iter()
        .chain(stops_when_done())
        .collect::<Vec<_>>()
    );
}

#[test]
fn a_failed_add_body_is_an_error() {
    let r = rig();
    r.http.push_for(
        "torrents/add",
        200,
        json!({"success_count": 0, "failure_count": 1}).to_string(),
    );
    let job = started(
        &r.core,
        Call::DownloadReleases {
            items: vec![episode(1)],
            name: Some("Show".to_string()),
        },
    );
    let done = common::wait_job(&r.c, job);
    assert!(
        matches!(failed(&done), CoreError::Service { code, .. } if code == "add_failed"),
        "{done:?}"
    );
}

/// A rolling pick of forty single episodes adds the first twelve now, and
/// the add's hashes come back one per release, so the roll can follow
/// each part in qBittorrent.
#[test]
fn download_with_rolling_works_on_native() {
    let r = rig();
    r.http.push_for("torrents/add", 200, "Ok.");
    let items: Vec<Release> = (1..=40)
        .rev()
        .map(|n| {
            release(
                &format!("[Group] Show - {n:03} [1080p].mkv"),
                &format!("magnet:?xt=urn:btih:{n:040x}"),
            )
        })
        .collect();
    let job = started(
        &r.core,
        Call::DownloadReleasesWith {
            items,
            name: Some("Show".to_string()),
            options: DownloadOptions {
                rolling: Some(true),
                ..DownloadOptions::default()
            },
        },
    );
    let done = common::wait_job(&r.c, job);
    let result = added(&done);
    let hashes: Vec<String> = (1..=12).map(|n| format!("{n:040x}")).collect();
    assert_eq!(result.count, 12);
    assert_eq!(result.hashes, hashes);
    let calls = qbt_calls(&r.http);
    let urls = field(called(&calls, "torrents/add"), "urls").unwrap();
    assert_eq!(urls.lines().count(), 12);
}

/// A small but whole .torrent file.
const TORRENT: &[u8] = b"d8:announce15:http://x.test/a4:infod6:lengthi1e4:name5:a.mkvee";

fn torrent_hash() -> String {
    anibeam_core::releases::stats::info_hash(TORRENT)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A web link's .torrent is fetched here and uploaded, so its hash is
/// known and qBittorrent never fetches it itself.
#[test]
fn a_torrent_url_is_fetched_and_uploaded_with_its_hash() {
    let r = rig();
    r.http
        .push_for("dl.example/a.torrent", 200, TORRENT.to_vec());
    r.http.push_for("torrents/info", 200, "[]");
    r.http.push_for("torrents/add", 200, "Ok.");
    let job = started(
        &r.core,
        Call::DownloadReleases {
            items: vec![release(
                "[Group] Show - 01 (1080p)",
                "https://dl.example/a.torrent",
            )],
            name: Some("Show".to_string()),
        },
    );
    let done = common::wait_job(&r.c, job);
    assert_eq!(added(&done).hashes, vec![torrent_hash()]);
    let calls = qbt_calls(&r.http);
    assert!(
        calls
            .iter()
            .any(|(p, _)| *p == format!("torrents/info?hashes={}", torrent_hash())),
        "{calls:?}"
    );
    let add = called(&calls, "torrents/add");
    let Some(Body::Multipart { fields, files }) = &add.body else {
        panic!("not an upload: {:?}", add.body)
    };
    assert_eq!(
        fields,
        &[
            ("savepath".to_string(), "/srv/TV/Show".to_string()),
            ("tags".to_string(), "Anime".to_string()),
        ]
        .into_iter()
        .chain(stops_when_done())
        .collect::<Vec<_>>()
    );
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].field, "torrents");
    assert_eq!(files[0].file_name, "a.torrent");
    assert_eq!(files[0].bytes, TORRENT);
    assert_eq!(
        calls.iter().filter(|(p, _)| p == "torrents/add").count(),
        1,
        "no second add by URL"
    );
}
