//! An episode cut for a TV to stream, on any machine that holds the file: the one casting it
//! itself, or the host whose episode another device casts. Matroska becomes HLS over
//! fragmented MP4 with every video and audio frame copied as it is, so nothing is re-encoded.
//! The file's own index says where segments start, and each segment is read only when it is
//! asked for, so an episode is ready at once however large it is.

pub mod ebml;
pub mod fmp4;
pub mod media;
pub mod mkv;
pub mod vtt;

pub use media::{Answer, Prepared, Subs, Want};
