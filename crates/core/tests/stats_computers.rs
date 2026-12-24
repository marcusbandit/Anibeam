//! Stats on a phone count what was watched on the computers it reads (#1919). Three cores:
//! a phone, and two computers serving their real routers on loopback, read through a
//! stand-in for the phone's client. Every finish is one show's episode at one moment, and
//! counts once however many devices keep it.

mod common;
mod fixtures;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::host::reach::{Computer, Reach};
use anibeam_core::*;
use anibeam_host_api as wire;
use axum::extract::connect_info::MockConnectInfo;
use rusqlite::params;

/// A tailnet with nobody else on it, so nothing but the named computers is read.
const ALONE: &[u8] =
    br#"{"Self": {"ID": "nSelf", "HostName": "phone", "TailscaleIPs": ["100.64.0.9"]}, "Peer": {}}"#;

/// Unix seconds for a day of 2026 at noon UTC.
fn day(month: u32, d: u32) -> i64 {
    let days_before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][(month - 1) as usize];
    1_767_225_600 + i64::from(days_before + d - 1) * 86_400 + 12 * 3600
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

/// The phone's client, as far as reading goes: plain requests on the test's runtime.
struct Stand {
    rt: tokio::runtime::Handle,
    http: reqwest::Client,
}

impl Stand {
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
        Err(CoreError::internal("nothing is sent in this test"))
    }

    fn play_base(&self, base: &str, _file: u64) -> Result<String, CoreError> {
        Ok(base.to_string())
    }
}

/// A series matched to `anilist`, with its record saying `episodes` and finished.
fn series(core: &Core, title: &str, anilist: u64, episodes: u32) -> u64 {
    let src = fixtures::insert_source(core, &format!("/lib/{title}"));
    let id = fixtures::insert_series(
        core,
        src,
        SeriesKind::Show,
        &format!("/lib/{title}/{title}"),
        title,
    );
    fixtures::media(anilist, title)
        .episodes(episodes)
        .insert(core);
    fixtures::match_series(core, id, Some(anilist), None);
    id
}

/// One finish in the watch log, as `how` writes it, for `profile`.
fn finish(core: &Core, profile: u64, series: u64, key: &str, at: i64, how: &'static str) {
    let key = key.to_string();
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT OR IGNORE INTO profiles (id, created_at) VALUES (?1, 0)",
                params![profile as i64],
            )?;
            c.execute(
                "INSERT INTO watch_log (profile_id, series_id, episode_key, at, how) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![profile as i64, series as i64, key, at, how],
            )?;
            if how != "marked" {
                c.execute(
                    "INSERT OR REPLACE INTO completed (profile_id, series_id, episode_key, at) VALUES (?1, ?2, ?3, ?4)",
                    params![profile as i64, series as i64, key, at],
                )?;
            }
            Ok(())
        })
        .unwrap();
}

fn stats(core: &Core) -> Stats {
    match core
        .call(Call::GetStats {
            year: Some(2026),
            utc_offset: 0,
            month_starts: Vec::new(),
        })
        .unwrap()
    {
        Reply::Stats { stats } => stats,
        other => panic!("{other:?}"),
    }
}

/// Reads the named computers and waits for the read to end.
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

fn get(rt: &tokio::runtime::Runtime, url: String) -> wire::WatchLog {
    let body = rt.block_on(async { reqwest::get(&url).await.unwrap().bytes().await.unwrap() });
    if wire::is_gzip(&body) {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&body[..]), &mut out).unwrap();
        return serde_json::from_slice(&out).unwrap();
    }
    serde_json::from_slice(&body).unwrap()
}

