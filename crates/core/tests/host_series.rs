//! A computer's series as full as one of the phone's own (#1919): its page comes from the
//! computer that holds it, an unchanged page costs an empty answer, the page kept on disk
//! shows with the computer away, and a computer from before the page keeps the page the
//! snapshot makes. Two cores, one serving its real router on loopback and the other
//! reading it through a stand-in for the phone's client.

mod common;
mod fixtures;

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_core::host::kept::{self, Kept};
use anibeam_core::host::reach::{Computer, Reach};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;

const ALONE: &[u8] =
    br#"{"Self": {"ID": "nSelf", "HostName": "phone", "TailscaleIPs": ["100.64.0.9"]}, "Peer": {}}"#;

const STORY: &str =
    "A keeper's apprentice finds letters in the harbour that nobody admits to writing.";

/// A core with no way out: the franchise crawl behind a page read would otherwise reach
/// AniList and change the page under the test.
fn offline() -> (common::Dir, Arc<Core>, Arc<anibeam_core::events::Collector>) {
    common::open_core_with_http(anibeam_core::net::FakeHttp::new())
}

fn serve(rt: &tokio::runtime::Runtime, core: &Arc<Core>) -> String {
    let me: SocketAddr = "127.0.0.1:40000".parse().unwrap();
    let app = core.host_router().layer(MockConnectInfo(me));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("{at}")
    })
}

/// A show of three episodes on `core`, matched to a made-up AniList record with a story,
/// genres, a studio, tags and a title for its first episode.
fn show(dir: &std::path::Path, core: &Core, c: &anibeam_core::events::Collector) -> u64 {
    let folder = dir.join("lib").join("Lumo Vante");
    std::fs::create_dir_all(&folder).unwrap();
    for n in 1..=3 {
        std::fs::write(
            folder.join(format!("[Group] Lumo Vante - {n:02} (1080p).mkv")),
            b"x",
        )
        .unwrap();
    }
    core.call(Call::AddSource {
        path: dir.join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    let id = common::cards(core, Tab::All, false)
        .into_iter()
        .find(|c| c.title == "Lumo Vante")
        .unwrap()
        .id;
    fixtures::media(4242, "Lumo Vante").episodes(3).insert(core);
    fixtures::match_series(core, id, Some(4242), None);
    core.store()
        .write(|c| {
            c.execute(
                "UPDATE anilist_media SET description = ?1, genres = '[\"Drama\",\"Mystery\"]', studio = 'Example Works',
                 tags = '[{\"name\":\"Coastal\",\"rank\":88,\"spoiler\":false,\"adult\":false,\"category\":\"Setting\"}]'
                 WHERE id = 4242",
                [STORY],
            )?;
            Ok(())
        })
        .unwrap();
    fixtures::insert_episode(core, 4242, 1, Some("The Lamp on the Pier"), None);
    id
}

/// The phone's client: plain requests on the test's runtime, unreachable while `down`, a
/// computer from before the page while `old`, and a note of every path asked with the size
/// of what came back.
struct Stand {
    rt: tokio::runtime::Handle,
    http: reqwest::Client,
    down: AtomicBool,
    old: AtomicBool,
    asked: Mutex<Vec<(String, usize)>>,
}

impl Stand {
    fn new(rt: &tokio::runtime::Runtime) -> Arc<Stand> {
        Arc::new(Stand {
            rt: rt.handle().clone(),
            http: reqwest::Client::new(),
            down: AtomicBool::new(false),
            old: AtomicBool::new(false),
            asked: Mutex::default(),
        })
    }

    fn get_url(&self, url: String) -> Result<Vec<u8>, CoreError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(CoreError::service("host", "unreachable", "away"));
        }
        let http = self.http.clone();
        self.rt.block_on(async move {
            let answer = http
                .get(&url)
                .send()
                .await
                .map_err(|e| CoreError::service("host", "unreachable", e.to_string()))?;
            if !answer.status().is_success() {
                return Err(CoreError::service(
                    "host",
                    "refused",
                    answer.status().to_string(),
                ));
            }
            Ok(answer.bytes().await.unwrap().to_vec())
        })
    }

    /// The series pages asked for, with the bytes of each answer.
    fn pages(&self) -> Vec<(String, usize)> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, _)| p.starts_with("/api/v1/series/") && !p.contains("/images/"))
            .cloned()
            .collect()
    }

    fn images(&self) -> Vec<(String, usize)> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, _)| p.contains("/images/"))
            .cloned()
            .collect()
    }
}

impl Reach for Stand {
    fn hello(&self, base: &str) -> Result<wire::Hello, CoreError> {
        let body = self.get_url(format!("{base}{}", wire::HELLO))?;
        let mut hello: wire::Hello = serde_json::from_slice(&body).unwrap();
        if self.old.load(Ordering::SeqCst) {
            hello.features.retain(|f| f != wire::FEATURE_SERIES);
        }
        Ok(hello)
    }

