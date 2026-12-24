//! What the asking device's person watched on the host (#1919), for a phone whose Stats
//! counts the computers it reads too.
//!
//! [`WATCH_LOG`] answers [`WatchLog`]: every finish of an episode the player reached on
//! the host itself, for the person the asking device belongs to ([`crate::Hello::profile`]),
//! and for each series those finishes name what Stats adds up: its length, genres, studio,
//! season and score. A finish that came to the host from somewhere else (another
//! computer's history merged in, an episode a phone sent over, an export read in) is left
//! out, and so is progress set by hand: the device it was watched on counts it, so no
//! finish is counted twice. Hidden and missing series are in it too, as Stats on the host
//! counts them.
//!
//! The body is JSON, gzipped once it is more than a few hundred bytes, as [`crate::LIBRARY`]
//! sends it: a client tells the two apart by gzip's first two bytes ([`crate::is_gzip`]).

use serde::{Deserialize, Serialize};

use crate::{Kind, Titles};

/// `GET`: [`WatchLog`], with [`FEATURE_WATCH_LOG`].
pub const WATCH_LOG: &str = "/api/v1/watch-log";
/// In [`crate::Hello::features`] when the host answers [`WATCH_LOG`].
pub const FEATURE_WATCH_LOG: &str = "watch-log-v1";

/// `GET` [`WATCH_LOG`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WatchLog {
    /// The machine's name.
    #[serde(default)]
    pub host: String,
    /// Every series with a finish in the log, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<Watched>,
}

/// One series of a [`WatchLog`], and its finishes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Watched {
    /// The host's id for it, as [`crate::Series::id`].
    pub id: u64,
    pub kind: Kind,
    /// In the language the host's user picked, or the folder's name without a match.
    pub title: String,
    #[serde(default, skip_serializing_if = "Titles::is_empty")]
    pub titles: Titles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mal_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tvmaze_id: Option<u64>,
    /// As the match names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio: Option<String>,
    /// The season's word as the match has it, `WINTER` to `FALL`, and its year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    /// One episode's length in minutes, when the match says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// As the match names it: AniList's `FINISHED`, `RELEASING` and the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// How many episodes the match says it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_episodes: Option<u32>,
    /// The person's own score, 0 to 10, as their list on the host has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_score: Option<f64>,
    /// Each finish: the episode's key, as [`crate::Episode::key`], and when.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finishes: Vec<(String, i64)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finish_is_a_key_and_a_moment_and_the_rest_may_be_absent() {
        let log = WatchLog {
            host: "desk".into(),
            series: vec![Watched {
                id: 3,
                title: "Paper Comet".into(),
                anilist_id: Some(101),
                finishes: vec![("1".into(), 1_700_000_000)],
                ..Watched::default()
            }],
        };
        let text = serde_json::to_string(&log).unwrap();
        assert_eq!(
            text,
            r#"{"host":"desk","series":[{"id":3,"kind":"show","title":"Paper Comet","anilist_id":101,"finishes":[["1",1700000000]]}]}"#
        );
        assert_eq!(serde_json::from_str::<WatchLog>(&text).unwrap(), log);
        let bare: WatchLog = serde_json::from_str(r#"{"from_the_future": 1}"#).unwrap();
        assert!(bare.series.is_empty());
    }
}
