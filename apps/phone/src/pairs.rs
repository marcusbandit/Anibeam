//! Pairing with a computer (#557), on threads of its own: the answer to a Trust is held
//! until the person at the computer answers too, up to two minutes, and the sync thread
//! must not wait on it.
//!
//! Each tap of Pair is an attempt with an id. Closing the card, saving an address or
//! tapping Pair again makes the attempt before it old: the computer hears a refusal, and
//! nothing more of that attempt is said here. The one exception is a pairing the computer
//! had finished by then. It lists this phone, so the phone keeps it too.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anibeam_companion::address::HostAddress;
use anibeam_companion::client::{self, HostClient, HostError, Pairing};

use crate::worker::{Command, Commands, Event};

/// How long a Trust whose connection dropped is asked again: as long as the computer keeps
/// a pairing.
const LASTS: Duration = Duration::from_secs(120);
const AGAIN: Duration = Duration::from_secs(2);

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

#[derive(Default)]
struct State {
    /// The attempt under way, or the last one's successor once that is closed.
    now: u64,
    /// The pairing whose code is on both screens.
    open: Option<(HostAddress, Pairing)>,
}

#[derive(Clone)]
pub struct Pairs {
    state: Arc<Mutex<State>>,
    deliver: Arc<dyn Fn(Event) + Send + Sync>,
    commands: Commands,
}

impl Pairs {
    pub fn new(commands: Commands, deliver: impl Fn(Event) + Send + Sync + 'static) -> Pairs {
        Pairs {
            state: Arc::default(),
            deliver: Arc::new(deliver),
            commands,
        }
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
            let started = HostClient::new(client::agent(), address.clone()).pair_start(&name);
            let shown = match started {
                Ok(pairing) => {
                    let shown = (pairing.shown(), pairing.host.clone());
                    let mut state = pairs.state();
                    if state.now != id {
                        drop(state);
                        refuse(&address, &pairing);
                        return;
                    }
                    state.open = Some((address, pairing));
                    Ok(shown)
                }
                Err(e) => Err(e.to_string()),
            };
            if pairs.is_now(id) {
                (pairs.deliver)(Event::PairCode(attempt, shown));
            }
        });
        id
    }

    /// Trusts the computer whose code is shown. `PairDone` says how the pairing ended.
    pub fn trust(&self) {
        let (id, (address, pairing)) = {
            let state = self.state();
            let Some(open) = state.open.clone() else {
                return;
            };
            (state.now, open)
        };
        let pairs = self.clone();
        spawn(move || {
            let since = Instant::now();
            let host = HostClient::new(client::agent(), address.clone());
            let answered = loop {
                match host.pair_answer(&pairing, true) {
                    Err(HostError::Unreachable(_))
                        if pairs.is_now(id) && since.elapsed() < LASTS =>
                    {
                        std::thread::sleep(AGAIN);
                        // Closed meanwhile: a Trust must not follow the refusal.
                        if !pairs.is_now(id) {
                            return;
                        }
                    }
                    other => break other,
                }
            };
            let now = {
                let mut state = pairs.state();
                let now = state.now == id;
                if now {
                    state.open = None;
                }
                now
            };
            let attempt = Attempt {
                id,
                address: address.display(),
            };
            match answered {
                // The sync thread keeps the key, then says so.
                Ok(true) => {
                    let _ =
                        pairs
                            .commands
                            .send(Command::Paired(attempt, address, pairing.host_key));
                }
                other if now => {
                    let ended = other.map_err(|e| e.to_string());
                    (pairs.deliver)(Event::PairDone(attempt, ended));
                }
                _ => {}
            }
        });
    }

    /// Ends the attempt under way, before or after the Trust, and tells the computer.
    pub fn close(&self) {
        let open = {
            let mut state = self.state();
            state.now += 1;
            state.open.take()
        };
        if let Some((address, pairing)) = open {
            spawn(move || refuse(&address, &pairing));
        }
    }
}