    fn get(&self, base: &str, path: &str) -> Result<Vec<u8>, CoreError> {
        let body = self.get_url(format!("{base}{path}"))?;
        self.asked
            .lock()
            .unwrap()
            .push((path.to_string(), body.len()));
        Ok(body)
    }

    fn poster(&self, base: &str, series: u64, width: u32) -> Result<Vec<u8>, CoreError> {
        self.get(base, &wire::poster_sized_path(series, width))
    }

    fn snapshot(&self, base: &str) -> Result<wire::Snapshot, CoreError> {
        let body = self.get_url(format!("{base}{}", wire::SNAPSHOT))?;
        Ok(serde_json::from_slice(&body).unwrap())
    }

    fn post(&self, _base: &str, _path: &str, _body: &[u8]) -> Result<(u16, Vec<u8>), CoreError> {
        Err(CoreError::service(
            "host",
            "unreachable",
            "not in this test",
        ))
    }

    fn play_base(&self, base: &str, _file: u64) -> Result<String, CoreError> {
        Ok(base.to_string())
    }
}

fn read(core: &Core, c: &anibeam_core::events::Collector) {
    let reads = |events: &[Event]| {
        events
            .iter()
            .filter(|e| matches!(e.body, EventBody::HostsRead))
            .count()
    };
    let before = reads(&c.events());
    core.read_hosts_now();
    assert!(
        c.wait_for(|events| reads(events) > before, Duration::from_secs(20)),
        "no read ended"
    );
}

fn until(limit: Duration, ok: impl Fn() -> bool) -> Option<Duration> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if ok() {
            return Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

/// One request as it crosses, with one more header: its status, every byte of the answer,
/// headers and all, and its body.
fn raw_get(address: &str, path: &str, header: &str) -> (u16, usize, usize) {
    let mut s = std::net::TcpStream::connect(address).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\n{header}Connection: close\r\n\r\n"
    )
    .unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let head = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let status = String::from_utf8_lossy(&all[9..12]).parse().unwrap();
    (status, all.len(), all.len() - head)
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    *detail
}

/// The phone's id for the computer's only series.
fn remote_id(core: &Core) -> u64 {
    common::cards(core, Tab::All, false)
        .into_iter()
        .find(|c| c.places.iter().any(|p| p.holder == Holder::Host))
        .expect("the computer's series")
        .id
}

#[test]
fn a_computers_series_opens_full_and_costs_nothing_unchanged() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = offline();
    let (b_dir, b, b_c) = offline();
    let on_b = show(b_dir.path(), &b, &b_c);
    let address = serve(&rt, &b);
    let base = format!("http://{address}");
    settled(&rt, &base, on_b);
    let cache = CorePaths::under(a_dir.path()).cache_dir;

    let stand = Stand::new(&rt);
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(stand.clone());
    a.set_host_libraries(true);
    a.set_host_computers(vec![Computer {
        address: address.clone(),
        key: String::new(),
    }]);
    read(&a, &a_c);
    let id = remote_id(&a);

    // Before the page comes, the page the snapshot makes; then the computer's own.
    assert!(detail(&a, id).synopsis.is_empty());
    a.want_host_page(id);
    until(Duration::from_secs(10), || detail(&a, id).synopsis == STORY)
        .expect("the page never came");
    let full = detail(&a, id);
    assert_eq!(full.genres, ["Drama", "Mystery"]);
    assert_eq!(full.studio.as_deref(), Some("Example Works"));
    assert_eq!(full.tags[0].name, "Coastal");
    assert_eq!(
        full.episodes[0].title.as_deref(),
        Some("The Lamp on the Pier")
    );
    assert!(full.episodes.iter().all(|e| e.path.is_empty()));
    let first = stand.pages();
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(!first[0].0.contains("have="), "{first:?}");
    assert!(
        anibeam_core::host::pages::page_file(&cache, &base, on_b).exists(),
        "kept on disk"
    );

    // Asked again, the tag it holds answers with nothing.
    std::thread::sleep(Duration::from_millis(5_100));
    a.want_host_page(id);
    until(Duration::from_secs(10), || stand.pages().len() == 2).expect("asked again");
    let second = stand.pages()[1].clone();
    assert!(second.0.contains("have="), "{second:?}");
    if second.1 != 0 {
        let now = first_body(&rt, &base, &wire::series_path(on_b, None));
        let now = anibeam_core::host::series::decode(&now, 1 << 24).unwrap();
        panic!(
            "the page moved after the first open: {second:?} {}",
            serde_json::to_string(&now).unwrap()
        );
    }

    // As it crosses: the whole page, then an unchanged one by either way of naming its tag.
    let tag = second.0.split("have=").nth(1).unwrap().to_string();
    let path = wire::series_path(on_b, None);
    let (status, whole, body) = raw_get(&address, &path, "");
    assert_eq!(status, 200);
    let (status, named, named_body) =
        raw_get(&address, &path, &format!("If-None-Match: \"{tag}\"\r\n"));
    assert_eq!((status, named_body), (304, 0));
    let (status, have, have_body) = raw_get(&address, &wire::series_path(on_b, Some(&tag)), "");
    assert_eq!((status, have_body), (200, 0));
    eprintln!(
        "on the wire: first open {whole} B ({body} B body), unchanged {named} B as a 304, {have} B as an empty 200"
    );
    assert!(named < 300 && have < 300, "{named} {have}");
    // No path and no tracker word in it
    let page = anibeam_core::host::series::decode(&first_body(&rt, &base, &path), 1 << 24).unwrap();
    let json = serde_json::to_string(&page).unwrap();
    assert!(!json.contains(b_dir.path().to_str().unwrap()), "{json}");
}

