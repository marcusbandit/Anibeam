//! Pairing with a device that asks (#557), in the scheme of
//! `anibeam_host_api::pair`.
//!
//! One device pairs at a time. It commits to a nonce, hears this host's
//! nonce, reveals its own, and from then on both sides show the same six
//! digits. The person taps Trust on both; once both did, this host keeps the
//! device's key (`keys::pair`). Either side refusing, or two minutes passing,
//! ends it. After a pairing that did not end paired, a new one waits a few
//! seconds, so a device cannot flood the person with codes to compare.
//!
//! The state is pure: every step takes the time, so each rule is tested
//! without a server. The routes and the one-shot expiry are in `server` and
//! the crate root.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anibeam_contract::PairRequest;
use anibeam_foundation::sync::recover;
use anibeam_host_api::{PairStarted, pair};
use tokio::sync::watch;

/// How long a pairing waits for both answers.
pub const LASTS: Duration = Duration::from_secs(120);
/// How long after a pairing that did not end paired before another starts.
pub const QUIET: Duration = Duration::from_secs(10);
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
}

impl Refused {
    pub fn status(self) -> u16 {
        match self {
            Refused::Busy => 409,
            Refused::TooSoon => 429,
            Refused::Gone => 410,
            Refused::Bad => 400,
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Refused::Busy => "Another device is pairing with this computer. Try again in a moment.",
            Refused::TooSoon => "A pairing just ended. Try again in a few seconds.",
            Refused::Gone => "That pairing is over. Start again.",
            Refused::Bad => "That pairing request could not be read.",
        }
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
}

#[derive(Default)]
pub struct Pairing {
    state: Mutex<State>,
}

/// A name as a device gave it, cut to something a dialog can show. None when
/// nothing is left.
pub fn clean_name(name: &str) -> Option<String> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

impl Pairing {
    /// A device with `key` asks to pair under `name`, committing to its nonce.
    /// `random` becomes the host's nonce. Asking again with the same commit
    /// while it waits answers the same, so a retried request changes nothing;
    /// the same device with a new commit starts over. Answers the pairing's
    /// id, what the device is told, and the id of a pairing this one ended,
    /// which is the id itself when a retry changed nothing.
    pub fn start(
        &self,
        key: &str,
        name: &str,
        commit: &str,
        random: [u8; 32],
        now: Instant,
        now_secs: i64,
    ) -> Result<(u64, PairStarted, Option<u64>), Refused> {
        let name = clean_name(name).ok_or(Refused::Bad)?;
        if anibeam_host_api::proof::unhex::<32>(commit).is_none() {
            return Err(Refused::Bad);
        }
        let mut st = recover(&self.state);
        let ran_out = expire(&mut st, now);
        let mut replaced = None;
        if let Some(p) = &st.pending {
            if p.key != key {
                return Err(Refused::Busy);
            }
            if p.commit == commit && p.code.is_none() {
                return Ok((p.id, p.started(now), Some(p.id)));
            }
            replaced = Some(p.id);
        }
        if replaced.is_none() && st.quiet_until.is_some_and(|q| now < q) {
            return Err(Refused::TooSoon);
        }
        if let Some(old) = st.pending.take() {
            let _ = old.done.send(Some(false));
        }
        st.last_id += 1;
        let id = st.last_id;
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
        Ok((id, started, ran_out.or(replaced)))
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
        expire(&mut st, now);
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
    /// what it did and a receiver that says how the pairing ends.
    pub fn answer_device(
        &self,
        key: &str,
        host_nonce: &str,
        trust: bool,
        now: Instant,
    ) -> Result<(Step, watch::Receiver<Option<bool>>, Instant), Refused> {
        let mut st = recover(&self.state);
        expire(&mut st, now);
        let p = st
            .pending
            .as_mut()
            .filter(|p| p.key == key && p.host_nonce.eq_ignore_ascii_case(host_nonce))
            .filter(|p| p.code.is_some())
            .ok_or(Refused::Gone)?;
        // A second answer from the device changes nothing it already said.
        if p.device.is_none() {
            p.device = Some(trust);
        }
        let rx = p.done.subscribe();
        let until = p.until;
        let step = settle(&mut st, now);
        Ok((step, rx, until))
    }

    /// This side's answer to the pairing with `id`.
    pub fn answer_here(&self, id: u64, trust: bool, now: Instant) -> Result<Step, Refused> {
        let mut st = recover(&self.state);
        expire(&mut st, now);
        let p = st
            .pending
            .as_mut()
            .filter(|p| p.id == id && p.code.is_some())
            .ok_or(Refused::Gone)?;
        p.here = Some(trust);
        Ok(settle(&mut st, now))
    }

    /// The request to show, once the device revealed its nonce.
    pub fn request(&self, now: Instant) -> (Option<PairRequest>, Option<u64>) {
        let mut st = recover(&self.state);
        let ran_out = expire(&mut st, now);
        (st.pending.as_ref().and_then(Pending::request), ran_out)
    }

    /// Ends the pairing with `id` when it has run out by `now`. Answers its
    /// id when it did.
    pub fn expire(&self, id: u64, now: Instant) -> Option<u64> {
        let mut st = recover(&self.state);
        if st.pending.as_ref().is_some_and(|p| p.id == id) {
            expire(&mut st, now)
        } else {
            None
        }
    }

    /// The id of the pairing waiting now, for a test.
    pub fn waiting(&self) -> Option<u64> {
        recover(&self.state).pending.as_ref().map(|p| p.id)
    }
}

/// Ends a pairing that ran out. Answers its id.
fn expire(st: &mut State, now: Instant) -> Option<u64> {
    if st.pending.as_ref().is_some_and(|p| now >= p.until) {
        return Some(end(st, false, now));
    }
    None
}

/// Ends the pairing waiting now and says so to the device.
fn end(st: &mut State, paired: bool, now: Instant) -> u64 {
    let Some(p) = st.pending.take() else {
        return 0;
    };
    let _ = p.done.send(Some(paired));
    if !paired {
        st.quiet_until = Some(now + QUIET);
    }
    p.id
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
        Two {
            pairing: Pairing::default(),
            phone: DeviceKey::from_seed([7; 32]).public(),
            host: DeviceKey::from_seed([9; 32]).public(),
            t0: Instant::now(),
        }
    }

