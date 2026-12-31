//! Where downloads save (#1005): Anibeam's own qBittorrent saves a new show into the first
//! library folder rather than a folder in Downloads, a show already in the library into its
//! own folder, and a folder picked in Settings wins over both. The user's own qBittorrent
//! keeps its own default. Anibeam's own never saves where anirss's config for another machine
//! says, and waits for a library drive that is out (#1193), also when its bare mount point is
//! still there (#1690). Against `FakeHttp`, on the core's own engine.
#![cfg(unix)]

mod common;
use common::started;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anibeam_core::downloads::backend::DownloadsBackend;
use anibeam_core::downloads::qbt_client;
use anibeam_core::downloads::rolling::{self, RollClient};
use anibeam_core::events::Collector;
use anibeam_core::net::{Body, FakeHttp, HttpRequest};
use anibeam_core::store::settings as kv;
use anibeam_core::*;
use serde_json::json;

fn settings(mode: TorrentMode, torrent_url: &str) -> DownloadSettings {
    DownloadSettings {
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: mode,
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

/// A core whose downloads use Anibeam's own qBittorrent, already up: its Web UI answers.
fn managed() -> Rig {
    let mut s = settings(TorrentMode::Managed, "http://127.0.0.1:47321");
    s.torrent_username = "anibeam".to_string();
    let r = rig(s);
    assert_eq!(status(&r.core).settings.torrent_mode, TorrentMode::Managed);
    r
}

fn rig(s: DownloadSettings) -> Rig {
    let http = FakeHttp::new();
    let (dir, core, c) = common::open_core_with_http(http.clone());
    let reply = core
        .call(Call::SetDownloadSettings {
            settings: s,
            torrent_password: None,
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
    Rig { dir, core, c, http }
}

fn status(core: &Core) -> DownloadsStatus {
    match core.call(Call::GetDownloads).unwrap() {
        Reply::Downloads { status } => status,
        other => panic!("{other:?}"),
    }
}

/// An empty library folder, added and scanned.
fn add_library(r: &Rig, name: &str) -> String {
    let lib = r.dir.path().join(name);
    std::fs::create_dir_all(&lib).unwrap();
    let path = lib.to_string_lossy().into_owned();
    r.core.call(Call::AddSource { path: path.clone() }).unwrap();
    path
}

/// A folder on this machine's disk, made.
fn folder(r: &Rig, name: &str) -> String {
    let at = r.dir.path().join(name);
    std::fs::create_dir_all(&at).unwrap();
    at.to_string_lossy().into_owned()
}

/// anirss's config in the sandbox's home, with these `[downloads]` lines.
fn anirss_config(r: &Rig, downloads: &str) {
    let home = Path::new(&CorePaths::under(r.dir.path()).state_dir).join("home");
    let dir = home.join(".config/anirss");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        format!("[downloads]\n{downloads}\n"),
    )
    .unwrap();
}

fn episode(n: u32) -> Release {
    serde_json::from_value(json!({
        "title": format!("[Group] Show - {n:02} (1080p)"),
        "link": format!("magnet:?xt=urn:btih:{n:040x}"),
        "source": "feed",
    }))
    .unwrap()
}

/// Downloads one episode and returns the folder the add named.
fn download(r: &Rig, series: Option<u64>) -> String {
    // The core asks whether its client is up, and how old it is for the seeding limit
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("torrents/add", 200, "Ok.");
    let job = started(
        &r.core,
        Call::DownloadReleasesWith {
            items: vec![episode(1)],
            name: None,
            options: DownloadOptions {
                series,
                ..Default::default()
            },
        },
    );
    let done = common::wait_job(&r.c, job);
    let EventBody::TorrentsAdded { result } = &done.body else {
        panic!("{done:?}");
    };
    let sent = add_field(&r.http, "savepath");
    assert_eq!(sent, result.save_path);
    sent
}

/// Downloads one film and returns the folder the add named.
fn download_film(r: &Rig) -> String {
    // The core asks whether its client is up, and how old it is for the seeding limit
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("torrents/add", 200, "Ok.");
    let done = common::wait_job(&r.c, started(&r.core, film()));
    assert!(
        matches!(done.body, EventBody::TorrentsAdded { .. }),
        "{done:?}"
    );
    add_field(&r.http, "savepath")
}

fn film() -> Call {
    Call::DownloadMovie {
        link: format!("magnet:?xt=urn:btih:{:040x}", 7),
        needs_video: false,
        provider: String::new(),
        to: Vec::new(),
    }
}

fn new_show() -> Call {
    Call::DownloadReleases {
        items: vec![episode(1)],
        name: None,
    }
}

/// The folder a call was refused over, its drive not connected.
fn refused_over(r: &Rig, call: Call) -> String {
    let done = common::wait_job(&r.c, started(&r.core, call));
    match done.body {
        EventBody::JobFailed {
            error: CoreError::Unavailable { path },
        } => path,
        other => panic!("{other:?}"),
    }
}

/// Runs `work` on the core's own engine, the way a job does.
fn on_engine<T, F: Future<Output = Result<T, CoreError>>>(
    r: &Rig,
    work: impl FnOnce(DownloadsBackend) -> F,
) -> T {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async { work(DownloadsBackend::open(r.core.downloads()).await?).await })
        .unwrap()
}

fn add_field(http: &FakeHttp, key: &str) -> String {
    let add: HttpRequest = http
        .requests()
        .into_iter()
        .rfind(|r| r.url.ends_with("/api/v2/torrents/add"))
        .expect("no add");
    match &add.body {
        Some(Body::Form(pairs)) => pairs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default(),
        other => panic!("not a form: {other:?}"),
    }
}

fn asked_default(http: &FakeHttp) -> bool {
    http.requests()
        .iter()
        .any(|r| r.url.contains("app/defaultSavePath"))
}

#[test]
fn anibeams_own_saves_a_new_show_into_the_library_folder() {
    let r = managed();
    let lib = add_library(&r, "Anime");
    let saved = download(&r, None);
    assert_eq!(saved, format!("{lib}/Show"));
    // The client's own folder is never asked for: the library answers first
    assert!(!asked_default(&r.http));
    assert_eq!(
        status(&r.core).save_folder,
        SaveFolder {
            path: lib,
            from: SaveFolderFrom::Library,
            here: true,
        }
    );
}

#[test]
fn the_first_library_folder_added_wins_and_a_missing_one_is_skipped() {
    let r = managed();
    let first = add_library(&r, "First");
    let second = add_library(&r, "Second");
    assert_eq!(status(&r.core).save_folder.path, first);
    std::fs::remove_dir_all(&first).unwrap();
    assert_eq!(status(&r.core).save_folder.path, second);
}

#[test]
fn with_no_library_folder_the_client_decides_until_one_is_added() {
    let r = managed();
    let before = status(&r.core).save_folder;
    assert_eq!(before.from, SaveFolderFrom::Client);
    assert_eq!(before.path, "");
    let fallback = folder(&r, "fallback");
    r.http
        .push_for("app/defaultSavePath", 200, fallback.clone());
    assert_eq!(download(&r, None), format!("{fallback}/Show"));

    // Adding the first library folder moves the default there
    let lib = add_library(&r, "Anime");
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Library);
    assert_eq!(download(&r, None), format!("{lib}/Show"));
}

#[test]
fn a_show_already_in_the_library_saves_into_its_own_folder() {
    let r = managed();
    let show = common::library_show(r.dir.path(), &r.core, &r.c);
    assert_eq!(download(&r, Some(1)), show);
    // A show not in the library yet gets a folder of its own beside it
    let lib = Path::new(&show)
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(download(&r, None), format!("{lib}/Show"));
}

#[test]
fn a_folder_picked_in_settings_wins_and_reset_goes_back_to_the_library() {
    let r = managed();
    let lib = add_library(&r, "Anime");
    let picked = r.dir.path().join("Picked").to_string_lossy().into_owned();
    std::fs::create_dir_all(&picked).unwrap();
    let reply = r
        .core
        .call(Call::SetSaveFolder {
            folder: Some(picked.clone()),
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
    let st = status(&r.core).save_folder;
    assert_eq!(
        (st.path.as_str(), st.from),
        (picked.as_str(), SaveFolderFrom::Chosen)
    );
    assert_eq!(download(&r, None), format!("{picked}/Show"));
    // Films follow the picked folder too, into its Movies folder
    assert_eq!(download_film(&r), format!("{picked}/Movies"));

    // An unmounted drive falls back instead of being recreated under its mount point
    std::fs::remove_dir_all(&picked).unwrap();
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Library);
    std::fs::create_dir_all(&picked).unwrap();

    r.core.call(Call::SetSaveFolder { folder: None }).unwrap();
    let st = status(&r.core).save_folder;
    assert_eq!(
        (st.path.as_str(), st.from),
        (lib.as_str(), SaveFolderFrom::Library)
    );
}

#[test]
fn a_folder_that_is_not_a_full_path_missing_or_the_root_is_refused() {
    let r = managed();
    let missing = r.dir.path().join("Gone").to_string_lossy().into_owned();
    for folder in ["Anime".to_string(), missing, "/".to_string()] {
        let refused = r.core.call(Call::SetSaveFolder {
            folder: Some(folder),
        });
        assert!(
            matches!(refused, Err(CoreError::Invalid { ref field, .. }) if field == "folder"),
            "{refused:?}"
        );
    }
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Client);
}

#[test]
fn the_users_own_client_keeps_its_own_default_folder() {
    let r = rig(settings(TorrentMode::Existing, "http://192.0.2.10:9090"));
    add_library(&r, "Anime");
    let st = status(&r.core).save_folder;
    assert_eq!(st.from, SaveFolderFrom::Client);
    assert!(!st.here);
    r.http.push_for("app/defaultSavePath", 200, "/srv/TV");
    assert_eq!(download(&r, None), "/srv/TV/Show");
    // A folder picked on this machine is no path on a client elsewhere
    let picked = r.dir.path().join("Picked").to_string_lossy().into_owned();
    std::fs::create_dir_all(&picked).unwrap();
    r.core
        .call(Call::SetSaveFolder {
            folder: Some(picked),
        })
        .unwrap();
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Client);
}

