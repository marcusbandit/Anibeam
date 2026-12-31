//! This Anibeam's own key, the keys it is paired with, and the proofs it has
//! already seen (#555). The scheme itself is `anibeam_host_api::proof`.
//!
//! The key is made once and kept in its own owner-only file beside the
//! database, not in the keyring: a keyring still locked at start would read
//! as no key, and a new key would undo every pairing. The paired keys are
//! kept in the store; pairing (#557) is what adds them. A request may carry a
//! proof: one that does not check out is refused whatever its address, one
//! from a paired key is known to be that device, and one from any other key
//! changes nothing, so only a paired key's nonces are kept.

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_host_api::proof::{self, DeviceKey, ProofError};
use serde::{Deserialize, Serialize};

use crate::Host;
use crate::trust::Tailnet;
use anibeam_contract::CoreError;
use anibeam_foundation::store::settings;
use anibeam_foundation::sync::recover;
use anibeam_foundation::trust::{Asker, TailnetUser};

/// More fresh proofs than this at once and new ones are refused, so a
/// paired device signing as fast as it can cannot grow the list without end.
const SEEN_MAX: usize = 100_000;
/// After the key could not be read or made, how long before trying again,
/// so a broken file is not read on every request.
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// How many seconds a client's idea of this machine's clock may lag: it hears whole
/// seconds, and a moment late.
const CLOCKS: i64 = 2;

/// One Anibeam this one is paired with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paired {
    /// Its public key, in hex.
    pub key: String,
    /// Its name, as it said at pairing.
    pub name: String,
    /// When it paired, Unix seconds; 0 for a pairing older than the field.
    #[serde(default)]
    pub at: i64,
    /// Whose device it is, as this machine last saw it. None for a pairing
    /// kept before this was: such a device is answered off the tailnet only
    /// once a signed request over the tailnet says whose it is.
    #[serde(default)]
    pub whose: Option<Whose>,
}

/// Whose device a paired key is (#558). Off the tailnet only the key says who
/// asks, so what the tailnet said of the device is kept beside it: another
/// person's phone stays theirs on the home network, and a device switched off
/// stays off there. The default is the owner's own, never seen on the tailnet:
/// one paired on the home network, where the owner tapping Trust is all there
/// is to go by.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whose {
    /// Its stable Tailscale id, the one the switches in Settings go by.
    #[serde(default)]
    pub node: Option<String>,
    /// The Tailscale user it belongs to, the owner included: a tagged machine can
    /// get another owner (#663). None when the tailnet named nobody, as for a
    /// tagged device, which is the owner's.
    #[serde(default)]
    pub user: Option<PersonKept>,
    /// Who that was to this machine then.
    #[serde(default)]
    pub was: Was,
}

/// Who the user of a paired device was to this machine when it was last seen on
/// the tailnet: what goes while this machine cannot tell whose it is itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Was {
    #[default]
    Owner,
    Other,
    /// This machine, tagged, had nobody picked as its owner.
    Undecided,
}

/// A Tailscale user as kept beside a paired key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonKept {
    pub id: String,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub name: String,
}

impl Whose {
    /// Whether a request over the tailnet may change what is kept to `seen`: a
    /// device never seen there may turn out to be anyone's, the tailnet may say
    /// something new of the same device, and a person's device may get another
    /// Tailscale id. Another person's device never takes it over; that takes
    /// pairing again.
    fn may_become(&self, seen: &Whose) -> bool {
        let id = |w: &Whose| w.user.as_ref().map(|u| u.id.clone());
        self.node.is_none() || self.node == seen.node || id(self) == id(seen)
    }

    /// Whether the device is on the tailnet no more, as last read. Not when it was
    /// never seen there, nor while the tailnet does not say.
    fn left(&self, tailnet: Option<&Tailnet>) -> bool {
        self.node
            .as_deref()
            .zip(tailnet)
            .is_some_and(|(node, t)| t.lacks(node))
    }

