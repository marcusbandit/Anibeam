//! The library by change (#1919), for a client that keeps the last one it read.
//!
//! [`LIBRARY`] answers [`Library`]: the whole library the first time, and after that only
//! the series that changed since the [`Library::rev`] the client names, and the ids of the
//! ones that went. An unchanged library is a few dozen bytes. Asked with `wait`, the host
//! holds an unchanged answer until something changes or the wait is over, so a client that
//! asks again as each answer lands hears of a change within a second or two and sends
//! nothing while nothing happens.
//!
//! The body is JSON, gzipped once it is more than a few hundred bytes: a client tells the
//! two apart by gzip's first two bytes ([`is_gzip`]). The type says `application/gzip`
//! rather than `Content-Encoding: gzip`, so no HTTP client unpacks it on the way.
//!
//! In the series it sends, an episode's [`crate::Episode::key`] and
//! [`crate::Episode::code`] are left empty where they follow from its season and number;
//! [`fill_episode`] puts them back. Everything else is as [`crate::SNAPSHOT`] has it.

use serde::{Deserialize, Serialize};

use crate::{Episode, Series};

/// `GET`: [`Library`], with [`FEATURE_LIBRARY`]. See [`library_query`].
pub const LIBRARY: &str = "/api/v1/library";
/// In [`crate::Hello::features`] when the host answers [`LIBRARY`]. An older host has
/// only the snapshot.
pub const FEATURE_LIBRARY: &str = "library-v1";
/// The longest a host holds an unchanged answer, in seconds.
pub const LIBRARY_WAIT_MAX: u32 = 60;
/// What a gzipped [`LIBRARY`] answer says it is.
pub const LIBRARY_GZIP: &str = "application/gzip";

/// The [`LIBRARY`] request for what changed since `since` (the last answer's
/// [`Library::rev`], or None for the whole library), held for up to `wait` seconds while
/// nothing does.
pub fn library_query(since: Option<&str>, wait: u32) -> String {
    let mut path = LIBRARY.to_string();
    let mut sep = '?';
    if let Some(rev) = since.filter(|r| is_rev(r)) {
        path.push_str(&format!("{sep}since={rev}"));
        sep = '&';
    }
    if wait > 0 {
        path.push_str(&format!("{sep}wait={}", wait.min(LIBRARY_WAIT_MAX)));
    }
    path
}

/// Whether text can be a [`Library::rev`]: letters, digits and dots, and short.
pub fn is_rev(rev: &str) -> bool {
    !rev.is_empty()
        && rev.len() <= 40
        && rev.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
}

/// `GET` [`LIBRARY`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// What to name as `since` next time. Opaque to the client.
    pub rev: String,
    /// Set when [`Library::series`] is the whole library: what the client had goes. The
    /// first answer, and one to a `since` the host no longer knows (it restarted, or the
    /// client is too far behind).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full: bool,
    /// The series new or changed since `since`, whole; every series when `full`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<Series>,
    /// The ids of the series gone since `since`. Empty when `full`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<u64>,
    /// The machine's name, with a `full` answer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub host: String,
    /// The Anibeam version, with a `full` answer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
}

/// gzip's first two bytes.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Whether a [`LIBRARY`] body is gzipped, by its first bytes.
pub fn is_gzip(body: &[u8]) -> bool {
    body.starts_with(&GZIP_MAGIC)
}

/// The episode's key and code as the host makes them from its season and number:
/// `"7"` and `"E07"`, `"S02E01"` for both past a first season, a half episode `"7.5"`.
pub fn episode_names(season: Option<u32>, number: f64) -> (String, String) {
    let n = if number.fract() == 0.0 && number >= 0.0 {
        format!("{:02}", number as u64)
    } else {
        // The shortest text that reads back as the number.
        format!("{number}")
    };
    match season {
        Some(s) if s > 1 => {
            let code = format!("S{s:02}E{n}");
            (code.clone(), code)
        }
        Some(s) => (key_number(number), format!("S{s:02}E{n}")),
        None => (key_number(number), format!("E{n}")),
    }
}

fn key_number(number: f64) -> String {
    if number.fract() == 0.0 && number >= 0.0 {
        format!("{}", number as u64)
    } else {
        format!("{number}")
    }
}

/// Leaves out an episode's key and code where [`fill_episode`] makes them back the same.
pub fn trim_episode(e: &mut Episode) {
    let (key, code) = episode_names(e.season, e.number);
    if e.key == key {
        e.key.clear();
    }
    if e.code == code {
        e.code.clear();
    }
}

/// Puts back what [`trim_episode`] left out.
pub fn fill_episode(e: &mut Episode) {
    if e.key.is_empty() || e.code.is_empty() {
        let (key, code) = episode_names(e.season, e.number);
        if e.key.is_empty() {
            e.key = key;
        }
        if e.code.is_empty() {
            e.code = code;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_names_only_what_it_asks() {
        assert_eq!(library_query(None, 0), "/api/v1/library");
        assert_eq!(library_query(Some("ab.3"), 0), "/api/v1/library?since=ab.3");
        assert_eq!(
            library_query(Some("ab.3"), 999),
            "/api/v1/library?since=ab.3&wait=60"
        );
        assert_eq!(library_query(Some("a b"), 5), "/api/v1/library?wait=5");
        assert!(!is_rev("") && !is_rev("../x") && is_rev("0f.12"));
    }

    #[test]
    fn a_trimmed_episode_fills_back_the_same() {
        for (season, number, key, code) in [
            (None, 7.0, "7", "E07"),
            (None, 7.5, "7.5", "E7.5"),
            (Some(1), 3.0, "3", "S01E03"),
            (Some(2), 1.0, "S02E01", "S02E01"),
            (None, 120.0, "120", "E120"),
        ] {
            let mut e = Episode {
                key: key.into(),
                code: code.into(),
                number,
                season,
                ..Episode::default()
            };
            trim_episode(&mut e);
            assert!(e.key.is_empty() && e.code.is_empty(), "{key} {code}");
            fill_episode(&mut e);
            assert_eq!((e.key.as_str(), e.code.as_str()), (key, code));
        }
        // What does not follow stays.
        let mut e = Episode {
            key: "special".into(),
            code: "SP1".into(),
            number: 0.0,
            ..Episode::default()
        };
        trim_episode(&mut e);
        assert_eq!((e.key.as_str(), e.code.as_str()), ("special", "SP1"));
    }

    #[test]
    fn an_old_client_reads_an_answer_with_nothing_changed() {
        let none = Library {
            rev: "a.1".into(),
            ..Library::default()
        };
        let text = serde_json::to_string(&none).unwrap();
        assert_eq!(text, r#"{"rev":"a.1"}"#);
        let back: Library = serde_json::from_str(&text).unwrap();
        assert_eq!(back, none);
    }
}
