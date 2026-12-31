//! Pairing with a device that asks (#557), in the scheme of
//! `anibeam_host_api::pair`.
//!
//! One device pairs at a time. It commits to a nonce, hears this host's
//! nonce, reveals its own, and from then on both sides show the same six
//! digits. The person taps Trust on both; once both did, this host keeps the
//! device's key (`keys::pair`). Either side refusing, or two minutes passing,
//! ends it, and so does a device whose held Trust goes away: this side never
//! finishes alone. After a pairing that did not end paired, a new one waits, and the
//! wait doubles with each such end in a row (`quiet_for`). A device in the
//! middle learns the host's code before the person sees it, so without that
//! wait it could start over and over until the host's code matched the one
//! it showed the phone; with it, a million tries take years.
//!
//! The tailnet and the home network each have a pairing of their own
//! ([`Pairings`], #1825), each with its own wait. A device on the home network
//! that starts over and over makes only the home network wait, so the owner's
//! phone still pairs over Tailscale, and the wait that stops a device in the
//! middle from rerolling the code is as strict as it was.
//!
//! The state is pure: every step takes the time, so each rule is tested
//! without a server. The routes and the one-shot expiry are in `server` and
//! the crate root.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anibeam_contract::PairRequest;
use anibeam_foundation::sync::recover;
use anibeam_host_api::{PairStarted, pair};
use tokio::sync::watch;

/// How long a pairing waits for both answers.
pub const LASTS: Duration = Duration::from_secs(anibeam_host_api::PAIR_LASTS_SECS);
/// How long a device that paired still hears so, from the pairing's end.
const KEPT: Duration = Duration::from_secs(anibeam_host_api::PAIR_KEPT_SECS);
/// How many devices' ended pairings are remembered at most.
const KEPT_MAX: usize = 8;
/// How long after a pairing that did not end paired before another starts.
/// Each such end in a row doubles it, up to `QUIET_MAX`.
pub const QUIET: Duration = Duration::from_secs(10);
/// The longest wait between pairings.
pub const QUIET_MAX: Duration = Duration::from_secs(640);
/// How long without a pairing before the count of failed ones starts over.
const FORGIVE: Duration = Duration::from_secs(3600);
/// The longest name a device may give, in characters.
const NAME_MAX: usize = 64;

/// Why a step was refused, and what the device is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Another device is pairing right now.
    Busy,
    /// A pairing just ended unpaired; try again in a moment.
    TooSoon,
    /// No pairing of this device is waiting at this step.
    Gone,
    /// The query is not what the step reads, or the nonce does not open the
    /// commit.
    Bad,
    /// No window is open here to show the code and take the answer.
    NoWindow,
}

impl Refused {
    pub fn status(self) -> u16 {
        match self {
            Refused::Busy => 409,
            Refused::TooSoon => 429,
            Refused::Gone => 410,
            Refused::Bad => 400,
            Refused::NoWindow => anibeam_host_api::PAIR_NO_WINDOW,
        }
    }

    /// In this computer's language. A device words the refusals it knows
    /// from the status, in its own.
    pub fn message(self) -> String {
        let id = match self {
            Refused::Busy => "core-pair-busy",
            Refused::TooSoon => "core-pair-too-soon",
            Refused::Gone => "core-pair-gone",
            Refused::Bad => "core-pair-bad",
            Refused::NoWindow => "core-pair-no-window",
        };
        anibeam_contract::i18n::tr(id, &[])
    }
}

/// What an answer did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Waiting for the other side.
    Waiting,
    /// Both trusted: keep this key under this name.
    Paired { id: u64, key: String, name: String },
    /// One side refused.
    Ended { id: u64 },
}

struct Pending {
    id: u64,
    key: String,
    name: String,
    commit: String,
    host_nonce: String,
    /// Set once the device revealed its nonce.
    code: Option<String>,
    here: Option<bool>,
    device: Option<bool>,
    until: Instant,
    expires_at: i64,
    /// Says how it ended: `Some(true)` paired, `Some(false)` not.
    done: watch::Sender<Option<bool>>,
}

impl Pending {
    fn started(&self, now: Instant) -> PairStarted {
        PairStarted {
            host_nonce: self.host_nonce.clone(),
            expires_in: self.until.saturating_duration_since(now).as_secs(),
        }
    }

    /// Whether the device trusted and no longer holds a request to hear the end.
    fn left(&self) -> bool {
        self.device == Some(true) && self.done.receiver_count() == 0
    }

    fn request(&self) -> Option<PairRequest> {
        Some(PairRequest {
            id: self.id,
            name: self.name.clone(),
            code: self.code.clone()?,
            expires_at: self.expires_at,
            trusted_here: self.here == Some(true),
        })
    }
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    last_id: u64,
    quiet_until: Option<Instant>,
    /// Pairings in a row that ended without pairing.
    fails: u32,
    /// When the last pairing ended.
    last_end: Option<Instant>,
    /// The pairings that ended paired within `KEPT`, the last one of each
    /// device, oldest first, at most `KEPT_MAX`. A device hears so only once
    /// its key is kept (`Pairing::tell`), and again if that answer was lost.
    over: Vec<Over>,
    /// A pairing that ran out inside a step that has no way to say so. The
    /// pairing's own timer says it instead (`Pairing::expire`).
    ran_out: Option<u64>,
}

struct Over {
    id: u64,
    key: String,
    host_nonce: String,
    /// When it is forgotten.
    until: Instant,
    done: watch::Sender<Option<bool>>,
}

