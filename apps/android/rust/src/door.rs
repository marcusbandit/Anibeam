//! Asks and answers. The first byte of an answer says how it went, the rest is JSON.

use anibeam_core::{Call, Core, CoreError};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{player, views};

/// The first byte of an answer that holds what was asked for.
pub const OK: u8 = 1;
/// The first byte of an answer that holds a [`Refused`].
pub const REFUSED: u8 = 0;

/// Why an ask got no answer: what happened in a person's words, what to do about it, the
/// one fix a button offers, the core's own text for Details, and the core's error for a
/// page that branches on it.
#[derive(Debug, Serialize)]
pub struct Refused {
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub next: String,
    /// `retry`, `settings:<section>`, or empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fix: String,
    pub detail: String,
    pub error: CoreError,
}

/// Answers one ask. Blocks for as long as the core does, so never on the UI thread. A panic
/// answers as an error: it must not unwind into Java.
pub fn ask(core: &Core, name: &str, body: &[u8]) -> Vec<u8> {
    let asked = std::panic::AssertUnwindSafe(|| route(core, name, body));
    let answer = std::panic::catch_unwind(asked)
        .unwrap_or_else(|_| Err(CoreError::internal(format!("{name} panicked"))));
    match answer {
        Ok(bytes) => bytes,
        Err(e) => refuse(e),
    }
}

/// The one table of names. A new screen's read is a line here and a module in `views`.
fn route(core: &Core, name: &str, body: &[u8]) -> Result<Vec<u8>, CoreError> {
    match name {
        "call" => answer(&core.call(read::<Call>(name, body)?)?),
        "player" => answer(&player::ask(core, read(name, body)?)?),
        "room" => answer(&player::room::ask(core, read(name, body)?)),
        "home" => answer(&views::home::read(core, read(name, body)?)?),
        "activity" => answer(&views::activity::read(core, read(name, body)?)?),
        "schedule" => answer(&views::schedule::read(core, read(name, body)?)?),
        "schedule-file" => answer(&views::schedule::file(core, read(name, body)?)?),
        "discover-airing" => answer(&views::discover::airing(core, read(name, body)?)?),
        "discover-recommended" => answer(&views::discover::recommended(core, read(name, body)?)?),
        "discover-search" => answer(&views::discover::search(core, read(name, body)?)?),
        "discover-lists" => answer(&views::discover::lists(core, read(name, body)?)?),
        "discover-next" => answer(&views::discover::next(core, read(name, body)?)?),
        "discover-stats" => answer(&views::discover::stats(core, read(name, body)?)?),
        "library" => answer(&views::library::read(core, read(name, body)?)?),
        "info" => answer(&views::info::read(core, read(name, body)?)?),
        "show" => answer(&views::show::read(core, read(name, body)?)?),
        "show-rows" => answer(&views::show::rows(core, read(name, body)?)?),
        "show-family" => answer(&views::show::family(core, read(name, body)?)?),
        "show-dates" => answer(&views::show::dates::act(core, read(name, body)?)?),
        "listing" => answer(&views::listing::read(core, read(name, body)?)?),
        "hosts" => answer(&views::hosts::read(core)),
        "hosts.add" => answer(&views::hosts::add(core, read(name, body)?)?),
        "hosts.forget" => answer(&views::hosts::forget(core, read(name, body)?)?),
        "hosts.try" => answer(&views::hosts::try_now(core)),
        "hosts.pair" => answer(&views::hosts::pair(core, read(name, body)?)?),
        "hosts.trust" => answer(&views::hosts::trust(core, read(name, body)?)?),
        "hosts.awake" => answer(&views::hosts::awake(core, read(name, body)?)),
        "downloads" => answer(&views::downloads::queue(core)?),
        "downloads.more" => answer(&views::downloads::more(core)?),
        "downloads.do" => answer(&views::downloads::act(core, read(name, body)?)?),
        "downloads.storage" => answer(&views::downloads::storage(core)?),
        "find" => answer(&views::find::search(core, read(name, body)?)?),
        "find.narrow" => answer(&views::find::narrow(core, read(name, body)?)?),
        "find.get" => answer(&views::find::get(core, read(name, body)?)?),
        "find.names" => answer(&views::find::names(core, read(name, body)?)?),
        "remove" => answer(&views::remove::plan(core, read(name, body)?)?),
        "settings" => answer(&views::settings::read(core, read(name, body)?)?),
        "news" => answer(&views::settings::news(core, read(name, body)?)?),
        "settings-set" => answer(&views::settings::change(core, read(name, body)?)?),
        "whats-new" => answer(&views::settings::whats_new(core, read(name, body)?)?),
        "log" => answer(&views::settings::log(core)?),
        "settings-netcheck" => answer(&views::netcheck::run(core, read(name, body)?)?),
        _ => Err(CoreError::internal(format!("no ask named {name}"))),
    }
}

pub fn refuse(e: CoreError) -> Vec<u8> {
    let p = crate::problem::plain(&e);
    let refused = Refused {
        message: p.said,
        next: if names_a_desktop_place(&e) {
            String::new()
        } else {
            p.next
        },
        fix: section(&p.fix.key()),
        detail: e.to_string(),
        error: e,
    };
    let mut out = vec![REFUSED];
    // Strings and numbers alone, which always serialize
    let _ = serde_json::to_writer(&mut out, &refused);
    out
}

