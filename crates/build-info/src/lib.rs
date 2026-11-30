//! What this build calls itself, worked out by build.rs. Only the binaries (desktop, CLI,
//! phone) depend on this crate and hand the two strings to `anibeam_core::name_build` first
//! thing. Kept apart from every other crate, so a new commit or nightly number rebuilds this
//! one tiny crate and relinks the binaries: the core is the same for every build of the same
//! Rust, and the shell's heavy build script never reruns for a commit (#1633).

/// The version CI shipped this build as, or the git describe string (`2.0.0.r14.g1a2b3c4`)
/// at a commit, or the workspace version without git.
pub const VERSION: &str = env!("ANIBEAM_VERSION");

/// The version CI shipped this build as, or the workspace version: what the update check
/// reads its track and its age from.
pub const RELEASE: &str = env!("ANIBEAM_RELEASE");
