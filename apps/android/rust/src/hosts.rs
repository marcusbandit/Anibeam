//! The computers this phone reads (#1919): which ones, pairing with one, and the client the
//! core reaches them through.
//!
//! The list is `computers.json` beside the core's folder. The first time it is missing it is
//! made from the computer the Slint app saved (`settings.json`, its address and the key it
//! paired with), so nobody pairs again after the update. The phone's key is the Slint app's
//! own `device-key`, for the same reason. Requests go through the Slint app's client
//! (`anibeam_companion::client`): it finds the computer on the tailnet or the home network,
//! signs where the computer reads proofs, holds a computer to the key it paired with, and
//! asks for a ticket where the player needs one.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anibeam_companion::address::HostAddress;
use anibeam_companion::api as wire;
use anibeam_companion::client::{self, HostClient, HostError, Pairing};
use anibeam_companion::store::Store;
use anibeam_core::host::reach::{self, Computer, Reach};
use anibeam_core::{Core, CoreError};
use serde::{Deserialize, Serialize};

use crate::log;

/// The list, beside the core's folder.
const FILE: &str = "computers.json";

/// Pixels across a poster the host scales to: a card at its widest on a phone, at about 3x.
const POSTER_WIDTH: u32 = 360;

/// The process's computers, once [`start`] ran.
static HOSTS: OnceLock<Hosts> = OnceLock::new();

struct Hosts {
    file: PathBuf,
    store: Store,
    agent: ureq::Agent,
    list: Mutex<Vec<Computer>>,
    pairing: Mutex<Option<Open>>,
}

/// The pairing whose code is on both screens.
struct Open {
    address: HostAddress,
    pairing: Pairing,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    computers: Vec<Computer>,
}

/// Turns reading on and names the saved computers, before the core starts so its first read
/// has them. Nothing happens a second time.
pub fn start(core: &Arc<Core>, data_dir: &Path) {
    if HOSTS.get().is_some() {
        return;
    }
    let store = match Store::open(data_dir) {
        Ok(store) => store,
        Err(e) => {
            log(&format!("computers: no store: {e}"));
            return;
        }
    };
    match store.device_key() {
        Ok(key) => client::use_device_key(key),
        // Unsigned, a computer on the tailnet still answers; one on the home network wants
        // pairing, which this key would have done.
        Err(e) => log(&format!("computers: the device key: {e}")),
    }
    let file = data_dir.join(FILE);
    let list = load(&file, &store);
    for c in &list {
        pin(c);
    }
    // Every computer this phone paired with counts as paired at any address, also one
    // whose address was changed or forgotten since (#1811).
    store.remember_paired_keys(list.iter().map(|c| c.key.as_str()));
    let agent = client::agent();
    core.set_host_reach(Arc::new(Companion {
        agent: agent.clone(),
    }));
    core.set_host_poster_width(POSTER_WIDTH);
    core.set_host_libraries(true);
    core.set_host_computers(list.clone());
    let _ = HOSTS.set(Hosts {
        file,
        store,
        agent,
        list: Mutex::new(list),
        pairing: Mutex::new(None),
    });
}

/// The saved list, or the Slint app's one computer when there is no list yet.
fn load(file: &Path, store: &Store) -> Vec<Computer> {
    if let Ok(bytes) = std::fs::read(file) {
        match serde_json::from_slice::<Saved>(&bytes) {
            Ok(saved) => return saved.computers,
            // Kept aside rather than written over by the next change, so its keys can still
            // be recovered by hand.
            Err(e) => {
                log(&format!("computers: {} does not read: {e}", file.display()));
                let _ = std::fs::rename(file, file.with_extension("json.unread"));
            }
        }
    }
    let settings = store.settings();
    settings
        .host()
        .map(|address| Computer {
            address: address.display(),
            key: settings.host_key.clone(),
        })
        .into_iter()
        .collect()
}

fn pin(c: &Computer) {
    if let Ok(address) = HostAddress::parse(&c.address) {
        client::pin_host_key(&address, Some(&c.key));
    }
}

