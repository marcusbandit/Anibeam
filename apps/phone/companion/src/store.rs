//! What the app keeps in its internal storage, so it shows everything with the host away.
//!
//! ```text
//! <dir>/settings.json        the host address
//! <dir>/cache.json           the last snapshot, and when and from where it came
//! <dir>/anilist.json         airing times AniList gave while the host was away
//! <dir>/posters/<id>         one series' poster as the host sent it
//! <dir>/posters/<id>.tag     its Series::poster tag, written after the image
//! ```
//!
//! Every file is written to a temporary name, synced and renamed over the old one, so a
//! kill mid-write leaves the previous version rather than half a file.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::address::HostAddress;
use crate::anilist::Schedule;
use crate::api::Snapshot;
use crate::client::pin_host_key;

/// The last snapshot and where it came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cache {
    /// The address it was fetched from, as typed in Settings.
    pub address: String,
    /// The host's own name, from its hello ("desktop").
    pub host: String,
    /// The phone's clock when it arrived.
    pub synced_at: i64,
    pub snapshot: Snapshot,
    /// The other Anibeams the host saw on the tailnet at that sync. Empty
    /// from a host older than the list.
    #[serde(default)]
    pub peers: Vec<crate::api::PeerHost>,
    /// Whose progress the host answered with, from its hello. None from a host
    /// older than profiles, and from one that could not name the person.
    #[serde(default)]
    pub profile: Option<crate::api::Profile>,
}

/// Empty until someone types their computer's address in: a fresh install points nowhere.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub address: String,
    /// The key the computer at `address` showed when this phone paired with it (#557):
    /// a hello there with another key is another computer. Empty until paired.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub host_key: String,
}

impl Settings {
    /// The computer to reach, or None when there is none: nothing saved, or it was removed.
    pub fn host(&self) -> Option<crate::address::HostAddress> {
        crate::address::HostAddress::parse(&self.address).ok()
    }
}

/// AniList's schedules, by AniList id, and when they were asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AniListCache {
    /// The last answer that came back. 0 for never.
    pub fetched_at: i64,
    /// The last time it was asked, answered or not. The once-an-hour limit runs off this.
    pub attempted_at: i64,
    #[serde(default)]
    pub error: Option<String>,
    pub shows: BTreeMap<u64, Schedule>,
}

pub struct Store {
    dir: PathBuf,
}

/// Held while settings.json is read, changed and written, and the key it holds pinned: the
/// screen saves the address and a pairing thread saves the key (#1820), each through a
/// `Store` of its own.
static SETTINGS: Mutex<()> = Mutex::new(());

