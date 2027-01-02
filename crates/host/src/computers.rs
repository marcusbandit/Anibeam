//! The computers a person saved for this device to read (#1919): the list on disk, adding
//! and forgetting one, pairing with one, and the client the core reaches them through.
//!
//! The list is a JSON file the shell names (`Core::use_computers`). The first time it is
//! missing it is made from a seed the shell hands over (on the phone, the computer its
//! Slint app saved, with the key it paired with), so nobody pairs again after an update.
//! Requests go through `anibeam_host_client` ([`Through`]): it finds the computer on the
//! tailnet or the home network, signs where the computer reads proofs, holds a computer to
//! the key it paired with, and asks for a ticket where the player needs one.
//!
//! The calls (#2353) are here too: the list with this computer first ([`list`]), a test of
//! one address ([`test`]), which libraries are shown ([`set_shown`]), and the one sweep of
//! the tailnet a desktop that read it before starts its list with ([`seed_from_tailnet`]).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use anibeam_contract::{
    ComputerTest, CoreError, EventBody, LibrarySource, Reply, SourceState, Stage,
};
use anibeam_foundation::prefs;
use anibeam_host_api as wire;
use anibeam_host_client::address::HostAddress;
use anibeam_host_client::client::{self, HostClient, HostError, Pairing};
use serde::{Deserialize, Serialize};

use crate::Host;
use crate::libraries::{self, Pick};
use crate::reach::{self, Computer, PairOffer, Reach};

/// The file as it is kept.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    computers: Vec<Computer>,
}

/// The saved computers, once a shell named their file, and the pairing under way.
#[derive(Default)]
pub struct Computers {
    kept: Mutex<Option<Kept>>,
    pairing: Mutex<Option<Open>>,
}

struct Kept {
    file: PathBuf,
    list: Vec<Computer>,
    reach: Arc<dyn Reach>,
    /// There was no file when it was opened, and no sweep has started the list since.
    fresh: bool,
}

/// The pairing whose code is on both screens: where, and the key the computer showed.
struct Open {
    address: HostAddress,
    host_key: String,
}

/// What [`Computers::open`] made: the way to the computers and the list, for the core to
/// take, and why the device key did not read, if it did not.
pub struct Opened {
    pub reach: Arc<dyn Reach>,
    pub list: Vec<Computer>,
    pub key: Result<(), String>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn not_read() -> CoreError {
    CoreError::internal("the computers are not read yet")
}

/// The address as it is kept, or why it does not read.
fn parse(address: &str) -> Result<HostAddress, CoreError> {
    HostAddress::parse(address).map_err(|why| CoreError::invalid("address", why))
}

impl Computers {
    /// Signs with the device key in `key_dir`, reads the list in `file` (or takes `seed`
    /// when there is none yet), and holds each computer to the key it paired with.
    pub fn open(&self, file: PathBuf, key_dir: &Path, seed: Option<Computer>) -> Opened {
        let key = match anibeam_host_client::device_key(key_dir) {
            Ok(key) => {
                client::use_device_key(key);
                Ok(())
            }
            // Unsigned, a computer on the tailnet still answers; one on the home network
            // wants pairing, which this key would have done.
            Err(e) => Err(e.to_string()),
        };
        let fresh = !file.exists();
        let list = load(&file, seed);
        let reach: Arc<dyn Reach> = Arc::new(Through::new());
        for c in &list {
            reach.pin(&c.base(), Some(&c.key));
        }
        *lock(&self.kept) = Some(Kept {
            file,
            list: list.clone(),
            reach: reach.clone(),
            fresh,
        });
        Opened { reach, list, key }
    }

    /// Reaches the computers through `reach` from now on, for a test's stand-in.
    pub fn set_reach(&self, reach: Arc<dyn Reach>) {
        if let Some(kept) = lock(&self.kept).as_mut() {
            kept.reach = reach;
        }
    }

    /// Whether the list had no file when it was opened and no sweep has started it since;
    /// true once, for the one sweep.
    fn take_fresh(&self) -> bool {
        lock(&self.kept)
            .as_mut()
            .is_some_and(|k| std::mem::replace(&mut k.fresh, false))
    }

    fn reach(&self) -> Result<Arc<dyn Reach>, CoreError> {
        lock(&self.kept)
            .as_ref()
            .map(|k| k.reach.clone())
            .ok_or_else(not_read)
    }

    /// Changes the list, writes it, and hands it to `apply`, all under the list's lock: two
    /// changes at once land one after the other, the file and the core with both.
    fn change(
        &self,
        apply: impl FnOnce(Vec<Computer>),
        edit: impl FnOnce(&mut Vec<Computer>),
    ) -> Result<(), CoreError> {
        self.change_when(|_| true, apply, edit).map(|_| ())
    }