fn hosts() -> Result<&'static Hosts, CoreError> {
    HOSTS
        .get()
        .ok_or_else(|| CoreError::internal("the computers are not read yet"))
}

impl Hosts {
    fn list(&self) -> std::sync::MutexGuard<'_, Vec<Computer>> {
        self.list.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Changes the list, writes it, and hands it to the core, all under the list's lock: two
    /// changes at once land one after the other, the file and the core with both.
    fn change(&self, core: &Core, edit: impl FnOnce(&mut Vec<Computer>)) -> Result<(), CoreError> {
        let mut list = self.list();
        let mut next = list.clone();
        edit(&mut next);
        let bytes = serde_json::to_vec(&Saved {
            computers: next.clone(),
        })?;
        anibeam_core::atomic_file::write_private(&self.file, &bytes)
            .map_err(|e| CoreError::internal(format!("computers: {e}")))?;
        *list = next.clone();
        core.set_host_computers(next);
        Ok(())
    }
}

/// The address as it is kept, or why it does not read.
fn parse(address: &str) -> Result<HostAddress, CoreError> {
    HostAddress::parse(address).map_err(|why| CoreError::invalid("address", why))
}

/// Saves a computer to read. One already saved stays as it is, paired or not.
pub fn add(core: &Core, address: &str) -> Result<(), CoreError> {
    let address = parse(address)?.display();
    hosts()?.change(core, |list| {
        if !list.iter().any(|c| c.address == address) {
            list.push(Computer {
                address,
                key: String::new(),
            });
        }
    })
}

/// Stops reading a computer, and which key its address takes. Its cards go with the next
/// read. The key stays paired, so the same computer added again at any address is still
/// the one this phone paired with (#1811).
pub fn forget(core: &Core, address: &str) -> Result<(), CoreError> {
    let address = parse(address)?;
    let shown = address.display();
    let hosts = hosts()?;
    hosts.change(core, |list| list.retain(|c| c.address != shown))?;
    client::pin_host_key(&address, None);
    // The Slint app's own computer goes too, so a later update does not bring it back.
    if hosts.store.settings().address == shown {
        let _ = hosts.store.forget_host();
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
    add(core, address)?;
    let hosts = hosts()?;
    let address = parse(address)?;
    let older = hosts
        .pairing
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(older) = older {
        let host = HostClient::new(hosts.agent.clone(), older.address);
        let _ = host.pair_answer(&older.pairing, false);
    }
    let host = HostClient::new(hosts.agent.clone(), address.clone());
    let pairing = host
        .pair_start(name, || Some(()))
        .map_err(error)?
        .ok_or_else(|| CoreError::internal("the pairing did not start"))?;
    let code = Code {
        code: pairing.shown(),
        host: pairing.host.clone(),
        lasts: pairing.lasts.as_secs(),
    };
    *hosts.pairing.lock().unwrap_or_else(|e| e.into_inner()) = Some(Open { address, pairing });
    Ok(code)
}

/// This phone's answer to the pairing on screen. Trusting waits until the person at the
/// computer answers too, up to two minutes; true once both trusted, and the computer's key
/// is kept from then on.
pub fn trust(core: &Core, trust: bool) -> Result<bool, CoreError> {
    let hosts = hosts()?;
    let open = hosts
        .pairing
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| CoreError::internal("no pairing is under way"))?;
    let host = HostClient::new(hosts.agent.clone(), open.address.clone());
    let paired = match host.pair_answer(&open.pairing, trust) {
        Ok(paired) => paired,
        // Not reached: the code is still on both screens, so another try can answer it.
        Err(e @ HostError::Unreachable(_)) => {
            let mut pairing = hosts.pairing.lock().unwrap_or_else(|e| e.into_inner());
            if pairing.is_none() {
                *pairing = Some(open);
            }
            return Err(error(e));
        }
        Err(e) => return Err(error(e)),
    };
    if paired {
        let shown = open.address.display();
        let key = open.pairing.host_key.to_ascii_lowercase();
        client::pin_host_key(&open.address, Some(&key));
        hosts.change(core, |list| {
            match list.iter_mut().find(|c| c.address == shown) {
                Some(c) => c.key = key.clone(),
                None => list.push(Computer {
                    address: shown.clone(),
                    key: key.clone(),
                }),
            }
        })?;
        // Kept as paired at any address, and by the Slint app's store where that computer
        // is its saved one.
        let _ = hosts.store.keep_host_key(&open.address, &key);
    }
    Ok(paired)
}