fn settings_turn() -> MutexGuard<'static, ()> {
    SETTINGS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> std::io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(dir.join("posters"))?;
        Ok(Store { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read_json<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        let bytes = fs::read(self.dir.join(name)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn write_json<T: Serialize>(&self, name: &str, value: &T) -> std::io::Result<()> {
        let bytes = serde_json::to_vec(value).map_err(std::io::Error::other)?;
        write_atomic(&self.dir.join(name), &bytes)
    }

    /// The phone's key (#555), made and kept on first use. A key file that does not read
    /// is an error and is left alone: a new key would undo every pairing made with it.
    pub fn device_key(&self) -> std::io::Result<anibeam_host_api::proof::DeviceKey> {
        use anibeam_host_api::proof::{DeviceKey, hex, unhex};
        let path = self.dir.join("device-key");
        match fs::read_to_string(&path) {
            Ok(text) => unhex::<32>(text.trim())
                .map(DeviceKey::from_seed)
                .ok_or_else(|| std::io::Error::other("the device key does not read")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut seed = [0u8; 32];
                getrandom::fill(&mut seed).map_err(|e| std::io::Error::other(e.to_string()))?;
                let key = DeviceKey::from_seed(seed);
                write_atomic(&path, hex(&key.seed()).as_bytes())?;
                Ok(key)
            }
            Err(e) => Err(e),
        }
    }

    /// What More saved. A phone from before #736 that synced on the old built-in address
    /// without ever pressing Save has no settings.json, so it keeps the computer its cache
    /// came from; a fresh install has neither and points nowhere.
    pub fn settings(&self) -> Settings {
        self.read_json("settings.json").unwrap_or_else(|| Settings {
            address: self.cache().map(|c| c.address).unwrap_or_default(),
            host_key: String::new(),
        })
    }

    /// Points the phone at `address`. The same computer keeps its pairing; another one has
    /// none yet.
    pub fn save_host(&self, address: &HostAddress) -> std::io::Result<()> {
        let _turn = settings_turn();
        let old = self.settings();
        let settings = Settings {
            host_key: if old.address == address.display() {
                old.host_key
            } else {
                String::new()
            },
            address: address.display(),
        };
        self.write_json("settings.json", &settings)?;
        pin_host_key(address, Some(&settings.host_key));
        Ok(())
    }

    /// Stops reaching a computer: the phone keeps to its own library.
    pub fn forget_host(&self) -> std::io::Result<()> {
        let _turn = settings_turn();
        self.write_json("settings.json", &Settings::default())
    }

    /// Keeps the key of the computer at `address`, which this phone just paired with.
    /// False, with nothing written, when another computer is the saved one by now.
    pub fn keep_host_key(&self, address: &HostAddress, host_key: &str) -> std::io::Result<bool> {
        let _turn = settings_turn();
        let mut settings = self.settings();
        if settings.address != address.display() {
            return Ok(false);
        }
        settings.host_key = host_key.to_string();
        self.write_json("settings.json", &settings)?;
        pin_host_key(address, Some(host_key));
        Ok(true)
    }

    /// Makes the saved computer keep the key this phone paired with, from the start.
    pub fn pin_saved_host(&self) {
        let _turn = settings_turn();
        let settings = self.settings();
        if let Some(address) = settings.host() {
            pin_host_key(&address, Some(&settings.host_key));
        }
    }

    pub fn cache(&self) -> Option<Cache> {
        self.read_json("cache.json")
    }

    pub fn save_cache(&self, cache: &Cache) -> std::io::Result<()> {
        self.write_json("cache.json", cache)
    }

    /// Keeps the snapshot a sync with `address` brought. False, with nothing written, when
    /// another computer is the saved one by now: its own copy, the one it shows while it is
    /// away, stays.
    pub fn keep_cache(&self, address: &HostAddress, cache: &Cache) -> std::io::Result<bool> {
        let _turn = settings_turn();
        if self.settings().host().as_ref() != Some(address) {
            return Ok(false);
        }
        self.save_cache(cache)?;
        Ok(true)
    }

    pub fn anilist(&self) -> AniListCache {
        self.read_json("anilist.json").unwrap_or_default()
    }

    pub fn save_anilist(&self, anilist: &AniListCache) -> std::io::Result<()> {
        self.write_json("anilist.json", anilist)
    }

    fn poster_file(&self, series_id: u64) -> PathBuf {
        self.dir.join("posters").join(series_id.to_string())
    }

    fn tag_file(&self, series_id: u64) -> PathBuf {
        self.dir.join("posters").join(format!("{series_id}.tag"))
    }

    fn source_file(&self, series_id: u64) -> PathBuf {
        self.dir.join("posters").join(format!("{series_id}.from"))
    }

    /// Whether the poster on disk came from the computer at `address`, whose snapshot gives it
    /// `tag` now. Series ids on two computers overlap, so another one's never counts. An older
    /// picture of this one's does: it stands in until the new one is fetched. A poster saved
    /// before its computer was written down counts only by its tag.
    pub fn poster_is_from(&self, series_id: u64, address: &str, tag: &str) -> bool {
        match fs::read_to_string(self.source_file(series_id)) {
            Ok(from) => from == address,
            Err(_) => self.poster_tag(series_id).as_deref() == Some(tag),
        }
    }

    /// The tag of the poster on disk, when there is a whole one.
    pub fn poster_tag(&self, series_id: u64) -> Option<String> {
        fs::read_to_string(self.tag_file(series_id)).ok()
    }

    pub fn poster(&self, series_id: u64) -> Option<Vec<u8>> {
        self.poster_tag(series_id)?;
        fs::read(self.poster_file(series_id)).ok()
    }

    /// The image and the computer it came from first, then its tag: a tag on disk always means
    /// what is beside it is the poster it names.
    pub fn save_poster(
        &self,
        series_id: u64,
        address: &str,
        tag: &str,
        bytes: &[u8],
    ) -> std::io::Result<()> {
        let _ = fs::remove_file(self.tag_file(series_id));
        write_atomic(&self.poster_file(series_id), bytes)?;
        write_atomic(&self.source_file(series_id), address.as_bytes())?;
        write_atomic(&self.tag_file(series_id), tag.as_bytes())
    }

    /// Deletes the posters of series that are no longer in the library.
    pub fn prune_posters(&self, keep: &HashSet<u64>) {
        let Ok(entries) = fs::read_dir(self.dir.join("posters")) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let id = name.split('.').next().and_then(|s| s.parse::<u64>().ok());
            if id.is_none_or(|id| !keep.contains(&id)) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Every file the companion keeps goes through the core's atomic write (#575): one name per
/// file, each save of it waits its turn, a failed one removes its half-written copy, and the
/// bytes reach the disk before the rename. The private variant also keeps the device key's
/// seed readable by this app alone.
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    anibeam_foundation::atomic_file::write_private(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cache_saved_before_the_peer_list_still_reads() {
        let mut old = serde_json::to_value(Cache::default()).unwrap();
        old.as_object_mut().unwrap().remove("peers");
        let cache: Cache = serde_json::from_value(old).unwrap();
        assert!(cache.peers.is_empty());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anibeam-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_device_key_is_made_once_and_never_replaced() {
        let store = Store::open(scratch("key")).unwrap();
        let first = store.device_key().unwrap().public();
        assert_eq!(store.device_key().unwrap().public(), first);
        let reopened = Store::open(store.dir().to_path_buf()).unwrap();
        assert_eq!(reopened.device_key().unwrap().public(), first);

        fs::write(store.dir().join("device-key"), "not a key").unwrap();
        assert!(store.device_key().is_err());
        assert_eq!(
            fs::read_to_string(store.dir().join("device-key")).unwrap(),
            "not a key",
            "a key that does not read is left for a person to look at"
        );
    }

    #[test]
    fn a_store_from_before_settings_keeps_the_computer_its_cache_came_from() {
        let store = Store::open(scratch("upgrade")).unwrap();
        let snapshot: Snapshot = serde_json::from_str(include_str!(
            "../../../../crates/host-api/fixtures/snapshot.json"
        ))
        .unwrap();
        let cache = Cache {
            address: "desktop:8790".into(),
            host: "desktop".into(),
            synced_at: 1_792_242_100,
            snapshot,
            peers: Vec::new(),
            profile: None,
        };
        store.save_cache(&cache).unwrap();
        assert_eq!(store.settings().address, "desktop:8790");
        store.forget_host().unwrap();
        assert_eq!(
            store.settings().host(),
            None,
            "a removed computer stays removed"
        );
    }

    #[test]
    fn a_pairing_key_is_kept_only_for_the_computer_that_is_saved() {
        let store = Store::open(scratch("host-key")).unwrap();
        let at = |text: &str| HostAddress::parse(text).unwrap();
        let (desk, attic) = (at("desk.example:8790"), at("attic.example:8790"));
        assert!(!store.keep_host_key(&desk, "aa").unwrap(), "none is saved");
        assert_eq!(store.settings(), Settings::default());

        store.save_host(&desk).unwrap();
        // A pairing thread writes through a store of its own.
        let other = Store::open(store.dir().to_path_buf()).unwrap();
        assert!(other.keep_host_key(&desk, "aa").unwrap());
        store.save_host(&desk).unwrap();
        assert_eq!(store.settings().host_key, "aa", "saved again, still paired");

        store.save_host(&attic).unwrap();
        assert_eq!(store.settings().host_key, "", "another computer");
        assert!(!other.keep_host_key(&desk, "aa").unwrap());
        assert_eq!(store.settings().address, attic.display());
    }

    #[test]
    fn a_late_answer_never_replaces_the_saved_computers_snapshot() {
        let store = Store::open(scratch("late-answer")).unwrap();
        let at = |text: &str| HostAddress::parse(text).unwrap();
        let (desk, attic) = (at("desk.example:8790"), at("attic.example:8790"));
        let from = |address: &HostAddress| Cache {
            address: address.display(),
            ..Cache::default()
        };
        store.save_host(&desk).unwrap();
        assert!(store.keep_cache(&desk, &from(&desk)).unwrap());
        // The attic answers after the desk was saved again, then after none is.
        assert!(!store.keep_cache(&attic, &from(&attic)).unwrap());
        assert_eq!(store.cache().unwrap().address, desk.display());
        store.forget_host().unwrap();
        assert!(!store.keep_cache(&attic, &from(&attic)).unwrap());
        assert_eq!(store.cache().unwrap().address, desk.display());
    }

    #[test]
    fn a_poster_counts_for_its_own_computer_even_when_its_tag_is_old() {
        let store = Store::open(scratch("poster-from")).unwrap();
        store.save_poster(1, "desk:8790", "old", b"image").unwrap();
        assert!(store.poster_is_from(1, "desk:8790", "new"));
        assert!(!store.poster_is_from(1, "attic:8790", "old"));
        // One saved before the computer was written down.
        fs::remove_file(store.source_file(1)).unwrap();
        assert!(store.poster_is_from(1, "desk:8790", "old"));
        assert!(!store.poster_is_from(1, "desk:8790", "new"));
    }

    #[test]
    fn posters_are_whole_or_absent_and_prune_drops_strangers() {
        let store = Store::open(scratch("posters")).unwrap();
        store
            .save_poster(12, "desk:8790", "abc", b"jpeg bytes")
            .unwrap();
        store
            .save_poster(3, "desk:8790", "def", b"png bytes")
            .unwrap();
        assert_eq!(store.poster_tag(12).as_deref(), Some("abc"));
        assert_eq!(store.poster(12).unwrap(), b"jpeg bytes");
        // An image without its tag is half a write: not a poster.
        fs::remove_file(store.tag_file(3)).unwrap();
        assert!(store.poster(3).is_none());
        store.prune_posters(&HashSet::from([12]));
        assert!(store.poster_file(12).exists());
        assert!(!store.poster_file(3).exists());
        assert!(!store.source_file(3).exists());
    }
}
