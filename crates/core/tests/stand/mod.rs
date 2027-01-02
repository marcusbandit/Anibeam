//! A stand-in for the host client (#2353), shared by the tests of the computers added by
//! hand: plain requests on the test's runtime, a few ports that answer as a computer would
//! that wants pairing, is not an Anibeam or refuses, and a pairing that always shows the
//! same code. Computers are served on loopback with [`serve`] and libraries made with
//! [`show`].

#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_core::events::Collector;
use anibeam_core::host::reach::{self, PairOffer, Reach};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;

/// A tailnet with nobody else on it, so nothing but the added computers is read.
pub const ALONE: &[u8] =
    br#"{"Self": {"ID": "nSelf", "HostName": "desk", "TailscaleIPs": ["100.64.0.9"]}, "Peer": {}}"#;

/// An address whose computer answers only once paired.
pub const PAIR_FIRST: &str = "198.51.100.8:7";
/// An address where something that is not an Anibeam answers.
pub const NOT_ANIBEAM: &str = "198.51.100.8:8";
/// An address whose computer refuses this device.
pub const REFUSES: &str = "198.51.100.8:9";
/// An address where nothing listens.
pub const NOBODY: &str = "127.0.0.1:1";

/// Serves a core's host on loopback, as a device on the tailnet reaches it: `ip:port`.
pub fn serve(rt: &tokio::runtime::Runtime, core: &Arc<Core>) -> String {
    let me: SocketAddr = "127.0.0.1:40000".parse().unwrap();
    let app = core.host_router().layer(MockConnectInfo(me));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("{at}")
    })
}

/// A library of the shows `names`, two episodes each, scanned.
pub fn show(dir: &std::path::Path, core: &Core, c: &Collector, names: &[&str]) {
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
    assert!(
        c.wait_for(
            |events| events
                .iter()
                .any(|e| matches!(e.body, EventBody::ScanFinished { .. })),
            Duration::from_secs(10),
        ),
        "no scan finished"
    );
}

/// Reads the added computers again and waits for the read to end.
pub fn read(core: &Core, c: &Collector) {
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

pub struct Stand {
    rt: tokio::runtime::Handle,
    http: reqwest::Client,
    pub asked: Mutex<Vec<String>>,
}

impl Stand {
    pub fn new(rt: &tokio::runtime::Runtime) -> Arc<Stand> {
        Arc::new(Stand {
            rt: rt.handle().clone(),
            http: reqwest::Client::new(),
            asked: Mutex::default(),
        })
    }

    fn get_url(&self, url: String) -> Result<Vec<u8>, CoreError> {
        let http = self.http.clone();
        self.rt.block_on(async move {
            let answer = http
                .get(&url)
                .timeout(Duration::from_secs(5))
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
        if base.ends_with(PAIR_FIRST) {
            return Err(reach::needs_pairing("pair first"));
        }
        if base.ends_with(NOT_ANIBEAM) {
            return Err(CoreError::service("host", "not-anibeam", "not an Anibeam"));
        }
        if base.ends_with(REFUSES) {
            return Err(CoreError::service("host", "refused", "switched off"));
        }
        let body = self.get_url(format!("{base}{}", wire::HELLO))?;
        Ok(serde_json::from_slice(&body).unwrap())
    }

    fn get(&self, base: &str, path: &str) -> Result<Vec<u8>, CoreError> {
        self.get_url(format!("{base}{path}"))
    }

    fn poster(&self, base: &str, series: u64, _width: u32) -> Result<Vec<u8>, CoreError> {
        self.get_url(format!("{base}{}", wire::poster_path(series)))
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

    fn pair_start(&self, base: &str, name: &str) -> Result<PairOffer, CoreError> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("pair {base} as {name}"));
        Ok(PairOffer {
            code: "123 456".into(),
            host: "desk".into(),
            lasts: 120,
            host_key: "AB12".into(),
        })
    }

    fn pair_answer(&self, _base: &str, trust: bool) -> Result<bool, CoreError> {
        Ok(trust)
    }
}

/// The rows `ListComputers` answers.
pub fn computers(core: &Core) -> Vec<LibrarySource> {
    match core.call(Call::ListComputers).unwrap() {
        Reply::Computers { computers } => computers,
        other => panic!("{other:?}"),
    }
}

/// The cards Library shows, by title.
pub fn library(core: &Core) -> Vec<SeriesCard> {
    let Reply::Library { series, .. } = core
        .call(Call::ListLibrary {
            tab: Tab::All,
            query: String::new(),
            sort: Sort::Alpha,
            direction: Direction::Asc,
            reveal_hidden: false,
        })
        .unwrap()
    else {
        panic!()
    };
    series
}

/// The titles of the cards Library shows, sorted.
pub fn titles(core: &Core) -> Vec<String> {
    let mut titles: Vec<String> = library(core).into_iter().map(|c| c.title).collect();
    titles.sort();
    titles
}