fn refuse(address: &HostAddress, pairing: &Pairing) {
    let _ = HostClient::new(client::agent(), address.clone()).pair_answer(pairing, false);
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
    use std::sync::mpsc::{self, Receiver};

    use anibeam_host_api::proof::DeviceKey;
    use anibeam_host_api::{HELLO, PAIR_ANSWER};

    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    /// A computer that pairs: it holds a Trust until `ends` says how the pairing ended,
    /// which a refusal from the phone does too. `asked` hears each request's path.
    struct Computer {
        address: HostAddress,
        asked: Receiver<String>,
        ends: Arc<(Mutex<Option<bool>>, Condvar)>,
    }

    fn computer() -> Computer {
        client::use_device_key(DeviceKey::from_seed([7; 32]));
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let (tx, asked) = mpsc::channel();
        let ends: Arc<(Mutex<Option<bool>>, Condvar)> = Arc::default();
        let ended = ends.clone();
        std::thread::spawn(move || {
            for stream in l.incoming() {
                let (mut stream, tx, ended) = (stream.unwrap(), tx.clone(), ended.clone());
                std::thread::spawn(move || {
                    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                    let first = lines.next().unwrap().unwrap();
                    while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                    let path = first.split(' ').nth(1).unwrap().to_string();
                    let _ = tx.send(path.clone());
                    let body = if path == HELLO {
                        serde_json::json!({
                            "app": "anibeam", "api": 1, "version": "3.0.0", "host": "desk",
                            "now": anibeam_companion::now(),
                            "features": ["proof-v1", anibeam_host_api::FEATURE_PAIR],
                            "key": DeviceKey::from_seed([9; 32]).public(),
                        })
                    } else if path.starts_with(PAIR_ANSWER) {
                        let (end, changed) = &*ended;
                        let mut end = end.lock().unwrap();
                        if path.ends_with("trust=0") {
                            end.get_or_insert(false);
                            changed.notify_all();
                        }
                        while end.is_none() {
                            end = changed.wait(end).unwrap();
                        }
                        serde_json::json!({ "paired": end.unwrap() })
                    } else {
                        serde_json::json!({ "host_nonce": "02".repeat(32), "expires_in": 120 })
                    }
                    .to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                });
            }
        });
        Computer {
            address,
            asked,
            ends,
        }
    }

    impl Computer {
        /// Waits for a request whose path ends in `tail`.
        fn hears(&self, tail: &str) {
            while !self.asked.recv_timeout(LONG).unwrap().ends_with(tail) {}
        }

        fn end(&self, paired: bool) {
            *self.ends.0.lock().unwrap() = Some(paired);
            self.ends.1.notify_all();
        }
    }

    fn pairs() -> (Pairs, Receiver<Event>, Receiver<Command>) {
        let (events, said) = mpsc::channel();
        let (commands, sent) = mpsc::channel();
        let pairs = Pairs::new(commands, move |e| {
            let _ = events.send(e);
        });
        (pairs, said, sent)
    }

    fn code(said: &Receiver<Event>) -> Attempt {
        match said.recv_timeout(LONG).unwrap() {
            Event::PairCode(attempt, Ok((_, host))) => {
                assert_eq!(host, "desk");
                attempt
            }
            _ => panic!("no code"),
        }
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
    fn a_trust_waits_for_the_computer_and_hands_its_key_on() {
        let desk = computer();
        let (pairs, said, sent) = pairs();
        let id = pairs.start(desk.address.clone(), "Phone".into());
        assert_eq!(code(&said).id, id);
        pairs.trust();
        desk.hears("trust=1");
        assert!(sent.try_recv().is_err(), "the computer has not answered");
        desk.end(true);
        let Command::Paired(attempt, address, key) = sent.recv_timeout(LONG).unwrap() else {
            panic!("not paired");
        };
        assert_eq!((attempt.id, address), (id, desk.address.clone()));
        assert_eq!(key, DeviceKey::from_seed([9; 32]).public());
    }

    #[test]
    fn closing_the_card_tells_the_computer_before_and_after_the_trust() {
        // With the code on screen.
        let desk = computer();
        let (pairs, said, _sent) = pairs();
        pairs.start(desk.address.clone(), "Phone".into());
        code(&said);
        pairs.close();
        desk.hears("trust=0");

        // While it waits for the computer.
        let desk = computer();
        pairs.start(desk.address.clone(), "Phone".into());
        code(&said);
        pairs.trust();
        desk.hears("trust=1");
        pairs.close();
        desk.hears("trust=0");

        // Before the code came: it is refused when it does, and never shown.
        let desk = computer();
        pairs.start(desk.address.clone(), "Phone".into());
        pairs.close();
        desk.hears("trust=0");
        assert!(
            said.recv_timeout(Duration::from_millis(300)).is_err(),
            "a closed attempt says nothing"
        );
    }

    #[test]
    fn a_pairing_the_computer_finished_first_is_kept_with_the_card_closed() {
        let desk = computer();
        let (pairs, said, sent) = pairs();
        pairs.start(desk.address.clone(), "Phone".into());
        code(&said);
        pairs.trust();
        desk.hears("trust=1");
        desk.end(true);
        pairs.close();
        assert!(matches!(
            sent.recv_timeout(LONG).unwrap(),
            Command::Paired(..)
        ));
    }
}