/// The core's way to the computers: the Slint app's client.
struct Companion {
    agent: ureq::Agent,
}

impl Companion {
    fn client(&self, base: &str) -> Result<HostClient, CoreError> {
        Ok(HostClient::new(self.agent.clone(), parse(base)?))
    }
}

impl Reach for Companion {
    fn hello(&self, base: &str) -> Result<wire::Hello, CoreError> {
        self.client(base)?.hello().map_err(error)
    }

    fn get(&self, base: &str, path: &str) -> Result<Vec<u8>, CoreError> {
        self.client(base)?.get_bytes(path).map_err(error)
    }

    fn poster(&self, base: &str, series: u64, width: u32) -> Result<Vec<u8>, CoreError> {
        let client = self.client(base)?;
        // Scaled, a poster is far under the client's megabyte; a computer from before
        // scaling sends it whole, which only the poster's own limit takes.
        if width > 0
            && let Ok(bytes) = client.get_bytes(&wire::poster_sized_path(series, width))
        {
            return Ok(bytes);
        }
        client.poster(series).map_err(error)
    }

    fn picture(&self, base: &str, name: &str) -> Result<Vec<u8>, CoreError> {
        self.client(base)?.picture(name).map_err(error)
    }

    fn snapshot(&self, base: &str) -> Result<wire::Snapshot, CoreError> {
        self.client(base)?.snapshot().map_err(error)
    }

    fn post(&self, base: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), CoreError> {
        self.client(base)?.post(path, body).map_err(error)
    }

    fn play_base(&self, base: &str, file: u64) -> Result<String, CoreError> {
        self.client(base)?.stream_base(file).map_err(error)
    }
}

/// The client's error as the core's, with a computer that wants pairing first said so.
fn error(e: HostError) -> CoreError {
    let said = e.to_string();
    match e {
        HostError::Unreachable(_) => CoreError::service("host", "unreachable", said),
        HostError::NotAnibeam(_) => CoreError::service("host", "not-anibeam", said),
        HostError::TooNew(_) => CoreError::service("host", "too-new", said),
        HostError::Gone(_) => CoreError::service("host", "gone", said),
        HostError::Bad(why) if why == anibeam_core::i18n::tr("core-host-pair-first", &[]) => {
            reach::needs_pairing(why)
        }
        HostError::Bad(_) => CoreError::service("host", "refused", said),
    }
}

#[cfg(test)]
mod tests {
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
        let file = dir.join(FILE);
        let list = load(&file, &store);
        assert_eq!(
            list,
            [Computer {
                address: "desk.example:8790".into(),
                key: "ab12".into(),
            }]
        );
        // Once there is a list, it is the list, even an empty one.
        std::fs::write(&file, br#"{"computers": []}"#).unwrap();
        assert!(load(&file, &store).is_empty());
    }

    #[test]
    fn a_fresh_phone_reads_no_computer() {
        let dir = scratch("fresh");
        let store = Store::open(&dir).unwrap();
        assert!(load(&dir.join(FILE), &store).is_empty());
    }

    #[test]
    fn a_computer_that_wants_pairing_says_so() {
        let why = anibeam_core::i18n::tr("core-host-pair-first", &[]);
        let e = error(HostError::Bad(why));
        assert!(matches!(e, CoreError::Service { code, .. } if code == reach::PAIR_FIRST));
        let e = error(HostError::Unreachable("off".into()));
        assert!(matches!(e, CoreError::Service { code, .. } if code == "unreachable"));
    }
}