/// A folder in anirss's config for a client on another machine.
const ELSEWHERE: &str = "/srv/elsewhere/Anime";

#[test]
fn a_folder_from_another_machines_anirss_config_is_never_used() {
    let r = managed();
    anirss_config(
        &r,
        &format!("save_base = \"{ELSEWHERE}/\"\nmovie_path = \"{ELSEWHERE}/Films\""),
    );
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Client);
    let own = folder(&r, "own");
    r.http.push_for("app/defaultSavePath", 200, own.clone());
    assert_eq!(download(&r, None), format!("{own}/Show"));
    // The films keep a folder apart from the shows, as that config had them
    r.http.push_for("app/defaultSavePath", 200, own.clone());
    assert_eq!(download_film(&r), format!("{own}/Movies"));
}

#[test]
fn an_anirss_folder_on_this_machine_still_counts_with_its_films_folder() {
    let r = managed();
    let base = folder(&r, "TV");
    // anirss makes the films' folder with the first film
    anirss_config(
        &r,
        &format!("save_base = \"{base}\"\nmovie_path = \"{base}/Films\""),
    );
    assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Helper);
    assert_eq!(download(&r, None), format!("{base}/Show"));
    assert_eq!(download_film(&r), format!("{base}/Films"));
    // A missing one anywhere else may be on a drive that is out
    anirss_config(
        &r,
        &format!("save_base = \"{base}\"\nmovie_path = \"{ELSEWHERE}\""),
    );
    assert_eq!(download_film(&r), format!("{base}/Movies"));
}