    /// [`Computers::change`], only when `when` holds for the list as kept, asked under the
    /// same lock. Whether it changed.
    fn change_when(
        &self,
        when: impl FnOnce(&Kept) -> bool,
        apply: impl FnOnce(Vec<Computer>),
        edit: impl FnOnce(&mut Vec<Computer>),
    ) -> Result<bool, CoreError> {
        let mut kept = lock(&self.kept);
        let kept = kept.as_mut().ok_or_else(not_read)?;
        if !when(kept) {
            return Ok(false);
        }
        let mut next = kept.list.clone();
        edit(&mut next);
        let bytes = serde_json::to_vec(&Saved {
            computers: next.clone(),
        })?;
        anibeam_foundation::atomic_file::write_private(&kept.file, &bytes)
            .map_err(|e| CoreError::internal(format!("computers: {e}")))?;
        kept.list = next.clone();
        apply(next);
        Ok(true)
    }

    /// Saves a computer to read. One already saved stays as it is, paired or not.
    pub fn add(&self, address: &str, apply: impl FnOnce(Vec<Computer>)) -> Result<(), CoreError> {
        let address = parse(address)?.display();
        self.change(apply, |list| {
            if !list.iter().any(|c| c.address == address) {
                list.push(Computer {
                    address,
                    key: String::new(),
                });
            }
        })
    }

    /// Stops reading a computer, and forgets its key. Its cards go with the next read.
    pub fn forget(
        &self,
        address: &str,
        apply: impl FnOnce(Vec<Computer>),
    ) -> Result<(), CoreError> {
        let address = parse(address)?;
        let shown = address.display();
        let reach = self.reach()?;
        self.change(apply, |list| list.retain(|c| c.address != shown))?;
        reach.pin(&address.base_url(), None);
        Ok(())
    }

    /// Asks the computer at `address` to pair, as `name`, saving it first. The code comes
    /// back once the computer shows it too. A pairing under way before this one is dropped.
    pub fn pair(
        &self,
        address: &str,
        name: &str,
        apply: impl FnOnce(Vec<Computer>),
    ) -> Result<PairOffer, CoreError> {
        self.add(address, apply)?;
        let reach = self.reach()?;
        let address = parse(address)?;
        lock(&self.pairing).take();
        let offer = reach.pair_start(&address.base_url(), name)?;
        *lock(&self.pairing) = Some(Open {
            address,
            host_key: offer.host_key.clone(),
        });
        Ok(offer)
    }

