//! The sync thread. It owns the network and every write to the store; the UI thread only
//! sends it commands and gets events back through the Slint event loop.

use std::sync::mpsc::{Receiver, Sender};

use anibeam_companion::address::HostAddress;
use anibeam_companion::client::HostError;
use anibeam_companion::store::{AniListCache, Cache, Settings, Store};
use anibeam_companion::sync::Syncer;

pub enum Command {
    /// Sync with the saved address.
    Sync,
    /// Save this address, then sync with it.
    SaveAndSync(HostAddress),
    /// Only ask the host who it is.
    Test(HostAddress),
    /// Stop reaching a computer: the phone keeps to its own library.
    Forget,
    /// Ask the saved computer to pair (#557), as this device's name.
    PairStart(String),
    /// This phone's answer to the pairing under way.
    PairAnswer(bool),
}

pub enum Event {
    SyncStarted,
    Snapshot(Box<Cache>),
    Poster(u64, crate::posters::Decoded),
    AniList(AniListCache),
    /// The sync ended; `None` when the host answered.
    SyncDone {
        at: i64,
        error: Option<HostError>,
    },
    TestStarted,
    TestDone(Result<String, String>),
    /// The code to compare and the computer's name, or why there is none.
    PairCode(Result<(String, String), String>),
    /// How the pairing ended: paired, or not, or why it failed.
    PairDone(Result<bool, String>),
}

/// Starts the thread. `deliver` hands each event to the UI thread.
pub fn start(
    store: Store,
    inbox: Receiver<Command>,
    deliver: impl Fn(Event) + Send + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("anibeam-sync".into())
        .spawn(move || {
            // A computer this phone paired with must keep the key it paired with.
            let settings = store.settings();
            if let Some(address) = settings.host() {
                anibeam_companion::client::pin_host_key(&address, Some(&settings.host_key));
            }
            Worker {
                syncer: Syncer::new(store),
                deliver,
                pairing: std::cell::RefCell::new(None),
            }
            .run(inbox)
        })
        .expect("the sync thread starts")
}

struct Worker<F: Fn(Event)> {
    syncer: Syncer,
    deliver: F,
    /// The pairing under way, and with which computer.
    pairing: std::cell::RefCell<Option<(HostAddress, anibeam_companion::client::Pairing)>>,
}

impl<F: Fn(Event)> Worker<F> {
    fn run(self, inbox: Receiver<Command>) {
        // Posters already on disk first, so a cached library has its pictures at once.
        if let Some(cache) = self.syncer.store().cache() {
            for series in &cache.snapshot.series {
                self.send_poster(series.id);
            }
        }
        while let Ok(first) = inbox.recv() {
            // Several sync requests in a row (launch, resume, the timer) make one sync.
            let mut sync = false;
            for command in std::iter::once(first).chain(inbox.try_iter()) {
                match command {
                    Command::Sync => sync = true,
                    Command::SaveAndSync(address) => {
                        // The same computer keeps its pairing; another one has none yet.
                        let old = self.syncer.store().settings();
                        let host_key = if old.address == address.display() {
                            old.host_key
                        } else {
                            String::new()
                        };
                        anibeam_companion::client::pin_host_key(&address, Some(&host_key));
                        let _ = self.syncer.store().save_settings(&Settings {
                            address: address.display(),
                            host_key,
                        });
                        sync = true;
                    }
                    Command::PairStart(name) => self.pair_start(&name),
                    Command::PairAnswer(trust) => {
                        if self.pair_answer(trust) {
                            sync = true;
                        }
                    }
                    Command::Test(address) => self.test(&address),
                    Command::Forget => {
                        let _ = self.syncer.store().save_settings(&Settings::default());
                    }
                }
            }
            if sync {
                self.sync();
            }
        }
    }

    fn send_poster(&self, series_id: u64) {
        if let Some(decoded) = self
            .syncer
            .store()
            .poster(series_id)
            .and_then(|b| crate::posters::decode(&b))
        {
            (self.deliver)(Event::Poster(series_id, decoded));
        }
    }

