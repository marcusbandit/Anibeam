//! The limits both relays share, pure so the Worker and the native relay apply
//! the same numbers: messages a second per connection, how long a socket may
//! go without saying hello, and the address a per address limit counts by.
//!
//! [`Budget`] and [`Unsaved`] are for a relay that stores its rooms and pays for
//! every row: how many rows one room may write, and when each change is stored.
//! [`Meter`] holds what one key may use in a day where only a minute is counted.

use std::net::{IpAddr, Ipv6Addr};

use serde::{Deserialize, Serialize};

use crate::proto::{ClientMsg, ErrorCode, ServerMsg};
use crate::room::Change;

/// The most messages one connection, or one member, may send in a second.
pub const RATE_PER_SEC: u32 = 20;

/// How long a socket may stay open without saying hello, in ms. Past it the
/// relay closes the socket.
pub const HELLO_MS: u64 = 10_000;

/// What to do with one message under the rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Within the rate: handle it.
    Pass,
    /// The first one over: drop it and answer [`refusal`].
    Refuse,
    /// Further over: drop it without a word.
    Drop,
}

/// Counts messages in one second windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    start_ms: u64,
    count: u32,
}

impl Window {
    pub fn new(now_ms: u64) -> Window {
        Window {
            start_ms: now_ms,
            count: 0,
        }
    }

    /// A window as a caller stored it: when it started and what it counted.
    pub fn from_parts(start_ms: u64, count: u32) -> Window {
        Window { start_ms, count }
    }

    /// When the window started and what it has counted, for a caller that
    /// stores them.
    pub fn parts(self) -> (u64, u32) {
        (self.start_ms, self.count)
    }

    /// Counts one message sent at `now_ms`.
    pub fn hit(&mut self, now_ms: u64) -> Verdict {
        if now_ms >= self.start_ms.saturating_add(1_000) || now_ms < self.start_ms {
            *self = Window::new(now_ms);
        }
        self.count = self.count.saturating_add(1);
        if self.count <= RATE_PER_SEC {
            Verdict::Pass
        } else if self.count == RATE_PER_SEC + 1 {
            Verdict::Refuse
        } else {
            Verdict::Drop
        }
    }
}

/// Whether a frame is a `bye`, which no rate ever drops: a lost one would hold
/// the seat, and the host role, for the whole grace.
pub fn is_bye(text: &str) -> bool {
    matches!(ClientMsg::parse(text), Ok(ClientMsg::Bye))
}

/// The rows a room may write before it slows down, for each of the two things
/// it counts apart: who is in it, and what plays. Neither can use up the other's.
pub const ROOM_ROWS: u32 = 500;

/// How often a room gets one of each back, in ms.
pub const ROW_BACK_MS: u64 = 120_000;

/// The most rows one room writes in a day at full speed.
pub const ROOM_ROWS_A_DAY: u32 = 2 * (ROOM_ROWS + (24 * 3_600_000 / ROW_BACK_MS) as u32);

/// The rows statuses leave to the play state.
pub const STATUS_LEAVES: u32 = ROOM_ROWS / 2;

/// How long after one write the play state is stored again, in ms.
pub const SAVE_EVERY_MS: u64 = 1_000;

/// How long after any write a status alone is stored, in ms.
pub const STATUS_EVERY_MS: u64 = 60_000;

/// Rows left, one back every [`ROW_BACK_MS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Rows {
    left: u32,
    /// When `left` last grew.
    at_ms: u64,
}

impl Default for Rows {
    fn default() -> Rows {
        Rows {
            left: ROOM_ROWS,
            at_ms: 0,
        }
    }
}

impl Rows {
    fn left(&mut self, now_ms: u64) -> u32 {
        refill(
            &mut self.left,
            &mut self.at_ms,
            ROOM_ROWS,
            ROW_BACK_MS,
            now_ms,
        );
        self.left
    }

    fn pay(&mut self) {
        self.left = self.left.saturating_sub(1);
    }
}