#[test]
fn a_new_show_waits_for_the_library_drive() {
    let r = managed();
    let show = common::library_show(r.dir.path(), &r.core, &r.c);
    let lib = r.dir.path().join("lib");
    let path = lib.to_string_lossy().into_owned();
    // Not into anirss's folder either, though it is here
    let tv = folder(&r, "TV");
    anirss_config(&r, &format!("save_base = \"{tv}\""));
    let out = r.dir.path().join("unplugged");
    std::fs::rename(&lib, &out).unwrap();

    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, new_show()), path);
    assert_eq!(refused_over(&r, film()), path);
    // Settings shows where it will go, not the client's own folder
    let st = status(&r.core).save_folder;
    assert_eq!(
        (st.path.as_str(), st.from),
        (path.as_str(), SaveFolderFrom::Library)
    );
    assert!(
        !r.http
            .requests()
            .iter()
            .any(|q| q.url.ends_with("torrents/add"))
    );

    // Left empty, it is an unmounted drive's mount point or a library whose last show was
    // deleted: nothing saves there, and nothing waits for it
    std::fs::create_dir(&lib).unwrap();
    assert_eq!(download(&r, None), format!("{tv}/Show"));
    // Unless it was picked by hand
    r.core
        .call(Call::SetSaveFolder {
            folder: Some(path.clone()),
        })
        .unwrap();
    assert_eq!(download(&r, None), format!("{path}/Show"));

    // Plugged in again, it counts at once, before any scan
    std::fs::remove_dir(&lib).unwrap();
    std::fs::rename(&out, &lib).unwrap();
    r.core.call(Call::SetSaveFolder { folder: None }).unwrap();
    assert!(Path::new(&show).is_dir());
    assert_eq!(download(&r, None), format!("{path}/Show"));
}

#[test]
fn what_needs_no_save_folder_works_with_the_library_drive_out() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    std::fs::rename(r.dir.path().join("lib"), r.dir.path().join("unplugged")).unwrap();
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("app/version", 200, "v5.0.0");

    // An add and a subscription that name their own folder
    let own = folder(&r, "own");
    r.http.push_for("torrents/add", 200, "Ok.");
    let added = on_engine(&r, async |b| {
        b.download(&[episode(1)], None, Some(&own), "").await
    });
    assert_eq!(added.save_path, own);

    r.core
        .call(Call::AddCustomEndpoint {
            name: "feed".into(),
            url: "https://feed.example/rss?q={query}".into(),
            credentials: vec![],
        })
        .unwrap();
    r.http.push_for("rss/rules", 200, "{}");
    r.http.push_for("rss/addFeed", 200, "");
    r.http.push_for("rss/setRule", 200, "");
    let made = on_engine(&r, async |b| {
        b.subscribe("Show", "feed", &[episode(1)], None, Some(&own))
            .await
    });
    assert_eq!(made.save_path, own);

    // Removing a subscription
    r.http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": ["https://feed.example/rss?q=Show"], "savePath": own}})
            .to_string(),
    );
    r.http.push_for("rss/items", 200, "{}");
    r.http.push_for("torrents/info", 200, "[]");
    r.http.push_for("rss/removeRule", 200, "");
    let gone = on_engine(&r, async |b| {
        b.remove(&["Show".to_string()], true, false, false).await
    });
    assert_eq!(gone[0].name, "Show");

    // With its files too, under the client's own default folder
    let default = folder(&r, "default");
    r.http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": [], "savePath": format!("{default}/Show")}}).to_string(),
    );
    r.http.push_for("rss/items", 200, "{}");
    r.http.push_for("torrents/info", 200, "[]");
    r.http.push_for("app/defaultSavePath", 200, default);
    r.http.push_for("rss/removeRule", 200, "");
    let gone = on_engine(&r, async |b| {
        b.remove(&["Show".to_string()], true, true, false).await
    });
    assert_eq!(gone[0].name, "Show");

    // But never when that folder is the home folder
    let home = std::env::home_dir().unwrap().to_string_lossy().into_owned();
    r.http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": [], "savePath": format!("{home}/no such folder")}})
            .to_string(),
    );
    r.http.push_for("rss/items", 200, "{}");
    r.http.push_for("torrents/info", 200, "[]");
    r.http.push_for("app/defaultSavePath", 200, home);
    // A dry run, so that nothing could ever be trashed
    let refused = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let b = DownloadsBackend::open(r.core.downloads()).await?;
            b.remove(&["Show".to_string()], true, true, true).await
        });
    assert!(
        matches!(refused, Err(CoreError::Invalid { ref field, .. }) if field == "files"),
        "{refused:?}"
    );
}

#[test]
fn a_missing_default_folder_gives_way_to_anibeams_own() {
    let r = managed();
    let gone = r.dir.path().join("gone").to_string_lossy().into_owned();
    let home = Path::new(&CorePaths::under(r.dir.path()).state_dir).join("home");
    let first = home.join("Downloads/Anime").to_string_lossy().into_owned();
    r.http.push_for("app/defaultSavePath", 200, gone.clone());
    assert_eq!(download(&r, None), format!("{first}/Show"));
    // A subscription saving under the missing one can still go with its files
    r.http.push_for("app/defaultSavePath", 200, gone.clone());
    r.http.push_for(
        "rss/rules",
        200,
        json!({"Show": {"affectedFeeds": [], "savePath": format!("{gone}/Show")}}).to_string(),
    );
    r.http.push_for("rss/items", 200, "{}");
    r.http.push_for("torrents/info", 200, "[]");
    r.http.push_for("app/defaultSavePath", 200, gone);
    r.http.push_for("rss/removeRule", 200, "");
    let removed = on_engine(&r, async |b| {
        b.remove(&["Show".to_string()], true, true, false).await
    });
    assert_eq!(removed[0].name, "Show");
    // That one is made with the first download
    r.http.push_for("app/defaultSavePath", 200, first.clone());
    assert_eq!(download(&r, None), format!("{first}/Show"));
}

