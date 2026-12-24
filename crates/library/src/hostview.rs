//! The library as the tailnet host serves it (`host`): each series reduced to
//! the wire record the phone app reads. Built off the same `Snapshot` the
//! cards are, so the phone and the desktop page can never disagree about
//! what is on disk, what is watched or when the next episode airs.

use std::collections::{HashMap, HashSet};

use anibeam_host_api as wire;

use crate::classifier::format_number;
use crate::detail::{episode_versions, version_key};
use crate::snapshot::{FileRow, SeriesRow, Snapshot};
use anibeam_contract::*;
use anibeam_foundation::time;

/// How many future airings one series carries. A long-running show has
/// hundreds scheduled; a phone counting down needs the next few months.
pub(crate) const UPCOMING_CAP: usize = 26;

/// One series on the wire, and the poster file behind its `poster` tag.
pub struct HostSeries {
    pub series: wire::Series,
    /// The local file the card's poster is. `host` stats it for the tag and
    /// serves it; nothing about it reaches the wire but the tag.
    pub poster_path: Option<String>,
}

impl Snapshot {
    /// Every series that is in the library and not hidden, in id order.
    /// A missing series (its folder is gone) is out: nothing on disk to
    /// show for it.
    pub fn host_series(&self) -> Vec<HostSeries> {
        // Each series' newest resume point, found in one pass. A tie goes to the larger key,
        // so the pick is the same whatever order the map walks in.
        let mut left: HashMap<u64, (&str, i64)> = HashMap::new();
        for ((id, key), at) in &self.resume_at {
            let newer = left
                .get(id)
                .is_none_or(|(k, was)| (*at, key.as_str()) > (*was, *k));
            if newer && self.resume.contains_key(&(*id, key.clone())) {
                left.insert(*id, (key.as_str(), *at));
            }
        }
        self.series
            .iter()
            .filter(|row| !row.hidden && !row.missing)
            .map(|row| self.host_row(row, left.get(&row.id).copied()))
            .collect()
    }

    fn host_row(&self, row: &SeriesRow, left: Option<(&str, i64)>) -> HostSeries {
        let now = time::to_secs(self.now);
        let card = self.card_of(row);
        let m = card.match_info.as_ref();
        let upcoming = self.upcoming(row, now);
        let completed = self.done_keys(row);
        let files = self.episodes_on_disk(row.id);
        let versions = episode_versions(&files);
        let episodes = files
            .into_iter()
            .map(|f| {
                let mut e = self.host_episode(row, f, &completed, card.watched);
                e.versions = versions
                    .get(&version_key(f))
                    .map(|list| list.iter().map(wire_version).collect())
                    .unwrap_or_default();
                e
            })
            .collect();
        let series = wire::Series {
            id: row.id,
            kind: match row.kind {
                SeriesKind::Show => wire::Kind::Show,
                SeriesKind::Movie => wire::Kind::Movie,
            },
            title: card.title.clone(),
            titles: wire::Titles {
                romaji: card.titles.romaji.clone(),
                english: card.titles.english.clone(),
                native: card.titles.native.clone(),
            },
            status: card.status.map(|s| wire_status(s).to_string()),
            format: card.format.clone(),
            year: card.year,
            season: card.season.clone(),
            anilist_id: m.and_then(|m| m.anilist_id),
            mal_id: m.and_then(|m| m.mal_id),
            tvmaze_id: m.and_then(|m| m.tvmaze_id),
            total_episodes: card.total_episodes,
            episodes_on_disk: card.episodes_on_disk,
            progress: card.watched,
            next_airing: upcoming.first().cloned(),
            upcoming,
            poster: None,
            episodes,
            added_at: row.added_at,
            latest_activity_at: time::to_secs(card.latest_activity_at),
            resume: left.and_then(|(key, at)| {
                let (position, duration) = self.resume.get(&(row.id, key.to_string()))?;
                Some(wire::Resume {
                    key: key.to_string(),
                    position: *position,
                    duration: *duration,
                    at,
                })
            }),
            last_watched_at: card.last_viewed_at.map(time::to_secs),
            downloaded_at: card.downloaded_at.map(time::to_secs),
            genres: card.genres.clone(),
            score: card.community_score,
            my_score: card.my_score,
        };
        HostSeries {
            series,
            poster_path: row.poster_path.clone(),
        }
    }

