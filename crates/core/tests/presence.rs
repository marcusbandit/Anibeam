//! Discord rich presence through the core: what a playback session sends to
//! the transport, and that nothing is sent with the switch off.

mod common;
mod fixtures;

use std::sync::{Arc, Mutex};

use anibeam_core::presence::{Activity, Party, SendError, Transport};
use anibeam_core::*;

#[derive(Clone, Debug, PartialEq)]
enum Sent {
    Connect,
    Set(Activity),
    Clear,
    Close,
    /// An activity Discord refused, under `reject_all`.
    Refused(Activity),
}

/// Records what the worker asks of it. `fail` makes every connect fail, and
/// the `reject_` switches make Discord refuse an activity.
#[derive(Clone, Default)]
struct Fake {
    log: Arc<Mutex<Vec<Sent>>>,
    fail: bool,
    /// Every connect finds a Discord that refuses the handshake.
    refuse: bool,
    /// Refuses an activity whose payload has buttons, as a Discord that
    /// predates them might.
    reject_links: bool,
    reject_all: bool,
    /// The party on each activity set, which `Sent::Set` leaves off.
    parties: Arc<Mutex<Vec<Option<Party>>>>,
    /// The payload of each activity set, as Discord gets it, party and all.
    payloads: Arc<Mutex<Vec<serde_json::Value>>>,
}

impl Fake {
    fn push(&self, sent: Sent) {
        self.log.lock().unwrap().push(sent);
    }

    fn sent(&self) -> Vec<Sent> {
        self.log.lock().unwrap().clone()
    }
}

impl Transport for Fake {
    fn connect(&mut self, _client_id: &str) -> Result<(), SendError> {
        self.push(Sent::Connect);
        if self.fail {
            Err(SendError::Gone("no Discord".to_string()))
        } else if self.refuse {
            Err(SendError::Rejected("Invalid Client ID".to_string()))
        } else {
            Ok(())
        }
    }

    fn send(&mut self, activity: Option<&Activity>) -> Result<(), SendError> {
        if let (true, Some(a)) = (self.reject_all, activity) {
            self.push(Sent::Refused(a.clone()));
            return Err(SendError::Rejected("details".to_string()));
        }
        if self.reject_links && activity.is_some_and(|a| a.to_json().get("buttons").is_some()) {
            return Err(SendError::Rejected("buttons".to_string()));
        }
        if let Some(a) = activity {
            self.parties.lock().unwrap().push(a.party.clone());
            self.payloads.lock().unwrap().push(a.to_json());
        }
        self.push(match activity {
            Some(a) => Sent::Set(Activity {
                party: None,
                ..a.clone()
            }),
            None => Sent::Clear,
        });
        Ok(())
    }

    fn close(&mut self) {
        self.push(Sent::Close);
    }
}

struct Library {
    ep1: u64,
    ep2: u64,
}

fn library(core: &Core) -> Library {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Bebop", "Bebop");
    let ep1 = fixtures::insert_episode_file(core, series, "/lib/Bebop/Episode 1.mkv", 1.0, now);
    let ep2 = fixtures::insert_episode_file(core, series, "/lib/Bebop/Episode 2.mkv", 2.0, now);
    fixtures::media(1, "Media 1")
        .cover("https://img.example/bebop.jpg")
        .insert(core);
    fixtures::insert_episode(core, 1, 2, Some("Stray Dog Strut"), None);
    fixtures::match_series(core, series, Some(1), None);
    Library { ep1, ep2 }
}

fn switch(core: &Core, on: bool) {
    core.call(Call::SetPreferences {
        preferences: Preferences {
            discord_presence: on,
            ..Preferences::default()
        },
    })
    .unwrap();
}

fn open(core: &Core, file: u64) -> u64 {
    match core.call(Call::OpenPlayback { file }).unwrap() {
        Reply::Playback { session } => session.session,
        other => panic!("{other:?}"),
    }
}

fn tick(core: &Core, session: u64, position: f64, paused: bool) {
    core.call(Call::Tick {
        session,
        position,
        paused,
    })
    .unwrap();
}

fn close(core: &Core, session: u64) {
    core.call(Call::ClosePlayback {
        session,
        position: 10.0,
        reason: CloseReason::Stopped,
    })
    .unwrap();
}

fn presence_reply(core: &Core) -> (bool, bool) {
    match core.call(Call::GetPresence).unwrap() {
        Reply::Presence {
            available,
            connected,
            ..
        } => (available, connected),
        other => panic!("{other:?}"),
    }
}

fn sets(sent: &[Sent]) -> Vec<&Activity> {
    sent.iter()
        .filter_map(|s| match s {
            Sent::Set(a) => Some(a),
            _ => None,
        })
        .collect()
}

