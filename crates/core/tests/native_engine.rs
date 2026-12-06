//! The desktop's search, refine and subscription preview on the core's own
//! engine (#119), against `FakeHttp`: settings the retired anirss engine
//! stored read as working settings (#1418), the three calls answered off the
//! feed alone, and one feed giving the releases and groups anirss's rules
//! give.

mod common;
use common::started;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::net::FakeHttp;
use anibeam_core::trackers::Secrets;
use anibeam_core::*;
use serde_json::{Value, json};

fn settings() -> DownloadSettings {
    DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: TorrentMode::Existing,
        torrent_url: "http://localhost:9090".to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
    }
}

fn save(core: &Core, settings: DownloadSettings) {
    save_with(core, settings, None);
}

fn save_with(core: &Core, settings: DownloadSettings, password: Option<&str>) {
    let reply = core
        .call(Call::SetDownloadSettings {
            settings,
            torrent_password: password.map(str::to_string),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
}

fn status(core: &Core) -> DownloadsStatus {
    match core.call(Call::GetDownloads).unwrap() {
        Reply::Downloads { status } => status,
        other => panic!("{other:?}"),
    }
}

// The setting ------------------------------------------------------------------------------

/// A core over `root`, its network the given fake and its secrets in the root's own file.
fn open_at(
    root: &Path,
    http: Arc<FakeHttp>,
) -> (Arc<Core>, Arc<Collector>, Arc<events::Subscription>) {
    let paths = CorePaths::under(root);
    let secrets = Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_http_and_secrets(paths, http, secrets).unwrap();
    core.use_own_qbittorrent(None);
    let c = Arc::new(Collector::default());
    let sub = core.subscribe(c.clone());
    (core, c, sub)
}

/// The downloads blob as the store holds it.
fn stored_blob(root: &Path) -> Value {
    let conn = rusqlite::Connection::open(CorePaths::under(root).db_path()).unwrap();
    anibeam_core::store::settings::get::<Value>(&conn, anibeam_core::store::settings::DOWNLOADS)
        .unwrap()
        .expect("a stored downloads blob")
}

/// Settings a build with the anirss engine stored, engine choice and every anirss key with
/// it, read as working settings on the core's own engine (#1418): the person's torrent
/// client and its password, their subscriptions in qBittorrent and their installed sources
/// are all still there, and the next save drops the engine choice.
#[test]
fn settings_the_anirss_engine_stored_read_as_working_settings() {
    let dir = tempfile::tempdir().unwrap();
    let http = FakeHttp::new();
    {
        let (core, _c, _sub) = open_at(dir.path(), http.clone());
        let mut mine = settings();
        mine.torrent_url = "http://192.0.2.10:8080".to_string();
        mine.torrent_username = "someone".to_string();
        mine.prune_finished_feeds = false;
        save_with(&core, mine, Some("pw"));
        core.call(Call::AddCustomEndpoint {
            name: "feed".into(),
            url: FEED_URL.into(),
            credentials: vec![],
        })
        .unwrap();
        core.shutdown();
    }
    // What that build left: the same blob with its engine and its anirss keys
    let mut blob = stored_blob(dir.path());
    for (key, value) in [
        ("engine", json!("Anirss")),
        ("anirss_mode", json!("Remote")),
        ("anirss_command", json!("anirss")),
        ("anirss_url", json!("http://192.0.2.20:8787")),
        ("has_anirss_token", json!(true)),
        ("jackett_command", json!("jackett")),
    ] {
        blob[key] = value;
    }
    {
        let conn = rusqlite::Connection::open(CorePaths::under(dir.path()).db_path()).unwrap();
        anibeam_core::store::settings::set(&conn, anibeam_core::store::settings::DOWNLOADS, &blob)
            .unwrap();
    }

    let (core, c, _sub) = open_at(dir.path(), http.clone());
    let read = status(&core).settings;
    assert_eq!(read.torrent_mode, TorrentMode::Existing);
    assert_eq!(read.torrent_url, "http://192.0.2.10:8080");
    assert_eq!(read.torrent_username, "someone");
    assert!(read.has_torrent_password, "the client's password is kept");
    assert!(!read.prune_finished_feeds);

    // The installed source is still there, listed on a connect
    let done = common::wait_job(&c, started(&core, Call::ConnectDownloads));
    let EventBody::DownloadsStatusChanged { status: connected } = done.body else {
        panic!("{:?}", done.body)
    };
    let names: Vec<&str> = connected
        .endpoints
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["feed"]);

    // The subscriptions are qBittorrent's rules, read straight from the client
    http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": ["https://feed.example/rss?q=Show"], "savePath": "/srv/TV/Show"}})
            .to_string(),
    );
    http.push_for("torrents/info", 200, "[]".to_string());
    assert_eq!(core.call(Call::ListSubscriptionRules).unwrap(), Reply::Ok);
    let event = common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::SubscriptionsRead { .. }),
        Duration::from_secs(10),
    );
    let EventBody::SubscriptionsRead { rules } = event.body else {
        unreachable!()
    };
    let rules: Vec<&str> = rules.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(rules, ["Show"]);
    assert!(
        http.requests()
            .iter()
            .any(|r| r.url.starts_with("http://192.0.2.10:8080/api/v2/rss/rules")),
        "{:?}",
        http.requests()
    );
    assert!(
        http.requests()
            .iter()
            .all(|r| !r.url.contains("192.0.2.20")),
        "the old anirss address was asked: {:?}",
        http.requests()
    );

    // The next save drops the engine choice and keeps the person's settings
    save(&core, read.clone());
    let after = stored_blob(dir.path());
    assert!(after.get("engine").is_none(), "{after}");
    assert_eq!(after["torrent_url"], json!("http://192.0.2.10:8080"));
    assert_eq!(status(&core).settings, read);
}