/// Gives `left` one back for every `every_ms` since `at_ms`, up to `most`.
fn refill(left: &mut u32, at_ms: &mut u64, most: u32, every_ms: u64, now_ms: u64) {
    let back = now_ms.saturating_sub(*at_ms) / every_ms;
    if back >= u64::from(most.saturating_sub(*left)) {
        *left = most;
        *at_ms = now_ms;
    } else {
        *left += back as u32;
        *at_ms += back * every_ms;
    }
}

/// The rows one room may still write. It never refuses anyone: a change the
/// room has no row for rides on the sockets ([`Step::Carry`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    people: Rows,
    play: Rows,
    /// When the room was last stored.
    saved_ms: u64,
}

/// What a relay does next about the changes it has not stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing: all of it is stored, or on the sockets.
    Done,
    /// Have every socket carry the room.
    Carry,
    /// Store the room after this many ms, and ask again then if it is not 0.
    Store(u64),
}

impl Budget {
    fn step(&mut self, change: Change, now_ms: u64) -> Step {
        let since = now_ms.saturating_sub(self.saved_ms);
        match change {
            Change::Nothing => Step::Done,
            Change::Always => Step::Store(0),
            Change::People if self.people.left(now_ms) > 0 => Step::Store(0),
            Change::Play if self.play.left(now_ms) > 0 => {
                Step::Store(SAVE_EVERY_MS.saturating_sub(since))
            }
            Change::Status
                if self.play.left(now_ms) > STATUS_LEAVES && since >= STATUS_EVERY_MS =>
            {
                Step::Store(0)
            }
            _ => Step::Carry,
        }
    }

    /// Pays for storing `change`, which stores the whole room.
    pub fn stored(&mut self, change: Change, now_ms: u64) {
        if change <= Change::Play || self.people.left(now_ms) == 0 {
            self.play.pay();
        } else {
            self.people.pay();
        }
        self.saved_ms = now_ms;
    }

    /// Pays for setting the alarm.
    pub fn alarm(&mut self) {
        self.people.pay();
    }

    /// Whether the room has a row for the alarm that closes a silent socket.
    pub fn has_alarm(&mut self, now_ms: u64) -> bool {
        self.people.left(now_ms) > 0
    }
}

/// What a room has that storage does not, and whether the sockets carry it. A
/// relay follows [`Unsaved::step`] until it says [`Step::Done`] before it lets a
/// room leave memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unsaved {
    /// The most important change.
    change: Change,
    /// Whether the play state is among them, which is stored even when there is
    /// no row for who is in the room.
    play: bool,
    #[serde(skip)]
    carried: bool,
}

impl Unsaved {
    /// The changes of a room read back from the sockets that carried it.
    pub fn read_back(self) -> Unsaved {
        Unsaved {
            carried: true,
            ..self
        }
    }

    pub fn change(&self) -> Change {
        self.change
    }

    pub fn add(&mut self, change: Change) {
        if change != Change::Nothing {
            self.change = self.change.max(change);
            self.play |= change == Change::Play;
            self.carried = false;
        }
    }

    /// Takes back what could not be stored after all.
    pub fn restore(&mut self, lost: Unsaved) {
        self.add(lost.change);
        self.play |= lost.play;
    }

    /// What to do next.
    pub fn step(&self, budget: &mut Budget, now_ms: u64) -> Step {
        let mut step = budget.step(self.change, now_ms);
        if step == Step::Carry && self.play {
            step = budget.step(Change::Play, now_ms);
        }
        match step {
            Step::Carry if self.carried => Step::Done,
            step => step,
        }
    }

    /// Every socket carries the room as it is now.
    pub fn carried(&mut self) {
        self.carried = true;
    }

    /// Storage has the room as it is now.
    pub fn stored(&mut self) {
        *self = Unsaved::default();
    }
}

/// A limit on what one key may use, a minute and over a day, for a relay whose
/// counters only know a minute. The minute is cut in lanes of `lane` uses. The
/// first is free; each further one is paid from a [`Ledger`].
#[derive(Clone, Copy, Debug)]
pub struct Meter {
    /// Uses in one lane.
    pub lane: u32,
    /// The most lanes in a minute.
    pub lanes: u32,
    /// The most uses the ledger holds for busy minutes.
    pub saved: u32,
    /// How often one of those comes back, in ms.
    pub back_ms: u64,
}