#[test]
fn a_session_sets_on_play_stops_the_clock_on_pause_and_clears_on_close() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake::default();
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);

    // Opening announces nothing: a file that never plays is not watched.
    let s = open(&core, lib.ep2);
    core.presence_flush();
    assert!(fake.sent().is_empty());

    tick(&core, s, 1.0, false);
    tick(&core, s, 2.0, false);
    tick(&core, s, 3.0, false);
    core.presence_flush();
    let sent = fake.sent();
    assert_eq!(sent[0], Sent::Connect);
    assert_eq!(sent.len(), 2, "unchanged ticks send nothing: {sent:#?}");
    let Sent::Set(a) = &sent[1] else {
        panic!("{sent:#?}")
    };
    assert_eq!(a.details, "Media 1");
    assert_eq!(a.state.as_deref(), Some("EP 2 - Stray Dog Strut"));
    assert_eq!(a.poster.as_deref(), Some("https://img.example/bebop.jpg"));
    assert_eq!(a.large_text, "Media 1");
    let start = a.start.expect("a playing activity counts up");
    assert!(start > 0);

    // Each flushed, since the worker skips a state that a newer one
    // replaced before it looked.
    tick(&core, s, 4.0, true);
    core.presence_flush();
    let before = anibeam_core::time::now_secs() as u64;
    tick(&core, s, 4.0, false);
    let after = anibeam_core::time::now_secs() as u64;
    core.presence_flush();
    close(&core, s);
    core.presence_flush();
    let sent = fake.sent();
    let all = sets(&sent);
    assert_eq!(all.len(), 3);
    assert_eq!(all[1].start, None, "paused, so no clock");
    let resumed = all[2].start.expect("playing again counts up");
    assert!(
        (before - 4..=after - 4).contains(&resumed),
        "the clock reads the position, not the time since the first play"
    );
    assert_eq!(sent.last(), Some(&Sent::Clear));
    assert_eq!(presence_reply(&core), (true, true));
}

#[test]
fn a_stale_close_leaves_the_next_episode_alone() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake::default();
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);

    let first = open(&core, lib.ep1);
    tick(&core, first, 1.0, false);
    core.presence_flush();
    let second = open(&core, lib.ep2);
    tick(&core, second, 1.0, false);
    close(&core, first);
    core.presence_flush();
    let sent = fake.sent();
    assert!(!sent.contains(&Sent::Clear), "{sent:#?}");
    assert_eq!(sets(&sent).len(), 2);
    assert_eq!(sets(&sent)[0].state.as_deref(), Some("EP 1"));
}

#[test]
fn a_tick_that_comes_after_its_close_shows_nothing() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake::default();
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);

    let first = open(&core, lib.ep1);
    tick(&core, first, 1.0, false);
    core.presence_flush();
    close(&core, first);
    core.presence_flush();
    let closed = fake.sent();
    assert_eq!(closed.last(), Some(&Sent::Clear));

    // The tick lost the race with the close: its session is gone.
    let late = Activity::describe("Bebop", "EP 1", None, false, false, None);
    core.presence_tick(first, &late, 2.0, false);
    core.presence_flush();
    assert_eq!(fake.sent(), closed);

    let second = open(&core, lib.ep2);
    tick(&core, second, 1.0, false);
    core.presence_flush();
    let sent = fake.sent();
    let Some(Sent::Set(a)) = sent.last() else {
        panic!("{sent:#?}")
    };
    assert_eq!(a.state.as_deref(), Some("EP 2 - Stray Dog Strut"));
}

#[test]
fn nothing_is_sent_with_the_switch_off() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake::default();
    core.set_presence_transport(Box::new(fake.clone()));

    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    tick(&core, s, 2.0, true);
    close(&core, s);
    core.presence_flush();
    assert!(fake.sent().is_empty());
    assert_eq!(presence_reply(&core), (true, false));
}

#[test]
fn switching_on_mid_episode_shows_it_and_off_lets_go() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake::default();
    core.set_presence_transport(Box::new(fake.clone()));

    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    switch(&core, true);
    core.presence_flush();
    // One set: the switch hands the worker what plays and its party
    // together, here none outside a room, so the one set has the buttons.
    // room.rs checks the same with a room's party.
    let sent = fake.sent();
    assert_eq!(sets(&sent).len(), 1, "{sent:#?}");
    assert!(fake.parties.lock().unwrap()[0].is_none());
    assert!(fake.payloads.lock().unwrap()[0].get("buttons").is_some());

    switch(&core, false);
    tick(&core, s, 2.0, false);
    // Back on with a fresh flush point: the off sent its clear and closed.
    switch(&core, true);
    core.presence_flush();
    let sent = fake.sent();
    let off = sent.iter().position(|x| *x == Sent::Close).expect("closed");
    assert_eq!(sent[off - 1], Sent::Clear);
    assert!(matches!(sent.last(), Some(Sent::Set(_))));
    assert_eq!(sent.iter().filter(|x| **x == Sent::Connect).count(), 2);
}