#[test]
fn the_users_own_client_keeps_anirsss_folders_unseen() {
    // Even on a local address: the port may be a tunnel to another machine
    for url in ["http://192.0.2.10:9090", "http://localhost:9090"] {
        let r = rig(settings(TorrentMode::Existing, url));
        anirss_config(
            &r,
            &format!("save_base = \"{ELSEWHERE}\"\nmovie_path = \"{ELSEWHERE}/Films\""),
        );
        assert_eq!(download(&r, None), format!("{ELSEWHERE}/Show"));
        assert_eq!(download_film(&r), format!("{ELSEWHERE}/Films"));
    }
}

/// Makes `folder` one that was on a drive mounted at `mount`, which is a plain folder now: the
/// drive is unplugged and its mount point left behind.
fn drive_gone_from(r: &Rig, folder: &str, mount: &str) {
    let seen = json!({ folder: [mount, 40] });
    r.core
        .store()
        .write(move |c| kv::set(c, kv::LIBRARY_DRIVES, &seen))
        .unwrap();
}

/// The same for a drive that was mounted at `at` inside the library folder `source`, which is
/// on a drive that is there.
fn inner_drive_gone_from(r: &Rig, source: &str, at: &str) {
    let inside = json!({ source: { at: at } });
    r.core
        .store()
        .write(move |c| {
            kv::set(c, kv::LIBRARY_DRIVES, &json!({}))?;
            kv::set(c, kv::DRIVES_INSIDE, &inside)
        })
        .unwrap();
}

/// The torrent client's answers to one removal of the subscription "Show" saving to `saves`.
fn holds_subscription(r: &Rig, saves: &str) {
    let rules = json!({"Show": {"affectedFeeds": [], "savePath": saves}});
    r.http.push_for("rss/rules", 200, rules.to_string());
    r.http.push_for("torrents/info", 200, "[]");
}

/// Removes the subscription "Show" with its files; the engine's own answer.
fn remove_with_files(r: &Rig, dry_run: bool) -> Result<Vec<RemovePlan>, CoreError> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let b = DownloadsBackend::open(r.core.downloads()).await?;
        b.remove(&["Show".to_string()], true, true, dry_run).await
    })
}

fn pick(r: &Rig, folder: Option<&str>) {
    let folder = folder.map(str::to_string);
    r.core.call(Call::SetSaveFolder { folder }).unwrap();
}

#[test]
fn a_new_episode_waits_for_the_drive_its_show_is_on() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let lib = r.dir.path().join("lib");
    let path = lib.to_string_lossy().into_owned();
    let second = add_library(&r, "Second");
    let episode_of_show = || Call::DownloadReleasesWith {
        items: vec![episode(3)],
        name: None,
        options: DownloadOptions {
            series: Some(1),
            ..Default::default()
        },
    };
    std::fs::rename(&lib, r.dir.path().join("unplugged")).unwrap();
    assert_eq!(refused_over(&r, episode_of_show()), path);

    // With its bare mount point left behind too
    std::fs::create_dir(&lib).unwrap();
    drive_gone_from(&r, &path, &path);
    assert_eq!(refused_over(&r, episode_of_show()), path);

    // Marked missing by a scan of what is under the mount point
    r.core
        .store()
        .write(|c| {
            c.execute("UPDATE series SET missing_since = 1 WHERE id = 1", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(refused_over(&r, episode_of_show()), path);

    // A show of no library folder goes to the one that is there
    assert_eq!(download(&r, None), format!("{second}/Show"));
}

/// So that its held episodes wait for the drive the first ones are on.
#[test]
fn a_rolling_download_of_a_new_show_keeps_the_folder_it_started_in() {
    let r = managed();
    let lib = add_library(&r, "Anime");
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("torrents/add", 200, "Ok.");
    let rolling = Call::DownloadReleasesWith {
        items: (1..=24).map(episode).collect(),
        name: None,
        options: DownloadOptions {
            rolling: Some(true),
            ..Default::default()
        },
    };
    let done = common::wait_job(&r.c, started(&r.core, rolling));
    assert!(
        matches!(done.body, EventBody::TorrentsAdded { .. }),
        "{done:?}"
    );
    let rolls = rolling::load(r.core.services()).unwrap();
    assert!(rolls[0].parts.iter().any(|p| !p.added), "none is held");
    assert_eq!(rolls[0].home, Some(format!("{lib}/Show")));
}

#[test]
fn a_bare_mount_point_with_a_stray_show_is_not_the_library() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    drive_gone_from(&r, &path, &path);
    // The fallbacks name the same folder
    anirss_config(&r, &format!("save_base = \"{path}\""));
    r.http
        .push_for("app/defaultSavePath", 200, format!("{path}/Shows"));

    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, new_show()), path);
    assert_eq!(refused_over(&r, film()), path);
    let st = status(&r.core).save_folder;
    assert_eq!((st.path, st.from), (path.clone(), SaveFolderFrom::Library));

    // Removed and added again, the folder is taken as it is
    let source = match r.core.call(Call::ListSources).unwrap() {
        Reply::Sources { sources } => sources[0].id,
        other => panic!("{other:?}"),
    };
    r.core.call(Call::RemoveSource { source }).unwrap();
    r.core.call(Call::AddSource { path: path.clone() }).unwrap();
    assert_eq!(download(&r, None), format!("{path}/Show"));
}

