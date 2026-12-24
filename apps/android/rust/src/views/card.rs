//! A series as a tile draws it.

use std::time::{SystemTime, UNIX_EPOCH};

use anibeam_core::{Holder, ListStatus, SeriesCard};
use serde::Serialize;

fn no(b: &bool) -> bool {
    !b
}

fn none(n: &u64) -> bool {
    *n == 0
}

/// Unix seconds; 0 for a time before 1970, which the core uses for "never".
pub fn secs(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub id: u64,
    pub title: String,
    /// The poster's file on this phone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// One state code per episode (`library::cards::cubes`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cubes: String,
    #[serde(skip_serializing_if = "no")]
    pub film: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watched: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u32>,
    /// How many different episodes can be played, wherever they are.
    #[serde(skip_serializing_if = "none")]
    pub have: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<ListStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Next>,
    /// Whether any episode is on this phone, playable with no connection.
    #[serde(skip_serializing_if = "no")]
    pub here: bool,
    /// The computers that hold it, by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
}

/// The next episode to air.
#[derive(Debug, Serialize)]
pub struct Next {
    pub episode: u32,
    pub at: i64,
    /// Guessed from the ones already out.
    #[serde(skip_serializing_if = "no")]
    pub guess: bool,
}

impl From<SeriesCard> for Card {
    fn from(c: SeriesCard) -> Card {
        let on: Vec<String> = c
            .places
            .iter()
            .filter(|p| p.holder == Holder::Host)
            .map(|p| p.device.clone())
            .collect();
        let held = c.places.iter().map(|p| u64::from(p.episodes)).max();
        Card {
            id: c.id,
            here: c.episodes_on_disk > 0
                && (on.is_empty()
                    || c.places
                        .iter()
                        .any(|p| p.holder == Holder::Here && p.episodes > 0)),
            have: held.unwrap_or(0).max(c.distinct_episodes),
            title: c.title,
            poster: c.poster,
            cubes: c.cubes,
            film: c.film,
            watched: c.watched,
            total: c.total_episodes,
            score: c.community_score,
            mine: c.my_score,
            list: c.list_status,
            next: c.next_airing.map(|a| Next {
                episode: a.episode,
                at: secs(a.at),
                guess: a.predicted,
            }),
            on,
        }
    }
}
