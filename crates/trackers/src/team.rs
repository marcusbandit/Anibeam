//! The trackers team (#854): AniList and MAL accounts, the list writes,
//! Watching, on hold and plan to watch.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU16, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock};

use anibeam_contract::Tracker;
use anibeam_foundation::above::Above;
use anibeam_foundation::services::Services;
use anibeam_library::Hosts;
use anibeam_net::Net;

/// The loopback port both providers redirect back to. Registered on their
/// developer panels, so it is a constant rather than a preference.
const DEFAULT_OAUTH_PORT: u16 = 53682;
/// A minute: long past any sign-in that is going well, and short of the
/// point where a browser gives up on the request itself.
const DEFAULT_SIGN_IN_HOLD_MS: u64 = 60_000;
/// A minute: most failures are a moment's.
const DEFAULT_OWED_RETRY_MS: u64 = 60_000;

pub struct Trackers {
    pub(crate) services: Arc<Services>,
    pub(crate) net: Arc<Net>,
    /// The loopback port the OAuth listener binds while a connect is in
    /// flight. Fixed rather than ephemeral: both providers only redirect
    /// to a URL registered on their developer panel, so the port is part
    /// of that registration. A test moves it out of the way.
    pub oauth_port: AtomicU16,
    /// How long, in milliseconds, the browser's callback request is held
    /// open for the sign-in to finish before the tab is let go. A test
    /// shortens it.
    pub sign_in_hold_ms: AtomicU64,
    /// The series whose rewatch a mark is writing right now (#776).
    pub(crate) rewatching: super::writes::Rewatching,
    /// Each series' tracker writes, one after another (#1112).
    pub(crate) write_line: super::writes::WriteLine,
    /// The first wait, in milliseconds, before owed marks are tried again
    /// (#2082). A test shortens it.
    pub owed_retry_ms: AtomicU64,
    /// The wait under way, if any.
    pub(crate) owed_alarm: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// The profiles' accounts a write last found signed out. Nothing owed to
    /// them is waited for: only a sign-in helps.
    pub(crate) signed_out: Mutex<HashSet<(u64, Tracker)>>,
    /// A test's stand-in for the app id a launch retires (#1416), by SHA-256.
    pub retired_mal_sha256: OnceLock<String>,
    /// Other Anibeams' libraries, as `Library::hosts`: which season a list entry
    /// holds is read over every device's episodes (#2165).
    pub hosts: Above<dyn Hosts>,
}

impl Trackers {
    pub fn new(services: Arc<Services>, net: Arc<Net>) -> Trackers {
        Trackers {
            services,
            net,
            oauth_port: AtomicU16::new(DEFAULT_OAUTH_PORT),
            sign_in_hold_ms: AtomicU64::new(DEFAULT_SIGN_IN_HOLD_MS),
            rewatching: Default::default(),
            write_line: Default::default(),
            owed_retry_ms: AtomicU64::new(DEFAULT_OWED_RETRY_MS),
            owed_alarm: Default::default(),
            signed_out: Default::default(),
            retired_mal_sha256: Default::default(),
            hosts: Above::default(),
        }
    }
}