    /// Who a request from this device is answered as, when this machine
    /// belongs to the Tailscale user `me`. While that is not known it is who the
    /// device was before, and nobody for one seen while nobody was picked.
    pub fn asker(&self, me: Option<&str>) -> Asker {
        // Before the missing user: a tagged device names none either, and it was no more
        // than anybody else's while nobody was picked (#1830).
        if me.is_none() && self.was == Was::Undecided {
            return Asker::Unknown;
        }
        let Some(user) = &self.user else {
            return Asker::Owner;
        };
        let owners = match me {
            Some(me) => user.id == me,
            None => self.was == Was::Owner,
        };
        if owners {
            return Asker::Owner;
        }
        Asker::Person(TailnetUser {
            id: user.id.clone(),
            login: user.login.clone(),
            name: user.name.clone(),
        })
    }
}

/// What a request's proof says about who sent it.
#[derive(Clone, Debug, PartialEq)]
pub enum Proof {
    /// No proof, or this machine has no key to check one against: the
    /// request is judged by its address alone.
    None,
    /// A good proof from a device this one is paired with: its key and name.
    Paired { key: String, name: String },
    /// A good proof from a key this one is not paired with.
    Unpaired { key: String },
    /// A proof that does not check out, and what the device is told.
    Refused(&'static str),
}

pub struct Keys {
    /// Held while the key is read or made, so two first requests make one.
    mine: Mutex<Mine>,
    paired: Mutex<Vec<Paired>>,
    /// Held while the list changes in the store and then in `paired`, so two
    /// changes at once cannot leave the older list in memory, and with it a
    /// device that was just unpaired.
    changing: Mutex<()>,
    seen: Mutex<Seen>,
    /// When this core started to remember them.
    since: Instant,
    /// The device whose pairing was last taken, and whose it was then.
    asking: Mutex<Option<(String, Whose)>>,
}

#[derive(Default)]
struct Mine {
    key: Option<Arc<DeviceKey>>,
    tried: Option<Instant>,
}

/// The paired keys' nonces still fresh, oldest first by when this machine
/// saw them.
#[derive(Default)]
struct Seen {
    ids: HashSet<(String, String)>,
    order: VecDeque<(i64, (String, String))>,
}

impl Default for Keys {
    fn default() -> Self {
        Keys::new()
    }
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            mine: Mutex::new(Mine::default()),
            paired: Mutex::new(Vec::new()),
            changing: Mutex::new(()),
            seen: Mutex::new(Seen::default()),
            since: Instant::now(),
            asking: Mutex::new(None),
        }
    }

    /// How long this core has remembered the proofs it answered ([`Keys::judge`]).
    pub fn up(&self) -> Duration {
        self.since.elapsed()
    }

    /// Notes whose device `key` is as its pairing starts, for when both sides
    /// trust it. None when nothing says.
    pub fn asks(&self, key: &str, whose: Option<Whose>) {
        *recover(&self.asking) = whose.map(|whose| (key.to_ascii_lowercase(), whose));
    }

    /// Whose device `key` was when its pairing started.
    pub fn asked(&self, key: &str) -> Option<Whose> {
        recover(&self.asking)
            .as_ref()
            .filter(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, whose)| whose.clone())
    }

    /// Whose device the paired `key` is. None when it is not paired, or this
    /// machine never learnt whose it is.
    pub fn whose(&self, key: &str) -> Option<Whose> {
        recover(&self.paired)
            .iter()
            .find(|p| p.key.eq_ignore_ascii_case(key))
            .and_then(|p| p.whose.clone())
    }

    /// This machine's key, kept at `path` and made there on first use. None
    /// when it can be neither read nor made, and then not tried again for
    /// `RETRY_AFTER`. Reads the file the first time.
    pub fn mine(&self, path: &Path) -> Option<Arc<DeviceKey>> {
        let mut mine = recover(&self.mine);
        if let Some(key) = &mine.key {
            return Some(key.clone());
        }
        if mine.tried.is_some_and(|at| at.elapsed() < RETRY_AFTER) {
            return None;
        }
        mine.tried = Some(Instant::now());
        mine.key = load_or_make(path).map(Arc::new);
        mine.key.clone()
    }

    /// This machine's key if it was already read, without touching the file.
    pub fn mine_now(&self) -> Option<Arc<DeviceKey>> {
        recover(&self.mine).key.clone()
    }

    /// Uses `key` as this machine's key, for a test.
    pub fn set_mine(&self, key: DeviceKey) {
        recover(&self.mine).key = Some(Arc::new(key));
    }

    pub fn set_paired(&self, list: Vec<Paired>) {
        *recover(&self.paired) = list;
    }

    pub fn paired(&self) -> Vec<Paired> {
        recover(&self.paired).clone()
    }

    /// Whether this machine is paired with the device whose key is `key`.
    pub fn is_paired(&self, key: &str) -> bool {
        recover(&self.paired)
            .iter()
            .any(|p| p.key.eq_ignore_ascii_case(key))
    }

    /// What the proof in `header`, if any, says of a `method` request for
    /// `path` at this machine's time `now`. With `up`, one made longer ago than that
    /// is refused: the core before this one may have answered it already, and this one
    /// did not see that.
    pub fn judge(
        &self,
        header: Option<&str>,
        method: &str,
        path: &str,
        now: i64,
        up: Option<Duration>,
    ) -> Proof {
        let (Some(header), Some(mine)) = (header, self.mine_now()) else {
            return Proof::None;
        };
        let proven = match proof::check(header, &mine.public(), method, path, now) {
            Ok(proven) => proven,
            Err(ProofError::Unreadable) => return Proof::Refused(UNREADABLE),
            Err(ProofError::Forged) => return Proof::Refused(FORGED),
            Err(ProofError::Stale) => return Proof::Refused(STALE),
        };
        let paired = recover(&self.paired)
            .iter()
            .find(|p| p.key == proven.key)
            .map(|p| p.name.clone());
        // Another key's proof opens nothing, so replaying it gains nothing
        // either, and keeping its nonce would let anyone fill the list.
        let Some(name) = paired else {
            return Proof::Unpaired { key: proven.key };
        };
        let age = now.saturating_sub(proven.time);
        if up.is_some_and(|up| age > up.as_secs() as i64 + CLOCKS) {
            return Proof::Refused(STALE);
        }
        let mut seen = recover(&self.seen);
        // A proof is fresh for `FRESH_FOR` either side of its time, so one
        // seen here more than twice that long ago can no longer come again.
        let horizon = now.saturating_sub(2 * proof::FRESH_FOR);
        while seen.order.front().is_some_and(|(at, _)| *at < horizon) {
            if let Some((_, id)) = seen.order.pop_front() {
                seen.ids.remove(&id);
            }
        }
        let key = proven.key.clone();
        let id = (proven.key, proven.nonce);
        if seen.ids.contains(&id) {
            return Proof::Refused(REPLAYED);
        }
        if seen.ids.len() >= SEEN_MAX {
            return Proof::Refused(BUSY);
        }
        seen.ids.insert(id.clone());
        seen.order.push_back((now, id));
        Proof::Paired { key, name }
    }
}

