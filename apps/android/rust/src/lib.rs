//! The Rust half of Anibeam for Android: `anibeam-core` behind one door.
//!
//! The app is Kotlin and Compose. It reaches the core through four JNI functions
//! (`jni.rs`): open the core, ask it something, listen to it, and read a word from the
//! catalog. An ask is a name and a JSON body, and its answer is JSON bytes. The name `call`
//! passes any of the core's own calls through; every other name is a read shaped for one
//! screen (`views`), so a page gets what it draws and nothing else crosses.

pub mod door;
pub mod events;
pub mod hosts;
#[cfg(target_os = "android")]
mod jni;
pub mod open;
pub mod player;
// The desktop's own wording of every core error, shared as written
#[path = "../../../desktop/src/problem.rs"]
#[allow(dead_code)]
mod problem;
pub mod views;

/// One line to logcat, or to stderr off the phone.
pub(crate) fn log(line: &str) {
    #[cfg(target_os = "android")]
    jni::log(line);
    #[cfg(not(target_os = "android"))]
    eprintln!("{line}");
}
