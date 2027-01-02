//! The computers a shell names for this core to read (#1919), and the way it reaches them.
//!
//! A desktop finds the other Anibeams on its tailnet itself (`libraries::discover`). A phone
//! cannot list tailnet devices, and on the home network it signs every request with the key
//! it paired with. So the computers a person saved are named ([`Computer`]) and reached
//! through the host client ([`Reach`], `computers::Through`): the one the phone app has
//! always used, with its pairing, its pinned keys and its tickets. The core keeps the rest:
//! what each computer holds, laid over the cards, and how each read went ([`Seen`]).

use anibeam_contract::CoreError;
use anibeam_host_api as wire;
use serde::{Deserialize, Serialize};

/// One computer to read, as the shell saved it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Computer {
    /// Where it answers: `desk:8790`, `198.51.100.7:8790`, or a base URL.
    pub address: String,
    /// The key it showed when this device paired with it, in hex; empty when unpaired, as
    /// a computer on the tailnet needs no pairing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

impl Computer {
    /// `http://<address>`: the base every path goes after, and the name this core numbers it
    /// by. An address that already says `http://` keeps it.
    pub fn base(&self) -> String {
        let address = self.address.trim().trim_end_matches('/');
        if address
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        {
            format!("http://{}", &address[7..])
        } else {
            format!("http://{address}")
        }
    }

    /// The id its library goes by: its key once paired, which no address change moves, and
    /// its address until then.
    pub fn id(&self) -> String {
        if self.key.is_empty() {
            self.base()
        } else {
            self.key.to_ascii_lowercase()
        }
    }
}

/// How the core reaches a computer the shell named. Every method blocks, and is called off
/// the runtime's own threads. `base` is [`Computer::base`].
pub trait Reach: Send + Sync {
    /// Who answers there, checked as the shell checks it: the key it paired with, a full
    /// answer and not the one a device that is not paired gets. A computer that answers
    /// only as far as pairing is [`needs_pairing`].
    fn hello(&self, base: &str) -> Result<wire::Hello, CoreError>;
    /// The body of a `GET` that answered 200, of up to a megabyte.
    fn get(&self, base: &str, path: &str) -> Result<Vec<u8>, CoreError>;
    /// A series' poster, which may be several megabytes; scaled to `width` pixels across
    /// ([`wire::poster_sized_path`]) where it is not 0 and the computer can.
    fn poster(&self, base: &str, series: u64, width: u32) -> Result<Vec<u8>, CoreError>;
    /// A picture a show's page names, by its [`wire::picture_name`], which may be several
    /// megabytes.
    fn picture(&self, base: &str, name: &str) -> Result<Vec<u8>, CoreError> {
        self.get(base, &wire::picture_path(name))
    }
    /// The whole snapshot, which may be many megabytes.
    fn snapshot(&self, base: &str) -> Result<wire::Snapshot, CoreError>;
    /// A `POST` of JSON, and the status and body that came back, whatever the status.
    fn post(&self, base: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), CoreError>;
    /// Where a player finds `file`'s routes: the base with the name looked up, and a ticket
    /// on the end where the computer asks for one. [`wire::file_path`] goes after it.
    fn play_base(&self, base: &str, file: u64) -> Result<String, CoreError>;
    /// Holds the computer at `base` to the key it paired with, or lets it go (`None`). A way
    /// that checks no keys does nothing.
    fn pin(&self, base: &str, key: Option<&str>) {
        let _ = (base, key);
    }
    /// Asks the computer at `base` to pair with this device, as `name`, and comes back once
    /// the code is on both screens. The way keeps the pairing for [`Reach::pair_answer`]; a
    /// pairing under way before this one is dropped.
    fn pair_start(&self, base: &str, name: &str) -> Result<PairOffer, CoreError> {
        let _ = (base, name);
        Err(CoreError::Unsupported {
            what: "pairing".into(),
        })
    }
    /// This device's answer to the pairing under way with `base`: true once both sides
    /// trusted. Trusting waits for the person at the computer.
    fn pair_answer(&self, base: &str, trust: bool) -> Result<bool, CoreError> {
        let _ = (base, trust);
        Err(CoreError::Unsupported {
            what: "pairing".into(),
        })
    }
}

/// What a pairing shows on both screens, and the key the computer showed with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairOffer {
    /// "123 456".
    pub code: String,
    /// The computer's name.
    pub host: String,
    /// Seconds the computer waits for both answers.
    pub lasts: u64,
    /// The computer's key in hex, kept once both sides trusted.
    pub host_key: String,
}

/// The error a [`Reach`] says a computer wants this device paired first with.
pub fn needs_pairing(why: impl Into<String>) -> CoreError {
    CoreError::service("host", PAIR_FIRST, why)
}

/// The code of [`needs_pairing`].
pub const PAIR_FIRST: &str = "pair-first";

/// How the last read of one computer went, for a page that lists them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub address: String,
    /// Paired: the shell keeps a key for it.
    pub paired: bool,
    /// Its name, from its last hello that answered; empty until one did.
    pub name: String,
    /// Its Anibeam version, from the same hello.
    pub version: String,
    /// Whether the last read reached it.
    pub online: bool,
    /// Whether it answers this device only once paired.
    pub pair_first: bool,
    /// When it was last asked, answered or not, and when it last answered: Unix seconds, 0
    /// for never.
    pub checked_at: i64,
    pub answered_at: i64,
    /// What it holds, as last read.
    pub series: u32,
    pub episodes: u32,
    /// Why the last read did not reach it, in words to show.
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_computer_is_named_by_its_key_once_paired() {
        let c = |address: &str, key: &str| Computer {
            address: address.into(),
            key: key.into(),
        };
        assert_eq!(c("desk:8790", "").base(), "http://desk:8790");
        assert_eq!(c("HTTP://desk:8790/", "").base(), "http://desk:8790");
        assert_eq!(c("[fd7a::1]:8790", "").base(), "http://[fd7a::1]:8790");
        assert_eq!(c("desk:8790", "").id(), "http://desk:8790");
        assert_eq!(c("desk:8790", "AB12").id(), "ab12");
    }
}