#[test]
fn a_picked_folder_waits_for_its_drive() {
    let r = managed();
    let drive = folder(&r, "drive");
    let lib = add_library(&r, "drive/Anime");
    // Above the library on the drive that is out, and the library folder itself, picked while
    // it was connected: before mounts were kept with the picks, and since
    drive_gone_from(&r, &lib, &drive);
    r.http.push_for("app/version", 200, "v5.0.0");
    for (picked, mount) in [(&drive, None), (&drive, Some(&*drive)), (&lib, None)] {
        pick(&r, Some(picked));
        picked_on(&r, &[(picked, mount)]);
        assert_eq!(refused_over(&r, new_show()), *picked);
        let st = status(&r.core).save_folder;
        assert_eq!((&st.path, st.from), (picked, SaveFolderFrom::Chosen));
    }

    // One on a drive with no library on it, connected when it was picked
    let other = folder(&r, "other");
    pick(&r, Some(&other));
    assert_eq!(download(&r, None), format!("{other}/Show"));
    let drive_gone = || picked_on(&r, &[(&other, Some(&other))]);
    drive_gone();
    assert_eq!(refused_over(&r, new_show()), other);
    // Picked again, it is taken as it is
    pick(&r, Some(&other));
    assert_eq!(download(&r, None), format!("{other}/Show"));
    // As a library folder, its scans know better than the pick
    drive_gone();
    let path = other.clone();
    r.core
        .store()
        .write(move |c| {
            let sql = "INSERT INTO sources (path, added_at, scanned_at) VALUES (?1, 0, 1)";
            c.execute(sql, [path])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(download(&r, None), format!("{other}/Show"));
}

/// The folders picked so far, each with the mount point it was on, as Settings keeps them.
fn picked_on(r: &Rig, picks: &[(&str, Option<&str>)]) {
    let picks: Vec<_> = picks
        .iter()
        .map(|(folder, mount)| json!([folder, mount]))
        .collect();
    r.core
        .store()
        .write(move |c| kv::set(c, kv::SAVE_FOLDERS_PICKED, &picks))
        .unwrap();
}

#[test]
fn an_older_pick_on_a_retired_drive_does_not_hold_back_one_below_it() {
    let r = managed();
    let data = folder(&r, "data");
    let anime = folder(&r, "data/Anime");
    picked_on(&r, &[(&data, Some(&data))]);
    pick(&r, Some(&format!("{anime}/")));
    assert_eq!(download(&r, None), format!("{anime}/Show"));
}

#[test]
fn a_folder_picked_beside_a_retired_library_drive_is_used() {
    let r = managed();
    let drive = folder(&r, "drive");
    drive_gone_from(&r, &format!("{drive}/Films"), &drive);
    let new = folder(&r, "drive/New");
    pick(&r, Some(&new));
    assert_eq!(download(&r, None), format!("{new}/Show"));
}

#[test]
fn a_folder_picked_before_picks_were_kept_is_kept_with_its_mount_when_it_changes() {
    let r = managed();
    let first = folder(&r, "First");
    pick(&r, Some(&first));
    let kept = || -> serde_json::Value {
        r.core
            .store()
            .read(|c| kv::get(c, kv::SAVE_FOLDERS_PICKED))
            .unwrap()
            .unwrap()
    };
    let with_mount = kept();
    assert!(with_mount[0][1].is_string(), "{with_mount}");
    picked_on(&r, &[]);
    pick(&r, None);
    assert_eq!(kept(), with_mount);
}

#[test]
fn a_library_started_again_on_this_disk_is_taken_by_a_scan_asked_for() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    drive_gone_from(&r, &path, &path);
    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, new_show()), path);
    // A scan of everything names no folder, and one stray show is not the library
    let everything = started(&r.core, Call::Scan { source: None });
    common::wait_job(&r.c, everything);
    assert_eq!(refused_over(&r, new_show()), path);
    let this_one = started(&r.core, Call::Scan { source: Some(1) });
    common::wait_job(&r.c, this_one);
    assert_eq!(download(&r, None), format!("{path}/Show"));
}

/// Adds a held episode of `roll`, the way a pass over the rolling downloads does.
fn add_held(r: &Rig, roll: &mut rolling::Roll) -> Result<String, CoreError> {
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http.push_for("torrents/add", 200, "Ok.");
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let qbt = qbt_client(r.core.downloads()).await.unwrap();
        let held = [episode(9)];
        let mut added = RollClient::add(&*qbt, r.core.downloads(), &held, roll).await;
        added.remove(0)
    })
}

fn roll_in(home: &str) -> rolling::Roll {
    serde_json::from_value(json!({
        "id": 1, "created_at": 0, "title": "Show", "ahead": 3, "delete_watched": true,
        "home": home, "parts": [],
    }))
    .unwrap()
}

/// The held episodes of a rolling download, once the drive it began on is given up.
#[test]
fn held_episodes_follow_a_new_pick_and_wait_for_the_same_one() {
    let r = managed();
    let usb = folder(&r, "usb");
    let new = folder(&r, "New");
    let mut roll = roll_in(&folder(&r, "usb/The Show"));
    let out = Err(CoreError::Unavailable { path: usb.clone() });
    pick(&r, Some(&usb));
    picked_on(&r, &[(&usb, Some(&usb))]);
    assert_eq!(add_held(&r, &mut roll), out);

    // The library is on that drive too, and still waits for it
    pick(&r, Some(&new));
    drive_gone_from(&r, &format!("{usb}/Anime"), &usb);
    assert_eq!(add_held(&r, &mut roll), out);
    r.core
        .store()
        .write(|c| kv::set(c, kv::LIBRARY_DRIVES, &json!({})))
        .unwrap();

    // Under the name the show has, not the release's
    let there = folder(&r, "New/The Show");
    add_held(&r, &mut roll).unwrap();
    assert_eq!(add_field(&r.http, "savepath"), there);
    // The rest stays with it once the old drive is back
    picked_on(&r, &[(&usb, Some("/")), (&new, Some("/"))]);
    add_held(&r, &mut roll).unwrap();
    assert_eq!(add_field(&r.http, "savepath"), there);
}

/// One pass over a rolling download of three episodes in `show`, all added, the first two
/// `watched` or all three: how many deletes were asked for so far, and whether it goes on.
fn pass(r: &Rig, show: &str) -> (usize, bool) {
    let listed: Vec<_> = (1..=3)
        .map(|n| {
            json!({
                "hash": format!("{n:040x}"), "name": "x", "state": "uploading", "progress": 1.0,
                "save_path": show, "content_path": format!("{show}/{n}.mkv"),
            })
        })
        .collect();
    r.http.push_for("app/version", 200, "v5.0.0");
    r.http
        .push_for("torrents/info", 200, json!(listed).to_string());
    r.http.push_for("torrents/delete", 200, "");
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let qbt = qbt_client(r.core.downloads()).await.unwrap();
        let torrents = qbt.torrents().await.unwrap();
        rolling::tick(r.core.downloads(), &*qbt, &torrents).await;
    });
    let goes_on = !rolling::load(r.core.services()).unwrap().is_empty();
    (deletes(r), goes_on)
}