#[test]
fn a_computer_answers_only_what_its_player_finished_for_the_asker() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, desk, _c) = common::open_core();
    let comet = series(&desk, "Paper Comet", 501, 3);
    finish(&desk, 1, comet, "1", day(3, 1), "imported");
    finish(&desk, 1, comet, "2", day(3, 2), "played");
    finish(&desk, 1, comet, "3", day(3, 3), "marked");
    // Another person's watching on the same computer is theirs
    finish(&desk, 2, comet, "3", day(3, 4), "played");
    let base = serve(&rt, &desk);

    let hello: wire::Hello = rt.block_on(async {
        reqwest::get(format!("http://{base}{}", wire::HELLO))
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert!(
        hello.features.iter().any(|f| f == wire::FEATURE_WATCH_LOG),
        "{:?}",
        hello.features
    );
    let log = get(&rt, format!("http://{base}{}", wire::WATCH_LOG));
    assert!(!log.host.is_empty());
    assert_eq!(log.series.len(), 1, "{log:#?}");
    let one = &log.series[0];
    assert_eq!(one.id, comet);
    assert_eq!(one.title, "Paper Comet");
    assert_eq!(one.anilist_id, Some(501));
    assert_eq!(one.total_episodes, Some(3));
    assert_eq!(one.status.as_deref(), Some("FINISHED"));
    assert_eq!(one.finishes, [("2".to_string(), day(3, 2))]);
}

#[test]
fn a_phones_stats_count_each_finish_on_its_computers_once() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_p_dir, phone, phone_c) = common::open_core();
    let (_d_dir, desk, _d_c) = common::open_core();
    let (_l_dir, laptop, _l_c) = common::open_core();

    // The phone watched episode 1 itself, and holds episode 2 as the desk's history it
    // read in.
    let here = series(&phone, "Paper Comet", 501, 3);
    finish(&phone, 1, here, "1", day(3, 1), "played");
    finish(&phone, 1, here, "2", day(3, 2), "imported");

    // The desk got episode 1 sent over from the phone, played episode 2 itself, and
    // played episode 3 to the phone, which streamed it. It also played a show the phone
    // does not hold.
    let comet = series(&desk, "Paper Comet", 501, 3);
    finish(&desk, 1, comet, "1", day(3, 1), "imported");
    finish(&desk, 1, comet, "2", day(3, 2), "played");
    finish(&desk, 1, comet, "3", day(3, 3), "played");
    let tram = series(&desk, "Midnight Tram", 777, 12);
    finish(&desk, 1, tram, "1", day(4, 1), "played");

    // The laptop merged the desk's history, and holds the tram's episode under its own
    // series, with the same moment.
    let comet_too = series(&laptop, "Paper Comet", 501, 3);
    finish(&laptop, 1, comet_too, "3", day(3, 3), "imported");
    let tram_too = series(&laptop, "Midnight Tram", 777, 12);
    finish(&laptop, 1, tram_too, "1", day(4, 1), "played");
    finish(&laptop, 1, tram_too, "2", day(4, 2), "played");

    // Alone, the phone counts its own two.
    let alone = stats(&phone);
    assert_eq!((alone.episodes, alone.series_completed), (2, 0));

    let stand = Arc::new(Stand {
        rt: rt.handle().clone(),
        http: reqwest::Client::new(),
    });
    phone.set_tailscale_status(Some(ALONE.to_vec()));
    phone.set_host_reach(stand);
    phone.set_host_libraries(true);
    phone.set_host_computers(vec![
        Computer {
            address: serve(&rt, &desk),
            key: String::new(),
        },
        Computer {
            address: serve(&rt, &laptop),
            key: String::new(),
        },
    ]);
    read(&phone, &phone_c);

    let s = stats(&phone);
    // Paper Comet: 1 here, 2 here and on the desk, 3 on the desk. Midnight Tram: 1 on the
    // desk and the laptop, 2 on the laptop.
    assert_eq!(s.episodes, 5, "{s:#?}");
    assert_eq!(s.minutes, 5 * 24);
    assert_eq!((s.months[2].episodes, s.months[3].episodes), (3, 2));
    // Every episode of Paper Comet is watched now, over the phone and the desk
    assert_eq!(s.series_completed, 1);
    assert_eq!(s.months[2].series_completed, 1);
    let top: Vec<(&str, u32)> = s
        .top_series
        .iter()
        .map(|t| (t.title.as_str(), t.episodes))
        .collect();
    assert_eq!(top, [("Paper Comet", 3), ("Midnight Tram", 2)]);
    assert_eq!(
        s.top_series[0].series, here,
        "the phone's own show opens here"
    );
    let (_, theirs) = anibeam_core::library::overlay::split(s.top_series[1].series)
        .expect("a computer's show opens there");
    assert!(theirs == tram || theirs == tram_too);

    // The desk itself still counts only its own history.
    let desk_alone = stats(&desk);
    assert_eq!(desk_alone.episodes, 4);
}
