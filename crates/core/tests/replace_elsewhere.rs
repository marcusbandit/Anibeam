//! Replacing an episode with a torrent client on another machine (#2199): what it finished
//! is there, so the file here goes to the trash only once the library lists the new one.
//! Linux only: the trash of a test is in its own data home there, and the person's elsewhere.
#![cfg(target_os = "linux")]

mod common;
use common::started;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::net::{BoxFuture, FakeHttp, Http, HttpError, HttpRequest, HttpResponse};
use anibeam_core::*;
use serde_json::json;

const WAIT: Duration = Duration::from_secs(10);
const NEW: &str = "[Kumo-Subs] Example Show - 02 [1080p].mkv";
const NEW_SIZE: usize = 100;

/// The data home, and so the trash, of every test here: one for the process, as the
/// variable is.
static HOME: LazyLock<tempfile::TempDir> = LazyLock::new(|| {
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("XDG_DATA_HOME", home.path()) };
    home
});

/// A qBittorrent on another machine: it lists `torrents`, and the one file of each as done
/// as the torrent is.
#[derive(Default)]
struct Remote {
    torrents: Mutex<serde_json::Value>,
    asked: Mutex<Vec<HttpRequest>>,
    off: AtomicBool,
    rest: Arc<FakeHttp>,
}

impl Http for Remote {
    fn send(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        if self.off.load(Ordering::SeqCst) {
            // What `FakeHttp` has no answer for, it fails
            return self.rest.send(req);
        }
        self.asked.lock().unwrap().push(req.clone());
        let torrents = self.torrents.lock().unwrap().clone();
        let list = torrents.as_array().cloned().unwrap_or_default();
        let body = if req.url.contains("torrents/info") {
            json!(list).to_string()
        } else if req.url.contains("torrents/files") {
            let of = list
                .iter()
                .find(|t| req.url.contains(t["hash"].as_str().unwrap()));
            json!(
                of.map(|t| {
                    let name = Path::new(t["content_path"].as_str().unwrap()).file_name();
                    json!({"name": name.unwrap().to_str(), "size": t["size"],
                       "progress": t["progress"], "priority": 1})
                })
                .into_iter()
                .collect::<Vec<_>>()
            )
            .to_string()
        } else if req.url.contains("transfer/info") {
            "{}".to_string()
        } else if req.url.contains("app/version") {
            "v5.2.4".to_string()
        } else if req.url.contains("app/defaultSavePath") {
            "/srv/TV".to_string()
        } else if req.url.contains("torrents/add") {
            "Ok.".to_string()
        } else if req.url.contains("/api/v2/") {
            String::new()
        } else {
            return self.rest.send(req);
        };
        Box::pin(async move {
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: body.into_bytes(),
            })
        })
    }
}

struct Rig {
    dir: common::Dir,
    core: Arc<Core>,
    c: Arc<Collector>,
    client: Arc<Remote>,
    /// The show's folder in the library here.
    show: PathBuf,
}

impl Rig {
    /// A library with episodes 1 to 3 of a show, and a client on another machine.
    fn open() -> Rig {
        LazyLock::force(&HOME);
        let client = Arc::new(Remote::default());
        let (dir, core, c) = common::open_core_with_http(client.clone());
        core.settle_arrivals_in(Duration::from_millis(100));
        let settings = DownloadSettings {
            torrent_client: TorrentClient::Qbittorrent,
            torrent_mode: TorrentMode::Existing,
            torrent_url: "http://192.0.2.10:8080".to_string(),
            torrent_username: "me".to_string(),
            has_torrent_password: false,
            saved_clients: Vec::new(),
            active_client: String::new(),
            prune_finished_feeds: true,
            rolling: Default::default(),
            seed_rooms: false,
        };
        core.call(Call::SetDownloadSettings {
            settings,
            torrent_password: Some("pw".to_string()),
        })
        .unwrap();
        let lib = std::fs::canonicalize(dir.path()).unwrap().join("lib");
        let show = lib.join("Example Show");
        std::fs::create_dir_all(&show).unwrap();
        let rig = Rig {
            dir,
            core,
            c,
            client,
            show,
        };
        for n in 1..=3 {
            std::fs::write(rig.old(n), b"x").unwrap();
        }
        rig.core
            .call(Call::AddSource {
                path: lib.to_string_lossy().into_owned(),
            })
            .unwrap();
        common::wait_for(
            &rig.c,
            |e| matches!(e.body, EventBody::ScanFinished { .. }),
            WAIT,
        );
        rig
    }

    fn old(&self, n: u32) -> PathBuf {
        self.show
            .join(format!("[Lumen] Example Show - {n:02} (1080p).mkv"))
    }

    fn hash() -> String {
        format!("{:040}", 2)
    }

    /// Asks for another release of episode 2, to replace it.
    fn replace(&self, cancel: Vec<String>) {
        let job = started(
            &self.core,
            Call::DownloadReleasesWith {
                items: vec![
                    serde_json::from_value(json!({
                        "title": NEW.trim_end_matches(".mkv"),
                        "link": format!("magnet:?xt=urn:btih:{}", Self::hash())
                    }))
                    .unwrap(),
                ],
                name: Some("Example Show".to_string()),
                options: DownloadOptions {
                    series: Some(1),
                    replace: vec![ReplaceItem {
                        item: 0,
                        episodes: vec![2],
                    }],
                    cancel,
                    ..Default::default()
                },
            },
        );
        let done = common::wait_job(&self.c, job);
        assert!(
            matches!(&done.body, EventBody::TorrentsAdded { .. }),
            "{:?}",
            done.body
        );
    }

    fn lists(&self, torrents: serde_json::Value) {
        *self.client.torrents.lock().unwrap() = torrents;
    }

