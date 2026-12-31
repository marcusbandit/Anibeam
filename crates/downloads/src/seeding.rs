//! Nothing seeds unless the person asks for it (#2286).
//!
//! qBittorrent seeds a finished torrent for ever unless it is told a limit, so every torrent
//! and every subscription rule handed to it says how it shares (`Share`): not at all, or, for
//! a source the person turned seeding on for (`repos::set_seeds`), on. The limit sits in the
//! client, so it holds while Anibeam is closed. Anibeam's own client is told the same for any
//! torrent with no limit of its own, which stops the ones added before this. A client of the
//! person's own keeps its settings, and the torrents they put in it are never touched.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use anibeam_contract::{CoreError, Torrent};
use anibeam_releases::endpoints::source_of;
use anibeam_releases::repos;

use crate::Downloads;
use crate::qbt::QbtClient;

/// What qBittorrent calls its own limit, and no limit at all.
const GLOBAL: i64 = -2;
const NONE: i64 = -1;

/// How a torrent shares once it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// It stops the moment it is done.
    Never,
    /// It seeds until the client's own limits say otherwise.
    Client,
    /// It seeds with no limit: the person asked for this one, or the client's own limit would
    /// stop it at once.
    Always,
}

impl Share {
    /// Ratio, every other limit, whether one of them is enough, and what happens then. Any one
    /// is, for a torrent that is to stop: a client set to wait for all of them would seed on
    /// until its own time limit.
    fn limits(self) -> (i64, i64, &'static str, &'static str) {
        match self {
            Share::Never => (0, GLOBAL, "MatchAny", "Stop"),
            Share::Client => (GLOBAL, GLOBAL, "Default", "Default"),
            Share::Always => (NONE, NONE, "Default", "Default"),
        }
    }

    /// The fields of `torrents/setShareLimits`. Each version refuses a call that lacks one it
    /// knows, and leaves one it does not know alone: 5.2 wants the action, 5.3 the mode, and
    /// the one after it the seed count.
    pub fn set_fields(self) -> Vec<(String, String)> {
        let (ratio, other, mode, action) = self.limits();
        [
            ("ratioLimit", ratio.to_string()),
            ("seedingTimeLimit", other.to_string()),
            ("inactiveSeedingTimeLimit", other.to_string()),
            ("minSeedCountLimit", other.to_string()),
            ("shareLimitsMode", mode.to_string()),
            ("shareLimitAction", action.to_string()),
        ]
        .map(|(k, v)| (k.to_string(), v))
        .to_vec()
    }

    /// The fields of `torrents/add`: none where the client's own limits are to hold.
    pub fn add_fields(self) -> Vec<(String, String)> {
        match self {
            Share::Client => Vec::new(),
            _ => self.set_fields(),
        }
    }

    /// The same in a rule's `torrentParams`, which qBittorrent 4.6 and later read.
    pub fn write_params(self, params: &mut Map<String, Value>) {
        let (ratio, other, mode, action) = self.limits();
        for (key, value) in [
            ("ratio_limit", json!(ratio)),
            ("seeding_time_limit", json!(other)),
            ("inactive_seeding_time_limit", json!(other)),
            ("min_seed_count_limit", json!(other)),
            ("share_limits_mode", json!(mode)),
            ("share_limit_action", json!(action)),
        ] {
            params.insert(key.to_string(), value);
        }
    }
}

/// Whether the client has the torrent stopped. Version 4 says paused.
pub fn is_stopped(state: &str) -> bool {
    state.starts_with("stopped") || state.starts_with("paused")
}

/// Whether a torrent that now has more files to fetch has to be started for it: one that was
/// done has stopped, or will before it is asked. One the person stopped halfway stays stopped,
/// and a forced one runs whatever its limits say.
pub fn to_wake(t: &Torrent) -> bool {
    !(is_stopped(&t.state) && t.progress < 1.0) && !t.state.starts_with("forced")
}

/// Whether a start would only seed: it is all there, and nothing is wrong with it.
pub fn only_seeds(t: &Torrent) -> bool {
    t.progress >= 1.0 && t.state != "error" && t.state != "missingFiles"
}