impl Meter {
    /// The most uses in a day at full speed.
    pub const fn a_day(&self) -> u32 {
        24 * 60 * self.lane + self.saved + (24 * 3_600_000 / self.back_ms) as u32
    }

    /// How long until an unused ledger is full again, in ms.
    pub const fn full_ms(&self) -> u64 {
        self.saved as u64 * self.back_ms
    }
}

/// What a key has left for its busy minutes, and how many lanes of this minute
/// it has paid. Two copies that pay for the same lane agree, so it may be kept
/// where the last write wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Ledger {
    minute: u64,
    lane: u32,
    left: u32,
    at_ms: u64,
}

impl Ledger {
    pub fn new(meter: &Meter, now_ms: u64) -> Ledger {
        Ledger {
            minute: now_ms / 60_000,
            lane: 0,
            left: meter.saved,
            at_ms: now_ms,
        }
    }

    /// The last lane paid for this minute.
    pub fn lane(&self, now_ms: u64) -> u32 {
        if self.minute == now_ms / 60_000 {
            self.lane
        } else {
            0
        }
    }

    /// Pays for one more lane. False when the minute has no more, or nothing is
    /// left to pay with.
    pub fn pay(&mut self, meter: &Meter, now_ms: u64) -> bool {
        let lane = self.lane(now_ms) + 1;
        refill(
            &mut self.left,
            &mut self.at_ms,
            meter.saved,
            meter.back_ms,
            now_ms,
        );
        if lane >= meter.lanes || self.left < meter.lane {
            return false;
        }
        self.left -= meter.lane;
        (self.minute, self.lane) = (now_ms / 60_000, lane);
        true
    }
}

/// How one use of an address was counted: for itself, for the site it is in and
/// for everybody. A wider count is only asked once the narrower one let it through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// The lane it used, `None` when the address has none left.
    pub lane: Option<u32>,
    pub site: bool,
    pub everybody: bool,
}

impl Counted {
    /// Whether something new is let in.
    pub fn admitted(&self) -> bool {
        self.lane.is_some() && self.site && self.everybody
    }

    /// Whether a message of someone already connected is heard. In its first lane
    /// of the minute an address answers for itself, not for everybody.
    pub fn heard(&self) -> bool {
        self.site && self.lane.is_some_and(|lane| lane == 0 || self.everybody)
    }
}

/// The answer to the first message over the rate. Not fatal.
pub fn refusal() -> ServerMsg {
    ServerMsg::Error {
        code: ErrorCode::RateLimited,
        message: format!("at most {RATE_PER_SEC} messages a second"),
    }
}

/// The answer to a socket that never said hello, just before it is closed.
pub fn no_hello() -> ServerMsg {
    ServerMsg::Error {
        code: ErrorCode::Proto,
        message: "hello must come first".into(),
    }
}

/// The address a per address limit counts: an IPv6 address by its /64, which
/// one machine usually has whole, and an IPv4 mapped one as plain IPv4.
pub fn limit_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

