//! The client for another Anibeam's host (#555, #557, #1919): the address as a person types
//! it, and the requests, signed where the computer reads proofs, with pairing, the pinned
//! keys and the tickets a player needs.
//!
//! The phone app has always reached its computers through it; the core reaches the
//! computers a person saved through it too (`anibeam_host::computers`). It knows nothing of
//! either, so it builds and tests on the desktop.

use std::path::Path;

pub use anibeam_host_api as api;

/// A line from the catalog by message ID, in the language the app speaks now:
/// `tr!("client-timeout", host = h)`. Declared before the modules so every one of them
/// sees it.
macro_rules! tr {
    ($id:expr) => {
        $crate::i18n::tr($id, &[])
    };
    ($id:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::tr($id, &[$((stringify!($name), $crate::i18n::Arg::from($value))),+])
    };
}

pub mod address;
pub mod client;
/// The contract's catalog lookup, so the client's words come from one place.
pub use anibeam_contract::i18n;

/// This device's clock, in Unix seconds.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// This device's key (#555) in `dir/device-key`, made and kept on first use. A key file that
/// does not read is an error and is left alone: a new key would undo every pairing made
/// with it.
pub fn device_key(dir: &Path) -> std::io::Result<api::proof::DeviceKey> {
    use api::proof::{DeviceKey, hex, unhex};
    let path = dir.join("device-key");
    match std::fs::read_to_string(&path) {
        Ok(text) => unhex::<32>(text.trim())
            .map(DeviceKey::from_seed)
            .ok_or_else(|| std::io::Error::other("the device key does not read")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).map_err(|e| std::io::Error::other(e.to_string()))?;
            let key = DeviceKey::from_seed(seed);
            // Readable by this app alone, written whole or not at all.
            anibeam_foundation::atomic_file::write_private(&path, hex(&key.seed()).as_bytes())?;
            Ok(key)
        }
        Err(e) => Err(e),
    }
}
