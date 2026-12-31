//! A named computer read by change (#1919): only what changed crosses, a change reaches a
//! following phone by itself, the last read shows at once on a cold start with the computer
//! away, and a play finished while it was away reaches it when it answers again. Two cores, one
//! serving its real router on loopback and the other reading it through a stand-in for the
//! phone's client.

mod common;
mod fixtures;

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_core::host::kept::{self, Kept};
use anibeam_core::host::reach::{Computer, Reach};
use anibeam_core::net::{Body, FakeHttp};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;

const ALONE: &[u8] =
    br#"{"Self": {"ID": "nSelf", "HostName": "phone", "TailscaleIPs": ["100.64.0.9"]}, "Peer": {}}"#;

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

fn show(dir: &std::path::Path, core: &Core, c: &anibeam_core::events::Collector, names: &[&str]) {
    for name in names {
        let folder = dir.join("lib").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        for n in 1..=3 {
            std::fs::write(
                folder.join(format!("[Group] {name} - {n:02} (1080p).mkv")),
                b"x",
            )
            .unwrap();
        }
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
}

/// The phone's client: plain requests on the test's runtime, unreachable while `down`, and
/// a note of every path asked with the size of what came back.
struct Stand {
    rt: tokio::runtime::Handle,
    http: reqwest::Client,
    down: AtomicBool,
    asked: Mutex<Vec<(String, usize)>>,
    /// Every call posted, as its path and body.
    posted: Mutex<Vec<(String, String)>>,
}

impl Stand {
    fn new(rt: &tokio::runtime::Runtime) -> Arc<Stand> {
        Arc::new(Stand {
            rt: rt.handle().clone(),
            http: reqwest::Client::new(),
            down: AtomicBool::new(false),
            asked: Mutex::default(),
            posted: Mutex::default(),
        })
    }

    fn away(&self) -> Result<(), CoreError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(CoreError::service("host", "unreachable", "away"));
        }
        Ok(())
    }

    fn get_url(&self, url: String) -> Result<Vec<u8>, CoreError> {
        self.away()?;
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

    fn asked(&self) -> Vec<(String, usize)> {
        self.asked.lock().unwrap().clone()
    }

    fn posted(&self) -> Vec<(String, String)> {
        self.posted.lock().unwrap().clone()
    }
}

impl Reach for Stand {
    fn hello(&self, base: &str) -> Result<wire::Hello, CoreError> {
        let body = self.get_url(format!("{base}{}", wire::HELLO))?;
        Ok(serde_json::from_slice(&body).unwrap())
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
        let path = match width {
            0 => wire::poster_path(series),
            w => wire::poster_sized_path(series, w),
        };
        self.get(base, &path)
    }

    fn snapshot(&self, base: &str) -> Result<wire::Snapshot, CoreError> {
        let body = self.get_url(format!("{base}{}", wire::SNAPSHOT))?;
        self.asked
            .lock()
            .unwrap()
            .push(("snapshot".into(), body.len()));
        Ok(serde_json::from_slice(&body).unwrap())
    }