    fn pair_start(&self, name: &str) {
        let Some(address) = self.syncer.store().settings().host() else {
            (self.deliver)(Event::PairCode(Err(tr!("host-none"))));
            return;
        };
        match self.syncer.pair_start(&address, name) {
            Ok(pairing) => {
                let shown = (pairing.shown(), pairing.host.clone());
                *self.pairing.borrow_mut() = Some((address, pairing));
                (self.deliver)(Event::PairCode(Ok(shown)));
            }
            Err(e) => (self.deliver)(Event::PairCode(Err(e.to_string()))),
        }
    }

    /// Answers the pairing under way. True when it ended paired, so a sync follows.
    fn pair_answer(&self, trust: bool) -> bool {
        let Some((address, pairing)) = self.pairing.borrow_mut().take() else {
            return false;
        };
        let answered = self.syncer.pair_answer(&address, &pairing, trust);
        let paired = matches!(answered, Ok(true));
        if paired {
            let store = self.syncer.store();
            let mut settings = store.settings();
            if settings.address == address.display() {
                settings.host_key = pairing.host_key.clone();
                let _ = store.save_settings(&settings);
            }
            anibeam_companion::client::pin_host_key(&address, Some(&pairing.host_key));
        }
        (self.deliver)(Event::PairDone(answered.map_err(|e| e.to_string())));
        paired
    }

    fn test(&self, address: &HostAddress) {
        (self.deliver)(Event::TestStarted);
        let result = self
            .syncer
            .test(address)
            .map(
                |hello| match crate::app::person_name(hello.profile.as_ref()) {
                    Some(name) => tr!(
                        "host-reached-for",
                        host = hello.host.as_str(),
                        version = hello.version.as_str(),
                        name = name
                    ),
                    None => tr!(
                        "host-reached",
                        host = hello.host.as_str(),
                        version = hello.version.as_str()
                    ),
                },
            )
            .map_err(|e| e.to_string());
        (self.deliver)(Event::TestDone(result));
    }

    fn sync(&self) {
        let store = self.syncer.store();
        // A fresh install has no computer until one is typed in, in onboarding or More (#736).
        // AniList's schedules for what the last computer had still come in.
        let Some(address) = store.settings().host() else {
            if let Some(cache) = store.cache()
                && let Some(anilist) = self
                    .syncer
                    .refresh_anilist_if_due(&cache, anibeam_companion::now())
            {
                (self.deliver)(Event::AniList(anilist));
            }
            return;
        };
        (self.deliver)(Event::SyncStarted);
        let now = anibeam_companion::now();
        match self.syncer.fetch_snapshot(&address, now) {
            Ok(cache) => {
                eprintln!(
                    "Anibeam sync: {} answered, {} series, {} subscriptions",
                    address.display(),
                    cache.snapshot.series.len(),
                    cache.snapshot.subscriptions.len()
                );
                (self.deliver)(Event::Snapshot(Box::new(cache.clone())));
                self.syncer
                    .fetch_posters(&address, &cache, |id| self.send_poster(id));
                // Last, so a host slow to ask its tailnet never holds up the screens.
                if let Some(cache) = self.syncer.fetch_peers(&address, &cache) {
                    (self.deliver)(Event::Snapshot(Box::new(cache)));
                }
                crate::airing::sync(&address);
                (self.deliver)(Event::SyncDone {
                    at: now,
                    error: None,
                });
            }
            Err(error) => {
                eprintln!("Anibeam sync: {} did not: {error:?}", address.display());
                if let Some(cache) = store.cache()
                    && let Some(anilist) = self.syncer.refresh_anilist_if_due(&cache, now)
                {
                    eprintln!(
                        "Anibeam sync: asked AniList, {} shows, error {:?}",
                        anilist.shows.len(),
                        anilist.error
                    );
                    (self.deliver)(Event::AniList(anilist));
                }
                (self.deliver)(Event::SyncDone {
                    at: now,
                    error: Some(error),
                });
            }
        }
    }
}

/// Commands go in through this; cloning it is cheap.
pub type Commands = Sender<Command>;
