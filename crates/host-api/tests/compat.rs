//! Old and new each way round (#1919): a phone from before the change list reads a new
//! host's snapshot, and a new phone reads an old host's.

use anibeam_host_api as wire;
use serde::Deserialize;

/// A series as a client from before #1919 reads it: every field it required then, and
/// none of the new ones.
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct OldSeries {
    id: u64,
    kind: wire::Kind,
    title: String,
    #[serde(default)]
    titles: wire::Titles,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    progress: Option<u32>,
    #[serde(default)]
    poster: Option<String>,
    #[serde(default)]
    upcoming: Vec<wire::Airing>,
    #[serde(default)]
    episodes: Vec<OldEpisode>,
    episodes_on_disk: u64,
    added_at: i64,
    latest_activity_at: i64,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct OldEpisode {
    key: String,
    #[serde(default)]
    file: Option<u64>,
    number: f64,
    code: String,
    #[serde(default)]
    title: Option<String>,
    watched: bool,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct OldSnapshot {
    api: u32,
    host: String,
    version: String,
    generated_at: i64,
    series: Vec<OldSeries>,
}

fn new_series() -> wire::Series {
    wire::Series {
        id: 4,
        title: "Lumo Vante".into(),
        episodes_on_disk: 2,
        added_at: 10,
        latest_activity_at: 20,
        episodes: vec![
            wire::Episode {
                key: "1".into(),
                code: "E01".into(),
                number: 1.0,
                watched: true,
                resume: Some([30.0, 1400.0]),
                ..wire::Episode::default()
            },
            wire::Episode {
                key: "2".into(),
                code: "E02".into(),
                number: 2.0,
                ..wire::Episode::default()
            },
        ],
        resume: Some(wire::Resume {
            key: "2".into(),
            position: 61.0,
            duration: 1420.0,
            at: 19,
        }),
        last_watched_at: Some(19),
        downloaded_at: Some(18),
        genres: vec!["Drama".into()],
        score: Some(7.9),
        my_score: Some(8.0),
        ..wire::Series::default()
    }
}

#[test]
fn an_old_client_reads_a_new_hosts_snapshot() {
    let snapshot = wire::Snapshot {
        api: wire::API_VERSION,
        host: "desk".into(),
        series: vec![new_series(), wire::Series::default()],
        ..wire::Snapshot::default()
    };
    let json = serde_json::to_vec(&snapshot).unwrap();
    let old: OldSnapshot = serde_json::from_slice(&json).unwrap();
    assert_eq!(old.series.len(), 2);
    assert_eq!(old.series[0].episodes[1].code, "E02");
    assert!(old.series[1].episodes.is_empty() && old.series[1].status.is_none());
}

#[test]
fn a_new_client_reads_an_old_hosts_snapshot() {
    let old = include_str!("../fixtures/snapshot.json");
    let snapshot: wire::Snapshot = serde_json::from_str(old).unwrap();
    assert!(!snapshot.series.is_empty());
    for s in &snapshot.series {
        assert!(s.resume.is_none() && s.genres.is_empty() && s.score.is_none());
        assert!(s.downloaded_at.is_none());
        assert!(s.episodes.iter().all(|e| e.resume.is_none()));
    }
    // Read back the way it came, nothing is lost.
    let again: wire::Snapshot =
        serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
    assert_eq!(again, snapshot);
}

#[test]
fn a_change_list_puts_back_what_it_left_out() {
    let mut s = new_series();
    for e in &mut s.episodes {
        wire::trim_episode(e);
    }
    let library = wire::Library {
        rev: "a.1".into(),
        series: vec![s],
        ..wire::Library::default()
    };
    let mut back: wire::Library =
        serde_json::from_slice(&serde_json::to_vec(&library).unwrap()).unwrap();
    for e in back.series.iter_mut().flat_map(|s| s.episodes.iter_mut()) {
        wire::fill_episode(e);
    }
    assert_eq!(back.series[0], new_series());
}