    fn post(&self, base: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), CoreError> {
        self.away()?;
        self.posted
            .lock()
            .unwrap()
            .push((path.to_string(), String::from_utf8_lossy(body).into_owned()));
        let (http, url, body) = (self.http.clone(), format!("{base}{path}"), body.to_vec());
        self.rt.block_on(async move {
            let answer = http
                .post(&url)
                .header("content-type", "application/json")
                .body(body)
                .send()
                .await
                .map_err(|e| CoreError::service("host", "unreachable", e.to_string()))?;
            let status = answer.status().as_u16();
            Ok((status, answer.bytes().await.unwrap().to_vec()))
        })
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

/// Waits up to `limit` for `ok`, and says how long it took.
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

/// One request as it crosses: every byte of the answer, headers and all, and its body.
fn raw_get(address: &str, path: &str) -> (usize, usize) {
    let mut s = std::net::TcpStream::connect(address).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let head = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    (all.len(), all.len() - head)
}

fn watched(core: &Core, title: &str) -> u64 {
    common::cards(core, Tab::All, false)
        .iter()
        .find(|c| c.title == title)
        .map_or(0, |c| c.watched_on_disk)
}

/// The files of a series by episode, on this core.
fn files(core: &Core, series: u64) -> Vec<u64> {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    detail.episodes.iter().map(|e| e.file).collect()
}

fn id_of(core: &Core, title: &str) -> u64 {
    common::cards(core, Tab::All, false)
        .into_iter()
        .find(|c| c.title == title)
        .unwrap()
        .id
}

/// Plays a host's file to its end through its call route, as a phone writing back does: the
/// host keeps it for the person the request comes as.
fn finish_there(rt: &tokio::runtime::Runtime, address: &str, file: u64) {
    let call = |call: &Call| -> serde_json::Value {
        rt.block_on(async {
            reqwest::Client::new()
                .post(format!("http://{address}{}", wire::CALL))
                .json(call)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap()
        })
    };
    let opened = call(&Call::OpenPlayback { file });
    let session = opened["Playback"]["session"]["session"]
        .as_u64()
        .expect("{opened}");
    call(&Call::ClosePlayback {
        session,
        position: 1400.0,
        reason: CloseReason::Ended,
    });
}

fn kept_rev(cache: &str, base: &str) -> Option<String> {
    kept::load(&kept::path(cache, base))
        .map(|k| k.rev)
        .filter(|r| !r.is_empty())
}

#[test]
fn a_named_computer_is_read_by_change_and_followed() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    show(b_dir.path(), &b, &b_c, &["Lumo Vante", "Sori Penka"]);
    let address = serve(&rt, &b);
    let base = format!("http://{address}");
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

    // Read by change, not by snapshot, and kept on disk.
    let asked = stand.asked();
    assert!(asked.iter().all(|(p, _)| p != "snapshot"), "{asked:?}");
    assert!(asked[0].0.starts_with(wire::LIBRARY), "{asked:?}");
    let cards = common::cards(&a, Tab::All, false);
    assert!(cards.iter().any(|c| c.title == "Sori Penka"), "{cards:#?}");
    until(Duration::from_secs(5), || kept_rev(&cache, &base).is_some()).expect("kept");

    // Unchanged, the next read costs one tiny answer.
    read(&a, &a_c);
    let (path, size) = stand.asked().last().cloned().unwrap();
    assert!(path.contains("since="), "{path}");
    assert!(size < 100, "{size}");
    let rev = kept_rev(&cache, &base).unwrap();
    let since = wire::library_query(Some(&rev), 0);
    let (unchanged, unchanged_body) = raw_get(&address, &since);

    // One episode watched on the host: only that series crosses.
    let on_b = files(&b, id_of(&b, "Lumo Vante"));
    finish_there(&rt, &address, on_b[0]);
    // The host builds again at most every second and a half.
    std::thread::sleep(Duration::from_millis(1600));
    let (one, one_body) = raw_get(&address, &since);
    eprintln!(
        "on the wire: unchanged {unchanged} B ({unchanged_body} body), one watched {one} B ({one_body} body)"
    );
    assert!(unchanged < 300, "{unchanged}");
    assert!(one < 2_000, "{one}");

    // Following, a change on the host shows here by itself, within a couple of seconds.
    a.set_host_following(true);
    until(Duration::from_secs(10), || watched(&a, "Lumo Vante") == 1).expect("caught up");
    finish_there(&rt, &address, on_b[1]);
    let took = until(Duration::from_secs(10), || watched(&a, "Lumo Vante") == 2)
        .expect("a followed change never arrived");
    eprintln!(
        "a change on the host showed on the phone in {} ms",
        took.as_millis()
    );
    assert!(took < Duration::from_secs(4), "{took:?}");
    a.set_host_following(false);
}

#[test]
fn the_last_read_shows_at_once_offline_and_a_finish_waits_for_its_computer() {
    let rt = tokio::runtime::Runtime::new().unwrap();

    // A cold start, the computer away: its 500 series show from disk before any answer.
    let (c_dir, c, _c_c) = common::open_core();
    let address = "198.51.100.7:8790";
    let cache = CorePaths::under(c_dir.path()).cache_dir;
    let made_up = anibeam_core::host::made_up::library(500);
    let kept = Kept {
        id: format!("http://{address}"),
        rev: "abc.7".into(),
        name: "desk".into(),
        features: vec![wire::FEATURE_STREAM.into(), wire::FEATURE_LIBRARY.into()],
        read_at: 1,
        series: made_up,
    };
    let file = kept::path(&cache, &kept.id);
    kept::save(&file, &kept).unwrap();
    let size = std::fs::metadata(&file).unwrap().len();
    let away = Stand::new(&rt);
    away.down.store(true, Ordering::SeqCst);
    c.set_tailscale_status(Some(ALONE.to_vec()));
    c.set_host_reach(away);
    c.set_host_libraries(true);
    let start = Instant::now();
    c.set_host_computers(vec![Computer {
        address: address.into(),
        key: String::new(),
    }]);
    let cards = common::cards(&c, Tab::All, false);
    let took = start.elapsed();
    eprintln!(
        "cold start: {} cards from a {size} B kept read in {} ms",
        cards.len(),
        took.as_millis()
    );
    // All leaves out the shows watched to the end.
    assert!(cards.len() > 400, "{}", cards.len());
    assert!(
        cards
            .iter()
            .all(|c| c.places.iter().any(|p| p.holder == Holder::Host))
    );

    // A play finished while the computer is away reaches it once it answers.
    let (_a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    show(b_dir.path(), &b, &b_c, &["Lumo Vante"]);
    let address = serve(&rt, &b);
    let stand = Stand::new(&rt);
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(stand.clone());
    a.set_host_libraries(true);
    a.set_host_computers(vec![Computer {
        address,
        key: String::new(),
    }]);
    read(&a, &a_c);
    let file = files(&a, id_of(&a, "Lumo Vante"))[0];
    let Reply::Playback { session } = a.call(Call::OpenPlayback { file }).unwrap() else {
        panic!()
    };
    stand.down.store(true, Ordering::SeqCst);
    a.call(Call::ClosePlayback {
        session: session.session,
        position: 1400.0,
        reason: CloseReason::Ended,
    })
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    read(&a, &a_c);
    assert_eq!(watched(&a, "Lumo Vante"), 0, "away, nothing reached it");
    stand.down.store(false, Ordering::SeqCst);
    // The read that finds it back sends the queue; the one after shows what it did.
    until(Duration::from_secs(15), || {
        read(&a, &a_c);
        watched(&a, "Lumo Vante") == 1
    })
    .expect("the queued finish never reached the host");
}

#[test]
fn a_finish_or_a_mark_of_a_copy_here_reaches_the_computer_holding_the_show() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    // The same show on both, matched alike: on the computer, and a copy on the phone.
    show(b_dir.path(), &b, &b_c, &["Lumo Vante"]);
    show(a_dir.path(), &a, &a_c, &["Lumo Vante"]);
    let (theirs, mine) = (id_of(&b, "Lumo Vante"), id_of(&a, "Lumo Vante"));
    for (core, series) in [(&b, theirs), (&a, mine)] {
        fixtures::media(4242, "Lumo Vante").episodes(3).insert(core);
        fixtures::match_series(core, series, Some(4242), None);
    }
    // The phone's own file, before the computer's show lays over its card
    let file = files(&a, mine)[0];
    let address = serve(&rt, &b);

    let stand = Stand::new(&rt);
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(stand.clone());
    a.set_host_libraries(true);
    // Paired: only the owner's own computers are written back to
    a.set_host_computers(vec![Computer {
        address: address.clone(),
        key: "ab12".into(),
    }]);
    read(&a, &a_c);

    // Played on the phone across its end line, then stopped: the episode finished on a tick,
    // and the computer finishes its own file of it.
    let Reply::Playback { session } = a.call(Call::OpenPlayback { file }).unwrap() else {
        panic!()
    };
    let session = session.session;
    let _ = a.call(Call::ReportChapters {
        session,
        chapters: Vec::new(),
        duration: 40.0,
    });
    for second in 0..=36 {
        a.call(Call::Tick {
            session,
            position: f64::from(second),
            paused: false,
        })
        .unwrap();
    }
    a.call(Call::ClosePlayback {
        session,
        position: 36.0,
        reason: CloseReason::Stopped,
    })
    .unwrap();
    until(Duration::from_secs(10), || watched(&b, "Lumo Vante") == 1)
        .expect("the finish never reached the computer");
    let posted = stand.posted();
    assert!(
        posted.iter().all(|(path, _)| path.contains("once=done-")),
        "{posted:?}"
    );

    // Marked on the phone while the computer is away: it waits, then goes under one id.
    stand.down.store(true, Ordering::SeqCst);
    // No tracker here: the computer's marks it, and that is the answer
    let marked = a.call(Call::MarkEpisode {
        series: mine,
        episode: 2.0,
        season: None,
    });
    assert!(matches!(marked, Ok(Reply::Ok)), "{marked:?}");
    std::thread::sleep(Duration::from_millis(300));
    let marks = |posted: &[(String, String)]| {
        posted
            .iter()
            .filter(|(_, body)| body.contains("MarkEpisode") && body.contains(&format!("{theirs}")))
            .map(|(path, _)| path.clone())
            .collect::<Vec<_>>()
    };
    assert!(marks(&stand.posted()).is_empty());
    stand.down.store(false, Ordering::SeqCst);
    read(&a, &a_c);
    until(Duration::from_secs(10), || {
        !marks(&stand.posted()).is_empty()
    })
    .expect("the mark never reached the computer");
    let sent = marks(&stand.posted());
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("once="), "{sent:?}");
}