fn deletes(r: &Rig) -> usize {
    let asked = r.http.requests();
    let deletes = asked.iter().filter(|q| q.url.contains("torrents/delete"));
    deletes.count()
}

/// The rolling download `pass` reads, with the first `watched` of its episodes watched.
fn rolls_watched(r: &Rig, show: &str, watched: u32, keep_watched: u32, released: bool) {
    let parts: Vec<_> = (1..=3)
        .map(|n| {
            json!({
                "release": episode(n), "hash": format!("{n:040x}"), "added": true,
                "single": true, "counted": true, "seen": true,
                "units": [{"file": null, "name": "x", "watched": n <= watched}],
            })
        })
        .collect();
    let mut roll = roll_in(show);
    roll.keep_watched = keep_watched;
    roll.released = released;
    roll.parts = serde_json::from_value(json!(parts)).unwrap();
    r.core
        .store()
        .write(move |c| kv::set(c, rolling::ROLLS, &[roll]))
        .unwrap();
}

/// With the drive out its file would stay, and be back with the drive.
#[test]
fn a_watched_episode_is_deleted_once_its_drive_is_back() {
    let r = managed();
    let usb = folder(&r, "usb");
    let show = folder(&r, "usb/Show");
    // Told to fetch every episode left, it ends once the delete is made and not before
    for released in [false, true] {
        let before = deletes(&r);
        rolls_watched(&r, &show, 2, 0, released);
        pick(&r, Some(&usb));
        picked_on(&r, &[(&usb, Some(&usb))]);
        assert_eq!(pass(&r, &show), (before, true));
        picked_on(&r, &[(&usb, Some("/"))]);
        assert_eq!(pass(&r, &show), (before + 1, !released));
    }
}

/// The same for a drive mounted inside the library folder, until the library lets go of it.
#[test]
fn a_watched_episode_on_a_drive_inside_the_library_waits_for_it() {
    let r = managed();
    let usb = folder(&r, "lib/usb");
    let show = folder(&r, "lib/usb/Show");
    // Its scan is over, which would forget a drive with nothing on record
    common::library_show(r.dir.path(), &r.core, &r.c);
    let lib = r.dir.path().join("lib").to_string_lossy().into_owned();
    rolls_watched(&r, &show, 2, 0, false);
    inner_drive_gone_from(&r, &lib, &usb);
    assert_eq!(pass(&r, &show), (0, true));
    r.core
        .store()
        .write(|c| kv::set(c, kv::DRIVES_INSIDE, &json!({})))
        .unwrap();
    assert_eq!(pass(&r, &show), (1, true));
}

/// Its watched episodes there would keep it for good.
#[test]
fn a_rolling_download_ends_when_its_old_drive_is_given_up() {
    let r = managed();
    let usb = folder(&r, "usb");
    let new = folder(&r, "New");
    let show = folder(&r, "usb/Show");
    pick(&r, Some(&usb));
    picked_on(&r, &[(&usb, Some(&usb))]);
    rolls_watched(&r, &show, 3, 0, false);
    assert_eq!(pass(&r, &show), (0, true));
    pick(&r, Some(&new));
    // One is still to be watched
    rolls_watched(&r, &show, 2, 0, false);
    assert_eq!(pass(&r, &show), (0, true));
    rolls_watched(&r, &show, 3, 0, false);
    assert_eq!(pass(&r, &show), (0, false));
}

#[test]
fn a_scan_asked_for_and_cancelled_says_nothing_of_a_later_one() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    drive_gone_from(&r, &path, &path);
    // A scan that cannot finish: the store is busy
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let (busy, held) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        // Dropped with a check that fails here, or the scope waits for the store forever
        let go = go;
        let store = r.core.store();
        s.spawn(move || {
            store
                .write(move |_| {
                    busy.send(()).unwrap();
                    let _ = wait.recv();
                    Ok(())
                })
                .unwrap()
        });
        held.recv().unwrap();
        let running = started(&r.core, Call::Scan { source: None });
        let asked_for = started(&r.core, Call::Scan { source: Some(1) });
        assert_eq!(asked_for, running);
        r.core.call(Call::CancelJob { job: running }).unwrap();
        let done = common::wait_job(&r.c, running);
        go.send(()).unwrap();
        assert!(matches!(done.body, EventBody::JobCancelled), "{done:?}");
    });
    let everything = started(&r.core, Call::Scan { source: None });
    common::wait_job(&r.c, everything);
    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, new_show()), path);
}

#[test]
fn a_scan_asked_for_takes_an_old_pick_where_it_is_now() {
    let r = managed();
    let show = common::library_show(r.dir.path(), &r.core, &r.c);
    // The show's own folder was picked while a drive was mounted there, then reset. The drive
    // is retired and its files are back at the same path.
    picked_on(&r, &[(&show, Some(&show))]);
    let episode_of_show = || Call::DownloadReleasesWith {
        items: vec![episode(3)],
        name: None,
        options: DownloadOptions {
            series: Some(1),
            ..Default::default()
        },
    };
    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, episode_of_show()), show);
    let scan = started(&r.core, Call::Scan { source: Some(1) });
    common::wait_job(&r.c, scan);
    assert_eq!(download(&r, Some(1)), show);
}

/// `/dev/shm` is a file system of its own on every Linux machine.
#[cfg(target_os = "linux")]
#[test]
fn a_drive_mounted_at_a_picked_folder_later_is_the_one_it_is_on() {
    let r = managed();
    let on = tempfile::tempdir_in("/dev/shm").unwrap();
    let picked = on.path().to_string_lossy().into_owned();
    // The last one was picked before picks were kept
    let kept = [vec![(&*picked, Some("/"))], vec![(&*picked, None)], vec![]];
    for before in kept {
        pick(&r, Some(&picked));
        picked_on(&r, &before);
        assert_eq!(download(&r, None), format!("{picked}/Show"));
        let kept: serde_json::Value = r
            .core
            .store()
            .read(|c| kv::get(c, kv::SAVE_FOLDERS_PICKED))
            .unwrap()
            .unwrap();
        assert_eq!(kept, json!([[picked, "/dev/shm"]]));
    }
}

