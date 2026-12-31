//! How a time in the contract is written. Serde writes a `SystemTime` as
//! `{ secs_since_epoch, nanos_since_epoch }` and refuses one before 1970, and the whole
//! reply fails with it, though an episode can have aired in 1963 and a file can carry any
//! date (#2236). This is the same shape with the seconds signed: a time from 1970 on is
//! written exactly as serde writes it. `nanos_since_epoch` always counts forward from the
//! second, so the two add up on either side of 1970.
//!
//! Every time field takes it: `#[serde(with = "crate::moment")]`, or for an `Option`
//! `#[serde(default, with = "crate::moment::opt")]`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

#[derive(Serialize, Deserialize)]
struct Moment {
    secs_since_epoch: i64,
    nanos_since_epoch: u32,
}

impl From<SystemTime> for Moment {
    fn from(t: SystemTime) -> Moment {
        let whole = |d: Duration| i64::try_from(d.as_secs()).unwrap_or(i64::MAX);
        match t.duration_since(UNIX_EPOCH) {
            Ok(d) => Moment {
                secs_since_epoch: whole(d),
                nanos_since_epoch: d.subsec_nanos(),
            },
            Err(e) => {
                let d = e.duration();
                match d.subsec_nanos() {
                    0 => Moment {
                        secs_since_epoch: -whole(d),
                        nanos_since_epoch: 0,
                    },
                    n => Moment {
                        secs_since_epoch: -whole(d) - 1,
                        nanos_since_epoch: 1_000_000_000 - n,
                    },
                }
            }
        }
    }
}

impl Moment {
    /// None for a time this platform cannot hold; Windows starts at 1601.
    fn time(&self) -> Option<SystemTime> {
        let secs = Duration::from_secs(self.secs_since_epoch.unsigned_abs());
        if self.secs_since_epoch >= 0 {
            UNIX_EPOCH.checked_add(secs)
        } else {
            UNIX_EPOCH.checked_sub(secs)
        }?
        .checked_add(Duration::from_nanos(self.nanos_since_epoch.into()))
    }
}

pub fn serialize<S: Serializer>(t: &SystemTime, s: S) -> Result<S::Ok, S::Error> {
    Moment::from(*t).serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<SystemTime, D::Error> {
    Moment::deserialize(d)?
        .time()
        .ok_or_else(|| D::Error::custom("a time out of range"))
}

pub mod opt {
    use super::*;

    pub fn serialize<S: Serializer>(t: &Option<SystemTime>, s: S) -> Result<S::Ok, S::Error> {
        t.map(Moment::from).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<SystemTime>, D::Error> {
        Option::<Moment>::deserialize(d)?
            .map(|m| {
                m.time()
                    .ok_or_else(|| D::Error::custom("a time out of range"))
            })
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Episode, Reply, SeriesCard};
    use serde_json::{Value, json};

    /// 23 November 1963, midnight UTC.
    const AIRED: i64 = -192_758_400;

    fn at(secs: i64) -> Value {
        json!({ "secs_since_epoch": secs, "nanos_since_epoch": 0 })
    }

    fn time(secs_before: u64) -> SystemTime {
        UNIX_EPOCH - Duration::from_secs(secs_before)
    }

    #[test]
    fn a_time_from_1970_on_is_written_as_serde_writes_it() {
        for t in [
            UNIX_EPOCH,
            UNIX_EPOCH + Duration::new(1_700_000_000, 250_000_000),
        ] {
            let ours = serialize(&t, serde_json::value::Serializer).unwrap();
            assert_eq!(ours, serde_json::to_value(t).unwrap());
            assert_eq!(deserialize(ours).unwrap(), t);
        }
    }

    #[test]
    fn a_time_before_1970_makes_the_round_trip() {
        for (t, secs, nanos) in [
            (time(1), -1, 0),
            (time(1) + Duration::from_millis(750), -1, 750_000_000),
            (time(1) - Duration::from_millis(250), -2, 750_000_000),
            (time(192_758_400), AIRED, 0),
        ] {
            let written = serialize(&t, serde_json::value::Serializer).unwrap();
            assert_eq!(
                written,
                json!({ "secs_since_epoch": secs, "nanos_since_epoch": nanos })
            );
            assert_eq!(deserialize(written).unwrap(), t);
        }
    }

    #[test]
    fn a_card_and_an_episode_from_1963_are_written() {
        let card = json!({
            "id": 1, "kind": "Show", "path": "", "title": "Example Show", "titles": { "folder": "" },
            "genres": [], "hidden": false, "missing": false, "episodes_on_disk": 1,
            "extras_on_disk": 0, "total_is_estimate": false, "watched_state": "Behind",
            "strip": { "watched": 0.0, "aired_unwatched": 1.0, "unknown": 0.0 },
            "distinct_episodes": 1, "episodes_here": [], "latest_activity_at": at(AIRED),
            "added_at": at(AIRED), "downloaded_at": at(AIRED),
        });
        let card: SeriesCard = serde_json::from_value(card).unwrap();
        assert_eq!(card.latest_activity_at, time(192_758_400));
        assert_eq!(card.last_viewed_at, None, "a missing time is none");
        let reply = Reply::Series { series: vec![card] };
        let written = serde_json::to_value(&reply).unwrap();
        let card = &written["Series"]["series"][0];
        assert_eq!(card["latest_activity_at"], at(AIRED));
        assert_eq!(card["downloaded_at"], at(AIRED));
        assert_eq!(serde_json::from_value::<Reply>(written).unwrap(), reply);

        let episode = json!({
            "file": 1, "number": 1.0, "code": "", "path": "", "sidecars": [],
            "stopped_short": false, "watched": false, "next_up": false, "air_date": at(AIRED),
        });
        let episode: Episode = serde_json::from_value(episode).unwrap();
        let written = serde_json::to_value(&episode).unwrap();
        assert_eq!(written["air_date"], at(AIRED));
    }

    /// Serde's own writing compiles as well and fails only on an old date, so a new field
    /// that forgets this module is caught here.
    #[test]
    fn every_time_in_the_contract_is_written_here() {
        for (file, text) in [
            ("calls.rs", include_str!("calls.rs")),
            ("downloads.rs", include_str!("downloads.rs")),
            ("enums.rs", include_str!("enums.rs")),
            ("error.rs", include_str!("error.rs")),
            ("events.rs", include_str!("events.rs")),
            ("records.rs", include_str!("records.rs")),
            ("words.rs", include_str!("words.rs")),
        ] {
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            for (i, line) in lines.iter().enumerate() {
                let want = if line.ends_with(": SystemTime,") {
                    "with = \"crate::moment\")"
                } else if line.contains("SystemTime") && line.ends_with(',') {
                    "with = \"crate::moment::opt\")"
                } else {
                    continue;
                };
                assert!(
                    i > 0 && lines[i - 1].contains(want),
                    "{file}:{}: `{line}` needs #[serde({want}]",
                    i + 1
                );
            }
        }
    }
}
