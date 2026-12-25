//! Anibeam for the iPhone: the Slint screens and the thread that syncs behind them.
//!
//! The entry point is the platform's (`platform/ios.rs`'s `ios_main`, which `main.rs`
//! calls), which hands `run` the data directory and calls back in through the functions
//! below.
//! Everything that differs by platform goes through `platform`.

slint::include_modules!();

// First, so its `tr!` reaches every module after it.
#[macro_use]
mod lang;
mod activity;
mod airing;
mod app;
mod away;
mod backup;
mod cast;
mod crease;
mod desk;
mod disk;
mod feed;
mod files;
mod find;
mod focus;
mod inspect;
mod link;
mod listmove;
mod local;
mod look;
mod mpv;
mod notes;
mod notify;
mod pairs;
mod phone;
mod places;
mod platform;
mod player;
mod posters;
mod prefs;
mod remote;
mod repos;
mod schedule;
mod seasons;
mod show;
mod show_match;
mod stats;
mod stream;
mod subtitles;
mod thumbs;
mod tr;
mod versions;
mod video;
mod worker;

pub use app::run;
#[cfg(target_os = "ios")]
pub use platform::ios_main;

// The calls a platform makes into the app. A target whose platform never makes them
// still keeps them, allowed unused there.

/// The device's light or dark setting or its language changed: Appearance's System mode
/// and a language left to follow the device follow it. Called on the UI loop.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub(crate) fn system_changed() {
    look::system_changed();
    lang::system_changed();
}

/// The platform moved the audio focus; `code` is Android's `AudioManager` change, which the
/// iPhone's interruptions are put into. Called on the UI loop.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
pub(crate) fn audio_focus(code: i32) {
    player::audio_focus(code);
}
