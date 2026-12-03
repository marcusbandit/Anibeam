//! Where downloads save (#1005): Anibeam's own qBittorrent saves a new show into the first
//! library folder rather than a folder in Downloads, a show already in the library into its
//! own folder, and a folder picked in Settings wins over both. The user's own qBittorrent
//! keeps its own default. Anibeam's own never saves where anirss's config for another machine
//! says, and waits for a library drive that is out (#1193). Against `FakeHttp`, on the core's
//! own engine.
#![cfg(unix)]

mod common;
use common::started;

use std::path::Path;
use std::sync::Arc;

use anibeam_core::downloads::backend::DownloadsBackend;
use anibeam_core::events::Collector;
use anibeam_core::net::{Body, FakeHttp, HttpRequest};
use anibeam_core::*;
use serde_json::json;

fn settings(mode: TorrentMode, torrent_url: &str) -> DownloadSettings {
    DownloadSettings {
        anirss_mode: AnirssMode::Remote,
        anirss_command: "anirss".to_string(),
        jackett_command: String::new(),
        anirss_url: "http://anirss.test".to_string(),
        has_anirss_token: false,
        torrent_client: TorrentClient::Qbittorrent,
        torrent_mode: mode,
        torrent_url: torrent_url.to_string(),
        torrent_username: "me".to_string(),
        has_torrent_password: false,
        saved_clients: Vec::new(),
        active_client: String::new(),
        prune_finished_feeds: true,
        rolling: Default::default(),
        engine: DownloadsEngine::Native,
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
            anirss_token: None,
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
fn a_library_that_was_never_on_this_machine_blocks_nothing() {
    let r = managed();
    anirss_config(&r, &format!("save_base = \"{ELSEWHERE}\""));
    // As an import from another machine leaves it: a source whose path is not here
    r.core
        .call(Call::AddSource {
            path: ELSEWHERE.to_string(),
        })
        .unwrap();
    let own = folder(&r, "own");
    r.http.push_for("app/defaultSavePath", 200, own.clone());
    assert_eq!(download(&r, None), format!("{own}/Show"));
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

    // An add and a subscription that name their own folder
    let own = folder(&r, "own");
    r.http.push_for("torrents/add", 200, "Ok.");
    let added = on_engine(&r, async |b| {
        b.download(&[episode(1)], None, Some(&own)).await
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
fn a_library_folder_that_cannot_be_read_is_passed_over() {
    use std::os::unix::fs::PermissionsExt;
    let r = managed();
    let lib = add_library(&r, "Locked");
    let mode = |m| std::fs::set_permissions(&lib, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o000);
    // Root reads it anyway
    if std::fs::read_dir(&lib).is_err() {
        assert_eq!(status(&r.core).save_folder.from, SaveFolderFrom::Client);
    }
    mode(0o755);
    assert_eq!(status(&r.core).save_folder.path, lib);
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