/// A phone with AniList connected and a computer, one show of theirs matched to one entry.
struct Pair {
    http: Arc<FakeHttp>,
    phone: Arc<Core>,
    computer: Arc<Core>,
    heard: Arc<anibeam_core::events::Collector>,
    mine: u64,
    theirs: u64,
    _dirs: [common::Dir; 2],
    _rt: tokio::runtime::Runtime,
}

/// For [`pair`]: files whose names say no season.
const NO_SEASON: u32 = 99;

/// The two holding these episodes, given as season and number, with the computer read.
fn pair(on_phone: &[(u32, u32)], on_computer: &[(u32, u32)]) -> Pair {
    pair_with(on_phone, on_computer, true)
}

/// [`pair`], with AniList connected or not.
fn pair_with(on_phone: &[(u32, u32)], on_computer: &[(u32, u32)], tracker: bool) -> Pair {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let http = FakeHttp::new();
    let (a_dir, a, a_c) = common::open_core_with_http(http.clone());
    let (b_dir, b, b_c) = common::open_core();
    for (dir, core, c, held) in [
        (&b_dir, &b, &b_c, on_computer),
        (&a_dir, &a, &a_c, on_phone),
    ] {
        let folder = dir.path().join("lib").join("Lumo Vante");
        std::fs::create_dir_all(&folder).unwrap();
        for (season, n) in held {
            let name = match *season {
                NO_SEASON => format!("Lumo Vante - {n:02}.mkv"),
                season => format!("Lumo Vante S{season:02}E{n:02}.mkv"),
            };
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        show(dir.path(), core, c, &[]);
        fixtures::media(4242, "Lumo Vante")
            .episodes(24)
            .insert(core);
        fixtures::match_series(core, id_of(core, "Lumo Vante"), Some(4242), None);
    }
    let (theirs, mine) = (id_of(&b, "Lumo Vante"), id_of(&a, "Lumo Vante"));
    if tracker {
        fixtures::connect_tracker(&a, Tracker::Anilist, 42, "atok");
        fixtures::insert_tracker_entry(&a, "anilist", 4242, 12, "watching", None);
    }
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(Stand::new(&rt));
    a.set_host_libraries(true);
    a.set_host_computers(vec![Computer {
        address: serve(&rt, &b),
        key: "ab12".into(),
    }]);
    read(&a, &a_c);
    Pair {
        http,
        phone: a,
        computer: b,
        heard: a_c,
        mine,
        theirs,
        _dirs: [a_dir, b_dir],
        _rt: rt,
    }
}

/// These numbers of a season.
fn run(season: u32, numbers: std::ops::RangeInclusive<u32>) -> Vec<(u32, u32)> {
    numbers.map(|n| (season, n)).collect()
}

/// The watched episodes of a season on a core's page.
fn seen(core: &Core, series: u64, season: u32) -> Vec<u32> {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    let rows = detail.episodes.iter();
    rows.filter(|e| e.watched && e.season == Some(season))
        .map(|e| e.number as u32)
        .collect()
}

fn page(core: &Core, series: u64) -> SeriesDetail {
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!()
    };
    *detail
}

