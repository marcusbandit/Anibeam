//! The computers this phone reads (#1919): which ones, and pairing with one. The core keeps
//! the list and reaches the computers (`anibeam_core::host::computers`); this is the
//! phone's side of it.
//!
//! The list is `computers.json` beside the core's folder. The first time it is missing it is
//! made from the computer the Slint app saved (`settings.json`, its address and the key it
//! paired with), so nobody pairs again after the update. The phone's key is the Slint app's
//! own `device-key`, for the same reason, and the Slint app's store follows a forget and a
//! pairing, so the two never disagree.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use anibeam_companion::address::HostAddress;
use anibeam_companion::store::Store;
use anibeam_core::host::reach::Computer;
use anibeam_core::{Core, CoreError};
use serde::Serialize;

use crate::log;

/// The list, beside the core's folder.
const FILE: &str = "computers.json";

/// Pixels across a poster the host scales to: a card at its widest on a phone, at about 3x.
const POSTER_WIDTH: u32 = 360;

/// The Slint app's store, once [`start`] ran.
static STORE: OnceLock<Store> = OnceLock::new();

/// Turns reading on and names the saved computers, before the core starts so its first read
/// has them. Nothing happens a second time.
pub fn start(core: &Arc<Core>, data_dir: &Path) {
    if STORE.get().is_some() {
        return;
    }
    let store = match Store::open(data_dir) {
        Ok(store) => store,
        Err(e) => {
            log(&format!("computers: no store: {e}"));
            return;
        }
    };
    core.set_host_poster_width(POSTER_WIDTH);
    core.set_host_libraries(true);
    if let Err(e) = core.use_computers(data_dir.join(FILE), data_dir, seed(&store)) {
        log(&format!("computers: {e}"));
    }
    let _ = STORE.set(store);
}

/// The Slint app's one computer, for a phone with no list yet.
fn seed(store: &Store) -> Option<Computer> {
    let settings = store.settings();
    settings.host().map(|address| Computer {
        address: address.display(),
        key: settings.host_key.clone(),
    })
}

/// Saves a computer to read. One already saved stays as it is, paired or not.
pub fn add(core: &Core, address: &str) -> Result<(), CoreError> {
    core.add_computer(address)
}

/// Stops reading a computer, and forgets its key. Its cards go with the next read.
pub fn forget(core: &Core, address: &str) -> Result<(), CoreError> {
    core.forget_computer(address)?;
    // The Slint app's own computer goes too, so a later update does not bring it back.
    if let (Some(store), Ok(address)) = (STORE.get(), HostAddress::parse(address))
        && store.settings().address == address.display()
    {
        let _ = store.forget_host();
    }
    Ok(())
}

/// Reads every computer again now.
pub fn try_now(core: &Core) {
    core.read_hosts_now();
}

/// What a pairing shows on both screens.
#[derive(Debug, Serialize)]
pub struct Code {
    /// "123 456".
    pub code: String,
    /// The computer's name.
    pub host: String,
    /// Seconds the computer waits for both answers.
    pub lasts: u64,
}

/// Asks the computer at `address` to pair, as `name`, saving it first. The code comes back
/// once the computer shows it too. A pairing under way before this one is dropped.
pub fn pair(core: &Core, address: &str, name: &str) -> Result<Code, CoreError> {
    let offer = core.pair_computer(address, name)?;
    Ok(Code {
        code: offer.code,
        host: offer.host,
        lasts: offer.lasts,
    })
}

/// This phone's answer to the pairing on screen. Trusting waits until the person at the
/// computer answers too, up to two minutes; true once both trusted, and the computer's key
/// is kept from then on.
pub fn trust(core: &Core, trust: bool) -> Result<bool, CoreError> {
    let Some(paired) = core.trust_computer(trust)? else {
        return Ok(false);
    };
    // The Slint app's store keeps it too, where that computer is its saved one.
    if let (Some(store), Ok(address)) = (STORE.get(), HostAddress::parse(&paired.address)) {
        let _ = store.keep_host_key(&address, &paired.key);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anibeam-hosts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_slint_apps_computer_and_key_carry_over() {
        let dir = scratch("carry");
        let store = Store::open(&dir).unwrap();
        let desk = HostAddress::parse("desk.example:8790").unwrap();
        store.save_host(&desk).unwrap();
        store.keep_host_key(&desk, "ab12").unwrap();
        assert_eq!(
            seed(&store),
            Some(Computer {
                address: "desk.example:8790".into(),
                key: "ab12".into(),
            })
        );
    }

    #[test]
    fn a_fresh_phone_has_no_computer_to_carry_over() {
        let dir = scratch("fresh");
        assert_eq!(seed(&Store::open(&dir).unwrap()), None);
    }
}