    /// This device's answer to the pairing on screen. Trusting waits until the person at
    /// the computer answers too, up to two minutes; the computer with its key once both
    /// trusted, which it is held to from then on, and `None` when either did not.
    pub fn trust(
        &self,
        trust: bool,
        apply: impl FnOnce(Vec<Computer>),
    ) -> Result<Option<Computer>, CoreError> {
        let reach = self.reach()?;
        let open = lock(&self.pairing)
            .take()
            .ok_or_else(|| CoreError::internal("no pairing is under way"))?;
        let paired = match reach.pair_answer(&open.address.base_url(), trust) {
            Ok(paired) => paired,
            Err(e) => {
                // Not reached: the code is still on both screens, so another try can answer it.
                if is_unreachable(&e) {
                    let mut pairing = lock(&self.pairing);
                    if pairing.is_none() {
                        *pairing = Some(open);
                    }
                }
                return Err(e);
            }
        };
        if !paired {
            return Ok(None);
        }
        let shown = open.address.display();
        let key = open.host_key.to_ascii_lowercase();
        reach.pin(&open.address.base_url(), Some(&key));
        self.change(apply, |list| {
            match list.iter_mut().find(|c| c.address == shown) {
                Some(c) => c.key = key.clone(),
                None => list.push(Computer {
                    address: shown.clone(),
                    key: key.clone(),
                }),
            }
        })?;
        Ok(Some(Computer {
            address: shown,
            key,
        }))
    }
}

/// `ListComputers`: this computer first, then each added computer with how its last read
/// went, and whether each is shown now and by default.
pub fn list(host: &Host) -> Vec<LibrarySource> {
    let libs = &host.libraries;
    let pick = libs.pick(host);
    let default = libs.default_pick(host);
    // What the pages show, which has this computer's when nothing picked could be read
    let here = libraries::shown(host).here;
    let mut rows = vec![LibrarySource {
        address: String::new(),
        name: anibeam_foundation::machine::hostname(),
        here: true,
        paired: true,
        state: SourceState::Online,
        shown: here,
        fallback: here && !pick.here,
        by_default: default.here,
        checked_at: 0,
        answered_at: 0,
        series: 0,
        episodes: 0,
        error: None,
    }];
    for seen in libs.seen() {
        let base = libraries::base_of(&seen.address);
        let state = if seen.online {
            SourceState::Online
        } else if seen.pair_first {
            SourceState::PairFirst
        } else if seen.checked_at == 0 {
            SourceState::Unread
        } else {
            SourceState::Offline
        };
        rows.push(LibrarySource {
            address: seen.address,
            name: seen.name,
            here: false,
            paired: seen.paired,
            state,
            shown: pick.shows(&base),
            fallback: false,
            by_default: default.shows(&base),
            checked_at: seen.checked_at,
            answered_at: seen.answered_at,
            series: u64::from(seen.series),
            episodes: u64::from(seen.episodes),
            error: seen.error,
        });
    }
    rows
}

/// `SetShownLibraries`: the libraries this run shows. Nothing at all is refused; an address
/// that is not added is passed over.
pub fn set_shown(host: &Arc<Host>, here: bool, computers: &[String]) -> Result<Reply, CoreError> {
    let wanted: HashSet<String> = computers.iter().map(|a| libraries::base_of(a)).collect();
    let added: Vec<String> = host
        .libraries
        .computers()
        .iter()
        .map(Computer::base)
        .collect();
    if !here && !added.iter().any(|b| wanted.contains(b)) {
        return Err(CoreError::invalid(
            "computers",
            anibeam_contract::i18n::tr("core-computers-none-shown", &[]),
        ));
    }
    let off = added.into_iter().filter(|b| !wanted.contains(b)).collect();
    host.libraries.set_pick(Pick { here, off });
    libraries::shown_changed(host);
    Ok(Reply::Computers {
        computers: list(host),
    })
}

/// A computer was forgotten: it goes from this run's pick and from the default, and the
/// pages read the library again. The computer is already gone from the list by now, so a
/// default that could not be pruned is logged rather than failing the forget; the address
/// left in it matches no computer and hides nothing.
pub fn forgotten(host: &Arc<Host>, address: &str) {
    let base = match parse(address) {
        Ok(address) => address.base_url(),
        Err(e) => {
            tracing::warn!("computers: the forgotten {address} does not read: {e}");
            return;
        }
    };
    host.libraries.forget_from_pick(&base);
    let pruned = host.services.store.write(move |c| {
        let mut p = prefs::load_preferences(c)?;
        let before = p.library_off_computers.len();
        p.library_off_computers
            .retain(|a| libraries::base_of(a) != base);
        let changed = p.library_off_computers.len() != before;
        if changed {
            prefs::save_preferences(c, &p)?;
        }
        Ok(changed.then_some(p))
    });
    match pruned {
        Ok(Some(p)) => {
            if let Err(e) = prefs::changed(&host.services, p) {
                tracing::warn!("computers: the default without {address} was not announced: {e}");
            }
        }
        Ok(None) => {}
        Err(e) => tracing::warn!("computers: {address} could not leave the default: {e}"),
    }
    host.services.bus.debug(
        Stage::Library,
        "a computer was forgotten",
        EventBody::LibrariesChanged,
    );
}

/// `TestComputer`: asks the computer at `address` once whether it serves its library to
/// this device, added or not. One that is added shows the answer in its row too.
pub fn test(host: &Arc<Host>, address: &str) -> Result<Reply, CoreError> {
    let base = parse(address)?.base_url();
    let reach = host
        .libraries
        .reach()
        .unwrap_or_else(|| Arc::new(Through::new()));
    let added = host.libraries.computers().iter().any(|c| c.base() == base);
    let hello = match reach.hello(&base) {
        Ok(hello) => hello,
        Err(e) => {
            if added {
                host.libraries.saw(&base, &Err(e.clone()));
            }
            return Ok(tested(failed(&e, String::new())));
        }
    };
    if hello.app != wire::APP {
        return Ok(tested(ComputerTest::NotAnibeam {
            reason: anibeam_contract::i18n::tr("core-computers-not-anibeam", &[]),
        }));
    }
    if !libraries::readable(&hello) {
        return Ok(tested(ComputerTest::NotSharing {
            name: hello.host,
            reason: anibeam_contract::i18n::tr("core-computers-too-new", &[]),
        }));
    }
    let read = reach.snapshot(&base);
    let result = match &read {
        Ok(snapshot) => {
            let held = snapshot
                .series
                .iter()
                .filter(|s| anibeam_library::overlay::holds(s));
            let (series, episodes) = held.fold((0u64, 0u64), |(n, e), s| {
                (n + 1, e + s.episodes.len() as u64)
            });
            ComputerTest::Serving {
                name: hello.host.clone(),
                version: hello.version.clone(),
                series,
                episodes,
                paired: host
                    .libraries
                    .computers()
                    .iter()
                    .any(|c| c.base() == base && !c.key.is_empty()),
            }
        }
        Err(e) => failed(e, hello.host.clone()),
    };
    if added {
        host.libraries
            .saw(&base, &read.map(|snapshot| Some((hello, snapshot))));
    }
    Ok(tested(result))
}

fn tested(result: ComputerTest) -> Reply {
    Reply::ComputerTested { result }
}

/// What a test that failed found, in the client's own words. `name` is the computer's, when
/// it said hello before failing.
fn failed(e: &CoreError, name: String) -> ComputerTest {
    let (code, reason) = match e {
        CoreError::Service { code, message, .. } => (code.as_str(), message.clone()),
        other => ("", other.to_string()),
    };
    match code {
        reach::PAIR_FIRST => ComputerTest::NeedsPairing,
        "unreachable" => ComputerTest::Unreachable { reason },
        "not-anibeam" => ComputerTest::NotAnibeam { reason },
        "too-new" => ComputerTest::NotSharing { name, reason },
        _ if !name.is_empty() => ComputerTest::NotSharing { name, reason },
        _ => ComputerTest::Refused { reason },
    }
}

/// Starts the list of a desktop that read the tailnet's Anibeams before they were added by
/// hand (#2353): when there was no list, every trusted Anibeam that answers on the tailnet
/// is added. The list is written only when the sweep found one; with none (Tailscale not up
/// yet, say) the file stays missing and the next start sweeps again, until a sweep finds one
/// or a computer is added by hand. A list already there is never swept or written over.
/// Nobody loses a computer they read. Off the caller's thread; ends in `LibrariesChanged`.
pub fn seed_from_tailnet(host: &Arc<Host>) {
    if !host.computers.take_fresh() {
        return;
    }
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        let found = libraries::sweep(&host).await;
        let added = if found.is_empty() {
            0
        } else {
            let seeded = host.clone();
            let done = tokio::task::spawn_blocking(move || {
                let n = found.len();
                // A list written while the sweep ran (a computer added by hand, or another
                // Anibeam on the same folder) is the person's: it is left as it is.
                seeded
                    .computers
                    .change_when(
                        |kept| !kept.file.exists(),
                        |list| libraries::name_computers(&seeded, list, true),
                        |list| {
                            for address in found {
                                if !list.iter().any(|c| c.address == address) {
                                    list.push(Computer {
                                        address,
                                        key: String::new(),
                                    });
                                }
                            }
                        },
                    )
                    .map(|changed| if changed { n } else { 0 })
            })
            .await;
            match done {
                Ok(Ok(n)) => n,
                Ok(Err(e)) => {
                    tracing::warn!("computers: the tailnet's could not be kept: {e}");
                    0
                }
                Err(e) => {
                    tracing::warn!("computers: the sweep of the tailnet stopped: {e}");
                    0
                }
            }
        };
        if added > 0 {
            host.services.bus.info(
                Stage::Library,
                anibeam_contract::i18n::tr("core-computers-seeded", &[("count", added.into())]),
                EventBody::LibrariesChanged,
            );
        } else {
            host.services.bus.debug(
                Stage::Library,
                "the tailnet was swept for computers",
                EventBody::LibrariesChanged,
            );
        }
    });
}