/// The rule as it should be for a source that seeds or does not. None when it is so already,
/// when the client is too old to keep limits in a rule, or when someone gave the rule a limit
/// of its own in qBittorrent.
fn settled(def: &Value, seeds: bool, share: Share) -> Option<Value> {
    let ratio = def["torrentParams"]
        .as_object()?
        .get("ratio_limit")
        .and_then(Value::as_f64)
        .unwrap_or(GLOBAL as f64);
    let differs = if seeds {
        ratio == 0.0
    } else {
        ratio < 0.0 && share == Share::Never
    };
    if !differs {
        return None;
    }
    let mut out = def.clone();
    share.write_params(out["torrentParams"].as_object_mut()?);
    Some(out)
}

/// Has every subscription on one of the installed sources seed or not as that source is set.
/// A rule on any other feed is the person's own and stays as it is.
pub async fn settle_rules(downloads: &Arc<Downloads>, qbt: &QbtClient) -> Result<(), CoreError> {
    // Before the switches are read, so of two flips the last one is written last
    let _one = downloads.rules.lock().await;
    // Filling in a source's address reads the secret store
    let services = downloads.services.clone();
    let (sources, seeding) = tokio::task::spawn_blocking(move || {
        let sources: Vec<_> = repos::fillers(&services)
            .into_iter()
            .map(|r| r.endpoint)
            .collect();
        (sources, repos::seeding(&services))
    })
    .await
    .map_err(|e| CoreError::internal(e.to_string()))?;
    if sources.is_empty() {
        return Ok(());
    }
    let rules = qbt.rules().await?;
    for (name, def) in rules.as_object().into_iter().flatten() {
        let feed = def["affectedFeeds"][0].as_str().unwrap_or("");
        let Some(source) = source_of(&sources, feed, None) else {
            continue;
        };
        let seeds = seeding.contains(&source.name);
        if let Some(def) = settled(def, seeds, qbt.share(seeds).await?) {
            qbt.set_rule(name, &def).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qbt::tests_torrent;

    fn at(state: &str, progress: f64) -> Torrent {
        Torrent {
            state: state.into(),
            progress,
            ..tests_torrent()
        }
    }

    #[test]
    fn a_batch_that_finished_wakes_and_one_the_person_stopped_does_not() {
        for (state, progress, wakes) in [
            ("stoppedUP", 1.0, true),
            ("pausedUP", 1.0, true),
            ("stalledUP", 1.0, true),
            ("downloading", 0.99, true),
            ("stoppedDL", 0.4, false),
            ("pausedDL", 0.4, false),
            ("forcedDL", 0.4, false),
        ] {
            assert_eq!(to_wake(&at(state, progress)), wakes, "{state}");
        }
    }

    #[test]
    fn starting_one_that_is_all_there_would_only_seed_it() {
        assert!(only_seeds(&at("stoppedUP", 1.0)));
        assert!(!only_seeds(&at("stoppedDL", 0.4)));
        assert!(!only_seeds(&at("missingFiles", 1.0)));
    }

    #[test]
    fn a_rule_follows_its_source_and_keeps_a_limit_someone_gave_it() {
        let rule = |ratio: f64| json!({"savePath": "/tv", "torrentParams": {"ratio_limit": ratio, "tags": ["TV"]}});
        let off = |ratio| settled(&rule(ratio), false, Share::Never);
        let out = off(-2.0).expect("a rule from before says so now");
        assert_eq!(out["torrentParams"]["ratio_limit"], 0);
        assert_eq!(out["torrentParams"]["share_limit_action"], "Stop");
        assert_eq!(out["torrentParams"]["tags"], json!(["TV"]));
        assert!(off(-1.0).is_some(), "seeding was turned off again");
        assert!(off(0.0).is_none());
        assert!(off(1.5).is_none(), "the person's own limit");
        let on = |ratio, share| settled(&rule(ratio), true, share);
        assert_eq!(
            on(0.0, Share::Always).unwrap()["torrentParams"]["ratio_limit"],
            -1
        );
        assert_eq!(
            on(0.0, Share::Client).unwrap()["torrentParams"]["ratio_limit"],
            -2
        );
        assert!(on(-2.0, Share::Client).is_none());
        // Too old to keep limits in a rule, and one that removes torrents at a limit
        assert!(settled(&json!({"savePath": "/tv"}), false, Share::Never).is_none());
        assert!(settled(&rule(-2.0), false, Share::Client).is_none());
    }
}
