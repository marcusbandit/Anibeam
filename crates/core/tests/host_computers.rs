//! The computers a shell names (#1919): a phone cannot list its tailnet, so it says which
//! computers to read and lends the core its own client for them. Two cores, one serving its
//! real router on loopback and the other reading it through a stand-in for the phone's
//! client, which counts what passes through it.

mod common;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_core::host::reach::{self, Computer, Reach};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;

/// A tailnet with nobody else on it, so nothing but the named computers is read.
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
        for n in 1..=2 {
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

/// The phone's client, as far as a test needs: plain requests on the test's runtime, a
/// computer at `pair_first` that answers only once paired, and a ticketed play base.
struct Stand {
    rt: tokio::runtime::Handle,
    http: reqwest::Client,
    pair_first: String,
    /// A computer that takes a second and a half to say it is not there.
    slow: String,
    asked: Mutex<Vec<String>>,
}

impl Stand {
    fn asked(&self, what: impl Into<String>) {
        self.asked.lock().unwrap().push(what.into());
    }

    fn get_url(&self, url: String) -> Result<Vec<u8>, CoreError> {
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
}

impl Reach for Stand {
    fn hello(&self, base: &str) -> Result<wire::Hello, CoreError> {
        self.asked(format!("hello {base}"));
        if base.ends_with(&self.pair_first) {
            return Err(reach::needs_pairing("pair first"));
        }
        if base.ends_with(&self.slow) {
            std::thread::sleep(Duration::from_millis(1500));
            return Err(CoreError::service("host", "unreachable", "slow"));
        }
        let body = self.get_url(format!("{base}{}", wire::HELLO))?;
        Ok(serde_json::from_slice(&body).unwrap())
    }

    fn get(&self, base: &str, path: &str) -> Result<Vec<u8>, CoreError> {
        self.asked(format!("get {path}"));
        self.get_url(format!("{base}{path}"))
    }

    fn poster(&self, base: &str, series: u64, _width: u32) -> Result<Vec<u8>, CoreError> {
        self.asked(format!("poster {series}"));
        self.get_url(format!("{base}{}", wire::poster_path(series)))
    }

    fn snapshot(&self, base: &str) -> Result<wire::Snapshot, CoreError> {
        self.asked("snapshot");
        let body = self.get_url(format!("{base}{}", wire::SNAPSHOT))?;
        Ok(serde_json::from_slice(&body).unwrap())
    }

    fn post(&self, base: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), CoreError> {
        let call: serde_json::Value = serde_json::from_slice(body).unwrap();
        let name = match &call {
            serde_json::Value::Object(o) => o.keys().next().unwrap().clone(),
            other => other.as_str().unwrap().to_string(),
        };
        self.asked(format!("post {name}"));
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

    fn play_base(&self, _base: &str, file: u64) -> Result<String, CoreError> {
        self.asked(format!("ticket {file}"));
        Ok("http://198.51.100.7:8790/t/abc".into())
    }
}

/// Reads the named computers again and waits for the read to end.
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

#[test]
fn a_named_computer_is_read_listed_and_played_through_the_shells_client() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    show(a_dir.path(), &a, &a_c, &["Show"]);
    show(b_dir.path(), &b, &b_c, &["Show", "Other"]);
    let address = serve(&rt, &b);

    let stand = Arc::new(Stand {
        rt: rt.handle().clone(),
        http: reqwest::Client::new(),
        pair_first: ":2".into(),
        slow: "nothing".into(),
        asked: Mutex::default(),
    });
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(stand.clone());
    a.set_host_libraries(true);
    let named = vec![
        Computer {
            address: address.clone(),
            key: String::new(),
        },
        Computer {
            address: "198.51.100.8:2".into(),
            key: String::new(),
        },
    ];
    a.set_host_computers(named.clone());
    let unread = a.host_computers();
    assert_eq!(unread.len(), 2);
    assert_eq!(unread[0].checked_at, 0, "not read before it is asked");
    read(&a, &a_c);

    // The list says how each read went.
    let seen = a.host_computers();
    assert!(seen[0].online, "{seen:#?}");
    assert!(seen[0].checked_at > 0 && seen[0].answered_at > 0);
    assert!(!seen[0].name.is_empty());
    assert_eq!((seen[0].series, seen[0].episodes), (2, 4));
    assert!(!seen[1].online && seen[1].pair_first, "{seen:#?}");
    assert!(seen[1].error.is_some());

    // What it holds is on the cards, its poster and its library read through the client.
    let cards = common::cards(&a, Tab::All, false);
    let other = cards
        .iter()
        .find(|c| c.title == "Other")
        .expect("{cards:#?}");
    assert_eq!(other.places[0].holder, Holder::Host);
    let library = format!("get {}", wire::LIBRARY);
    assert!(
        stand
            .asked
            .lock()
            .unwrap()
            .iter()
            .any(|a| a.starts_with(&library))
    );

    // Playing one opens it there through the client, and the player gets the ticketed base.
    let Reply::SeriesDetail { detail } = a.call(Call::GetSeries { series: other.id }).unwrap()
    else {
        panic!()
    };
    let file = detail.episodes[0].file;
    let Reply::Playback { session } = a.call(Call::OpenPlayback { file }).unwrap() else {
        panic!()
    };
    let (_, theirs) = anibeam_core::library::overlay::split(file).unwrap();
    assert_eq!(
        session.path,
        format!("http://198.51.100.7:8790/t/abc{}", wire::file_path(theirs))
    );
    let asked = stand.asked.lock().unwrap().clone();
    assert!(asked.iter().any(|a| a == "post OpenPlayback"), "{asked:?}");
    assert!(
        asked.iter().any(|a| a == &format!("ticket {theirs}")),
        "{asked:?}"
    );

    // Forgotten, it goes from the list and from the cards.
    a.set_host_computers(named[1..].to_vec());
    read(&a, &a_c);
    assert_eq!(a.host_computers().len(), 1);
    let cards = common::cards(&a, Tab::All, false);
    assert_eq!(cards.len(), 1, "{cards:#?}");
    assert!(cards[0].places.iter().all(|p| p.holder != Holder::Host));
}

#[test]
fn a_computer_that_does_not_answer_is_offline_with_why() {
    let (_dir, a, a_c) = common::open_core();
    let rt = tokio::runtime::Runtime::new().unwrap();
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(Arc::new(Stand {
        rt: rt.handle().clone(),
        http: reqwest::Client::new(),
        pair_first: "nothing".into(),
        slow: "nothing".into(),
        asked: Mutex::default(),
    }));
    a.set_host_libraries(true);
    // Nothing listens on port 1.
    a.set_host_computers(vec![Computer {
        address: "127.0.0.1:1".into(),
        key: "AB".into(),
    }]);
    read(&a, &a_c);
    let seen = a.host_computers();
    assert!(seen[0].paired && !seen[0].online && !seen[0].pair_first);
    assert!(seen[0].checked_at > 0 && seen[0].answered_at == 0);
    assert!(seen[0].error.is_some());
}

#[test]
fn a_computer_named_while_a_read_runs_is_read_when_it_ends() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_a_dir, a, a_c) = common::open_core();
    let (b_dir, b, b_c) = common::open_core();
    show(b_dir.path(), &b, &b_c, &["Show"]);
    let address = serve(&rt, &b);
    a.set_tailscale_status(Some(ALONE.to_vec()));
    a.set_host_reach(Arc::new(Stand {
        rt: rt.handle().clone(),
        http: reqwest::Client::new(),
        pair_first: "nothing".into(),
        slow: ":3".into(),
        asked: Mutex::default(),
    }));
    a.set_host_libraries(true);
    let slow = Computer {
        address: "198.51.100.8:3".into(),
        key: String::new(),
    };
    a.set_host_computers(vec![slow.clone()]);
    a.read_hosts_now();
    std::thread::sleep(Duration::from_millis(300));
    // Saved while the slow read still runs: the read that runs reads again as it ends.
    a.set_host_computers(vec![
        slow,
        Computer {
            address,
            key: String::new(),
        },
    ]);
    a.read_hosts_now();
    let read = a_c.wait_for(
        |_| a.host_computers().get(1).is_some_and(|s| s.online),
        Duration::from_secs(15),
    );
    assert!(read, "{:#?}", a.host_computers());
}