/// The saved list, or the seed when there is no list yet.
fn load(file: &Path, seed: Option<Computer>) -> Vec<Computer> {
    if let Ok(bytes) = std::fs::read(file) {
        match serde_json::from_slice::<Saved>(&bytes) {
            Ok(saved) => return saved.computers,
            // Kept aside rather than written over by the next change, so its keys can still
            // be recovered by hand.
            Err(e) => {
                tracing::warn!("computers: {} does not read: {e}", file.display());
                let _ = std::fs::rename(file, file.with_extension("json.unread"));
            }
        }
    }
    seed.into_iter().collect()
}

fn is_unreachable(e: &CoreError) -> bool {
    matches!(e, CoreError::Service { code, .. } if code == "unreachable")
}

/// The core's way to the saved computers: the host client, over one agent, holding the
/// pairing whose code is on both screens.
pub struct Through {
    agent: ureq::Agent,
    open: Mutex<Option<OpenPairing>>,
}

struct OpenPairing {
    address: HostAddress,
    pairing: Pairing,
}

impl Default for Through {
    fn default() -> Self {
        Self::new()
    }
}

impl Through {
    pub fn new() -> Self {
        Through {
            agent: client::agent(),
            open: Mutex::new(None),
        }
    }

    fn client(&self, base: &str) -> Result<HostClient, CoreError> {
        Ok(HostClient::new(self.agent.clone(), parse(base)?))
    }
}

