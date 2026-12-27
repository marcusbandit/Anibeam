//! Your computers: the ones this phone reads, how the last read of each went, and pairing
//! with one. The list reads again on `HostsRead`, which every read of them ends with.

use anibeam_core::host::reach::Seen;
use anibeam_core::{Core, CoreError};
use serde::{Deserialize, Serialize};

use crate::hosts::{self, Code};

#[derive(Debug, Serialize)]
pub struct Computers {
    computers: Vec<Row>,
}

/// One computer, as its row shows it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    address: String,
    /// Its own name, once it answered.
    #[serde(skip_serializing_if = "String::is_empty")]
    name: String,
    state: State,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    paired: bool,
    /// When it was last asked, and when it last answered; absent for never.
    #[serde(skip_serializing_if = "is_zero")]
    checked: i64,
    #[serde(skip_serializing_if = "is_zero")]
    answered: i64,
    #[serde(skip_serializing_if = "is_zero")]
    series: i64,
    #[serde(skip_serializing_if = "is_zero")]
    episodes: i64,
    /// Why the last read did not reach it.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Not asked yet.
    Unread,
    Online,
    Offline,
    /// It answers this phone once paired.
    Pair,
}

impl From<Seen> for Row {
    fn from(s: Seen) -> Row {
        let state = match (s.checked_at, s.online, s.pair_first) {
            (0, _, _) => State::Unread,
            (_, true, _) => State::Online,
            (_, _, true) => State::Pair,
            _ => State::Offline,
        };
        Row {
            address: s.address,
            name: s.name,
            state,
            paired: s.paired,
            checked: s.checked_at,
            answered: s.answered_at,
            series: i64::from(s.series),
            episodes: i64::from(s.episodes),
            error: s.error.filter(|_| state != State::Online),
        }
    }
}

pub fn read(core: &Core) -> Computers {
    Computers {
        computers: core.host_computers().into_iter().map(Row::from).collect(),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Address {
    address: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PairAsk {
    address: String,
    /// What the computer shows this phone as: the page sends the model, `Build.MODEL`.
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TrustAsk {
    trust: bool,
}

#[derive(Debug, Serialize)]
pub struct Paired {
    paired: bool,
}

/// Saves a computer, then reads the list.
pub fn add(core: &Core, ask: Address) -> Result<Computers, CoreError> {
    hosts::add(core, &ask.address)?;
    Ok(read(core))
}

pub fn forget(core: &Core, ask: Address) -> Result<Computers, CoreError> {
    hosts::forget(core, &ask.address)?;
    Ok(read(core))
}

pub fn try_now(core: &Core) -> Computers {
    hosts::try_now(core);
    read(core)
}

pub fn pair(core: &Core, ask: PairAsk) -> Result<Code, CoreError> {
    // The platform's name, as the Slint app falls back to, when the page sends no model
    let name = if ask.name.trim().is_empty() {
        "Android" // i18n: none
    } else {
        ask.name.trim()
    };
    hosts::pair(core, &ask.address, name)
}

/// Blocks until the computer answers too, up to two and a half minutes.
pub fn trust(core: &Core, ask: TrustAsk) -> Result<Paired, CoreError> {
    Ok(Paired {
        paired: hosts::trust(core, ask.trust)?,
    })
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Awake {
    awake: bool,
}

/// The app came to the front or left it: while in front, a change on a computer shows within
/// a couple of seconds; behind, nothing is asked.
pub fn awake(core: &Core, ask: Awake) -> Awake {
    core.set_host_following(ask.awake);
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_says_what_the_last_read_found() {
        let seen = |checked_at, online, pair_first| Seen {
            address: "desk:8790".into(),
            checked_at,
            online,
            pair_first,
            error: Some("no".into()),
            ..Seen::default()
        };
        assert_eq!(Row::from(seen(0, false, false)).state, State::Unread);
        let on = Row::from(seen(5, true, false));
        assert_eq!((on.state, on.error), (State::Online, None));
        assert_eq!(Row::from(seen(5, false, true)).state, State::Pair);
        assert_eq!(Row::from(seen(5, false, false)).state, State::Offline);
        let json = serde_json::to_string(&Row::from(seen(0, false, false))).unwrap();
        assert_eq!(
            json,
            r#"{"address":"desk:8790","state":"unread","error":"no"}"#
        );
    }
}