    /// Every episode still to air, soonest first, capped. An AniList match
    /// has one schedule; a TVmaze match has a schedule per season, and an
    /// announced next season counts, the same as it does for the card's
    /// `next_airing`, so `upcoming[0]` is that card's next airing.
    fn upcoming(&self, row: &SeriesRow, now: i64) -> Vec<wire::Airing> {
        let mut out: Vec<wire::Airing> = if row.seasoned() {
            self.tv_seasons_of(row)
                .flat_map(|(season, eps)| eps.iter().map(move |a| (Some(season), a)))
                .filter_map(|(season, a)| {
                    a.aired_at.filter(|at| *at > now).map(|at| wire::Airing {
                        episode: a.number,
                        season,
                        at,
                    })
                })
                .collect()
        } else {
            self.airing_of(row)
                .iter()
                .filter_map(|a| {
                    a.aired_at.filter(|at| *at > now).map(|at| wire::Airing {
                        episode: a.number,
                        season: None,
                        at,
                    })
                })
                .collect()
        };
        out.sort_by_key(|a| a.at);
        out.truncate(UPCOMING_CAP);
        out
    }

    /// One file on disk. `watched` is the series page's rule: a completed
    /// view of the episode, or the tracker's progress reaching its number.
    fn host_episode(
        &self,
        row: &SeriesRow,
        f: &FileRow,
        completed: &HashSet<&str>,
        tracked: Option<u32>,
    ) -> wire::Episode {
        let air = self.episode_airing(row, f);
        // An empty key would be left off the wire, and a client older than #1919 refuses
        // a snapshot with an episode that has none
        let key = if f.episode_key.is_empty() {
            wire::episode_names(f.season, f.number).0
        } else {
            f.episode_key.clone()
        };
        wire::Episode {
            key,
            number: f.number,
            season: f.season,
            code: episode_code(f.season, f.number),
            file: Some(f.id),
            title: air.and_then(|a| a.title.clone()),
            watched: completed.contains(f.episode_key.as_str())
                || tracked.is_some_and(|w| f.number <= f64::from(w)),
            aired_at: air.and_then(|a| a.aired_at),
            versions: Vec::new(),
            resume: self
                .resume
                .get(&(row.id, f.episode_key.clone()))
                .map(|(position, duration)| [*position, *duration]),
        }
    }
}

/// One version as the wire carries it.
fn wire_version(v: &EpisodeVersion) -> wire::EpisodeVersion {
    wire::EpisodeVersion {
        file: v.file,
        label: v.label.clone(),
    }
}

/// `E07` without a season, `S02E01` with one, a half episode as `E07.5`.
fn episode_code(season: Option<u32>, number: f64) -> String {
    let n = if number.fract() == 0.0 {
        format!("{:02}", number as i64)
    } else {
        format_number(number)
    };
    match season {
        Some(s) => format!("S{s:02}E{n}"),
        None => format!("E{n}"),
    }
}

/// The status as the host contract spells it. Named here, not taken from
/// the enum's Debug, so renaming a variant cannot change the wire.
fn wire_status(s: anibeam_contract::AiringStatus) -> &'static str {
    use anibeam_contract::AiringStatus as A;
    match s {
        A::Releasing => "Releasing",
        A::Finished => "Finished",
        A::NotYetReleased => "NotYetReleased",
        A::Cancelled => "Cancelled",
        A::Hiatus => "Hiatus",
    }
}