impl Reach for Through {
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

    fn pin(&self, base: &str, key: Option<&str>) {
        if let Ok(address) = HostAddress::parse(base) {
            client::pin_host_key(&address, key);
        }
    }

    fn pair_start(&self, base: &str, name: &str) -> Result<PairOffer, CoreError> {
        let address = parse(base)?;
        let older = lock(&self.open).take();
        if let Some(older) = older {
            let host = HostClient::new(self.agent.clone(), older.address);
            let _ = host.pair_answer(&older.pairing, false);
        }
        let host = HostClient::new(self.agent.clone(), address.clone());
        let pairing = host
            .pair_start(name, || Some(()))
            .map_err(error)?
            .ok_or_else(|| CoreError::internal("the pairing did not start"))?;
        let offer = PairOffer {
            code: pairing.shown(),
            host: pairing.host.clone(),
            lasts: pairing.lasts.as_secs(),
            host_key: pairing.host_key.clone(),
        };
        *lock(&self.open) = Some(OpenPairing { address, pairing });
        Ok(offer)
    }

    fn pair_answer(&self, base: &str, trust: bool) -> Result<bool, CoreError> {
        let address = parse(base)?;
        let open = {
            let mut slot = lock(&self.open);
            match slot.take() {
                Some(open) if open.address == address => open,
                other => {
                    *slot = other;
                    return Err(CoreError::internal("no pairing is under way"));
                }
            }
        };
        let host = HostClient::new(self.agent.clone(), open.address.clone());
        match host.pair_answer(&open.pairing, trust) {
            Ok(paired) => Ok(paired),
            // Not reached: the code is still on both screens, so another try can answer it.
            Err(e @ HostError::Unreachable(_)) => {
                let mut slot = lock(&self.open);
                if slot.is_none() {
                    *slot = Some(open);
                }
                Err(error(e))
            }
            Err(e) => Err(error(e)),
        }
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
        HostError::Bad(why) if why == anibeam_contract::i18n::tr("core-host-pair-first", &[]) => {
            reach::needs_pairing(why)
        }
        HostError::Bad(_) => CoreError::service("host", "refused", said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("anibeam-computers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_seed_is_the_list_until_there_is_one() {
        let dir = scratch("seed");
        let file = dir.join("computers.json");
        let desk = Computer {
            address: "desk.example:8790".into(),
            key: "ab12".into(),
        };
        assert_eq!(load(&file, Some(desk.clone())), std::slice::from_ref(&desk));
        // Once there is a list, it is the list, even an empty one.
        std::fs::write(&file, br#"{"computers": []}"#).unwrap();
        assert!(load(&file, Some(desk)).is_empty());
    }

    #[test]
    fn a_fresh_device_reads_no_computer() {
        let dir = scratch("fresh");
        assert!(load(&dir.join("computers.json"), None).is_empty());
    }

    #[test]
    fn a_failed_test_says_why_in_the_clients_words() {
        let e = |code: &str| CoreError::service("host", code, "why");
        let why = || "why".to_string();
        assert_eq!(
            failed(&e(reach::PAIR_FIRST), String::new()),
            ComputerTest::NeedsPairing
        );
        assert_eq!(
            failed(&e("unreachable"), String::new()),
            ComputerTest::Unreachable { reason: why() }
        );
        assert_eq!(
            failed(&e("refused"), String::new()),
            ComputerTest::Refused { reason: why() }
        );
        // One that said hello first answered, and only its library did not come.
        assert_eq!(
            failed(&e("refused"), "desk".into()),
            ComputerTest::NotSharing {
                name: "desk".into(),
                reason: why()
            }
        );
    }

    #[test]
    fn a_computer_that_wants_pairing_says_so() {
        let why = anibeam_contract::i18n::tr("core-host-pair-first", &[]);
        let e = error(HostError::Bad(why));
        assert!(matches!(e, CoreError::Service { code, .. } if code == reach::PAIR_FIRST));
        let e = error(HostError::Unreachable("off".into()));
        assert!(matches!(e, CoreError::Service { code, .. } if code == "unreachable"));
    }
}