/// The /48 an IPv6 address is in, the most one place usually gets. `None` for
/// IPv4, where the address itself is the whole.
pub fn site_key(ip: IpAddr) -> Option<IpAddr> {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            Some(IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], 0, 0, 0, 0, 0)))
        }
        IpAddr::V4(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_a_second_then_one_refusal_then_silence() {
        let mut w = Window::new(1_000);
        for i in 0..RATE_PER_SEC {
            assert_eq!(w.hit(1_000 + u64::from(i)), Verdict::Pass, "message {i}");
        }
        assert_eq!(w.hit(1_500), Verdict::Refuse);
        assert_eq!(w.hit(1_999), Verdict::Drop);
        assert_eq!(w.hit(2_000), Verdict::Pass, "a new second");
    }

    #[test]
    fn a_clock_that_goes_back_starts_a_new_window() {
        let mut w = Window::new(5_000);
        for _ in 0..=RATE_PER_SEC {
            w.hit(5_000);
        }
        assert_eq!(w.hit(4_000), Verdict::Pass);
    }

    /// Any time that starts a minute.
    const START: u64 = 1_700_000_040_000;
    const DAY: u64 = 24 * 3_600_000;

    /// A relay's side of a room: what it stored and what the sockets carry, both
    /// as the number of the last change in them.
    #[derive(Default)]
    struct Relay {
        budget: Budget,
        unsaved: Unsaved,
        last: u64,
        stored: u64,
        carried: u64,
        rows: u32,
    }

    impl Relay {
        fn change(&mut self, change: Change) {
            self.unsaved.add(change);
            self.last += 1;
        }

        /// Follows the steps to the end, as a relay does before it lets go of the
        /// room. Says when that was.
        fn settle(&mut self, mut now: u64) -> u64 {
            loop {
                match self.unsaved.step(&mut self.budget, now) {
                    Step::Done => return now,
                    Step::Carry => {
                        self.carried = self.last;
                        self.unsaved.carried();
                    }
                    Step::Store(0) => {
                        self.budget.stored(self.unsaved.change(), now);
                        self.stored = self.last;
                        self.unsaved.stored();
                        self.rows += 1;
                    }
                    Step::Store(wait) => now += wait,
                }
            }
        }
    }

    #[test]
    fn everything_unsaved_is_written_before_a_room_leaves_memory() {
        let kinds = [
            Change::Seat,
            Change::Status,
            Change::Play,
            Change::People,
            Change::Always,
        ];
        let mut relay = Relay::default();
        let mut now = START;
        // Far past what the room has rows for
        for i in 0..20_000u64 {
            for _ in 0..=i % 3 {
                relay.change(kinds[(i * 7 % 11 % 5) as usize]);
            }
            now = relay.settle(now + i % 700);
            assert_eq!(relay.stored.max(relay.carried), relay.last, "change {i}");
        }
        assert!(relay.stored < relay.last, "the last ones were carried");
        // Read back, it owes nothing and does nothing until something changes
        let json = serde_json::to_string(&relay.unsaved).unwrap();
        let back = serde_json::from_str::<Unsaved>(&json).unwrap().read_back();
        assert_eq!(back.step(&mut relay.budget, now), Step::Done);
    }

    #[test]
    fn a_stored_room_writes_nothing_until_something_changes() {
        let mut relay = Relay::default();
        for minute in 0..600 {
            relay.settle(START + minute * 60_000);
        }
        assert_eq!((relay.rows, relay.carried), (0, 0));
        relay.change(Change::Play);
        relay.settle(START + DAY);
        assert_eq!(relay.rows, 1);
    }

    #[test]
    fn a_room_at_full_speed_for_a_day_stays_within_its_rows() {
        let mut relay = Relay::default();
        for now in (START..START + DAY).step_by(500) {
            relay.change(Change::People);
            relay.settle(now);
            relay.change(Change::Play);
            relay.settle(now);
        }
        assert!(relay.rows <= ROOM_ROWS_A_DAY, "{}", relay.rows);
        assert!(relay.rows > ROOM_ROWS_A_DAY - 5);
        const { assert!(ROOM_ROWS_A_DAY == 2_440, "relay/worker/README.md says it") };
    }

    #[test]
    fn a_pause_is_stored_within_two_seconds_whatever_else_goes_on() {
        // Statuses and visitors all day long, and a pause every ten minutes
        let mut relay = Relay::default();
        for second in 0..DAY / 1_000 {
            let now = START + second * 1_000;
            relay.change(Change::Status);
            relay.settle(now);
            relay.change(Change::People);
            relay.settle(now);
            if second % 600 == 0 {
                relay.change(Change::Play);
                let at = relay.settle(now);
                assert_eq!(relay.stored, relay.last, "second {second}");
                assert!(at <= now + 2_000);
            }
        }
    }

    #[test]
    fn a_member_who_keeps_coming_back_costs_almost_nothing() {
        // Every 30 s for three hours: a drop and a rejoin, and the handover alarm
        // each two minutes
        let mut relay = Relay::default();
        for n in 0..360 {
            let now = START + n * 30_000;
            relay.change(Change::Seat);
            relay.settle(now);
            relay.change(Change::Seat);
            relay.settle(now + 1_000);
            if n % 4 == 0 {
                relay.budget.alarm();
            }
        }
        assert_eq!(relay.rows, 0);
        let now = START + 3 * 3_600_000;
        assert!(relay.budget.has_alarm(now));
        relay.change(Change::People);
        relay.settle(now);
        assert_eq!(relay.rows, 1, "someone new is still stored");
    }

    #[test]
    fn a_status_waits_a_minute_and_goes_along_with_anything_sooner() {
        let mut relay = Relay::default();
        relay.change(Change::Play);
        relay.settle(START);
        for second in 1..60 {
            relay.change(Change::Status);
            relay.settle(START + second * 1_000);
        }
        assert_eq!(relay.rows, 1);
        relay.change(Change::Play);
        relay.settle(START + 59_500);
        assert_eq!((relay.rows, relay.stored), (2, relay.last));
        relay.change(Change::Status);
        relay.settle(START + 119_500);
        assert_eq!(relay.rows, 3);
    }

    #[test]
    fn the_play_state_waits_out_the_second_after_any_write() {
        let mut budget = Budget::default();
        budget.stored(Change::People, 5_000);
        assert_eq!(budget.step(Change::Play, 5_300), Step::Store(700));
        assert_eq!(budget.step(Change::Play, 6_000), Step::Store(0));
        assert_eq!(
            budget.step(Change::Play, 4_000),
            Step::Store(SAVE_EVERY_MS),
            "a clock gone back"
        );
    }

    const METER: Meter = Meter {
        lane: 3,
        lanes: 20,
        saved: 300,
        back_ms: 60_000,
    };

    /// What everybody together may use where [`METER`] is an address's.
    const EVERYBODY: Meter = Meter {
        lane: 6,
        lanes: 30,
        saved: 600,
        back_ms: 60_000,
    };

    /// A key's counters, which forget each minute, and its ledger.
    struct Key {
        meter: Meter,
        minute: u64,
        used: Vec<u32>,
        ledger: Ledger,
    }

    impl Key {
        fn new() -> Key {
            Key::with(METER)
        }

        fn with(meter: Meter) -> Key {
            Key {
                meter,
                minute: 0,
                used: Vec::new(),
                ledger: Ledger::new(&meter, START),
            }
        }

        fn uses(&mut self, now: u64) -> bool {
            self.lane(now).is_some()
        }

        /// The lane one more use goes in.
        fn lane(&mut self, now: u64) -> Option<u32> {
            if self.minute != now / 60_000 {
                self.minute = now / 60_000;
                self.used = vec![0; self.meter.lanes as usize];
            }
            loop {
                let lane = self.ledger.lane(now);
                let used = &mut self.used[lane as usize];
                if *used < self.meter.lane {
                    *used += 1;
                    return Some(lane);
                }
                if !self.ledger.pay(&self.meter, now) {
                    return None;
                }
            }
        }
    }

    /// Counts one use of `address` and of `everybody`, as a relay does.
    fn count(address: &mut Key, everybody: &mut Key, now: u64) -> Counted {
        let lane = address.lane(now);
        Counted {
            lane,
            site: true,
            everybody: lane.is_some() && everybody.uses(now),
        }
    }

    #[test]
    fn everybody_together_stays_within_one_ceiling() {
        let mut everybody = Key::with(EVERYBODY);
        let mut admitted = 0;
        // A new address every two minutes, each with a full ledger
        for n in 0..24 * 30 {
            let mut address = Key::new();
            let start = START + n * 120_000;
            for now in (start..start + 120_000).step_by(500) {
                admitted += u32::from(count(&mut address, &mut everybody, now).admitted());
            }
        }
        assert!(admitted <= EVERYBODY.a_day(), "{admitted}");
        assert!(admitted > EVERYBODY.a_day() - 2 * EVERYBODY.lane);
    }

    #[test]
    fn a_member_in_their_own_first_lane_is_heard_past_the_ceiling() {
        let mut everybody = Key::with(EVERYBODY);
        while everybody.uses(START) {}
        let (mut quiet, mut busy) = (Key::new(), Key::new());
        for n in 0..u64::from(METER.lane) {
            let counted = count(&mut quiet, &mut everybody, START + n);
            assert!(counted.heard() && !counted.admitted(), "use {n}");
        }
        while busy.lane(START) == Some(0) {}
        assert!(!count(&mut busy, &mut everybody, START).heard());

        // An address or a site that has used its own is held to it all the same
        let spent = Counted {
            lane: None,
            site: true,
            everybody: true,
        };
        assert!(!spent.heard() && !spent.admitted());
        let site = Counted {
            lane: Some(0),
            site: false,
            everybody: true,
        };
        assert!(!site.heard() && !site.admitted());
    }

    #[test]
    fn a_ledger_runs_out_and_comes_back_one_at_a_time() {
        let mut ledger = Ledger::new(&METER, START);
        let mut paid = 0;
        let mut now = START;
        while ledger.pay(&METER, now) {
            paid += METER.lane;
            // No more than a minute's lanes at once
            if ledger.lane(now) + 1 == METER.lanes {
                now += 60_000;
            }
        }
        assert!(paid >= METER.saved, "{paid}");
        assert!(ledger.left < METER.lane);
        let short = u64::from(METER.lane - ledger.left);
        assert!(!ledger.pay(&METER, now + (short - 1) * METER.back_ms));
        assert!(ledger.pay(&METER, now + short * METER.back_ms));
        assert!(!ledger.pay(&METER, now + short * METER.back_ms + 1));
    }

    #[test]
    fn a_key_at_full_speed_for_a_day_stays_within_its_uses() {
        let mut key = Key::new();
        let used = (START..START + DAY)
            .step_by(200)
            .filter(|now| key.uses(*now))
            .count() as u32;
        assert!(used <= METER.a_day(), "{used}");
        assert!(used > METER.a_day() - 2 * METER.lane);
    }

    #[test]
    fn a_key_has_every_lane_in_a_busy_minute_and_the_first_in_every_minute() {
        let mut key = Key::new();
        let mut minute = |start: u64| {
            (start..start + 60_000)
                .step_by(100)
                .filter(|now| key.uses(*now))
                .count() as u32
        };
        assert_eq!(minute(START), METER.lane * METER.lanes);
        for n in 1..20 {
            minute(START + n * 60_000);
        }
        assert_eq!(minute(START + 20 * 60_000), METER.lane, "none saved");
        let later = START + 21 * 60_000 + METER.full_ms();
        assert_eq!(minute(later), METER.lane * METER.lanes, "all back");
    }

    #[test]
    fn two_copies_of_a_ledger_pay_for_a_lane_once() {
        let mut a = Ledger::new(&METER, START);
        let mut b = a;
        assert!(a.pay(&METER, START + 10) && b.pay(&METER, START + 20));
        assert_eq!((a.lane, a.left), (b.lane, b.left));
        assert_eq!(a.lane(START + 59_000), 1);
        assert_eq!(a.lane(START + 60_000), 0, "a new minute");
    }

    #[test]
    fn a_site_is_the_48_of_an_ipv6_address() {
        let site = |ip: &str| site_key(ip.parse().unwrap());
        assert_eq!(site("2001:db8:1:2::1"), site("2001:db8:1:ffff::9"));
        assert_ne!(site("2001:db8:1::1"), site("2001:db8:2::1"));
        assert_eq!(site("198.51.100.7"), None);
        assert_eq!(site("::ffff:198.51.100.7"), None);
    }

    #[test]
    fn an_ipv6_address_counts_by_its_64() {
        let a: IpAddr = "2001:db8:1:2:aaaa::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:bbbb::9".parse().unwrap();
        let c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(limit_key(a), limit_key(b));
        assert_ne!(limit_key(a), limit_key(c));
        let mapped: IpAddr = "::ffff:198.51.100.7".parse().unwrap();
        assert_eq!(limit_key(mapped), "198.51.100.7".parse::<IpAddr>().unwrap());
    }
}