fn tick(p: &Pair, season: u32, progress: u32) -> Reply {
    let call = Call::SetProgress {
        series: p.mine,
        progress,
        season: Some(season),
        episode: None,
    };
    p.phone.call(call).unwrap()
}

/// The computer still lists its library and plays none of it, and the phone has read so.
fn stop_streaming(p: &Pair) {
    let get = p.computer.call(Call::GetPreferences).unwrap();
    let Reply::Preferences { mut preferences } = get else {
        panic!()
    };
    preferences.stream_over_tailscale = false;
    let off = Call::SetPreferences { preferences };
    p.computer.call(off).unwrap();
    read(&p.phone, &p.heard);
}

fn wrote(http: &FakeHttp) -> bool {
    http.requests().into_iter().any(
        |r| matches!(&r.body, Some(Body::Json(v)) if v.to_string().contains("SaveMediaListEntry")),
    )
}

/// The player's button on a later season writes no list, so the computer hears of it from this
/// device, a tracker connected here or not (#2165).
#[test]
fn the_button_on_a_later_season_reaches_the_computer_with_a_tracker_connected() {
    let both = [run(1, 1..=3), run(2, 1..=3)].concat();
    let p = pair(&both, &both);
    let marked = p.phone.call(Call::MarkEpisode {
        series: p.mine,
        episode: 2.0,
        season: Some(2),
    });
    assert!(matches!(marked, Ok(Reply::Ok)), "{marked:?}");
    until(Duration::from_secs(10), || {
        seen(&p.computer, p.theirs, 2) == [2]
    })
    .expect("the finish never reached the computer");
    assert!(!wrote(&p.http));
}

