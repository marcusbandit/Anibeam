//! Every call error in a person's words: what happened, what to do about it, and the one
//! fix a button can offer. The core's own message stays as the detail, one click away,
//! never the only thing on screen. The words come from the catalog (#792), in the language
//! the app speaks when the error is shown.

use anibeam_core::i18n::{Arg, tr};
use anibeam_core::{CoreError, Provider, Refusal, provider_name, tracker_name};

/// What a button next to the error does. The shell turns each into a labelled button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Nothing a button can do; the next step is in the words.
    None,
    /// Run the same thing again.
    Retry,
    /// Open a settings tab by its id.
    Settings(&'static str),
}

impl Fix {
    /// The word the shell reads: `""`, `"retry"` or `"settings:<tab>"`.
    pub fn key(self) -> String {
        match self {
            Fix::None => String::new(),
            Fix::Retry => "retry".into(),
            Fix::Settings(tab) => format!("settings:{tab}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// What happened, one plain sentence.
    pub said: String,
    /// What to do about it, one plain sentence, or empty when there is nothing to do.
    pub next: String,
    pub fix: Fix,
}

fn problem(said: impl Into<String>, next: impl Into<String>, fix: Fix) -> Problem {
    Problem {
        said: said.into(),
        next: next.into(),
        fix,
    }
}

/// The codes of the host errors whose message is a whole sentence from the catalog.
const HOST_SAYS: [&str; 8] = [
    "away",
    "no-downloads",
    "no-receive",
    "conflict",
    "not-yours",
    "not-forwarded",
    "failed-there",
    "local-link",
];

/// A message from the catalog that takes no arguments.
fn t(id: &str) -> String {
    tr(id, &[])
}

/// A message from the catalog that names one service, site or provider as `$name`.
fn named(id: &str, name: &str) -> String {
    tr(id, &[("name", Arg::from(name))])
}

fn report() -> String {
    t("problem-report")
}

/// A message the core wrote for people, as a sentence of its own: a capital first letter
/// and a full stop.
fn as_sentence(message: &str) -> String {
    let m = message.trim();
    let mut chars = m.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().chain(chars).collect();
    if !out.ends_with(['.', '!', '?', '。', '！', '？']) {
        out.push('.');
    }
    out
}

/// The services Anibeam runs or talks to on this machine for downloads, by the name a
/// person knows them under. Anything else named in a `Service` error is a search source
/// or a site, which keeps its own name.
enum Service {
    TorrentClient,
    Trash,
    SourceList,
    Remote(String),
}

fn service_of(name: &str) -> Service {
    match name.to_ascii_lowercase().as_str() {
        "qbittorrent" | "torrent" | "torrents" => Service::TorrentClient,
        "trash" => Service::Trash,
        "endpoint repo" => Service::SourceList,
        _ => Service::Remote(name.to_string()),
    }
}

fn service_problem(service: &str, code: &str) -> Problem {
    // One message per service and code, so a language can say "the torrent client" in
    // whatever form its sentence needs; `who` is the start of the IDs, `problem-torrent`.
    let local = |who: &str| {
        let said = |what: &str| t(&format!("{who}-{what}"));
        match code {
            "unreachable" => problem(
                said("unreachable"),
                t("problem-downloads-unreachable-next"),
                Fix::Settings("downloads"),
            ),
            "unauthorized" => problem(
                said("unauthorized"),
                t("problem-downloads-unauthorized-next"),
                Fix::Settings("downloads"),
            ),
            "not_running" => problem(
                said("not-running"),
                t("problem-downloads-not-running-next"),
                Fix::Settings("downloads"),
            ),
            "missing" => problem(
                said("missing"),
                t("problem-downloads-missing-next"),
                Fix::Settings("downloads"),
            ),
            _ => problem(said("failed"), report(), Fix::Retry),
        }
    };
    match service_of(service) {
        Service::TorrentClient => local("problem-torrent"),
        Service::Trash => problem(t("problem-trash"), t("problem-trash-next"), Fix::None),
        Service::SourceList => problem(
            t("problem-source-list"),
            t("problem-source-list-next"),
            Fix::Settings("downloads"),
        ),
        Service::Remote(name) => match code {
            "unreachable" => problem(
                named("problem-remote-unreachable", &name),
                t("problem-remote-unreachable-next"),
                Fix::Retry,
            ),
            "unauthorized" => problem(
                named("problem-remote-unauthorized", &name),
                t("problem-remote-unauthorized-next"),
                Fix::Settings("downloads"),
            ),
            _ => problem(
                named("problem-remote-failed", &name),
                t("problem-remote-failed-next"),
                Fix::Retry,
            ),
        },
    }
}

fn provider_problem(provider: Provider, status: Option<u32>, retry_after: Option<f64>) -> Problem {
    let name = provider_name(provider);
    let signs_in = matches!(provider, Provider::Anilist | Provider::Mal);
    match status {
        Some(401) | Some(403) if signs_in => problem(
            named("problem-provider-sign-in", name),
            t("problem-provider-sign-in-next"),
            Fix::Settings("accounts"),
        ),
        Some(401) | Some(403) => problem(
            named("problem-provider-turned-away", name),
            t("problem-try-later"),
            Fix::Retry,
        ),
        Some(429) => problem(
            named("problem-provider-busy", name),
            t("problem-provider-busy-next"),
            Fix::Retry,
        ),
        _ if retry_after.is_some() => problem(
            named("problem-provider-busy", name),
            t("problem-provider-busy-next"),
            Fix::Retry,
        ),
        None => problem(
            named("problem-provider-no-answer", name),
            t("problem-provider-no-answer-next"),
            Fix::Retry,
        ),
        Some(s) if s >= 500 => problem(
            named("problem-provider-trouble", name),
            t("problem-provider-trouble-next"),
            Fix::Retry,
        ),
        Some(_) => problem(
            named("problem-provider-rejected", name),
            report(),
            Fix::Retry,
        ),
    }
}

pub fn plain(e: &CoreError) -> Problem {
    match e {
        CoreError::NotFound { .. } => problem(
            t("problem-not-found"),
            t("problem-not-found-next"),
            Fix::Retry,
        ),
        // The core writes these reasons for people ("already a source", "The address must
        // be https"), so the reason is the sentence; the field name is the log's.
        CoreError::Invalid { message, .. } => {
            problem(as_sentence(message), t("problem-invalid-next"), Fix::None)
        }
        CoreError::Unavailable { .. } => problem(
            t("problem-unavailable"),
            t("problem-unavailable-next"),
            Fix::Settings("library"),
        ),
        CoreError::NotConnected { tracker } => problem(
            tr(
                "problem-not-connected",
                &[("tracker", Arg::from(tracker_name(*tracker)))],
            ),
            t("problem-not-connected-next"),
            Fix::Settings("accounts"),
        ),
        CoreError::Refused { reason } => refused(*reason),
        CoreError::Provider {
            provider,
            status,
            retry_after,
            ..
        } => provider_problem(*provider, *status, *retry_after),
        CoreError::Io { .. } => problem(t("problem-io"), t("problem-io-next"), Fix::Retry),
        CoreError::Storage { .. } => {
            problem(t("problem-storage"), t("problem-storage-next"), Fix::Retry)
        }
        CoreError::Keyring { .. } => {
            problem(t("problem-keyring"), t("problem-keyring-next"), Fix::Retry)
        }
        // `what` names the feature the way the code does ("casting on this platform"), so
        // it stays in the details
        CoreError::Unsupported { .. } => problem(t("problem-unsupported"), "", Fix::None),
        CoreError::Version { .. } => problem(
            t("problem-version"),
            t("problem-version-next"),
            Fix::Settings("about"),
        ),
        CoreError::Internal { .. } => problem(t("problem-internal"), report(), Fix::Retry),
        // The safety net behind Play: the core's own words say which episode and how far
        // along it is
        CoreError::Service { code, message, .. } if code == "downloading" => problem(
            as_sentence(message),
            t("problem-downloading-next"),
            Fix::None,
        ),
        // A target or a send to another of the person's Anibeams (#1779): the core names
        // the computer and says what it needs in a sentence of its own from the catalog,
        // never a site to search elsewhere. Kept as written, since a computer's name keeps
        // its own case. Other host errors read as before.
        CoreError::Service {
            service,
            code,
            message,
        } if service == "host"
            && HOST_SAYS.contains(&code.as_str())
            && !message.trim().is_empty() =>
        {
            problem(message.trim(), String::new(), Fix::Retry)
        }
        // The same again would answer the same (#2165)
        CoreError::Service {
            service,
            code,
            message,
        } if service == "host" && code == "episode-elsewhere" => {
            problem(message.trim(), String::new(), Fix::None)
        }
        CoreError::Service { service, code, .. } => service_problem(service, code),
    }
}

/// Why the core did not open, in the words the window shows: which cause, and the core's
/// own line under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartFailure {
    /// The message ID of the sentence that says what is wrong and what to do.
    pub cause: &'static str,
    /// The core's own message, word for word, for a bug report.
    pub detail: String,
}

/// Why the library did not open at launch, as one of three causes the window can name: a
/// folder Anibeam may not write to, a full disk, or anything else that kept it from reading
/// the library. A file from a later build is opened as it is, so it is no cause of its own.
/// Each can change while the window waits, so each offers to try again; the core's message
/// stays as the detail.
///
/// The cause never comes from words a system translates. A file error ends in the system's
/// own number, `(os error N)`, which this platform's `io::ErrorKind` reads; SQLite's message
/// is its fixed English text for its result code, never translated.
pub fn cannot_open(e: &CoreError) -> StartFailure {
    use std::io::ErrorKind;
    let detail = e.to_string();
    let message = match e {
        CoreError::Storage { message } | CoreError::Io { message, .. } => message.as_str(),
        _ => "",
    };
    let kind = os_error(message).map(|n| std::io::Error::from_raw_os_error(n).kind());
    // A failed migration quotes its whole SQL first: only SQLite's own message after it
    let sqlite = message.rsplit("': ").next().unwrap_or(message);
    let cause = if matches!(
        kind,
        Some(ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
    ) || sqlite.contains("database or disk is full")
    {
        "start-failed-full"
    } else if matches!(
        kind,
        Some(ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem)
    ) || sqlite.contains("attempt to write a readonly database")
        || sqlite.contains("unable to open database file")
    {
        "start-failed-locked"
    } else {
        "start-failed-unreadable"
    };
    StartFailure { cause, detail }
}

/// The system's error number in an `io::Error`'s text: `... (os error 13)`.
fn os_error(message: &str) -> Option<i32> {
    let rest = &message[message.rfind("(os error ")? + "(os error ".len()..];
    rest[..rest.find(')')?].parse().ok()
}

fn refused(reason: Refusal) -> Problem {
    match reason {
        Refusal::Hidden => problem(
            t("problem-refused-hidden"),
            t("problem-refused-hidden-next"),
            Fix::None,
        ),
        Refusal::NoMatch => problem(
            t("problem-refused-no-match"),
            t("problem-refused-no-match-next"),
            Fix::None,
        ),
        Refusal::NotNewer => problem(t("problem-refused-not-newer"), "", Fix::None),
        Refusal::Extra => problem(t("problem-refused-extra"), "", Fix::None),
        Refusal::Unmatched => problem(
            t("problem-refused-unmatched"),
            t("problem-refused-unmatched-next"),
            Fix::None,
        ),
        Refusal::OnDisk => problem(t("problem-refused-on-disk"), "", Fix::None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_core::{Entity, Tracker};

    fn every_error() -> Vec<CoreError> {
        let mut all = vec![
            CoreError::NotFound {
                what: Entity::Series,
                id: 3,
            },
            CoreError::invalid("path", "already a source"),
            CoreError::Unavailable { path: "/m".into() },
            CoreError::NotConnected {
                tracker: Tracker::Mal,
            },
            CoreError::Io {
                path: None,
                message: "Permission denied (os error 13)".into(),
            },
            CoreError::Storage {
                message: "database is locked".into(),
            },
            CoreError::Keyring {
                message: "org.freedesktop.Secret: no such object".into(),
            },
            CoreError::Unsupported {
                what: "casting on this platform".into(),
            },
            CoreError::Version {
                found: 3,
                supported: 1,
            },
            CoreError::internal("json: expected value at line 1"),
        ];
        for provider in [Provider::Anilist, Provider::Tvmaze] {
            for status in [None, Some(400), Some(401), Some(404), Some(429), Some(503)] {
                all.push(CoreError::provider(
                    provider,
                    status,
                    "error sending request for url (https://graphql.anilist.co/)",
                ));
            }
        }
        for service in [
            "qBittorrent",
            "torrents",
            "trash",
            "Endpoint repo",
            "Some Feed",
        ] {
            for code in [
                "unreachable",
                "unauthorized",
                "not_running",
                "missing",
                "failed",
                "qbt_auth_required",
            ] {
                all.push(CoreError::service(service, code, "connection refused"));
            }
        }
        for r in [
            Refusal::Hidden,
            Refusal::NoMatch,
            Refusal::NotNewer,
            Refusal::Extra,
            Refusal::Unmatched,
            Refusal::OnDisk,
        ] {
            all.push(CoreError::Refused { reason: r });
        }
        all
    }

    #[test]
    fn every_error_says_what_to_do_or_offers_a_button() {
        for e in every_error() {
            let p = plain(&e);
            let terminal = matches!(
                e,
                CoreError::Unsupported { .. }
                    | CoreError::Refused {
                        reason: Refusal::NotNewer | Refusal::Extra | Refusal::OnDisk
                    }
            );
            assert!(
                terminal || !p.next.is_empty() || p.fix != Fix::None,
                "{e:?} leaves the person stuck"
            );
        }
    }

    #[test]
    fn only_a_list_site_sign_in_problem_opens_accounts() {
        let mal = CoreError::provider(Provider::Mal, Some(401), "invalid_token");
        assert_eq!(plain(&mal).fix, Fix::Settings("accounts"));
        assert_eq!(plain(&mal).said, "MyAnimeList rejected Anibeam's sign-in.");
        let tvmaze = CoreError::provider(Provider::Tvmaze, Some(403), "forbidden");
        assert_eq!(plain(&tvmaze).fix, Fix::Retry);
        let e = CoreError::NotConnected {
            tracker: Tracker::Anilist,
        };
        assert_eq!(plain(&e).fix.key(), "settings:accounts");
    }

    #[test]
    fn only_no_answer_blames_the_connection() {
        let at = |status| plain(&CoreError::provider(Provider::Tvmaze, status, "x"));
        assert_eq!(at(None).said, "TVmaze did not respond.");
        assert!(at(None).next.contains("internet"));
        for status in [Some(400), Some(404), Some(500), Some(503)] {
            assert!(!at(status).next.contains("internet"), "{status:?}");
        }
        assert_eq!(at(Some(503)).said, "TVmaze is having trouble right now.");
    }

    #[test]
    fn a_local_downloads_service_opens_downloads_settings() {
        let e = CoreError::service("qBittorrent", "unauthorized", "403");
        let p = plain(&e);
        assert_eq!(p.said, "The torrent client rejected the login.");
        assert_eq!(p.fix.key(), "settings:downloads");
    }

    #[test]
    fn a_remote_source_that_times_out_is_not_something_to_start() {
        let e = CoreError::service("Some Feed", "unreachable", "timed out");
        let p = plain(&e);
        assert_eq!(p.said, "Some Feed did not respond.");
        assert!(!p.next.contains("running"), "{}", p.next);
        assert_eq!(p.fix, Fix::Retry);
    }

    #[test]
    fn a_library_that_cannot_open_names_its_cause() {
        let storage = |m: &str| CoreError::Storage { message: m.into() };
        let io = |m: &str| CoreError::Io {
            path: Some("/data/library.db".into()),
            message: m.into(),
        };
        let cause = |e: &CoreError| cannot_open(e).cause;
        // The system's own numbers for a full disk and for no permission
        let (full, denied) = if cfg!(windows) { (112, 5) } else { (28, 13) };
        assert_eq!(
            cause(&storage("database or disk is full")),
            "start-failed-full"
        );
        assert_eq!(
            cause(&io(&format!("No space left on device (os error {full})"))),
            "start-failed-full"
        );
        assert_eq!(
            cause(&storage("attempt to write a readonly database")),
            "start-failed-locked"
        );
        assert_eq!(
            cause(&io(&format!("Permission denied (os error {denied})"))),
            "start-failed-locked"
        );
        assert_eq!(
            cause(&storage("unable to open database file")),
            "start-failed-locked"
        );
        // Another language's words, the same number: the number decides
        #[cfg(unix)]
        {
            assert_eq!(
                cause(&io("Keine Berechtigung (os error 13)")),
                "start-failed-locked"
            );
            assert_eq!(
                cause(&io("Schreibgeschütztes Dateisystem (os error 30)")),
                "start-failed-locked"
            );
            assert_eq!(cause(&io("(os error 130)")), "start-failed-unreadable");
        }
        #[cfg(windows)]
        {
            assert_eq!(
                cause(&io("Zugriff verweigert (os error 5)")),
                "start-failed-locked"
            );
            assert_eq!(
                cause(&io("Nicht genügend Speicherplatz (os error 112)")),
                "start-failed-full"
            );
        }
        // A migration's SQL may hold any word; only SQLite's message after it counts
        assert_eq!(
            cause(&storage(
                "error while executing query '-- unable to open database file, readonly\nCREATE TABLE t (x)': file is not a database"
            )),
            "start-failed-unreadable"
        );
        assert_eq!(
            cause(&storage(
                "error while executing query 'CREATE TABLE t (x)': database or disk is full"
            )),
            "start-failed-full"
        );
        let damaged = storage("file is not a database");
        assert_eq!(cause(&damaged), "start-failed-unreadable");
        assert!(
            cannot_open(&damaged)
                .detail
                .contains("file is not a database")
        );
    }

    #[test]
    fn another_anibeam_says_its_own_sentence() {
        let e = CoreError::service("host", "away", "desk is not responding right now.");
        let p = plain(&e);
        assert_eq!(p.said, "desk is not responding right now.");
        assert!(!p.said.contains("site"));
        assert_eq!(p.fix, Fix::Retry);
        // Nothing to try again where only the other one can change it
        let said = "Episodes that are only on desk cannot be marked from here.";
        let only = plain(&CoreError::service("host", "episode-elsewhere", said));
        assert_eq!((only.said.as_str(), only.next.as_str()), (said, ""));
        assert_eq!(only.fix, Fix::None);
        // Any other host error keeps the translated lines it had.
        let other = plain(&CoreError::service("host", "refused", "streaming is off"));
        assert_ne!(other.said, "streaming is off");
    }
}