const UNREADABLE: &str = "That request's proof of its device could not be read.";
const FORGED: &str = "That request's proof of its device did not check out.";
const STALE: &str =
    "That request's proof of its device is too old. Check the clock on that device.";
const REPLAYED: &str = "That request's proof of its device was already used.";
const BUSY: &str = "Too many requests at once. Try again in a moment.";

fn load_or_make(path: &Path) -> Option<DeviceKey> {
    match std::fs::read_to_string(path) {
        Ok(text) => match proof::unhex::<32>(text.trim()) {
            Some(seed) => Some(DeviceKey::from_seed(seed)),
            // A key that does not read is left for a person to look at, not
            // replaced: another key would undo every pairing made with it.
            None => {
                tracing::warn!(
                    "host: the device key at {} does not read; requests go unsigned",
                    path.display()
                );
                None
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let key = DeviceKey::from_seed(rand::random::<[u8; 32]>());
            match anibeam_foundation::atomic_file::write_private(path, proof::hex(&key.seed())) {
                Ok(()) => Some(key),
                Err(e) => {
                    tracing::warn!("host: the device key could not be stored: {e}");
                    None
                }
            }
        }
        Err(e) => {
            tracing::warn!("host: the device key could not be read: {e}");
            None
        }
    }
}

/// Reads the paired keys from the store into the host.
pub fn load(host: &Host) {
    let _changing = recover(&host.keys.changing);
    match host
        .services
        .store
        .read(|c| settings::get_or_default::<Vec<Paired>>(c, settings::PAIRED_DEVICES))
    {
        Ok(list) => host.keys.set_paired(list),
        // The list stays as it was rather than forgetting every pairing.
        Err(e) => tracing::warn!("host: the paired devices could not be read: {e}"),
    }
}

/// Pairs with the device whose public key is `key`, under `name`, or renames
/// it when already paired. Kept in the store, newest last. A device paired
/// before stays whose it was when its new pairing says nothing of that, as from
/// off the tailnet or while `tailscale` could not be read. One that has left the
/// tailnet and pairs from off it is like a new one there: the owner's.
pub fn pair(host: &Host, key: &str, name: &str, whose: Option<Whose>) -> Result<(), CoreError> {
    let Some(bytes) = proof::unhex::<32>(key) else {
        return Err(CoreError::Invalid {
            field: "key".into(),
            message: anibeam_contract::i18n::tr(
                "core-host-not-a-key",
                &[("key", format!("{key:?}").into())],
            ),
        });
    };
    let mut entry = Paired {
        key: proof::hex(&bytes),
        name: name.to_string(),
        at: anibeam_foundation::time::now_secs(),
        whose,
    };
    let _changing = recover(&host.keys.changing);
    let tailnet = host.tailnet_now();
    let list = host.services.store.write(move |c| {
        let mut list: Vec<Paired> = settings::get_or_default(c, settings::PAIRED_DEVICES)?;
        let known = list
            .iter()
            .find(|p| p.key == entry.key)
            .and_then(|p| p.whose.clone());
        let keeps = match (&entry.whose, &known) {
            (_, None) => false,
            (None, _) => true,
            (Some(new), Some(known)) => new.node.is_none() && !known.left(tailnet.as_deref()),
        };
        if keeps {
            entry.whose = known;
        }
        list.retain(|p| p.key != entry.key);
        list.push(entry);
        settings::set(c, settings::PAIRED_DEVICES, &list)?;
        Ok(list)
    })?;
    host.keys.set_paired(list);
    Ok(())
}

/// Keeps whose device the paired `key` is, as a signed request over the
/// tailnet just showed. Writes only when that is news, and never moves a known
/// device to another person (`Whose::may_become`) while the tailnet still lists
/// it: this machine and the device may both have moved to another account.
pub fn learn(host: &Host, key: &str, whose: Whose) -> Result<(), CoreError> {
    if host.keys.whose(key).as_ref() == Some(&whose) {
        return Ok(());
    }
    let _changing = recover(&host.keys.changing);
    if let Some(kept) = host.keys.whose(key)
        && !kept.may_become(&whose)
        && !kept.left(host.tailnet_now().as_deref())
    {
        tracing::debug!(
            "host: a paired key came from another person's device; it stays whose it was"
        );
        return Ok(());
    }
    let key = key.to_ascii_lowercase();
    let list = host.services.store.write(move |c| {
        let mut list: Vec<Paired> = settings::get_or_default(c, settings::PAIRED_DEVICES)?;
        for p in list.iter_mut().filter(|p| p.key == key) {
            p.whose = Some(whose.clone());
        }
        settings::set(c, settings::PAIRED_DEVICES, &list)?;
        Ok(list)
    })?;
    host.keys.set_paired(list);
    Ok(())
}

/// Forgets the pairing with `key`.
pub fn unpair(host: &Host, key: &str) -> Result<(), CoreError> {
    let key = key.to_ascii_lowercase();
    let _changing = recover(&host.keys.changing);
    let list = host.services.store.write(move |c| {
        let mut list: Vec<Paired> = settings::get_or_default(c, settings::PAIRED_DEVICES)?;
        list.retain(|p| p.key != key);
        settings::set(c, settings::PAIRED_DEVICES, &list)?;
        Ok(list)
    })?;
    host.keys.set_paired(list);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn keys() -> (Keys, String) {
        let k = Keys::new();
        k.set_mine(DeviceKey::from_seed([9; 32]));
        let host = k.mine_now().unwrap().public();
        (k, host)
    }

    fn phone() -> DeviceKey {
        DeviceKey::from_seed([7; 32])
    }

    fn pair_phone(k: &Keys) {
        k.set_paired(vec![Paired {
            key: phone().public(),
            name: "pixel".into(),
            at: 0,
            whose: None,
        }]);
    }

    fn whose(node: Option<&str>, user: Option<&str>, was: Was) -> Whose {
        Whose {
            node: node.map(str::to_string),
            user: user.map(|id| PersonKept {
                id: id.into(),
                login: String::new(),
                name: String::new(),
            }),
            was,
        }
    }

    #[test]
    fn a_known_device_stays_its_persons_until_it_pairs_again() {
        let owners = whose(Some("nPhone"), Some("100"), Was::Owner);
        let friends = whose(Some("nTablet"), Some("200"), Was::Other);
        assert!(!owners.may_become(&friends));
        assert!(!friends.may_become(&owners));
        let new_id = whose(Some("nNew"), Some("100"), Was::Owner);
        assert!(owners.may_become(&new_id));
        // The same device, which the tailnet now gives to somebody else.
        assert!(owners.may_become(&whose(Some("nPhone"), Some("200"), Was::Other)));
        // Paired at home and never seen on the tailnet: that says whose it is.
        assert!(Whose::default().may_become(&friends));
    }

    #[test]
    fn a_device_is_its_users_whoever_this_machine_belongs_to() {
        let person = |a, id: &str| matches!(a, Asker::Person(u) if u.id == id);
        let owners = whose(Some("nPhone"), Some("100"), Was::Owner);
        assert_eq!(owners.asker(Some("100")), Asker::Owner);
        // A tagged machine got another owner, and this one's device is still theirs.
        assert!(person(owners.asker(Some("200")), "100"));
        let friends = whose(Some("nTablet"), Some("200"), Was::Other);
        assert!(person(friends.asker(Some("100")), "200"));
        assert_eq!(friends.asker(Some("200")), Asker::Owner);
        // Before this machine knows whose it is, as when Tailscale is stopped.
        assert_eq!(owners.asker(None), Asker::Owner);
        assert!(person(friends.asker(None), "200"));
        let early = whose(Some("nPhone"), Some("200"), Was::Undecided);
        assert_eq!(early.asker(None), Asker::Unknown);
        assert_eq!(early.asker(Some("200")), Asker::Owner);
        assert!(person(early.asker(Some("100")), "200"));
        // Nobody's by name, a tagged device or one never seen there: the owner's.
        assert_eq!(Whose::default().asker(Some("100")), Asker::Owner);
        assert_eq!(Whose::default().asker(None), Asker::Owner);
        // But a tagged one kept while nobody was picked waits for the pick as the rest do.
        let tagged = whose(Some("nNas"), None, Was::Undecided);
        assert_eq!(tagged.asker(None), Asker::Unknown);
        assert_eq!(tagged.asker(Some("100")), Asker::Owner);
    }

    #[test]
    fn a_proof_from_before_this_core_started_is_refused_where_it_could_be_read() {
        let (k, host) = keys();
        pair_phone(&k);
        let up = |secs| Some(Duration::from_secs(secs));
        let made = |nonce: &str| phone().sign(&host, NOW - 60, nonce, "GET", "/");
        assert_eq!(
            k.judge(Some(&made("a1")), "GET", "/", NOW, up(30)),
            Proof::Refused(STALE)
        );
        let good = |p| matches!(p, Proof::Paired { .. });
        assert!(good(k.judge(Some(&made("a1")), "GET", "/", NOW, up(60))));
        assert!(good(k.judge(Some(&made("a2")), "GET", "/", NOW, None)));
        // A clock a little behind is no reason to refuse the first requests.
        let first = phone().sign(&host, NOW - 1, "a3", "GET", "/");
        assert!(good(k.judge(Some(&first), "GET", "/", NOW, up(0))));
    }

    #[test]
    fn a_good_proof_from_another_key_is_only_unpaired_and_never_kept() {
        let (k, host) = keys();
        let h = phone().sign(&host, NOW, "a1", "GET", "/");
        let unpaired = Proof::Unpaired {
            key: phone().public(),
        };
        assert_eq!(k.judge(Some(&h), "GET", "/", NOW, None), unpaired);
        // Its replay opens nothing either, and nothing of it was kept.
        assert_eq!(k.judge(Some(&h), "GET", "/", NOW, None), unpaired);
        assert!(recover(&k.seen).ids.is_empty());
    }

    #[test]
    fn a_paired_proof_used_twice_is_refused_the_second_time() {
        let (k, host) = keys();
        pair_phone(&k);
        let h = phone().sign(&host, NOW, "a1", "GET", "/");
        assert_eq!(
            k.judge(Some(&h), "GET", "/", NOW, None),
            Proof::Paired {
                key: phone().public(),
                name: "pixel".into()
            }
        );
        assert_eq!(
            k.judge(Some(&h), "GET", "/", NOW + 1, None),
            Proof::Refused(REPLAYED)
        );
    }

    #[test]
    fn a_nonce_is_forgotten_once_its_proof_could_not_come_again() {
        let (k, host) = keys();
        pair_phone(&k);
        let first = phone().sign(&host, NOW, "a1", "GET", "/");
        assert!(matches!(
            k.judge(Some(&first), "GET", "/", NOW, None),
            Proof::Paired { .. }
        ));
        let later = NOW + 2 * proof::FRESH_FOR + 1;
        let next = phone().sign(&host, later, "a2", "GET", "/");
        assert!(matches!(
            k.judge(Some(&next), "GET", "/", later, None),
            Proof::Paired { .. }
        ));
        assert_eq!(recover(&k.seen).ids.len(), 1, "the first nonce went");
    }

    #[test]
    fn a_bad_proof_is_refused_and_says_why_and_no_proof_is_none() {
        let (k, host) = keys();
        let wrong_host = phone().sign(&phone().public(), NOW, "a1", "GET", "/");
        assert_eq!(
            k.judge(Some(&wrong_host), "GET", "/", NOW, None),
            Proof::Refused(FORGED)
        );
        let old = phone().sign(&host, NOW - proof::FRESH_FOR - 60, "a2", "GET", "/");
        assert_eq!(
            k.judge(Some(&old), "GET", "/", NOW, None),
            Proof::Refused(STALE)
        );
        assert_eq!(
            k.judge(Some("v9 x"), "GET", "/", NOW, None),
            Proof::Refused(UNREADABLE)
        );
        // Without a proof, or without a key here, the address decides.
        assert_eq!(k.judge(None, "GET", "/", NOW, None), Proof::None);
        let keyless = Keys::new();
        let h = phone().sign(&host, NOW, "a1", "GET", "/");
        assert_eq!(keyless.judge(Some(&h), "GET", "/", NOW, None), Proof::None);
    }

    #[test]
    fn the_key_file_is_made_once_owner_only_and_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("device-key");
        let first = Keys::new().mine(&path).unwrap().public();
        let again = Keys::new().mine(&path).unwrap().public();
        assert_eq!(first, again);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "owner only, {mode:o}");
        }

        // A key file that does not read is left alone, and not read on
        // every request.
        let path = dir.path().join("broken-key");
        std::fs::write(&path, "not a key").unwrap();
        let k = Keys::new();
        assert!(k.mine(&path).is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not a key");
        // Fixed on disk, it still waits out the pause before the next try.
        std::fs::write(&path, proof::hex(&[5; 32])).unwrap();
        assert!(k.mine(&path).is_none());
        assert!(Keys::new().mine(&path).is_some());
    }
}