    fn torrent(folder: &Path, hash: &str, name: &str, progress: f64) -> serde_json::Value {
        json!({"hash": hash, "name": name.trim_end_matches(".mkv"), "state": "stoppedUP",
               "progress": progress, "size": NEW_SIZE, "save_path": folder,
               "content_path": folder.join(name), "added_on": 1, "completion_on": 2})
    }

    /// One read of the torrents, waited for.
    fn read(&self) {
        let seen = self.reads();
        assert_eq!(self.core.call(Call::ListTorrents).unwrap(), Reply::Ok);
        assert!(
            self.c.wait_for(
                |all| all
                    .iter()
                    .filter(|e| matches!(e.body, EventBody::TorrentsRead { .. }))
                    .count()
                    > seen,
                WAIT
            ),
            "the torrents were read"
        );
    }

    fn reads(&self) -> usize {
        self.c
            .bodies()
            .iter()
            .filter(|b| matches!(b, EventBody::TorrentsRead { .. }))
            .count()
    }

    fn scan(&self) {
        let job = started(&self.core, Call::Scan { source: None });
        common::wait_job(&self.c, job);
    }

    fn goes(&self, path: &Path) -> bool {
        let began = std::time::Instant::now();
        while path.exists() && began.elapsed() < WAIT {
            std::thread::sleep(Duration::from_millis(25));
        }
        !path.exists()
    }

    fn asked(&self, what: &str) -> Vec<String> {
        let asked = self.client.asked.lock().unwrap();
        asked
            .iter()
            .filter(|r| r.url.contains(what))
            .map(|r| match &r.body {
                Some(anibeam_core::net::Body::Form(pairs)) => pairs
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join("&"),
                other => format!("{other:?}"),
            })
            .collect()
    }
}

/// The client saves to its own disk, and something copies the file over later. The old
/// episode stays when the client is done, stays while the copy is under way, and goes once
/// the whole file is listed, though the client has dropped the torrent by then.
#[test]
fn an_episode_finished_on_another_machine_replaces_nothing_until_it_is_here() {
    let rig = Rig::open();
    rig.replace(Vec::new());
    let there = Path::new("/srv/TV/Example Show");
    rig.lists(json!([Rig::torrent(there, &Rig::hash(), NEW, 1.0)]));
    rig.read();
    std::thread::sleep(Duration::from_millis(500));
    assert!(rig.old(2).exists(), "the only episode 2 here stays");

    rig.lists(json!([]));
    let new = rig.show.join(NEW);
    std::fs::write(&new, vec![b'n'; NEW_SIZE / 2]).unwrap();
    rig.scan();
    std::thread::sleep(Duration::from_millis(500));
    assert!(rig.old(2).exists(), "half a copy replaces nothing");

    std::fs::write(&new, vec![b'n'; NEW_SIZE]).unwrap();
    rig.scan();
    assert!(rig.goes(&rig.old(2)), "the new file is here");
    assert!(new.exists() && rig.old(1).exists() && rig.old(3).exists());
    assert!(rig.asked("torrents/delete").is_empty());
    rig.core.shutdown();
}

/// The client writes into the library's own folder over a share, under a folder it named
/// itself.
#[test]
fn a_client_on_another_machine_that_writes_into_the_library_still_replaces() {
    let rig = Rig::open();
    rig.replace(Vec::new());
    let folder = rig.show.with_file_name("Example Show (TV)");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(NEW), vec![b'n'; NEW_SIZE]).unwrap();
    // The old episode's own torrent, on the same share
    let old = rig.old(2);
    let old_name = old.file_name().unwrap().to_str().unwrap();
    rig.lists(json!([
        Rig::torrent(&folder, &Rig::hash(), NEW, 1.0),
        Rig::torrent(&rig.show, "aa", old_name, 1.0),
    ]));
    rig.read();
    assert!(rig.goes(&old), "the new file is in the library");
    assert!(folder.join(NEW).exists() && rig.old(1).exists() && rig.old(3).exists());
    let began = std::time::Instant::now();
    while rig.asked("torrents/delete").is_empty() && began.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(
        rig.asked("torrents/delete"),
        ["hashes=aa&deleteFiles=false"],
        "the old torrent leaves the client"
    );
    rig.core.shutdown();
}

/// The machine that finished the episode is off by the time its file is here.
#[test]
fn an_episode_is_replaced_with_the_client_off() {
    let rig = Rig::open();
    rig.replace(Vec::new());
    let there = Path::new("/srv/TV/Example Show");
    rig.lists(json!([Rig::torrent(there, &Rig::hash(), NEW, 1.0)]));
    rig.read();
    rig.client.off.store(true, Ordering::SeqCst);
    let new = rig.show.join(NEW);
    std::fs::write(&new, vec![b'n'; NEW_SIZE]).unwrap();
    rig.scan();
    assert!(rig.goes(&rig.old(2)), "the new file is here");
    assert!(new.exists() && rig.old(1).exists() && rig.old(3).exists());
    rig.core.shutdown();
}

/// The unfinished download being replaced is on the other machine. The same path here is
/// somebody else's folder.
#[test]
fn a_path_from_another_machine_is_never_trashed_here() {
    let rig = Rig::open();
    let mine = rig.dir.path().join("TV/Example Show");
    std::fs::create_dir_all(&mine).unwrap();
    let name = "[Other] Example Show - 02 [720p].mkv";
    std::fs::write(mine.join(name), b"mine").unwrap();
    rig.lists(json!([Rig::torrent(&mine, "bb", name, 0.5)]));
    rig.replace(vec!["bb".to_string()]);
    assert_eq!(
        rig.asked("torrents/delete"),
        ["hashes=bb&deleteFiles=true"],
        "the client deletes its own"
    );
    assert!(mine.join(name).exists());
    rig.core.shutdown();
}