/// A tick on a later season is kept for the files here. One that was to change an episode only
/// the computer holds says so, with no list written and nothing changed there (#2165).
#[test]
fn a_tick_says_so_of_an_episode_only_the_computer_holds() {
    let set = |p: &Pair, progress| {
        let (series, season) = (p.mine, Some(2));
        p.phone.call(Call::SetProgress {
            series,
            progress,
            season,
            episode: None,
        })
    };
    let said = |set: Result<Reply, CoreError>| match set {
        Err(CoreError::Service { code, .. }) => code == "episode-elsewhere",
        _ => false,
    };
    let p = pair(&run(1, 1..=12), &run(2, 1..=5));
    assert!(said(set(&p, 3)));
    assert!(seen(&p.phone, p.mine, 2).is_empty());
    // Nor on a computer that does not stream, whose rows have no file to play
    stop_streaming(&p);
    let page = Call::GetSeries { series: p.mine };
    let Reply::SeriesDetail { detail } = p.phone.call(page).unwrap() else {
        panic!()
    };
    let there = detail.episodes.iter().filter(|e| e.season == Some(2));
    assert!(there.clone().count() == 5 && there.clone().all(|e| e.file == 0));
    assert!(said(set(&p, 3)));

    let mine = [run(1, 1..=12), run(2, 1..=3)].concat();
    let p = pair(&mine, &run(2, 3..=5));
    // Episode 3 is on both, 4 on the computer alone
    assert_eq!(set(&p, 3).unwrap(), Reply::Ok);
    assert_eq!(set(&p, 1).unwrap(), Reply::Ok);
    assert!(said(set(&p, 4)));
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3]);
    assert!(seen(&p.computer, p.theirs, 2).is_empty());
    assert_eq!(seen(&p.phone, p.mine, 1).len(), 12);

    // One watched there after the episode ticked here is not touched, and unticking it is not
    // done from here
    let there = Call::SetProgress {
        series: p.theirs,
        progress: 5,
        season: Some(2),
        episode: None,
    };
    p.computer.call(there).unwrap();
    read(&p.phone, &p.heard);
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3, 4, 5]);
    assert!(said(set(&p, 0)));
    for progress in 1..=3 {
        assert_eq!(set(&p, progress).unwrap(), Reply::Ok);
    }
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3, 4, 5]);
    assert!(said(set(&p, 4)));
    assert!(!wrote(&p.http));

    // An untick is one with unwatched episodes before it too, and none to end on
    for (theirs, progress) in [(4..=5, 4), (5..=5, 4)] {
        let p = pair(&mine, &run(2, theirs));
        p.computer
            .call(Call::SetProgress {
                series: p.theirs,
                progress: 5,
                season: Some(2),
                episode: None,
            })
            .unwrap();
        read(&p.phone, &p.heard);
        assert!(seen(&p.phone, p.mine, 2).ends_with(&[5]));
        assert!(said(set(&p, progress)));
    }

    // Unticking episode 5 there sends the count a tick on 4 here does, so the page names it
    let mine = [run(1, 1..=12), run(2, 1..=4)].concat();
    let p = pair(&mine, &run(2, 5..=5));
    let there = Call::SetProgress {
        series: p.theirs,
        progress: 5,
        season: Some(2),
        episode: None,
    };
    p.computer.call(there).unwrap();
    read(&p.phone, &p.heard);
    let on = |episode| {
        p.phone.call(Call::SetProgress {
            series: p.mine,
            progress: 4,
            season: Some(2),
            episode: Some(episode),
        })
    };
    assert_eq!(on(4.0).unwrap(), Reply::Ok);
    assert!(said(set(&p, 3)));
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3, 5]);
    assert!(said(on(5.0)));
}

