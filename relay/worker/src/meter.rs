//! What one address, one site and everybody at one Cloudflare location may use,
//! counted without writing a row.
//!
//! The rate limiting bindings count a minute at most, so what a key may use over
//! a day is a [`Ledger`] kept in the location's cache: the first lane of a minute
//! is free, and each further one is paid from it. A ledger the cache dropped
//! starts full. Like the bindings, all of this is approximate and holds for one
//! location. The Cache API does nothing on a `workers.dev` address; there a
//! ledger only lasts as long as the isolate.
//!
//! Two things are counted. A *door* is a room made, a socket opened or a join
//! page shown, counted before any Durable Object is asked. *Talk* is what comes
//! after, counted in the object: a row for each time a room is stored, and one
//! for every twenty messages, which is how Cloudflare counts them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::IpAddr;

use anibeam_room::limit::{self, Ledger, Meter};
use worker::{Cache, Env, Response, Result};

use crate::{now_ms, random};

/// One meter and the binding that counts its lanes. The binding's limit in
/// `wrangler.toml` is the meter's `lane`, a minute.
struct Counter {
    binding: &'static str,
    meter: Meter,
}

/// The counters of one kind of use, narrowest first.
pub struct Gate {
    address: Counter,
    site: Counter,
    everybody: Counter,
}

pub const DOORS: Gate = Gate {
    address: Counter {
        binding: "DOOR_ADDRESS",
        meter: Meter {
            lane: 2,
            lanes: 45,
            saved: 600,
            back_ms: 180_000,
        },
    },
    site: Counter {
        binding: "DOOR_SITE",
        meter: Meter {
            lane: 3,
            lanes: 40,
            saved: 900,
            back_ms: 60_000,
        },
    },
    everybody: Counter {
        binding: "DOOR_ALL",
        meter: Meter {
            lane: 6,
            lanes: 50,
            saved: 2_000,
            back_ms: 60_000,
        },
    },
};

pub const TALK: Gate = Gate {
    address: Counter {
        binding: "TALK_ADDRESS",
        meter: Meter {
            lane: 3,
            lanes: 54,
            saved: 2_000,
            back_ms: 60_000,
        },
    },
    site: Counter {
        binding: "TALK_SITE",
        meter: Meter {
            lane: 6,
            lanes: 40,
            saved: 3_500,
            back_ms: 60_000,
        },
    },
    everybody: Counter {
        binding: "TALK_ALL",
        meter: Meter {
            lane: 12,
            lanes: 60,
            saved: 8_000,
            back_ms: 30_000,
        },
    },
};

/// The most messages one use of [`TALK`] stands for.
const MESSAGES: u8 = 20;

/// Where the ledgers live in the cache. Nothing answers here: every request to
/// the host goes to the Worker first.
const LEDGERS: &str = "https://rooms.anibeam.app/.ledger";

/// The most ledgers an isolate remembers.
const REMEMBERED: usize = 1_000;

/// The most lanes one use looks at before it gives up.
const TRIES: usize = 20;

thread_local! {
    /// The ledgers this isolate has used, the newest it knows of each.
    static LATEST: RefCell<HashMap<String, Ledger>> = RefCell::default();
}

impl Gate {
    /// Counts one use by `from`. False when the address, its site or everybody
    /// here has used what there is. A wider count is only asked once the
    /// narrower one let it through, and without an address only the widest.
    pub async fn admits(&self, env: &Env, from: Option<IpAddr>) -> bool {
        if let Some(address) = from.map(limit::limit_key)
            && !self.address.admits(env, &address.to_string()).await
        {
            return false;
        }
        if let Some(site) = from.and_then(limit::site_key)
            && !self.site.admits(env, &site.to_string()).await
        {
            return false;
        }
        self.everybody.admits(env, "all").await
    }

    /// Counts one message by `from`: one in [`MESSAGES`], drawn at random, is a
    /// use.
    pub async fn hears(&self, env: &Env, from: Option<IpAddr>) -> bool {
        random::<1>()[0] > u8::MAX / MESSAGES || self.admits(env, from).await
    }
}

impl Counter {
    /// Counts one use of `key`. A missing binding or a failed check lets it
    /// through.
    async fn admits(&self, env: &Env, key: &str) -> bool {
        let Ok(limiter) = env.rate_limiter(self.binding) else {
            return true;
        };
        let id = format!("{}/{key}", self.binding);
        let now = now_ms();
        for _ in 0..TRIES {
            let lane = latest(&id).map_or(0, |ledger| ledger.lane(now));
            match limiter.limit(format!("{key}#{lane}")).await {
                Ok(outcome) if !outcome.success => {}
                _ => return true,
            }
            // Another isolate may have paid for more lanes already
            let kept = read(&id).await;
            let mut ledger = latest(&id)
                .max(kept)
                .unwrap_or_else(|| Ledger::new(&self.meter, now));
            if ledger.lane(now) > lane {
                remember(&id, ledger);
                continue;
            }
            if !ledger.pay(&self.meter, now) {
                return false;
            }
            remember(&id, ledger);
            if let Err(err) = write(&id, &ledger, &self.meter).await {
                worker::console_warn!("a ledger was not kept: {err}");
            }
        }
        false
    }
}

fn latest(id: &str) -> Option<Ledger> {
    LATEST.with_borrow(|latest| latest.get(id).copied())
}

fn remember(id: &str, ledger: Ledger) {
    LATEST.with_borrow_mut(|latest| {
        if latest.len() >= REMEMBERED {
            latest.clear();
        }
        latest.insert(id.to_owned(), ledger);
    });
}

async fn read(id: &str) -> Option<Ledger> {
    let kept = Cache::default().get(format!("{LEDGERS}/{id}"), true).await;
    let mut kept = kept.ok()??;
    kept.json().await.ok()
}

async fn write(id: &str, ledger: &Ledger, meter: &Meter) -> Result<()> {
    let mut kept = Response::from_json(ledger)?;
    // After this long it would be full again, but never keep an address past a day
    let secs = (meter.full_ms() / 1_000).min(24 * 3_600);
    kept.headers_mut()
        .set("Cache-Control", &format!("max-age={secs}"))?;
    Cache::default().put(format!("{LEDGERS}/{id}"), kept).await
}