/// A pick on the system disk says nothing of a library drive mounted inside it.
#[test]
fn a_library_drive_inside_a_picked_folder_is_still_waited_for() {
    let r = managed();
    let data = folder(&r, "data");
    let usb = folder(&r, "data/usb");
    let saves = folder(&r, "data/usb/Shows");
    drive_gone_from(&r, &format!("{usb}/Anime"), &usb);
    picked_on(&r, &[(&data, Some("/"))]);
    r.http.push_for("app/version", 200, "v5.0.0");
    let torrents = json!([{
        "hash": "cc", "name": "x", "state": "uploading", "progress": 1.0,
        "save_path": saves, "content_path": format!("{saves}/x.mkv"),
    }]);
    r.http.push_for("torrents/info", 200, torrents.to_string());
    let delete = |files| Call::ControlTorrents {
        hashes: vec!["cc".to_string()],
        action: TorrentAction::Delete { files },
    };
    assert_eq!(refused_over(&r, delete(true)), saves);
    let deleted = |r: &Rig| {
        let asked = r.http.requests();
        asked.iter().any(|q| q.url.contains("torrents/delete"))
    };
    assert!(!deleted(&r));
    // Off the list alone it goes
    r.http.push_for("torrents/delete", 200, "");
    let done = common::wait_job(&r.c, started(&r.core, delete(false)));
    assert!(
        matches!(done.body, EventBody::TorrentsControlled { .. }),
        "{done:?}"
    );
    assert!(deleted(&r));
}

/// The same drive, mounted elsewhere and linked into the pick.
#[test]
fn a_library_drive_linked_into_a_picked_folder_is_waited_for() {
    let r = managed();
    let data = folder(&r, "data");
    let usb = folder(&r, "usb");
    folder(&r, "usb/Shows");
    std::os::unix::fs::symlink(&usb, Path::new(&data).join("usb")).unwrap();
    drive_gone_from(&r, &format!("{usb}/Anime"), &usb);
    pick(&r, Some(&data));
    picked_on(&r, &[(&data, Some("/"))]);
    let shows = format!("{data}/usb/Shows");
    assert_eq!(
        add_held(&r, &mut roll_in(&shows)),
        Err(CoreError::Unavailable { path: shows })
    );
    // The rest of the pick is on the system disk
    let there = folder(&r, "data/Show");
    add_held(&r, &mut roll_in(&there)).unwrap();
    assert_eq!(add_field(&r.http, "savepath"), there);
}

/// Delete all on a show whose picked episodes are all still downloading: no file goes to the
/// trash, so nothing else says that the drive is out.
#[test]
fn downloads_of_a_deleted_show_stay_while_their_drive_is_out() {
    let r = managed();
    let show = common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    drive_gone_from(&r, &path, &path);
    let delete_all = || {
        let name = "[Group] Show - 05 (1080p).mkv";
        let torrents = json!([{
            "hash": "cc", "name": name, "state": "downloading", "progress": 0.5,
            "save_path": show, "content_path": format!("{show}/{name}"),
        }]);
        r.http.push_for("app/version", 200, "v5.0.0");
        r.http.push_for("torrents/info", 200, torrents.to_string());
        r.http.push_for("torrents/delete", 200, "");
        r.core
            .call(Call::DeleteEpisodes {
                series: 1,
                files: Vec::new(),
                stop_following: false,
                stop_downloading: vec![5],
            })
            .unwrap();
    };
    delete_all();
    common::wait_for(
        &r.c,
        |e| {
            matches!(&e.body, EventBody::DownloadsUnavailable {
                error: CoreError::Unavailable { path: out }, ..
            } if *out == path)
        },
        Duration::from_secs(10),
    );
    assert_eq!(deletes(&r), 0);

    r.core
        .store()
        .write(|c| kv::set(c, kv::LIBRARY_DRIVES, &json!({})))
        .unwrap();
    delete_all();
    let started = Instant::now();
    while deletes(&r) == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "not deleted");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The Downloads page's own removal, with everything.
#[test]
fn removing_a_show_with_its_files_changes_nothing_while_its_drive_is_out() {
    let r = managed();
    let show = common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    r.http.push_for("app/version", 200, "v5.0.0");
    let saves = format!("{show}/New");
    let season = format!("{show}/Season 1");
    let by_torrent = || (vec!["cc".to_string()], None);
    let by_show = || (vec![], Some(1));
    for (out, (hashes, series)) in [
        (&path, by_torrent()),
        (&path, by_show()),
        // The drive is one inside the source (#2142)
        (&show, by_torrent()),
        (&show, by_show()),
        // And one inside the show
        (&season, by_show()),
    ] {
        if *out == path {
            drive_gone_from(&r, &path, &path);
        } else {
            inner_drive_gone_from(&r, &path, out);
        }
        let torrents = json!([{
            "hash": "cc", "name": "x", "state": "uploading", "progress": 1.0,
            "save_path": saves, "content_path": format!("{saves}/x.mkv"),
        }]);
        r.http.push_for("torrents/info", 200, torrents.to_string());
        let remove = Call::RemoveShow {
            title: "Show".to_string(),
            rule: Some("Show".to_string()),
            hashes,
            torrents: true,
            files: true,
            series,
        };
        assert_eq!(refused_over(&r, remove), *out);
    }
    let asked = r.http.requests();
    let changed = ["torrents/delete", "rss/removeRule", "rss/removeItem"];
    assert!(
        !asked
            .iter()
            .any(|q| changed.iter().any(|c| q.url.contains(c)))
    );
    assert!(Path::new(&show).is_dir());
}