/// The wait after the `fails`-th pairing in a row that did not end paired.
pub fn quiet_for(fails: u32) -> Duration {
    let doubled = QUIET.saturating_mul(1 << fails.saturating_sub(1).min(16));
    doubled.min(QUIET_MAX)
}

/// What `Pairing::start` did.
pub struct Started {
    /// The pairing's id, what the device is told, and whether this was a
    /// retry of a start already answered; or why it was refused.
    pub outcome: Result<(u64, PairStarted, bool), Refused>,
    /// A pairing that ended along the way: ran out, or the same device
    /// started over.
    pub ended: Option<u64>,
}

#[derive(Default)]
pub struct Pairing {
    state: Mutex<State>,
    /// Whether a window here can show a pairing (`Pairing::set_shown`).
    shown: AtomicBool,
    /// How its ids are numbered: the `n`-th pairing is `n * step + offset`, so the ids of
    /// the two in [`Pairings`] never meet. `(0, 0)` counts 1, 2, 3.
    numbering: (u64, u64),
}

/// Where a device asks to pair from (#1825).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Over Tailscale.
    Tailnet,
    /// From the home network, or anywhere else off the tailnet.
    Home,
}

/// A pairing for each [`Side`], each with its own slot and its own wait, so a device on
/// one side can neither keep the other busy nor make it wait. A pairing's id says whose
/// it is: the tailnet's are even, the home network's odd.
pub struct Pairings {
    tailnet: Pairing,
    home: Pairing,
    /// The request on screen, which another never replaces while it lasts.
    front: Mutex<Front>,
}

#[derive(Default)]
struct Front {
    /// The request on screen.
    shown: Option<u64>,
    /// The last request the shell was told of.
    told: Option<u64>,
    /// Requests put away on screen (`HidePairRequest`), which never come up again.
    hidden: Vec<u64>,
}

impl Default for Pairings {
    fn default() -> Pairings {
        let numbered = |offset| Pairing {
            numbering: (2, offset),
            ..Pairing::default()
        };
        Pairings {
            tailnet: numbered(0),
            home: numbered(1),
            front: Mutex::default(),
        }
    }
}

impl Pairings {
    /// The pairing of devices that ask from `side`.
    pub fn side(&self, side: Side) -> &Pairing {
        match side {
            Side::Tailnet => &self.tailnet,
            Side::Home => &self.home,
        }
    }

    /// The pairing the one with `id` is in.
    fn of(&self, id: u64) -> &Pairing {
        if id % 2 == 1 {
            &self.home
        } else {
            &self.tailnet
        }
    }

    /// [`Pairing::set_shown`], for both.
    pub fn set_shown(&self, shown: bool) {
        self.tailnet.set_shown(shown);
        self.home.set_shown(shown);
    }

    /// [`Pairing::answer_here`], for the pairing with `id` wherever it is.
    pub fn answer_here(&self, id: u64, trust: bool, now: Instant) -> Result<Step, Refused> {
        self.of(id).answer_here(id, trust, now)
    }

    /// The request to show, with the pairings that ran out on the way. The one on screen
    /// stays there until it ends or is put away, so a stranger's request never takes its
    /// place under the owner's finger. With none on screen it is the tailnet's first, as
    /// the home network's may be a stranger's, so a stranger who starts over and over
    /// holds the screen for one pairing at most.
    pub fn request(&self, now: Instant) -> (Option<PairRequest>, Vec<u64>) {
        self.pick(&mut recover(&self.front), now)
    }

    /// [`Self::request`], and the request on screen once more when the shell was not told
    /// of it yet.
    pub fn to_tell(&self, now: Instant) -> (Option<PairRequest>, Vec<u64>) {
        let mut front = recover(&self.front);
        let (shown, ran_out) = self.pick(&mut front, now);
        let fresh = shown.filter(|r| front.told != Some(r.id));
        if let Some(r) = &fresh {
            front.told = Some(r.id);
        }
        (fresh, ran_out)
    }

    /// The request with `id` is off screen: the next one may come up in its place. It
    /// still runs out on its own, as unanswered is not a no.
    pub fn hide(&self, id: u64) {
        let mut front = recover(&self.front);
        if !front.hidden.contains(&id) {
            front.hidden.push(id);
        }
        if front.shown == Some(id) {
            front.shown = None;
        }
    }

    /// [`Self::request`] with the front held, taken before either side so the two are
    /// read as one: a request the other side brings up between them never slips in.
    fn pick(&self, front: &mut Front, now: Instant) -> (Option<PairRequest>, Vec<u64>) {
        let (tailnet, a) = self.tailnet.request(now);
        let (home, b) = self.home.request(now);
        // Only what still waits can be hidden, so the list stays two long at most.
        let live = |id: &u64| {
            [&tailnet, &home]
                .iter()
                .any(|r| r.as_ref().is_some_and(|r| r.id == *id))
        };
        front.hidden.retain(live);
        let (tailnet, home) = (
            tailnet.filter(|r| !front.hidden.contains(&r.id)),
            home.filter(|r| !front.hidden.contains(&r.id)),
        );
        let on = |r: &Option<PairRequest>| r.as_ref().is_some_and(|r| Some(r.id) == front.shown);
        let shown = if on(&tailnet) {
            tailnet
        } else if on(&home) {
            home
        } else {
            tailnet.or(home)
        };
        front.shown = shown.as_ref().map(|r| r.id);
        (shown, a.into_iter().chain(b).collect())
    }

    /// [`Pairing::expire`], for the pairing with `id` wherever it is.
    pub fn expire(&self, id: u64, now: Instant) -> Option<u64> {
        self.of(id).expire(id, now)
    }