// One feed ---------------------------------------------------------------------------------

const FEED_URL: &str = "https://feed.example/rss?q={query}";

/// Two posters, two episodes each, every one at 1080p and with its counts
/// as torznab attributes, so nothing is fetched for seeders.
const TITLES: [&str; 4] = [
    "[Group] Show - 01 (1080p) [ABCDEF12].mkv",
    "[Group] Show - 02 (1080p) [ABCDEF13].mkv",
    "[Other] Show - 01 [1080p][Multiple Subtitle]",
    "[Other] Show - 02 [1080p][Multiple Subtitle]",
];

fn link(n: usize) -> String {
    format!("magnet:?xt=urn:btih:{n:040}")
}

fn feed() -> String {
    let items: String = TITLES
        .iter()
        .enumerate()
        .map(|(n, t)| {
            format!(
                "<item><title>{t}</title><link>{}</link>\
                 <torznab:attr name=\"seeders\" value=\"{}\"/>\
                 <torznab:attr name=\"peers\" value=\"{}\"/>\
                 <torznab:attr name=\"size\" value=\"1503238553\"/></item>",
                link(n).replace('&', "&amp;"),
                10 + n,
                11 + n
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\"?><rss version=\"2.0\" xmlns:torznab=\"http://torznab.com/schemas/2015/feed\">\
         <channel><title>feed</title>{items}</channel></rss>"
    )
}

/// The core's engine on one endpoint added by hand, serving `feed()`.
fn native_core() -> (
    common::Dir,
    std::sync::Arc<Core>,
    std::sync::Arc<anibeam_core::events::Collector>,
    std::sync::Arc<FakeHttp>,
) {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    save(&core, settings());
    core.call(Call::AddCustomEndpoint {
        name: "feed".into(),
        url: FEED_URL.into(),
        credentials: vec![],
    })
    .unwrap();
    for _ in 0..3 {
        http.push_for("feed.example", 200, feed());
    }
    (dir, core, c, http)
}

fn search(core: &Core, c: &anibeam_core::events::Collector, query: &str) -> ReleaseSearch {
    let job = started(
        core,
        Call::SearchReleases {
            query: query.into(),
            endpoint: None,
        },
    );
    let done = common::wait_job(c, job);
    match done.body {
        EventBody::ReleasesFound { search } => search,
        other => panic!("{other:?}"),
    }
}

fn titles(items: &[Release]) -> Vec<&str> {
    items.iter().map(|i| i.title.as_str()).collect()
}

/// Every request went to the feed: no torrent client was asked or started
/// for it.
fn only_the_feed(http: &FakeHttp) {
    let sent: Vec<String> = http.requests().into_iter().map(|r| r.url).collect();
    assert!(!sent.is_empty());
    assert!(
        sent.iter().all(|u| u.starts_with("https://feed.example/")),
        "{sent:?}"
    );
}

#[test]
fn the_native_engine_searches_refines_and_previews_off_the_feed_alone() {
    let (_dir, core, c, http) = native_core();

    let found = search(&core, &c, "Show");
    assert_eq!(found.endpoint, "feed");
    assert_eq!(titles(&found.items), TITLES);
    assert_eq!(found.query, "Show 1080p");
    assert_eq!(found.fetched_query, "Show");
    assert_eq!(found.auto_resolution.as_deref(), Some("1080p"));
    assert!(found.client_side);
    assert!(!found.fell_back);
    assert_eq!(found.tried.len(), 1);
    assert_eq!(found.tried[0].status, "ok");
    assert_eq!(found.facts.len(), 4);
    assert_eq!(found.facts[1].episode, Some(2.0));
    assert!(
        http.requests()[0].url.contains("q=Show"),
        "{:?}",
        http.requests()[0].url
    );

    let job = started(
        &core,
        Call::RefineReleases {
            query: found.query.clone(),
            endpoint: found.endpoint.clone(),
            items: found.items.clone(),
            op: RefineOp::Tokens {
                tokens: vec!["[Group]".into()],
            },
        },
    );
    let done = common::wait_job(&c, job);
    let EventBody::ReleasesRefined { refinement } = done.body else {
        panic!("{:?}", done.body)
    };
    assert!(refinement.applied);
    assert_eq!(titles(&refinement.items), &TITLES[..2]);
    assert_eq!(refinement.previous_count, 4);
    assert_eq!(refinement.delta, -2);
    assert_eq!(refinement.facts.len(), 2);

    let job = started(
        &core,
        Call::PreviewSubscription {
            query: refinement.query.clone(),
            endpoint: refinement.endpoint.clone(),
            items: refinement.items.clone(),
        },
    );
    let done = common::wait_job(&c, job);
    let EventBody::SubscriptionPreviewed { spec } = done.body else {
        panic!("{:?}", done.body)
    };
    assert_eq!(spec.endpoint_name, "feed");
    assert!(
        spec.feed_url.starts_with("https://feed.example/rss?q="),
        "{}",
        spec.feed_url
    );

    only_the_feed(&http);
}

#[test]
fn the_page_lists_the_core_s_sources_on_a_connect() {
    let (_dir, core, c, _http) = native_core();
    let job = started(&core, Call::ConnectDownloads);
    let done = common::wait_job(&c, job);
    let EventBody::DownloadsStatusChanged { status } = done.body else {
        panic!("{:?}", done.body)
    };
    let names: Vec<&str> = status.endpoints.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["feed"]);
    match core.call(Call::GetDownloads).unwrap() {
        Reply::Downloads { status } => assert_eq!(status.endpoints.len(), 1),
        other => panic!("{other:?}"),
    }
    assert!(done.message.contains("Anibeam itself"), "{}", done.message);
}

#[test]
fn an_endpoint_the_core_does_not_hold_is_refused_on_the_native_engine() {
    let (_dir, core, c, http) = native_core();
    let job = started(
        &core,
        Call::SearchReleases {
            query: "Show".into(),
            endpoint: Some("elsewhere".into()),
        },
    );
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::JobFailed { .. }),
        "{:?}",
        done.body
    );
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

