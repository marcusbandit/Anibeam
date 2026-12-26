//! Pairing with a computer (#557), on threads of its own: the answer to a Trust is held
//! until the person at the computer answers too, up to two minutes, and the sync thread
//! must not wait on it. Nor does the computer's key wait on a sync: it is kept here.
//!
//! Each tap of Pair is an attempt with an id. Closing the card, saving another address or
//! tapping Pair again makes the attempt before it old: the computer hears a refusal, or
//! nothing at all if it was not asked yet, and nothing more of that attempt is said here.
//! The one exception is a pairing the computer had finished by then. It lists this phone,
//! so the phone keeps it too.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anibeam_companion::address::HostAddress;
use anibeam_companion::api;
use anibeam_companion::client::{self, HostClient, HostError, Pairing};
use anibeam_companion::store::Store;

use crate::worker::{Command, Commands, Event};

/// How long after the Trust an answer whose connection dropped or went silent is asked
/// again: as long as the computer may still say how the pairing ended.
const ASKS: Duration = Duration::from_secs(api::PAIR_LASTS_SECS + api::PAIR_KEPT_SECS);
const AGAIN: Duration = Duration::from_secs(2);

// Both of these are the process's, not one `Pairs`'s. Android can make the screen again in
// the same process, and what the old screen's attempts still do reaches the new one.

/// The id of the next attempt.
static NEXT: AtomicU64 = AtomicU64::new(1);
/// Held from the check that an attempt is still the one under way until the computer has
/// its whole request, so an old request never lands after a newer one.
static ASKING: Mutex<()> = Mutex::new(());

/// Which tap of Pair an event is of, and the address it asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub id: u64,
    pub address: String,
}

/// Whether the screen takes an event of `attempt`: it is the one the card shows, or it
/// says that the saved computer paired, which holds with the card closed too.
pub fn heard(card: Option<u64>, saved: &str, attempt: &Attempt, paired: bool) -> bool {
    attempt.address == saved && (paired || card == Some(attempt.id))
}

/// Whether saving `address` ends what the card shows. Saving the same address again, as
/// onboarding's Start does, leaves a pairing with that computer (`live`) alone.
pub fn save_closes(live: bool, saved: &str, address: &str) -> bool {
    !live || saved != address
}

/// The computer a tap of Pair asks for with `typed` in the address field, and whether it has
/// to be saved first. Text that does not read is an error and never saved: to Save, a blank
/// field means to forget the `saved` computer.
pub fn pairs_with(typed: &str, saved: &str) -> Result<(HostAddress, bool), String> {
    let address = HostAddress::parse(typed)?;
    let unsaved = address.display() != saved;
    Ok((address, unsaved))
}

#[derive(Default)]
struct State {
    /// The attempt under way, or the last one's successor once that is closed.
    now: u64,
    /// The pairing whose code is on both screens.
    open: Option<Open>,
    /// The last attempt whose key was kept. The held Trust and the question after a refusal
    /// may both hear that it paired.
    kept: u64,
}

#[derive(Clone)]
struct Open {
    address: HostAddress,
    pairing: Pairing,
    /// Set once this phone trusted, as from then on the computer may finish the pairing:
    /// until when it is asked how it ended.
    trusted: Option<Instant>,
    /// When the computer stops waiting for both answers.
    ends: Instant,
    /// The computer went silent and `ends` is past: the card is over, and only a late
    /// "paired" still counts.
    over: bool,
}

#[derive(Clone)]
pub struct Pairs {
    state: Arc<Mutex<State>>,
    store: Arc<Store>,
    deliver: Arc<dyn Fn(Event) + Send + Sync>,
    commands: Commands,
}

impl Pairs {
    pub fn new(
        store: Store,
        commands: Commands,
        deliver: impl Fn(Event) + Send + Sync + 'static,
    ) -> Pairs {
        Pairs {
            state: Arc::default(),
            store: Arc::new(store),
            deliver: Arc::new(deliver),
            commands,
        }
    }

    /// These attempts on the next screen, whose sync thread hears `commands`.
    pub fn on_screen(self, commands: Commands) -> Pairs {
        Pairs { commands, ..self }
    }