    /// [`Pairing::tell`], for the pairing with `id` wherever it is.
    pub fn tell(&self, id: u64, paired: bool) {
        self.of(id).tell(id, paired);
    }

    /// [`Pairing::unpaired`], on both sides.
    pub fn unpaired(&self, key: &str) {
        self.tailnet.unpaired(key);
        self.home.unpaired(key);
    }
}

/// A name as a device gave it, cut to something a dialog can show. None when
/// nothing is left. Markup characters go too: Qt reads text with tags in it as
/// rich text, and a device's name is shown as words, never laid out.
pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | '&'))
        .take(NAME_MAX)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

impl Pairing {
    /// Says whether a window here can show a pairing. The headless service has
    /// none, so until a shell says so every start is refused, which counts as
    /// no pairing and leaves the wait as it was.
    pub fn set_shown(&self, shown: bool) {
        self.shown.store(shown, Ordering::SeqCst);
    }

    /// A device with `key` asks to pair under `name`, committing to its nonce.
    /// `random` becomes the host's nonce. Asking again with the same commit
    /// while it waits answers the same, so a retried request changes nothing.
    /// The same device with a new commit ends its pairing and waits like any
    /// other that did not pair: starting over must cost the wait, or a device
    /// in the middle could reroll the host's code for free. Answers the
    /// pairing's id, what the device is told, and whether it was a retry;
    /// either way, also the id of a pairing that ended here.
    pub fn start(
        &self,
        key: &str,
        name: &str,
        commit: &str,
        random: [u8; 32],
        now: Instant,
        now_secs: i64,
    ) -> Started {
        let mut st = recover(&self.state);
        let mut ended = expire(&mut st, now);
        if !self.shown.load(Ordering::SeqCst) {
            return Started {
                outcome: Err(Refused::NoWindow),
                ended,
            };
        }
        let Some(name) = clean_name(name) else {
            return Started {
                outcome: Err(Refused::Bad),
                ended,
            };
        };
        if anibeam_host_api::proof::unhex::<32>(commit).is_none() {
            return Started {
                outcome: Err(Refused::Bad),
                ended,
            };
        }
        if let Some(p) = &st.pending {
            if p.key != key {
                return Started {
                    outcome: Err(Refused::Busy),
                    ended,
                };
            }
            if p.commit.eq_ignore_ascii_case(commit) && p.code.is_none() {
                let outcome = Ok((p.id, p.started(now), true));
                return Started { outcome, ended };
            }
            ended = Some(end(&mut st, false, now));
        }
        let outcome = if st.quiet_until.is_some_and(|q| now < q) {
            Err(Refused::TooSoon)
        } else {
            let id = next_id(&mut st, self.numbering);
            Ok(begin(&mut st, id, key, name, commit, random, now, now_secs))
        };
        Started { outcome, ended }
    }

    /// The device reveals its nonce. Answers what to show: the request with
    /// its code, once, and the same again if the device asks twice.
    pub fn reveal(
        &self,
        key: &str,
        host_key: &str,
        device_nonce: &str,
        now: Instant,
    ) -> Result<(PairStarted, PairRequest, bool), Refused> {
        let mut st = recover(&self.state);
        quietly_expire(&mut st, now);
        let p = st
            .pending
            .as_mut()
            .filter(|p| p.key == key)
            .ok_or(Refused::Gone)?;
        if !pair::is_nonce(device_nonce) || !pair::opens(&p.commit, key, host_key, device_nonce) {
            return Err(Refused::Bad);
        }
        let first = p.code.is_none();
        let code = pair::code(key, host_key, device_nonce, &p.host_nonce);
        p.code = Some(code);
        let request = p.request().ok_or(Refused::Gone)?;
        Ok((p.started(now), request, first))
    }

    /// The device's own answer, for the pairing with `host_nonce`. Hands back
    /// what it did and a receiver that says how the pairing ends. While the
    /// pairing waits, the device may take its Trust back. A device that lost
    /// the answer to a pairing that ended paired asks again and hears it.
    pub fn answer_device(
        &self,
        key: &str,
        host_nonce: &str,
        trust: bool,
        now: Instant,
    ) -> Result<(Step, watch::Receiver<Option<bool>>, Instant), Refused> {
        let mut st = recover(&self.state);
        quietly_expire(&mut st, now);
        let Some(p) = st
            .pending
            .as_mut()
            .filter(|p| p.key == key && p.host_nonce.eq_ignore_ascii_case(host_nonce))
            .filter(|p| p.code.is_some())
        else {
            return st
                .over
                .iter()
                .filter(|o| trust && o.key == key && now < o.until)
                .find(|o| o.host_nonce.eq_ignore_ascii_case(host_nonce))
                .map(|o| (Step::Waiting, o.done.subscribe(), o.until))
                .ok_or(Refused::Gone);
        };
        p.device = Some(trust);
        let rx = p.done.subscribe();
        let until = p.until;
        let step = settle(&mut st, now);
        Ok((step, rx, until))
    }

    /// The device's held answer went away. Ends its pairing when it had
    /// trusted and holds no other request, and answers the id: a device that is
    /// not there to hear the end must not be paired without knowing.
    pub fn device_gone(&self, key: &str, host_nonce: &str, now: Instant) -> Option<u64> {
        let mut st = recover(&self.state);
        st.pending
            .as_ref()
            .filter(|p| p.key == key && p.host_nonce.eq_ignore_ascii_case(host_nonce))
            .filter(|p| p.left())?;
        Some(end(&mut st, false, now))
    }