/// The feed through the core's engine gives what anirss gave for it: the
/// same releases in the same order, the same auto-resolution and the same
/// groups. The expected values are written out by hand from anirss's rules
/// (`titles.title_tokens`, `refinement.compute_groups` and
/// `auto_resolution`): the poster is a token of its own, a token every
/// release shares is no group, and releases with the same tokens share one
/// group, labelled poster first, then longest. Best fit is left out: it
/// follows the person's own trusted groups.
#[test]
fn the_feed_gives_the_releases_and_groups_anirss_s_rules_give() {
    let (_dir, core, c, _http) = native_core();
    let native = search(&core, &c, "Show");

    assert_eq!(titles(&native.items), TITLES);
    assert_eq!(native.endpoint, "feed");
    assert_eq!(native.query, "Show 1080p");
    assert_eq!(native.fetched_query, "Show");
    assert_eq!(native.auto_resolution.as_deref(), Some("1080p"));
    assert!(native.client_side);
    assert!(!native.fell_back);
    assert_eq!(
        native.tried,
        vec![EndpointTry {
            endpoint: "feed".into(),
            status: "ok".into(),
            count: 4,
            error: None,
        }]
    );
    let groups: Vec<Value> = native
        .groups
        .iter()
        .map(|g| serde_json::to_value(g).unwrap())
        .collect();
    assert_eq!(
        groups,
        vec![
            json!({"label": "[Group]", "tokens": ["[Group]"],
                   "member_count": 2, "has_poster": true, "members": [0, 1]}),
            json!({"label": "[Other]+Multiple+Subtitle",
                   "tokens": ["[Other]", "Multiple", "Subtitle"],
                   "member_count": 2, "has_poster": true, "members": [2, 3]}),
        ]
    );
}