    /// The attempt that trusted and waits for the computer: its id, the code and the
    /// computer's name.
    pub fn waiting(&self) -> Option<(u64, String, String)> {
        let state = self.state();
        let open = state.open.as_ref()?;
        (open.trusted.is_some() && !open.over).then(|| {
            let pairing = &open.pairing;
            (state.now, pairing.shown(), pairing.host.clone())
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_now(&self, id: u64) -> bool {
        self.state().now == id
    }

    /// Asks the computer at `address` to pair, as `name`. `PairCode` follows.
    pub fn start(&self, address: HostAddress, name: String) -> u64 {
        self.close();
        let id = self.state().now;
        let pairs = self.clone();
        spawn(move || {
            let attempt = Attempt {
                id,
                address: address.display(),
            };
            let host = HostClient::new(client::agent(), address.clone());
            let started = host.pair_start(&name, || {
                let turn = ASKING.lock().unwrap_or_else(|e| e.into_inner());
                pairs.is_now(id).then_some(turn)
            });
            let shown = match started {
                Ok(Some(pairing)) => {
                    let shown = (pairing.shown(), pairing.host.clone());
                    let mut state = pairs.state();
                    if state.now != id {
                        drop(state);
                        let _ = host.pair_answer(&pairing, false);
                        return;
                    }
                    state.open = Some(Open {
                        address,
                        ends: Instant::now() + pairing.lasts,
                        pairing,
                        trusted: None,
                        over: false,
                    });
                    Ok(shown)
                }
                // Closed before the computer heard of it.
                Ok(None) => return,
                Err(e) => Err(e.to_string()),
            };
            if pairs.is_now(id) {
                (pairs.deliver)(Event::PairCode(attempt, shown));
            }
        });
        id
    }

    /// Trusts the computer whose code is shown. `PairDone` says how the pairing ended. For a
    /// computer that went silent it says so once the pairing is over, and again if the
    /// computer turns out to have paired.
    pub fn trust(&self) {
        let until = Instant::now() + ASKS;
        let (id, address, pairing) = {
            let mut state = self.state();
            let id = state.now;
            let Some(open) = state.open.as_mut() else {
                return;
            };
            open.trusted = Some(until);
            (id, open.address.clone(), open.pairing.clone())
        };
        let pairs = self.clone();
        spawn(move || {
            let host = HostClient::new(client::agent(), address.clone());
            // Closed meanwhile: a Trust must not follow the refusal.
            let Some(answered) = until_heard(
                until,
                || pairs.is_now(id),
                |why| pairs.silent(id, why),
                || host.pair_answer(&pairing, true),
            ) else {
                return;
            };
            let now = {
                let mut state = pairs.state();
                let now = state.now == id;
                if now {
                    state.open = None;
                }
                now
            };
            match answered {
                Ok(true) => pairs.keep(id, &address, &pairing),
                other if now => {
                    let attempt = Attempt {
                        id,
                        address: address.display(),
                    };
                    let ended = other
                        .map(|paired| (paired, pairing.host.clone()))
                        .map_err(|e| e.to_string());
                    (pairs.deliver)(Event::PairDone(attempt, ended));
                }
                _ => {}
            }
        });
    }

    /// The computer did not answer the Trust of attempt `id`. Once the pairing is over
    /// nobody there can trust any more, so the card ends.
    fn silent(&self, id: u64, why: &HostError) {
        let attempt = {
            let mut state = self.state();
            let now = state.now == id;
            let Some(open) = state.open.as_mut() else {
                return;
            };
            if !now || open.over || Instant::now() < open.ends {
                return;
            }
            open.over = true;
            Attempt {
                id,
                address: open.address.display(),
            }
        };
        (self.deliver)(Event::PairDone(attempt, Err(why.to_string())));
    }

    /// Ends the attempt under way, before or after the Trust, and tells the computer.
    pub fn close(&self) {
        let (id, open) = {
            let mut state = self.state();
            let id = state.now;
            state.now = NEXT.fetch_add(1, Ordering::Relaxed);
            (id, state.open.take())
        };
        if let Some(open) = open {
            let pairs = self.clone();
            spawn(move || pairs.refuse(id, open));
        }
    }

    /// Tells the computer the pairing is off. After a Trust it may have finished already: it
    /// then answers that this pairing is over, and is asked how it ended.
    fn refuse(&self, id: u64, open: Open) {
        let Open {
            address,
            pairing,
            trusted,
            ..
        } = open;
        let host = HostClient::new(client::agent(), address.clone());
        let Some(until) = trusted else {
            let _ = host.pair_answer(&pairing, false);
            return;
        };
        let ask = |trust| until_heard(until, || true, |_| {}, || host.pair_answer(&pairing, trust));
        let refused = ask(false);
        if !matches!(refused, Some(Err(HostError::Gone(_)))) {
            return;
        }
        // Nothing waits there for this Trust to finish, so it only asks.
        if let Some(Ok(true)) = ask(true) {
            self.keep(id, &address, &pairing);
        }
    }

    /// Keeps the key of the computer that paired, while it is still the saved one, and says
    /// how that went.
    fn keep(&self, id: u64, address: &HostAddress, pairing: &Pairing) {
        {
            let mut state = self.state();
            if state.kept == id {
                return;
            }
            state.kept = id;
        }
        let ended = match self.store.keep_host_key(address, &pairing.host_key) {
            Ok(true) => Ok((true, pairing.host.clone())),
            Ok(false) => Err(tr!("pair-gone", host = pairing.host.as_str())),
            Err(e) => Err(tr!("client-pair-failed", why = e.to_string())),
        };
        let kept = ended.is_ok();
        let attempt = Attempt {
            id,
            address: address.display(),
        };
        (self.deliver)(Event::PairDone(attempt, ended));
        if kept {
            let _ = self.commands.send(Command::Sync);
        }
    }
}

/// Asks until the computer answers, as long as it is before `until`. `silent` hears why each
/// time it did not. None once the answer is no longer `wanted`.
fn until_heard(
    until: Instant,
    wanted: impl Fn() -> bool,
    silent: impl Fn(&HostError),
    ask: impl Fn() -> Result<bool, HostError>,
) -> Option<Result<bool, HostError>> {
    loop {
        match ask() {
            Err(why @ HostError::Unreachable(_)) if wanted() && Instant::now() < until => {
                silent(&why);
                std::thread::sleep(AGAIN);
                if !wanted() {
                    return None;
                }
            }
            answered => return Some(answered),
        }
    }
}

fn spawn(work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new()
        .name("anibeam-pair".into())
        .spawn(work)
    {
        eprintln!("Anibeam: no thread to pair on: {e}");
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Condvar;
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc::{self, Receiver};

    use anibeam_host_api::proof::DeviceKey;
    use anibeam_host_api::{HELLO, PAIR_ANSWER, PAIR_REVEAL, PAIR_START};

    use super::*;

    const LONG: Duration = Duration::from_secs(20);
    const SOON: Duration = Duration::from_millis(300);

    /// What a test makes the computer do.
    #[derive(Default)]
    struct Will {
        /// A Trust is held until this says how the pairing ended, which a refusal from the
        /// phone does too.
        end: Option<bool>,
        /// Both sides trusted and the phone does not know: a refusal comes too late.
        finished: bool,
        /// The phone's answers reach it, and what it answers is lost.
        cut: bool,
        /// A request whose path starts so waits.
        slow: Option<&'static str>,
        /// Its name, if not "desk".
        name: Option<&'static str>,
        /// How many seconds its pairings last, if not 120.
        lasts: Option<u64>,
    }

    /// A computer that pairs. `asked` hears each request's path.
    struct Computer {
        address: HostAddress,
        asked: Receiver<String>,
        will: Arc<(Mutex<Will>, Condvar)>,
    }

    fn computer() -> Computer {
        client::use_device_key(DeviceKey::from_seed([7; 32]));
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let (tx, asked) = mpsc::channel();
        let will: Arc<(Mutex<Will>, Condvar)> = Arc::default();
        let wills = will.clone();
        std::thread::spawn(move || {
            for stream in l.incoming() {
                let (mut stream, tx, will) = (stream.unwrap(), tx.clone(), wills.clone());
                std::thread::spawn(move || {
                    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                    let first = lines.next().unwrap().unwrap();
                    while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                    let path = first.split(' ').nth(1).unwrap().to_string();
                    let _ = tx.send(path.clone());
                    let (will, changed) = &*will;
                    let mut will = will.lock().unwrap();
                    while will.slow.is_some_and(|p| path.starts_with(p)) {
                        will = changed.wait(will).unwrap();
                    }
                    let (status, body) = if path == HELLO {
                        let hello = serde_json::json!({
                            "app": "anibeam", "api": 1, "version": "2.7.0", "host": will.name.unwrap_or("desk"),
                            "now": anibeam_companion::now(),
                            "features": ["proof-v1", anibeam_host_api::FEATURE_PAIR],
                            "key": DeviceKey::from_seed([9; 32]).public(),
                        });
                        (200, hello)
                    } else if path.starts_with(PAIR_ANSWER) {
                        let trust = path.ends_with("trust=1");
                        if !trust && !will.finished && !will.cut {
                            will.end.get_or_insert(false);
                            changed.notify_all();
                        }
                        while will.end.is_none() && !will.finished && !will.cut {
                            will = changed.wait(will).unwrap();
                        }
                        match (will.finished, will.end) {
                            (true, _) if trust => (200, serde_json::json!({ "paired": true })),
                            (true, _) => (410, serde_json::json!({ "error": "over" })),
                            (_, Some(end)) => (200, serde_json::json!({ "paired": end })),
                            (_, None) => return,
                        }
                    } else {
                        let nonce = "02".repeat(32);
                        let lasts = will.lasts.unwrap_or(120);
                        let started =
                            serde_json::json!({ "host_nonce": nonce, "expires_in": lasts });
                        (200, started)
                    };
                    let body = body.to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} .\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                });
            }
        });
        Computer {
            address,
            asked,
            will,
        }
    }

    impl Computer {
        fn next(&self) -> String {
            self.asked.recv_timeout(LONG).unwrap()
        }

        /// Waits for a request whose path ends in `tail`.
        fn hears(&self, tail: &str) {
            while !self.next().ends_with(tail) {}
        }

        fn will(&self, set: impl FnOnce(&mut Will)) {
            set(&mut self.will.0.lock().unwrap());
            self.will.1.notify_all();
        }

        fn end(&self, paired: bool) {
            self.will(|w| w.end = Some(paired));
        }
    }

    struct Phone {
        pairs: Pairs,
        said: Receiver<Event>,
        /// The sync thread's inbox. Nothing here reads it, as while a sync runs.
        sent: Receiver<Command>,
        store: Store,
    }

    /// A phone whose saved computer is `saved`.
    fn phone(saved: &HostAddress) -> Phone {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("anibeam-pairs-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::open(&dir).unwrap().save_host(saved).unwrap();
        screen(&dir)
    }

    /// The app's screen over the files in `dir`, which Android may make again in one process.
    fn screen(dir: &std::path::Path) -> Phone {
        let store = Store::open(dir).unwrap();
        let (events, said) = mpsc::channel();
        let (commands, sent) = mpsc::channel();
        let pairs = Pairs::new(Store::open(dir).unwrap(), commands, move |e| {
            let _ = events.send(e);
        });
        Phone {
            pairs,
            said,
            sent,
            store,
        }
    }

    impl Phone {
        fn code(&self) -> Attempt {
            match self.said.recv_timeout(LONG).unwrap() {
                Event::PairCode(attempt, Ok((_, host))) => {
                    assert_eq!(host, "desk");
                    attempt
                }
                _ => panic!("no code"),
            }
        }

        /// How a pairing with the computer named "desk" ended.
        fn done(&self) -> (Attempt, Result<bool, String>) {
            match self.said.recv_timeout(LONG).unwrap() {
                Event::PairDone(attempt, Ok((paired, host))) => {
                    assert_eq!(host, "desk");
                    (attempt, Ok(paired))
                }
                Event::PairDone(attempt, Err(why)) => (attempt, Err(why)),
                _ => panic!("not done"),
            }
        }

        fn says_nothing(&self) {
            assert!(self.said.recv_timeout(SOON).is_err());
        }
    }

    /// A phone that trusted `desk`, whose computer holds that Trust.
    fn trusting(desk: &Computer) -> (Phone, u64) {
        let phone = phone(&desk.address);
        let id = phone.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(phone.code().id, id);
        phone.pairs.trust();
        desk.hears("trust=1");
        (phone, id)
    }

    #[test]
    fn only_the_shown_attempt_is_heard_unless_the_saved_computer_paired() {
        let of = |id, address: &str| Attempt {
            id,
            address: address.into(),
        };
        let desk = "desk:8790";
        assert!(heard(Some(3), desk, &of(3, desk), false));
        // An older tap of Pair, or a closed card.
        assert!(!heard(Some(3), desk, &of(2, desk), false));
        assert!(!heard(None, desk, &of(3, desk), false));
        // Another computer was saved since, or none is.
        assert!(!heard(Some(3), "attic:8790", &of(3, desk), false));
        assert!(!heard(None, "", &of(3, desk), true));
        assert!(!heard(None, "attic:8790", &of(3, desk), true));
        // The computer finished it: the phone keeps up, card or no card.
        assert!(heard(None, desk, &of(3, desk), true));
        assert!(heard(Some(4), desk, &of(3, desk), true));
    }

    #[test]
    fn saving_the_same_address_leaves_a_pairing_with_it_alone() {
        assert!(!save_closes(true, "desk:8790", "desk:8790"));
        assert!(save_closes(true, "desk:8790", "attic:8790"));
        // Nothing under way: what the last pairing said goes.
        assert!(save_closes(false, "desk:8790", "desk:8790"));
    }

    #[test]
    fn pair_saves_only_another_address_that_reads() {
        let saved = "desk:8790";
        for blank in ["", " ", "\t ", "http://", "two words"] {
            assert!(pairs_with(blank, saved).is_err(), "{blank:?}");
        }
        let at = |text: &str| HostAddress::parse(text).unwrap();
        for same in ["desk", " desk:8790 ", "http://desk:8790/"] {
            assert_eq!(pairs_with(same, saved), Ok((at(saved), false)));
        }
        assert_eq!(pairs_with("attic", saved), Ok((at("attic:8790"), true)));
        assert_eq!(pairs_with("desk", ""), Ok((at(saved), true)));
    }

    #[test]
    fn a_trust_waits_for_the_computer_and_keeps_its_key_without_the_sync_thread() {
        let desk = computer();
        let (phone, id) = trusting(&desk);
        phone.says_nothing();
        assert_eq!(phone.store.settings().host_key, "");
        desk.end(true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended), (id, Ok(true)));
        assert_eq!(attempt.address, desk.address.display());
        let key = DeviceKey::from_seed([9; 32]).public();
        assert_eq!(phone.store.settings().host_key, key);
        assert!(matches!(
            phone.sent.recv_timeout(LONG).unwrap(),
            Command::Sync
        ));

        // With the app closed there is no sync thread and no screen.
        let desk = computer();
        let (closed, _) = trusting(&desk);
        let (store, since) = (closed.store, Instant::now());
        drop((closed.said, closed.sent));
        desk.end(true);
        while store.settings().host_key != key {
            assert!(since.elapsed() < LONG, "the key was not kept");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_pairing_that_could_not_be_kept_says_so() {
        // Another computer was saved meanwhile.
        let desk = computer();
        let (phone, id) = trusting(&desk);
        phone
            .store
            .save_host(&HostAddress::parse("attic.example:8790").unwrap())
            .unwrap();
        desk.end(true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended.is_err()), (id, true));
        assert_eq!(phone.store.settings().host_key, "");

        // The settings file does not take the key.
        let desk = computer();
        let (phone, id) = trusting(&desk);
        std::fs::create_dir(phone.store.dir().join("settings.json.tmp")).unwrap();
        desk.end(true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended.is_err()), (id, true));
        assert!(phone.sent.try_recv().is_err(), "nothing new to sync");
    }

    #[test]
    fn closing_the_card_tells_the_computer_before_and_after_the_trust() {
        // With the code on screen.
        let desk = computer();
        let phone = phone(&desk.address);
        phone.pairs.start(desk.address.clone(), "Phone".into());
        phone.code();
        phone.pairs.close();
        desk.hears("trust=0");

        // While it waits for the computer.
        let desk = computer();
        let (phone, _) = trusting(&desk);
        phone.pairs.close();
        desk.hears("trust=0");
        phone.says_nothing();

        // After the computer got the request and before its code came.
        let desk = computer();
        desk.will(|w| w.slow = Some(PAIR_START));
        phone.pairs.start(desk.address.clone(), "Phone".into());
        while !desk.next().starts_with(PAIR_START) {}
        phone.pairs.close();
        desk.will(|w| w.slow = None);
        desk.hears("trust=0");
        phone.says_nothing();
    }

    #[test]
    fn an_attempt_closed_before_the_computer_said_hello_never_asks_it() {
        let desk = computer();
        desk.will(|w| w.slow = Some(HELLO));
        let phone = phone(&desk.address);
        phone.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(desk.next(), HELLO);
        phone.pairs.close();
        desk.will(|w| w.slow = None);
        assert!(desk.asked.recv_timeout(SOON).is_err());
        phone.says_nothing();
    }

    #[test]
    fn an_older_request_reaches_the_computer_before_a_newer_one() {
        let desk = computer();
        desk.will(|w| w.slow = Some(PAIR_START));
        let phone = phone(&desk.address);
        phone.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(desk.next(), HELLO);
        assert!(desk.next().starts_with(PAIR_START));
        // The computer is slow to take it, and Pair is tapped again.
        let newer = phone.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(desk.next(), HELLO);
        assert!(
            desk.asked.recv_timeout(SOON).is_err(),
            "the newer request waits its turn"
        );
        desk.will(|w| w.slow = None);
        assert!(desk.next().starts_with(PAIR_REVEAL), "the older one's");
        assert_eq!(phone.code().id, newer);
    }

    #[test]
    fn a_pairing_from_an_older_screen_does_not_close_the_new_card() {
        let desk = computer();
        let (old, trusted) = trusting(&desk);
        // Android makes the screen again while that Trust waits, and Pair is tapped.
        let new = screen(old.store.dir());
        let card = new.pairs.start(desk.address.clone(), "Phone".into());
        assert_ne!(card, trusted);
        let saved = desk.address.display();
        assert!(heard(Some(card), &saved, &new.code(), false));
        // The old pairing ends, and its event reaches the screen there is now.
        desk.end(false);
        let (attempt, ended) = old.done();
        assert_eq!((attempt.id, ended), (trusted, Ok(false)));
        assert!(!heard(Some(card), &saved, &attempt, false));
        new.says_nothing();
        // The new card still answers for its own pairing.
        new.pairs.trust();
        assert_eq!(new.done().0.id, card);
    }

    #[test]
    fn an_older_screens_request_reaches_the_computer_first_too() {
        let desk = computer();
        desk.will(|w| w.slow = Some(PAIR_START));
        let old = phone(&desk.address);
        old.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(desk.next(), HELLO);
        assert!(desk.next().starts_with(PAIR_START));
        // The screen goes, which closes its attempt, and Pair is tapped on the next one.
        old.pairs.close();
        let new = screen(old.store.dir());
        let card = new.pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(desk.next(), HELLO);
        assert!(
            desk.asked.recv_timeout(SOON).is_err(),
            "the new screen's request waits its turn"
        );
        desk.will(|w| w.slow = None);
        assert!(desk.next().starts_with(PAIR_REVEAL), "the old screen's");
        assert_eq!(new.code().id, card);
        old.says_nothing();
    }

    #[test]
    fn a_refusal_that_came_too_late_keeps_the_pairing() {
        let desk = computer();
        let (phone, id) = trusting(&desk);
        // The phone's connection drops, the person at the computer trusts, and the phone's
        // person gives up.
        desk.will(|w| w.cut = true);
        std::thread::sleep(SOON);
        desk.will(|w| w.finished = true);
        phone.pairs.close();
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended), (id, Ok(true)));
        assert_ne!(phone.store.settings().host_key, "");
        phone.says_nothing();
    }

    #[test]
    fn a_silent_answer_is_asked_again_while_the_computer_may_still_know() {
        let silent = || Err(HostError::Unreachable("no answer".into()));
        let asked = AtomicU32::new(0);
        let ask = || match asked.fetch_add(1, Ordering::Relaxed) {
            0 => silent(),
            _ => Ok(true),
        };
        let soon = Instant::now() + LONG;
        assert_eq!(until_heard(soon, || true, |_| {}, ask), Some(Ok(true)));
        assert_eq!(asked.load(Ordering::Relaxed), 2);
        // Past that, and once nobody waits for it, the silence is the answer.
        let late = until_heard(Instant::now(), || true, |_| {}, silent);
        assert_eq!(late, Some(silent()));
        // One silent Trust is well within it.
        assert!(ASKS > client::PAIR_ANSWER_WAITS * 2);
    }

    #[test]
    fn a_silent_computer_ends_the_card_when_the_pairing_is_over_and_is_still_asked() {
        let lasts = Duration::from_secs(3);
        let desk = computer();
        desk.will(|w| w.lasts = Some(lasts.as_secs()));
        let since = Instant::now();
        let (phone, id) = trusting(&desk);
        desk.will(|w| w.cut = true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended.is_err()), (id, true));
        assert!(since.elapsed() >= lasts, "the computer could still answer");
        assert_eq!(phone.pairs.waiting(), None);
        // It had paired, and says so once it is back. The card is closed by then.
        desk.will(|w| w.finished = true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended), (id, Ok(true)));
        assert!(heard(None, &desk.address.display(), &attempt, true));
        assert_ne!(phone.store.settings().host_key, "");
    }

    #[test]
    fn a_late_pairing_goes_by_its_own_computers_name() {
        let (desk, attic) = (computer(), computer());
        attic.will(|w| w.name = Some("attic"));
        let (phone, id) = trusting(&desk);
        desk.will(|w| w.cut = true);
        std::thread::sleep(SOON);
        // Another computer shows its code, and then the first is saved again.
        phone.store.save_host(&attic.address).unwrap();
        phone.pairs.start(attic.address.clone(), "Phone".into());
        match phone.said.recv_timeout(LONG).unwrap() {
            Event::PairCode(_, Ok((_, host))) => assert_eq!(host, "attic"),
            _ => panic!("no code"),
        }
        phone.store.save_host(&desk.address).unwrap();
        phone.pairs.close();
        desk.will(|w| w.finished = true);
        // `done` checks that the event names the desk.
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended), (id, Ok(true)));
    }

    #[test]
    fn a_waiting_trust_goes_on_to_the_next_screen_and_can_be_cancelled_there() {
        let desk = computer();
        let phone = phone(&desk.address);
        let id = phone.pairs.start(desk.address.clone(), "Phone".into());
        phone.code();
        assert_eq!(phone.pairs.waiting(), None, "not trusted yet");
        phone.pairs.trust();
        desk.hears("trust=1");
        let next = phone.pairs.clone().on_screen(mpsc::channel().0);
        let (waiting, code, host) = next.waiting().unwrap();
        assert_eq!((waiting, host.as_str()), (id, "desk"));
        assert_eq!(code.len(), "123 456".len());
        next.close();
        desk.hears("trust=0");
        assert_eq!(next.waiting(), None);
        phone.says_nothing();
    }

    #[test]
    fn a_refusal_the_computer_did_not_answer_is_sent_again() {
        let desk = computer();
        let (phone, id) = trusting(&desk);
        desk.will(|w| w.cut = true);
        std::thread::sleep(SOON);
        phone.pairs.close();
        desk.hears("trust=0");
        desk.will(|w| w.finished = true);
        let (attempt, ended) = phone.done();
        assert_eq!((attempt.id, ended), (id, Ok(true)));
    }
}