#[test]
fn a_discord_that_is_not_there_is_tried_once_and_never_panics() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        fail: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);

    let s = open(&core, lib.ep2);
    for i in 0..20 {
        tick(&core, s, f64::from(i), i % 2 == 1);
        core.presence_flush();
    }
    close(&core, s);
    core.presence_flush();
    // Twenty transitions inside the retry window, one attempt.
    assert_eq!(fake.sent(), vec![Sent::Connect]);
    assert_eq!(presence_reply(&core), (true, false));
}

fn presence_events(c: &anibeam_core::events::Collector) -> Vec<bool> {
    c.events()
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::PresenceChanged { connected, .. } => Some(connected),
            _ => None,
        })
        .collect()
}

fn problem_reply(core: &Core) -> Option<PresenceProblem> {
    match core.call(Call::GetPresence).unwrap() {
        Reply::Presence { problem, .. } => problem,
        other => panic!("{other:?}"),
    }
}

fn problem_events(c: &anibeam_core::events::Collector) -> Vec<Option<PresenceProblem>> {
    c.events()
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::PresenceChanged { problem, .. } => Some(problem),
            _ => None,
        })
        .collect()
}

#[test]
fn a_discord_that_never_answers_is_named_once_and_never_connects() {
    let (_dir, core, c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        fail: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    for i in 0..5 {
        tick(&core, s, f64::from(i), i % 2 == 1);
        core.presence_flush();
    }
    // Settings says why nothing shows (#1029), and the shells hear it once.
    assert_eq!(problem_reply(&core), Some(PresenceProblem::NoDiscord));
    assert_eq!(problem_events(&c), vec![Some(PresenceProblem::NoDiscord)]);
    // Switching off takes the reason with it.
    switch(&core, false);
    core.presence_flush();
    assert_eq!(problem_reply(&core), None);
    assert_eq!(
        problem_events(&c),
        vec![Some(PresenceProblem::NoDiscord), None]
    );
    assert!(presence_events(&c).iter().all(|on| !on));
}

#[test]
fn no_discord_stops_being_named_once_nothing_plays() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        fail: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    core.presence_flush();
    assert_eq!(problem_reply(&core), Some(PresenceProblem::NoDiscord));
    // The episode ends: a Discord opened since is found on the next one, so
    // Settings no longer says it is missing.
    close(&core, s);
    core.presence_flush();
    assert_eq!(problem_reply(&core), None);
}

#[test]
fn a_discord_that_refuses_the_handshake_is_named_with_its_words() {
    let (_dir, core, c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        refuse: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    core.presence_flush();
    let refused = PresenceProblem::Refused {
        message: "Invalid Client ID".to_string(),
    };
    assert_eq!(problem_reply(&core), Some(refused.clone()));
    assert_eq!(problem_events(&c), vec![Some(refused)]);
    assert_eq!(presence_reply(&core), (true, false));
}

#[test]
fn a_refused_activity_is_named_while_connected() {
    let (_dir, core, c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        reject_all: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    core.presence_flush();
    // Connected, but the profile is empty: Settings says Discord refused, and why.
    assert_eq!(presence_reply(&core), (true, true));
    let refused = PresenceProblem::Refused {
        message: "details".to_string(),
    };
    assert_eq!(problem_reply(&core), Some(refused.clone()));
    assert_eq!(problem_events(&c), vec![None, Some(refused)]);
}

#[test]
fn a_refusal_that_is_not_the_posters_keeps_posters_for_the_next_activity() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        reject_all: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    core.presence_flush();
    tick(&core, s, 2.0, true);
    core.presence_flush();
    let posters: Vec<bool> = fake
        .sent()
        .iter()
        .filter_map(|x| match x {
            Sent::Refused(a) => Some(a.poster.is_some()),
            _ => None,
        })
        .collect();
    // Each activity is tried with its poster, then without, then with its
    // poster back and without the button, since the poster was not the reason.
    assert_eq!(posters, vec![true, false, true, true, false, true]);
}

#[test]
fn a_refused_button_falls_back_to_the_activity_without_it() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let fake = Fake {
        reject_links: true,
        ..Fake::default()
    };
    core.set_presence_transport(Box::new(fake.clone()));
    switch(&core, true);
    let s = open(&core, lib.ep2);
    tick(&core, s, 1.0, false);
    core.presence_flush();
    tick(&core, s, 2.0, true);
    core.presence_flush();
    let sent = fake.sent();
    let all = sets(&sent);
    // Both reach Discord with their poster, and the second never tries the
    // button again.
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|a| !a.links && a.poster.is_some()));
}