/// Whether the desktop's next step for `e` names a place only the desktop has (Settings >
/// Accounts, Settings > Library, the desktop's keyring). On the phone the fix button opens
/// the right section, so the line is left out rather than sending a person somewhere else.
fn names_a_desktop_place(e: &CoreError) -> bool {
    match e {
        CoreError::NotConnected { .. }
        | CoreError::Unavailable { .. }
        | CoreError::Keyring { .. } => true,
        CoreError::Provider {
            provider, status, ..
        } => {
            matches!(status, Some(401) | Some(403))
                && matches!(
                    provider,
                    anibeam_core::Provider::Anilist | anibeam_core::Provider::Mal
                )
        }
        _ => false,
    }
}

/// The desktop's settings tab as the Android Settings section that holds the same thing.
fn section(fix: &str) -> String {
    match fix.strip_prefix("settings:") {
        Some("accounts") => "settings:trackers".into(),
        Some("library") => "settings:storage".into(),
        _ => fix.into(),
    }
}

fn read<T: DeserializeOwned>(name: &str, body: &[u8]) -> Result<T, CoreError> {
    serde_json::from_slice(body).map_err(|e| CoreError::internal(format!("{name}: {e}")))
}

fn answer<T: Serialize>(value: &T) -> Result<Vec<u8>, CoreError> {
    let mut out = Vec::with_capacity(4096);
    out.push(OK);
    serde_json::to_writer(&mut out, value).map_err(|e| CoreError::internal(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> (std::sync::Arc<Core>, std::path::PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-door-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        (crate::open::core(&dir).unwrap(), dir)
    }

    #[test]
    fn a_core_call_passes_through() {
        let (core, _dir) = core();
        let said = ask(&core, "call", br#""ListSources""#);
        assert_eq!(said[0], OK, "{}", String::from_utf8_lossy(&said));
        let v: serde_json::Value = serde_json::from_slice(&said[1..]).unwrap();
        assert_eq!(v["Sources"]["sources"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_call_that_fails_says_why() {
        let (core, _dir) = core();
        for (name, body) in [
            ("call", &br#"{"GetSeries":{"series":99}}"#[..]),
            ("call", b"not json"),
            ("nothing", b"null"),
        ] {
            let said = ask(&core, name, body);
            assert_eq!(said[0], REFUSED);
            let v: serde_json::Value = serde_json::from_slice(&said[1..]).unwrap();
            assert!(!v["message"].as_str().unwrap().is_empty());
            assert!(!v["detail"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn a_refusal_is_worded_for_a_person_and_keeps_the_core_text_as_detail() {
        let (core, _dir) = core();
        let said = ask(&core, "call", br#"{"GetSeries":{"series":99}}"#);
        let v: serde_json::Value = serde_json::from_slice(&said[1..]).unwrap();
        let message = v["message"].as_str().unwrap();
        let detail = v["detail"].as_str().unwrap();
        assert_ne!(message, detail);
        assert!(message.ends_with('.'), "{message}");
        assert_eq!(v["fix"], "retry");
        assert!(!v["next"].as_str().unwrap().is_empty());
        assert!(v["error"].is_object());
    }

    #[test]
    fn no_next_step_sends_a_phone_to_a_desktop_place() {
        use anibeam_core::{Provider, Tracker};
        let errors = [
            CoreError::NotConnected {
                tracker: Tracker::Anilist,
            },
            CoreError::Unavailable { path: "/m".into() },
            CoreError::Keyring {
                message: "no such object".into(),
            },
            CoreError::Provider {
                provider: Provider::Anilist,
                status: Some(401),
                retry_after: None,
                message: "unauthorized".into(),
            },
        ];
        for e in errors {
            let v: serde_json::Value = serde_json::from_slice(&refuse(e)[1..]).unwrap();
            assert!(v.get("next").is_none(), "{v}");
            assert!(!v["message"].as_str().unwrap().contains("desktop"), "{v}");
        }
    }

    #[test]
    fn a_settings_fix_names_the_android_section() {
        assert_eq!(section("settings:accounts"), "settings:trackers");
        assert_eq!(section("settings:library"), "settings:storage");
        assert_eq!(section("settings:downloads"), "settings:downloads");
        assert_eq!(section("retry"), "retry");
    }

    #[test]
    fn an_empty_schedule_reads() {
        let (core, _dir) = core();
        let said = ask(&core, "schedule", br#"{"days":[0,86400,172800]}"#);
        assert_eq!(said[0], OK, "{}", String::from_utf8_lossy(&said));
        let v: serde_json::Value = serde_json::from_slice(&said[1..]).unwrap();
        assert_eq!(v["days"].as_array().unwrap().len(), 2);
        let said = ask(&core, "schedule", br#"{"days":[5,5]}"#);
        assert_eq!(said[0], REFUSED);
    }

    #[test]
    fn an_empty_library_reads() {
        let (core, _dir) = core();
        let said = ask(&core, "library", br#"{"tab":"All"}"#);
        assert_eq!(said[0], OK, "{}", String::from_utf8_lossy(&said));
    }

    #[test]
    fn a_room_reads_out_of_a_room() {
        let (core, _dir) = core();
        let said = ask(&core, "room", br#""read""#);
        assert_eq!(said[0], OK, "{}", String::from_utf8_lossy(&said));
        let v: serde_json::Value = serde_json::from_slice(&said[1..]).unwrap();
        assert!(v.get("room").is_none());
    }
}