/// Waits until the computer's page stops changing: matching and the franchise crawl behind
/// the first read of it may still be writing when the test starts.
fn settled(rt: &tokio::runtime::Runtime, base: &str, series: u64) {
    let path = wire::series_path(series, None);
    let mut last = first_body(rt, base, &path);
    let start = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(1_500));
        let now = first_body(rt, base, &path);
        if now == last {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the page never settled"
        );
        last = now;
    }
}

fn first_body(rt: &tokio::runtime::Runtime, base: &str, path: &str) -> Vec<u8> {
    let url = format!("{base}{path}");
    rt.block_on(async move {
        reqwest::get(url)
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap()
            .to_vec()
    })
}

#[test]
fn a_hidden_series_has_no_page_and_no_images() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (b_dir, b, b_c) = offline();
    let on_b = show(b_dir.path(), &b, &b_c);
    b.call(Call::SetHidden {
        series: on_b,
        hidden: true,
    })
    .unwrap();
    let address = serve(&rt, &b);
    let (status, _, _) = raw_get(&address, &wire::series_path(on_b, None), "");
    assert_eq!(status, 404);
    let (status, _, _) = raw_get(
        &address,
        &wire::series_image_path(on_b, "abcdef0123", 0),
        "",
    );
    assert_eq!(status, 404);
    let (status, _, _) = raw_get(&address, &wire::series_path(on_b + 1000, None), "");
    assert_eq!(status, 404);
}

#[test]
fn an_older_computer_keeps_the_page_the_snapshot_makes() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_a_dir, a, a_c) = offline();
    let (b_dir, b, b_c) = offline();
    show(b_dir.path(), &b, &b_c);
    let address = serve(&rt, &b);
    let stand = Stand::new(&rt);
    stand.old.store(true, Ordering::SeqCst);
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(stand.clone());
    a.set_host_libraries(true);
    a.set_host_computers(vec![Computer {
        address,
        key: String::new(),
    }]);
    read(&a, &a_c);
    let id = remote_id(&a);
    a.want_host_page(id);
    std::thread::sleep(Duration::from_millis(500));
    assert!(stand.pages().is_empty(), "{:?}", stand.pages());
    let plain = detail(&a, id);
    assert!(plain.synopsis.is_empty());
    assert_eq!(plain.episodes.len(), 3);
}

#[test]
fn a_kept_page_shows_with_the_computer_away() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (c_dir, c, _c_c) = offline();
    let address = "198.51.100.7:8790";
    let base = format!("http://{address}");
    let cache = CorePaths::under(c_dir.path()).cache_dir;
    kept::save(
        &kept::path(&cache, &base),
        &Kept {
            id: base.clone(),
            rev: "abc.7".into(),
            name: "desk".into(),
            features: vec![wire::FEATURE_LIBRARY.into(), wire::FEATURE_SERIES.into()],
            read_at: 1,
            series: anibeam_core::host::made_up::library(20),
        },
    )
    .unwrap();
    let away = Stand::new(&rt);
    away.down.store(true, Ordering::SeqCst);
    c.set_tailscale_status(Some(ALONE.to_vec()));
    c.set_host_reach(away.clone());
    c.set_host_libraries(true);
    c.set_host_computers(vec![Computer {
        address: address.into(),
        key: String::new(),
    }]);
    let id = remote_id(&c);
    let (_, sid) = anibeam_core::library::overlay::split(id).unwrap();

    // The page a read before kept, the computer away now
    let page = wire::SeriesPage {
        tag: "0a1b2c".into(),
        synopsis: STORY.into(),
        genres: vec!["Drama".into()],
        ..Default::default()
    };
    let file = anibeam_core::host::pages::page_file(&cache, &base, sid);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, anibeam_core::host::series::encode(&page).unwrap().0).unwrap();
    c.want_host_page(id);
    let shown = detail(&c, id);
    assert_eq!(shown.synopsis, STORY);
    assert_eq!(shown.genres, ["Drama"]);
    assert!(away.images().is_empty());
}