/// With no match an episode has the season it is listed under, so the computer's takes the
/// place of the one missing here.
#[test]
fn an_episode_the_computer_holds_of_an_unmatched_show_is_listed_once() {
    let mine = [run(1, 1..=2), run(2, 1..=4), run(2, 6..=6)].concat();
    let p = pair(&mine, &run(2, 5..=5));
    fixtures::match_series(&p.phone, p.mine, None, None);
    let detail = page(&p.phone, p.mine);
    let there = |e: &&Episode| (e.season, e.number) == (Some(2), 5.0);
    assert_eq!(detail.episodes.iter().filter(there).count(), 1);
    assert_eq!(detail.absent, []);
}

/// Which season the entry holds is read over every device's episodes: season 1 on the computer
/// keeps season 2 here off the list, and a season numbered on from it goes there.
#[test]
fn the_entrys_season_is_read_over_every_device() {
    let p = pair(&run(2, 1..=12), &run(1, 1..=12));
    assert_eq!(tick(&p, 2, 4), Reply::Ok);
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3, 4]);
    assert!(!wrote(&p.http));

    let p = pair(&run(1, 1..=12), &run(2, 13..=24));
    let set = tick(&p, 2, 13);
    assert!(matches!(set, Reply::Started { .. }), "{set:?}");

    // Files there that name no season do not make this device's own a later one
    let p = pair(&run(2, 1..=12), &run(NO_SEASON, 1..=12));
    let set = tick(&p, 2, 4);
    assert!(matches!(set, Reply::Started { .. }), "{set:?}");
    // And the page reads the count the same way, of both
    fixtures::insert_tracker_entry(&p.phone, "anilist", 4242, 4, "watching", None);
    let detail = page(&p.phone, p.mine);
    assert_eq!(detail.on_entry, [1, 2]);
    for season in [Some(2), None] {
        let rows = detail.episodes.iter().filter(|e| e.season == season);
        let ticks: Vec<bool> = rows.map(|e| e.watched).collect();
        assert_eq!(ticks, [[true; 4], [false; 4], [false; 4]].concat());
    }
}

/// A page says which of its seasons are on the entry by every file the show has, one past its
/// last episode included, as the tick does.
#[test]
fn a_page_says_which_seasons_are_on_the_entry() {
    let two = [run(1, 1..=2), run(2, 3..=4)].concat();
    let p = pair(&two, &two);
    assert_eq!(page(&p.phone, p.mine).on_entry, [1, 2]);
    assert_eq!(page(&p.computer, p.theirs).on_entry, [1, 2]);

    let stray = [two, run(1, 25..=25)].concat();
    let p = pair(&stray, &stray);
    for (core, series) in [(&p.phone, p.mine), (&p.computer, p.theirs)] {
        let detail = page(core, series);
        assert_eq!(detail.unmatched_files.len(), 1);
        assert_eq!(detail.on_entry, [1]);
    }
    assert_eq!(tick(&p, 2, 3), Reply::Ok);
    assert!(!wrote(&p.http));
}