    /// Starts and reveals as the phone would. Answers the id and host nonce.
    fn shown(t: &Two, key: &str, at: Instant) -> (u64, String, String) {
        let dn = pair::nonce([1; 32]);
        let commit = pair::commit(key, &t.host, &dn);
        let (id, started, _) = t
            .pairing
            .start(key, "Pixel", &commit, [2; 32], at, 0)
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
        assert_eq!(*rx.borrow(), Some(true));
        assert_eq!(t.pairing.waiting(), None);

        // Here first, then the device. A paired end leaves no quiet time.
        let (id, hn, _) = shown(&t, &t.phone, t.t0);
        assert_eq!(t.pairing.answer_here(id, true, t.t0).unwrap(), Step::Waiting);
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
            t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap_err(),
            Refused::Gone
        );
        let dn = pair::nonce([1; 32]);
        let commit = pair::commit(&t.phone, &t.host, &dn);
        assert_eq!(
            t.pairing
                .start(&t.phone, "Pixel", &commit, [2; 32], t.t0, 0)
                .unwrap_err(),
            Refused::TooSoon
        );
        let later = t.t0 + QUIET;
        let (id, hn, _) = shown(&t, &t.phone, later);
        let (step, rx, _) = t.pairing.answer_device(&t.phone, &hn, false, later).unwrap();
        assert_eq!(step, Step::Ended { id });
        assert_eq!(*rx.borrow(), Some(false));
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
                .unwrap_err(),
            Refused::Busy
        );
        assert_eq!(
            t.pairing.reveal(&stranger, &t.host, &dn, t.t0).unwrap_err(),
            Refused::Gone
        );
        assert_eq!(
            t.pairing.answer_device(&stranger, &hn, true, t.t0).unwrap_err(),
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
            t.pairing.answer_device(&t.phone, &hn, true, t.t0).unwrap_err(),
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
            .unwrap();
        let (again, b, same) = t
            .pairing
            .start(&t.phone, "Pixel", &commit, [3; 32], t.t0, 0)
            .unwrap();
        assert_eq!((id, &a.host_nonce), (again, &b.host_nonce));
        assert_eq!(same, Some(id), "a retry is not a new pairing");
        assert_eq!(t.pairing.expire(id, t.t0), None);
        assert_eq!(t.pairing.expire(id, t.t0 + LASTS), Some(id));
        assert_eq!(t.pairing.waiting(), None);
    }

    #[test]
    fn names_are_cut_to_something_a_dialog_shows() {
        assert_eq!(clean_name("  Pixel\n10 "), Some("Pixel10".into()));
        assert_eq!(clean_name(" \t "), None);
        assert_eq!(clean_name(&"x".repeat(200)).unwrap().len(), NAME_MAX);
    }
}