    /// This side's answer to the pairing with `id`. It cannot finish the
    /// pairing of a device that trusted and then went away.
    pub fn answer_here(&self, id: u64, trust: bool, now: Instant) -> Result<Step, Refused> {
        let mut st = recover(&self.state);
        quietly_expire(&mut st, now);
        let p = st
            .pending
            .as_mut()
            .filter(|p| p.id == id && p.code.is_some())
            .ok_or(Refused::Gone)?;
        p.here = Some(trust);
        if p.left() {
            return Ok(Step::Ended {
                id: end(&mut st, false, now),
            });
        }
        Ok(settle(&mut st, now))
    }

    /// The request to show, once the device revealed its nonce.
    pub fn request(&self, now: Instant) -> (Option<PairRequest>, Option<u64>) {
        let mut st = recover(&self.state);
        let ran_out = expire(&mut st, now);
        (st.pending.as_ref().and_then(Pending::request), ran_out)
    }

    /// Ends the pairing with `id` when it has run out by `now`. Answers its
    /// id when it did, or when a step already ended it that way unsaid.
    pub fn expire(&self, id: u64, now: Instant) -> Option<u64> {
        let mut st = recover(&self.state);
        if st.pending.as_ref().is_some_and(|p| p.id == id) {
            expire(&mut st, now)
        } else if st.ran_out == Some(id) {
            st.ran_out.take()
        } else {
            None
        }
    }

    /// Tells the device of the pairing with `id`, which ended paired, whether
    /// its key was kept. Until then its answer waits.
    pub fn tell(&self, id: u64, paired: bool) {
        if let Some(over) = recover(&self.state).over.iter().find(|o| o.id == id) {
            over.done.send_replace(Some(paired));
        }
    }

    /// The device with `key` was unpaired here, so it no longer hears that its
    /// pairing ended paired.
    pub fn unpaired(&self, key: &str) {
        let mut st = recover(&self.state);
        st.over.retain(|o| {
            let gone = o.key.eq_ignore_ascii_case(key);
            if gone {
                o.done.send_replace(Some(false));
            }
            !gone
        });
    }

    /// The id of the pairing waiting now, for a test.
    pub fn waiting(&self) -> Option<u64> {
        recover(&self.state).pending.as_ref().map(|p| p.id)
    }
}

/// The id of the next pairing, numbered as `numbering` says ([`Pairing::numbering`]).
fn next_id(st: &mut State, (step, offset): (u64, u64)) -> u64 {
    st.last_id += 1;
    if step == 0 {
        st.last_id
    } else {
        st.last_id * step + offset
    }
}

/// Starts pairing `id`, the state already checked.
#[allow(clippy::too_many_arguments)]
fn begin(
    st: &mut State,
    id: u64,
    key: &str,
    name: String,
    commit: &str,
    random: [u8; 32],
    now: Instant,
    now_secs: i64,
) -> (u64, PairStarted, bool) {
    let (done, _) = watch::channel(None);
    let p = Pending {
        id,
        key: key.to_string(),
        name,
        commit: commit.to_ascii_lowercase(),
        host_nonce: pair::nonce(random),
        code: None,
        here: None,
        device: None,
        until: now + LASTS,
        expires_at: now_secs + LASTS.as_secs() as i64,
        done,
    };
    let started = p.started(now);
    st.pending = Some(p);
    (id, started, false)
}

/// Ends a pairing that ran out. Answers its id.
fn expire(st: &mut State, now: Instant) -> Option<u64> {
    if st.pending.as_ref().is_some_and(|p| now >= p.until) {
        return Some(end(st, false, now));
    }
    None
}

/// Ends a pairing that ran out inside a step that cannot say so; its timer
/// says so instead.
fn quietly_expire(st: &mut State, now: Instant) {
    if let Some(id) = expire(st, now) {
        st.ran_out = Some(id);
    }
}

/// Ends the pairing waiting now. The device hears an unpaired end at once and
/// a paired one from `Pairing::tell`, once its key is kept.
fn end(st: &mut State, paired: bool, now: Instant) -> u64 {
    let Some(p) = st.pending.take() else {
        return 0;
    };
    let id = p.id;
    if paired {
        st.over.retain(|o| o.key != p.key && now < o.until);
        if st.over.len() >= KEPT_MAX {
            st.over.remove(0);
        }
        st.over.push(Over {
            id,
            key: p.key,
            host_nonce: p.host_nonce,
            until: now + KEPT,
            done: p.done,
        });
    } else {
        let _ = p.done.send(Some(false));
    }
    if paired {
        st.fails = 0;
        st.quiet_until = None;
    } else {
        if st
            .last_end
            .is_some_and(|t| now.saturating_duration_since(t) >= FORGIVE)
        {
            st.fails = 0;
        }
        st.fails = st.fails.saturating_add(1);
        st.quiet_until = Some(now + quiet_for(st.fails));
    }
    st.last_end = Some(now);
    id
}