/// A list's rewatch of season 1, which only the computer holds, leaves what was finished of
/// season 2 here.
#[test]
fn a_rewatch_of_a_season_held_elsewhere_leaves_this_one_alone() {
    let p = pair(&run(2, 1..=6), &run(1, 1..=12));
    let long_ago = anibeam_core::time::now_secs() - 90 * 86_400;
    for key in ["S02E01", "S02E02", "S02E03"] {
        fixtures::insert_completed(&p.phone, p.mine, key, long_ago);
    }
    fixtures::insert_tracker_entry(&p.phone, "anilist", 4242, 2, "repeating", None);
    assert_eq!(seen(&p.phone, p.mine, 1), [1, 2]);
    assert_eq!(seen(&p.phone, p.mine, 2), [1, 2, 3]);
    let page = Call::GetSeries { series: p.mine };
    let Reply::SeriesDetail { detail } = p.phone.call(page).unwrap() else {
        panic!()
    };
    let next = detail.episodes.iter().find(|e| e.next_up).unwrap();
    assert_eq!((next.season, next.number), (Some(1), 3.0));

    // With season 1 not to be played from there, no episode of season 2 stands in for it
    for key in ["S02E04", "S02E05", "S02E06"] {
        fixtures::insert_completed(&p.phone, p.mine, key, long_ago);
    }
    stop_streaming(&p);
    let page = Call::GetSeries { series: p.mine };
    let Reply::SeriesDetail { detail } = p.phone.call(page).unwrap() else {
        panic!()
    };
    assert_eq!(seen(&p.phone, p.mine, 2).len(), 6);
    assert_eq!(detail.next_up, None);
    assert!(!detail.episodes.iter().any(|e| e.next_up));
}

/// With no tracker, the player's button on a later season finishes it on both, and a special
/// only the computer holds is no place in a rewatch kept here.
#[test]
fn with_no_tracker_the_button_reaches_the_computer_and_a_special_moves_no_rewatch() {
    let mine = [run(1, 1..=12), run(2, 1..=3)].concat();
    let theirs = [run(0, 1..=2), run(2, 1..=3)].concat();
    let p = pair_with(&mine, &theirs, false);
    let button = Call::MarkEpisode {
        series: p.mine,
        episode: 2.0,
        season: Some(2),
    };
    assert_eq!(p.phone.call(button).unwrap(), Reply::Ok);
    assert_eq!(seen(&p.phone, p.mine, 2), [2]);
    until(Duration::from_secs(10), || {
        seen(&p.computer, p.theirs, 2) == [2]
    })
    .expect("the finish never reached the computer");

    for call in [
        Call::SetListStatus {
            series: p.mine,
            status: ListStatus::Completed,
        },
        Call::StartRewatch {
            series: p.mine,
            episode: 9.0,
            season: Some(1),
        },
    ] {
        p.phone.call(call).unwrap();
    }
    let special = Call::SetProgress {
        series: p.mine,
        progress: 2,
        season: Some(0),
        episode: None,
    };
    assert!(p.phone.call(special).is_err());
    assert_eq!(seen(&p.phone, p.mine, 1).len(), 8);
}

/// The last special here is not the end of a rewatch of a show whose seasons are on the computer.
#[test]
fn the_last_special_ends_no_rewatch_of_a_season_held_elsewhere() {
    let p = pair_with(&run(0, 1..=2), &run(1, 1..=3), false);
    let series = p.mine;
    let status = |status| Call::SetListStatus { series, status };
    for call in [
        status(ListStatus::Completed),
        status(ListStatus::Repeating),
        Call::MarkEpisode {
            series,
            episode: 2.0,
            season: Some(0),
        },
    ] {
        p.phone.call(call).unwrap();
    }
    assert_eq!(seen(&p.phone, series, 0), [2]);
    let page = Call::GetSeries { series };
    let Reply::SeriesDetail { detail } = p.phone.call(page).unwrap() else {
        panic!()
    };
    assert_eq!(detail.card.list_status, Some(ListStatus::Repeating));
}
