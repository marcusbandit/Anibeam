//! The sync thread. It fetches from the computer and writes what came to the store; the UI
//! thread sends it commands and gets events back through the Slint event loop. The address
//! and the pairing's key are not its to write: a sync can take minutes, and they must not
//! wait behind one (`Store::save_host`, `Store::keep_host_key`).

use std::sync::mpsc::{Receiver, Sender};

use anibeam_companion::address::HostAddress;
use anibeam_companion::client::HostError;
use anibeam_companion::store::{AniListCache, Cache, Store};
use anibeam_companion::sync::Syncer;

use crate::pairs::Attempt;

pub enum Command {
    /// Sync with the saved address.
    Sync,
    /// Only ask the host who it is.
    Test(HostAddress),
    /// Another computer is the saved one, or none is: the screens have let go of every poster.
    HostChanged,
}

pub enum Event {
    SyncStarted,
    Snapshot(Box<Cache>),
    /// A poster, by its series, from the computer at this address.
    Poster(String, u64, crate::posters::Decoded),
    AniList(AniListCache),
    /// The sync ended; `None` when the host answered.
    SyncDone {
        at: i64,
        error: Option<HostError>,
    },
    TestStarted,
    TestDone(Result<String, String>),
    /// The code to compare and the computer's name, or why there is none.
    PairCode(Attempt, Result<(String, String), String>),
    /// How the pairing ended: paired or not and the computer's name, or why it failed.
    PairDone(Attempt, Result<(bool, String), String>),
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
            store.pin_saved_host();
            Worker {
                syncer: Syncer::new(store),
                deliver,
                sent_for: None,
            }
            .run(inbox)
        })
        .expect("the sync thread starts")
}

struct Worker<F: Fn(Event)> {
    syncer: Syncer,
    deliver: F,
    /// The computer whose posters on disk the screens have.
    sent_for: Option<String>,
}

impl<F: Fn(Event)> Worker<F> {
    fn run(mut self, inbox: Receiver<Command>) {
        // Posters already on disk first, so a cached library has its pictures at once.
        self.send_stored();
        while let Ok(first) = inbox.recv() {
            // Several sync requests in a row (launch, resume, the timer) make one sync.
            let mut sync = false;
            for command in std::iter::once(first).chain(inbox.try_iter()) {
                match command {
                    Command::Sync => sync = true,
                    Command::Test(address) => self.test(&address),
                    Command::HostChanged => self.send_stored(),
                }
            }
            if sync {
                self.sync();
            }
        }
    }

    /// Sends the posters of the snapshot on disk, when it is the saved computer's.
    fn send_stored(&mut self) {
        self.sent_for = None;
        let store = self.syncer.store();
        let saved = store.settings().host().map(|a| a.display());
        if let Some(cache) = store.cache().filter(|c| Some(&c.address) == saved.as_ref()) {
            self.send_posters(&cache);
        }
    }

    /// Sends the posters on disk that came from this snapshot's computer.
    fn send_posters(&mut self, cache: &Cache) {
        let store = self.syncer.store();
        for series in &cache.snapshot.series {
            let own = series
                .poster
                .as_ref()
                .is_some_and(|tag| store.poster_is_from(series.id, &cache.address, tag));
            if own {
                self.send_poster(&cache.address, series.id);
            }
        }
        self.sent_for = Some(cache.address.clone());
    }

    fn send_poster(&self, address: &str, series_id: u64) {
        if let Some(decoded) = self
            .syncer
            .store()
            .poster(series_id)
            .and_then(|b| crate::posters::decode(&b))
        {
            (self.deliver)(Event::Poster(address.to_string(), series_id, decoded));
        }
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

    fn sync(&mut self) {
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
            // Another computer was saved meanwhile, and its own sync follows; or none is.
            Ok(None) => {}
            Ok(Some(cache)) => {
                eprintln!(
                    "Anibeam sync: {} answered, {} series, {} subscriptions",
                    address.display(),
                    cache.snapshot.series.len(),
                    cache.snapshot.subscriptions.len()
                );
                (self.deliver)(Event::Snapshot(Box::new(cache.clone())));
                if self.sent_for.as_ref() != Some(&cache.address) {
                    self.send_posters(&cache);
                }
                self.syncer
                    .fetch_posters(&address, &cache, |id| self.send_poster(&cache.address, id));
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