/// What the answers so far add up to.
fn settle(st: &mut State, now: Instant) -> Step {
    let Some(p) = &st.pending else {
        return Step::Waiting;
    };
    match (p.here, p.device) {
        (Some(false), _) | (_, Some(false)) => Step::Ended {
            id: end(st, false, now),
        },
        (Some(true), Some(true)) => {
            let (key, name) = (p.key.clone(), p.name.clone());
            let id = end(st, true, now);
            Step::Paired { id, key, name }
        }
        _ => Step::Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_host_api::proof::DeviceKey;

    struct Two {
        pairing: Pairing,
        phone: String,
        host: String,
        t0: Instant,
    }

    fn two() -> Two {
        let pairing = Pairing::default();
        pairing.set_shown(true);
        Two {
            pairing,
            phone: DeviceKey::from_seed([7; 32]).public(),
            host: DeviceKey::from_seed([9; 32]).public(),
            t0: Instant::now(),
        }
    }

    /// Starts and reveals as the phone would. Answers the id and host nonce.
    fn shown(t: &Two, key: &str, at: Instant) -> (u64, String, String) {
        shown_with(t, key, [2; 32], at)
    }

    /// `shown`, with the host's own random bytes.
    fn shown_with(t: &Two, key: &str, random: [u8; 32], at: Instant) -> (u64, String, String) {
        let dn = pair::nonce([1; 32]);
        let commit = pair::commit(key, &t.host, &dn);
        let (id, started, _) = t
            .pairing
            .start(key, "Pixel", &commit, random, at, 0)
            .outcome
            .unwrap();
        let (_, request, first) = t.pairing.reveal(key, &t.host, &dn, at).unwrap();
        assert!(first);
        assert_eq!(request.id, id);
        let device_code = pair::code(key, &t.host, &dn, &started.host_nonce);
        assert_eq!(request.code, device_code, "both sides show the same code");
        (id, started.host_nonce, request.code)
    }

    #[test]
    fn both_trusting_pairs_in_either_order() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let (step, rx, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        assert_eq!(step, Step::Waiting);
        assert_eq!(*rx.borrow(), None);
        let step = t.pairing.answer_here(id, true, t.t0).unwrap();
        assert_eq!(
            step,
            Step::Paired {
                id,
                key: t.phone.clone(),
                name: "Pixel".into()
            }
        );
        // The device hears it once the key is kept, not before.
        assert_eq!(*rx.borrow(), None);
        t.pairing.tell(id, true);
        assert_eq!(*rx.borrow(), Some(true));
        assert_eq!(t.pairing.waiting(), None);

        // Here first, then the device. A paired end leaves no quiet time.
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        assert_eq!(
            t.pairing.answer_here(id, true, t.t0).unwrap(),
            Step::Waiting
        );
        let (request, _) = t.pairing.request(t.t0);
        assert!(request.unwrap().trusted_here);
        let (step, _, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        assert!(matches!(step, Step::Paired { .. }));
    }

    #[test]
    fn either_side_refusing_ends_it_and_the_next_waits_a_moment() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        assert_eq!(
            t.pairing.answer_here(id, false, t.t0).unwrap(),
            Step::Ended { id }
        );
        assert_eq!(
            t.pairing
                .answer_device(&t.phone, &hn, true, t.t0)
                .unwrap_err(),
            Refused::Gone
        );
        let dn = pair::nonce([1; 32]);
        let commit = pair::commit(&t.phone, &t.host, &dn);
        assert_eq!(
            t.pairing
                .start(&t.phone, "Pixel", &commit, [2; 32], t.t0, 0)
                .outcome
                .unwrap_err(),
            Refused::TooSoon
        );
        let later = t.t0 + QUIET;
        let (id, hn, _) = shown(&t, &t.phone, later);
        let (step, rx, _) = t
            .pairing
            .answer_device(&t.phone, &hn, false, later)
            .unwrap();
        assert_eq!(step, Step::Ended { id });
        assert_eq!(*rx.borrow(), Some(false));
    }

    #[test]
    fn a_device_may_take_its_trust_back_while_the_pairing_waits() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let (_, held, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        let (step, _, _) = t.pairing.answer_device(&t.phone, &hn, false, t.t0).unwrap();
        assert_eq!(step, Step::Ended { id });
        assert_eq!(*held.borrow(), Some(false), "the held Trust hears it too");
        assert_eq!(
            t.pairing.answer_here(id, true, t.t0).unwrap_err(),
            Refused::Gone
        );
        assert!(costs_the_wait(&t), "backing out is no free reroll");
    }

    #[test]
    fn a_device_that_went_away_after_its_trust_is_not_paired_here_alone() {
        // The held request is dropped before the person here answers.
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let (_, held, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        assert_eq!(
            t.pairing.device_gone(&t.phone, &hn, t.t0),
            None,
            "still held"
        );
        drop(held);
        assert_eq!(
            t.pairing.answer_here(id, true, t.t0).unwrap(),
            Step::Ended { id }
        );
        assert!(costs_the_wait(&t));

        // Or the route says so first.
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        assert_eq!(
            t.pairing.device_gone(&t.phone, &hn, t.t0),
            None,
            "it has not answered yet"
        );
        drop(t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap());
        assert_eq!(
            t.pairing.device_gone(&t.phone, &pair::nonce([5; 32]), t.t0),
            None,
            "another pairing's request"
        );
        assert_eq!(t.pairing.device_gone(&t.phone, &hn, t.t0), Some(id));
        assert_eq!(t.pairing.device_gone(&t.phone, &hn, t.t0), None);
        assert!(costs_the_wait(&t));
    }

    #[test]
    fn a_device_that_lost_the_answer_of_a_paired_end_hears_it_again() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let (_, held, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        t.pairing.answer_here(id, true, t.t0).unwrap();
        drop(held);
        let ask = |key: &str, trust, at| t.pairing.answer_device(key, &hn, trust, at);
        let (step, rx, _) = ask(&t.phone, true, t.t0).unwrap();
        assert_eq!((step, *rx.borrow()), (Step::Waiting, None), "not kept yet");
        t.pairing.tell(id, true);
        assert_eq!(*rx.borrow(), Some(true));
        let (_, rx, _) = ask(&t.phone, true, t.t0).unwrap();
        assert_eq!(*rx.borrow(), Some(true));

        let stranger = DeviceKey::from_seed([8; 32]).public();
        assert_eq!(ask(&stranger, true, t.t0).unwrap_err(), Refused::Gone);
        assert_eq!(ask(&t.phone, false, t.t0).unwrap_err(), Refused::Gone);
    }

    /// Pairs `key` at `at`, trusted by the person here at `ends`, and hands back
    /// the host's nonce, which is the device's own.
    fn paired(t: &Two, key: &str, at: Instant, ends: Instant) -> String {
        let random = anibeam_host_api::proof::unhex(key).unwrap();
        let (id, hn, _) = shown_with(t, key, random, at);
        let _held = t.pairing.answer_device(key, &hn, true, at).unwrap();
        t.pairing.answer_here(id, true, ends).unwrap();
        t.pairing.tell(id, true);
        hn
    }

    #[test]
    fn a_paired_end_is_remembered_from_the_end_and_for_each_device() {
        let t = two();
        let second = Duration::from_secs(1);
        let ends = t.t0 + LASTS - second;
        let hn = paired(&t, &t.phone, t.t0, ends);
        // Another device pairs meanwhile.
        let tablet = DeviceKey::from_seed([8; 32]).public();
        let theirs = paired(&t, &tablet, ends + second, ends + second);

        let hears = |key: &str, hn: &str, at| {
            t.pairing
                .answer_device(key, hn, true, at)
                .is_ok_and(|(_, rx, _)| *rx.borrow() == Some(true))
        };
        assert!(hears(&t.phone, &hn, ends + KEPT - second));
        assert!(hears(&tablet, &theirs, ends + KEPT - second));
        assert!(!hears(&tablet, &hn, ends), "another device's pairing");
        assert!(!hears(&t.phone, &hn, ends + KEPT));

        // Unpairing one leaves the other's.
        t.pairing.unpaired(&t.phone);
        assert!(!hears(&t.phone, &hn, ends));
        assert!(hears(&tablet, &theirs, ends));
    }

    #[test]
    fn only_so_many_ended_pairings_are_remembered() {
        let t = two();
        let kept = || recover(&t.pairing.state).over.len();
        for n in 0..3 {
            paired(&t, &t.phone, t.t0, t.t0);
            assert_eq!(kept(), 1, "one a device, after {n} more");
        }
        for seed in 20..20 + 2 * KEPT_MAX as u8 {
            paired(&t, &DeviceKey::from_seed([seed; 32]).public(), t.t0, t.t0);
        }
        assert_eq!(kept(), KEPT_MAX);
        // The old ones go with the next pairing.
        let later = t.t0 + KEPT;
        paired(&t, &t.phone, later, later);
        assert_eq!(kept(), 1);
    }

    #[test]
    fn an_unpaired_device_no_longer_hears_that_it_paired() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let (_, held, _) = t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap();
        t.pairing.answer_here(id, true, t.t0).unwrap();
        t.pairing.tell(id, true);
        let ask = || t.pairing.answer_device(&t.phone, &hn, true, t.t0);
        t.pairing.unpaired(&DeviceKey::from_seed([8; 32]).public());
        assert_eq!(*ask().unwrap().1.borrow(), Some(true), "another device");
        t.pairing.unpaired(&t.phone);
        assert_eq!(ask().unwrap_err(), Refused::Gone);
        assert_eq!(*held.borrow(), Some(false));
    }

    #[test]
    fn a_pairing_no_window_can_show_is_refused_and_costs_no_wait() {
        let t = two();
        t.pairing.set_shown(false);
        for _ in 0..3 {
            assert_eq!(start_again(&t).unwrap_err(), Refused::NoWindow);
        }
        assert_eq!(t.pairing.waiting(), None);
        t.pairing.set_shown(true);
        assert!(start_again(&t).is_ok());
    }

    /// Another start by the phone at `t0`, with a nonce of its own.
    fn start_again(t: &Two) -> Result<(u64, PairStarted, bool), Refused> {
        let commit = pair::commit(&t.phone, &t.host, &pair::nonce([4; 32]));
        t.pairing
            .start(&t.phone, "Pixel", &commit, [5; 32], t.t0, 0)
            .outcome
    }

    fn costs_the_wait(t: &Two) -> bool {
        start_again(t).unwrap_err() == Refused::TooSoon
    }

    #[test]
    fn one_device_at_a_time_and_only_that_device_answers() {
        let t = two();
        let (_, hn, _) = shown(&t, &t.phone, t.t0);
        let stranger = DeviceKey::from_seed([8; 32]).public();
        let dn = pair::nonce([3; 32]);
        let commit = pair::commit(&stranger, &t.host, &dn);
        assert_eq!(
            t.pairing
                .start(&stranger, "Other", &commit, [4; 32], t.t0, 0)
                .outcome
                .unwrap_err(),
            Refused::Busy
        );
        assert_eq!(
            t.pairing.reveal(&stranger, &t.host, &dn, t.t0).unwrap_err(),
            Refused::Gone
        );
        assert_eq!(
            t.pairing
                .answer_device(&stranger, &hn, true, t.t0)
                .unwrap_err(),
            Refused::Gone
        );
        // The right device with the wrong host nonce is an old pairing's answer.
        assert_eq!(
            t.pairing
                .answer_device(&t.phone, &pair::nonce([5; 32]), true, t.t0)
                .unwrap_err(),
            Refused::Gone
        );
    }

    #[test]
    fn a_nonce_that_does_not_open_the_commit_shows_no_code() {
        let t = two();
        let commit = pair::commit(&t.phone, &t.host, &pair::nonce([1; 32]));
        t.pairing
            .start(&t.phone, "Pixel", &commit, [2; 32], t.t0, 0)
            .outcome
            .unwrap();
        assert_eq!(
            t.pairing
                .reveal(&t.phone, &t.host, &pair::nonce([6; 32]), t.t0)
                .unwrap_err(),
            Refused::Bad
        );
        assert_eq!(t.pairing.request(t.t0).0, None);
        // Nor can the device answer before a code was shown.
        let hn = pair::nonce([2; 32]);
        assert_eq!(
            t.pairing
                .answer_device(&t.phone, &hn, true, t.t0)
                .unwrap_err(),
            Refused::Gone
        );
    }

    #[test]
    fn a_retried_start_answers_the_same_and_a_pairing_runs_out() {
        let t = two();
        let commit = pair::commit(&t.phone, &t.host, &pair::nonce([1; 32]));
        let (id, a, _) = t
            .pairing
            .start(&t.phone, "Pixel", &commit, [2; 32], t.t0, 0)
            .outcome
            .unwrap();
        let (again, b, same) = t
            .pairing
            .start(&t.phone, "Pixel", &commit, [3; 32], t.t0, 0)
            .outcome
            .unwrap();
        assert_eq!((id, &a.host_nonce), (again, &b.host_nonce));
        assert!(same, "a retry is not a new pairing");
        assert_eq!(t.pairing.expire(id, t.t0), None);
        assert_eq!(t.pairing.expire(id, t.t0 + LASTS), Some(id));
        assert_eq!(t.pairing.waiting(), None);
    }

    #[test]
    fn a_pairing_that_runs_out_inside_an_answer_is_still_announced_once() {
        let t = two();
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        let late = t.t0 + LASTS;
        assert_eq!(
            t.pairing
                .answer_device(&t.phone, &hn, true, late)
                .unwrap_err(),
            Refused::Gone
        );
        // The answer could not say it ended, so the pairing's timer does.
        assert_eq!(t.pairing.expire(id, late), Some(id));
        assert_eq!(t.pairing.expire(id, late), None);
    }

    #[test]
    fn starting_over_costs_the_wait_and_the_wait_doubles() {
        // A device in the middle knows the host's code before the person sees
        // it, so starting over to reroll it must never be free.
        let t = two();
        let start = |seed: u8, at: Instant| {
            let commit = pair::commit(&t.phone, &t.host, &pair::nonce([seed; 32]));
            t.pairing
                .start(&t.phone, "Pixel", &commit, [seed; 32], at, 0)
        };
        let first = start(1, t.t0);
        let (id, _, retry) = first.outcome.unwrap();
        assert!(!retry);
        let again = start(2, t.t0);
        assert_eq!(again.outcome.unwrap_err(), Refused::TooSoon);
        assert_eq!(again.ended, Some(id), "the old pairing ended unpaired");
        assert_eq!(t.pairing.waiting(), None);

        // Each end in a row without pairing waits twice as long.
        let mut at = t.t0;
        for fails in 1..=3 {
            at += quiet_for(fails);
            let (id, _, _) = start(10 + fails as u8, at).outcome.unwrap();
            assert_eq!(t.pairing.expire(id, at + LASTS), Some(id));
            at += LASTS;
            let early = at + quiet_for(fails + 1) - Duration::from_secs(1);
            assert_eq!(start(20, early).outcome.unwrap_err(), Refused::TooSoon);
        }
        assert_eq!(quiet_for(1), QUIET);
        assert_eq!(quiet_for(2), QUIET * 2);
        assert_eq!(quiet_for(40), QUIET_MAX);

        // Pairing clears it.
        at += quiet_for(4);
        let (id, hn, _) = shown(&t, &t.phone, at);
        t.pairing.answer_here(id, true, at).unwrap();
        t.pairing.answer_device(&t.phone, &hn, true, at).unwrap();
        assert!(start(30, at).outcome.is_ok());
    }

    #[test]
    fn each_side_pairs_and_waits_on_its_own() {
        // #1825: a device on the home network that starts over and over never reveals,
        // and the owner's phone pairs over Tailscale meanwhile.
        let pairings = Pairings::default();
        pairings.set_shown(true);
        let host = DeviceKey::from_seed([9; 32]).public();
        let stranger = DeviceKey::from_seed([3; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]).public();
        let t0 = Instant::now();
        let start = |side, key: &str, seed: u8, at| {
            let commit = pair::commit(key, &host, &pair::nonce([seed; 32]));
            pairings
                .side(side)
                .start(key, "Device", &commit, [seed; 32], at, 0)
                .outcome
        };
        let (home_id, _, _) = start(Side::Home, &stranger, 1, t0).unwrap();
        assert_eq!(start(Side::Home, &phone, 2, t0).unwrap_err(), Refused::Busy);
        let (tailnet_id, started, _) = start(Side::Tailnet, &phone, 2, t0).unwrap();
        assert_ne!(home_id, tailnet_id);
        assert_eq!((home_id % 2, tailnet_id % 2), (1, 0), "an id says its side");
        // Rerolling on the home network costs the home network the wait, as before.
        assert_eq!(
            start(Side::Home, &stranger, 3, t0).unwrap_err(),
            Refused::TooSoon
        );
        let later = t0 + quiet_for(1);
        let (id, _, _) = start(Side::Home, &stranger, 4, later).unwrap();
        assert_eq!(pairings.expire(id, later + LASTS), Some(id));
        let early = later + LASTS + quiet_for(2) - Duration::from_secs(1);
        assert_eq!(
            start(Side::Home, &stranger, 5, early).unwrap_err(),
            Refused::TooSoon,
            "and the wait still doubles"
        );
        // The tailnet's pairing goes on: shown first, answered here by its id.
        let dn = pair::nonce([2; 32]);
        pairings
            .side(Side::Tailnet)
            .reveal(&phone, &host, &dn, t0)
            .unwrap();
        let (request, ran_out) = pairings.request(t0);
        assert_eq!(request.map(|r| r.id), Some(tailnet_id));
        assert!(ran_out.is_empty());
        let _held = pairings
            .side(Side::Tailnet)
            .answer_device(&phone, &started.host_nonce, true, t0)
            .unwrap();
        assert!(matches!(
            pairings.answer_here(tailnet_id, true, t0),
            Ok(Step::Paired { .. })
        ));
        // A device cannot answer the other side's pairing.
        assert_eq!(
            pairings
                .side(Side::Home)
                .answer_device(&phone, &started.host_nonce, true, t0)
                .unwrap_err(),
            Refused::Gone
        );
    }

    #[test]
    fn a_request_on_screen_is_never_replaced_by_another() {
        let pairings = Pairings::default();
        pairings.set_shown(true);
        let host = DeviceKey::from_seed([9; 32]).public();
        let stranger = DeviceKey::from_seed([3; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]).public();
        let t0 = Instant::now();
        let ask = |side, key: &str, seed: u8| {
            let nonce = pair::nonce([seed; 32]);
            let commit = pair::commit(key, &host, &nonce);
            let (id, _, _) = pairings
                .side(side)
                .start(key, "Device", &commit, [seed; 32], t0, 0)
                .outcome
                .unwrap();
            pairings.side(side).reveal(key, &host, &nonce, t0).unwrap();
            id
        };
        let shown = |pairings: &Pairings| pairings.request(t0).0.map(|r| r.id);
        // The stranger's request is on screen when the owner's phone asks over Tailscale:
        // the stranger's stays, and the shell is told of nothing new.
        let home = ask(Side::Home, &stranger, 1);
        assert_eq!(pairings.to_tell(t0).0.map(|r| r.id), Some(home));
        let tailnet = ask(Side::Tailnet, &phone, 2);
        assert_eq!(shown(&pairings), Some(home));
        assert_eq!(pairings.to_tell(t0).0, None);
        // Once it ends, the owner's comes up, and the shell hears of it.
        assert!(matches!(
            pairings.answer_here(home, false, t0),
            Ok(Step::Ended { .. })
        ));
        assert_eq!(pairings.to_tell(t0).0.map(|r| r.id), Some(tailnet));
        // The other way round: a stranger revealing now changes nothing on screen.
        let later = Pairings::default();
        later.set_shown(true);
        let t = {
            let nonce = pair::nonce([2; 32]);
            let commit = pair::commit(&phone, &host, &nonce);
            let (id, _, _) = later
                .side(Side::Tailnet)
                .start(&phone, "Device", &commit, [2; 32], t0, 0)
                .outcome
                .unwrap();
            later
                .side(Side::Tailnet)
                .reveal(&phone, &host, &nonce, t0)
                .unwrap();
            id
        };
        assert_eq!(later.to_tell(t0).0.map(|r| r.id), Some(t));
        let nonce = pair::nonce([1; 32]);
        let commit = pair::commit(&stranger, &host, &nonce);
        later
            .side(Side::Home)
            .start(&stranger, "Device", &commit, [1; 32], t0, 0)
            .outcome
            .unwrap();
        later
            .side(Side::Home)
            .reveal(&stranger, &host, &nonce, t0)
            .unwrap();
        assert_eq!(shown(&later), Some(t));
        assert_eq!(later.to_tell(t0).0, None);
    }

    #[test]
    fn a_request_put_away_lets_the_next_come_up_and_never_returns() {
        let pairings = Pairings::default();
        pairings.set_shown(true);
        let host = DeviceKey::from_seed([9; 32]).public();
        let stranger = DeviceKey::from_seed([3; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]).public();
        let t0 = Instant::now();
        let ask = |side, key: &str, seed: u8| {
            let nonce = pair::nonce([seed; 32]);
            let commit = pair::commit(key, &host, &nonce);
            let (id, _, _) = pairings
                .side(side)
                .start(key, "Device", &commit, [seed; 32], t0, 0)
                .outcome
                .unwrap();
            pairings.side(side).reveal(key, &host, &nonce, t0).unwrap();
            id
        };
        let home = ask(Side::Home, &stranger, 1);
        assert_eq!(pairings.to_tell(t0).0.map(|r| r.id), Some(home));
        let tailnet = ask(Side::Tailnet, &phone, 2);
        // The owner closes the stranger's: their own comes up at once, as news.
        pairings.hide(home);
        assert_eq!(pairings.to_tell(t0).0.map(|r| r.id), Some(tailnet));
        // Once the owner's ends, the stranger's stays away though it still waits.
        assert!(matches!(
            pairings.answer_here(tailnet, false, t0),
            Ok(Step::Ended { .. })
        ));
        assert_eq!(pairings.request(t0).0, None);
        assert_eq!(pairings.side(Side::Home).waiting(), Some(home));
    }

    #[test]
    fn names_are_cut_to_something_a_dialog_shows() {
        assert_eq!(clean_name("  Pixel\n10 "), Some("Pixel10".into()));
        assert_eq!(clean_name(" \t "), None);
        assert_eq!(
            clean_name("<b>Pixel</b> & co").as_deref(),
            Some("bPixel/b  co")
        );
        assert_eq!(clean_name(&"x".repeat(200)).unwrap().len(), NAME_MAX);
    }
}