#[test]
fn a_library_folder_goes_by_its_own_drive() {
    let r = managed();
    let drive = folder(&r, "drive");
    let anime = add_library(&r, "drive/Anime");
    // Films stayed behind on the drive, Anime was copied to this disk
    drive_gone_from(&r, &format!("{drive}/Films"), &drive);
    assert_eq!(download(&r, None), format!("{anime}/Show"));
}

#[test]
fn a_pick_on_a_drive_mounted_inside_the_library_waits_for_it() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let usb = folder(&r, "lib/usb");
    pick(&r, Some(&usb));
    picked_on(&r, &[(&usb, Some(&usb))]);
    r.http.push_for("app/version", 200, "v5.0.0");
    assert_eq!(refused_over(&r, new_show()), usb);
}

#[test]
fn a_pick_that_was_reset_is_no_fallback_while_its_drive_is_out() {
    let r = managed();
    let usb = folder(&r, "usb");
    picked_on(&r, &[(&usb, Some(&usb))]);
    let home = Path::new(&CorePaths::under(r.dir.path()).state_dir).join("home");
    let own = home.join("Downloads/Anime").to_string_lossy().into_owned();
    // As the client's own default, and as anirss's folder
    r.http.push_for("app/defaultSavePath", 200, usb.clone());
    assert_eq!(download(&r, None), format!("{own}/Show"));
    anirss_config(&r, &format!("save_base = \"{usb}\""));
    r.http.push_for("app/defaultSavePath", 200, usb.clone());
    assert_eq!(download(&r, None), format!("{own}/Show"));
    // Nor for the films, inside a save folder that is there
    let base = r.dir.path().to_string_lossy().into_owned();
    anirss_config(
        &r,
        &format!("save_base = \"{base}\"\nmovie_path = \"{usb}/Films\""),
    );
    assert_eq!(download_film(&r), format!("{base}/Movies"));
}

#[test]
fn a_subscription_keeps_its_files_and_itself_while_its_drive_is_out() {
    let r = managed();
    common::library_show(r.dir.path(), &r.core, &r.c);
    let path = r.dir.path().join("lib").to_string_lossy().into_owned();
    r.http.push_for("app/version", 200, "v5.0.0");
    let usb = format!("{path}/usb");
    // The library's own drive, and one inside it (#2142)
    for (out, saves) in [(&path, format!("{path}/New")), (&usb, format!("{usb}/New"))] {
        if *out == path {
            drive_gone_from(&r, &path, &path);
        } else {
            inner_drive_gone_from(&r, &path, out);
        }
        for dry_run in [true, false] {
            holds_subscription(&r, &saves);
            assert_eq!(
                remove_with_files(&r, dry_run),
                Err(CoreError::Unavailable { path: out.clone() })
            );
        }
    }
    let changed = ["torrents/delete", "rss/removeRule", "rss/removeItem"];
    let asked = r.http.requests();
    assert!(
        !asked
            .iter()
            .any(|q| changed.iter().any(|c| q.url.contains(c)))
    );
}

#[test]
fn a_subscription_in_a_folder_picked_before_goes_with_its_files() {
    let r = managed();
    add_library(&r, "Anime");
    let first = folder(&r, "First");
    let second = folder(&r, "Second");
    r.http.push_for("app/version", 200, "v5.0.0");
    pick(&r, Some(&first));
    pick(&r, Some(&second));
    pick(&r, None);
    for saves in [&first, &second] {
        holds_subscription(&r, &format!("{saves}/Show"));
        r.http.push_for("app/defaultSavePath", 200, second.clone());
        r.http.push_for("rss/removeRule", 200, "");
        assert_eq!(remove_with_files(&r, false).unwrap()[0].name, "Show");
    }
}

#[test]
fn the_home_folder_is_no_save_folder_of_a_client_here() {
    let r = rig(settings(TorrentMode::Existing, "http://localhost:9090"));
    let home = std::env::home_dir().unwrap().to_string_lossy().into_owned();
    r.http.push_for("app/version", 200, "v5.0.0");
    holds_subscription(&r, &format!("{home}/no such folder"));
    r.http.push_for("app/defaultSavePath", 200, home);
    // A dry run, so that nothing could ever be trashed
    let refused = remove_with_files(&r, true);
    assert!(
        matches!(refused, Err(CoreError::Invalid { ref field, .. }) if field == "files"),
        "{refused:?}"
    );
}

/// `/dev/shm` is a file system of its own on every Linux machine.
#[cfg(target_os = "linux")]
#[test]
fn a_scan_remembers_the_drive_a_library_folder_is_on() {
    let r = managed();
    let on = tempfile::tempdir_in("/dev/shm").unwrap();
    common::library_show(on.path(), &r.core, &r.c);
    let path = on.path().join("lib").to_string_lossy().into_owned();
    let seen: serde_json::Value = r
        .core
        .store()
        .read(|c| kv::get(c, kv::LIBRARY_DRIVES))
        .unwrap()
        .unwrap();
    assert_eq!(seen, json!({ path.as_str(): ["/dev/shm", 2] }));
    // Connected, it takes a new show
    assert_eq!(download(&r, None), format!("{path}/Show"));
}

/// Anibeam's own client is told to seed nothing each time it is reached (#2286): one an older
/// build started is still running, with torrents that seed for ever.
#[test]
fn anibeam_s_own_client_is_told_to_seed_nothing() {
    let r = managed();
    for _ in 0..3 {
        r.http.push_for("app/version", 200, "v5.1.2");
    }
    r.http.push_for("app/setPreferences", 200, "");
    common::wait_job(&r.c, common::started(&r.core, Call::ConnectDownloads));
    let told = r
        .http
        .requests()
        .into_iter()
        .find(|q| q.url.ends_with("app/setPreferences"))
        .expect("it was told");
    let said = format!("{:?}", told.body);
    assert!(said.contains(r#"\"max_ratio\":0"#), "{said}");
    assert!(said.contains(r#"\"max_ratio_enabled\":true"#), "{said}");
}
