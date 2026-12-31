//! Watch together rooms (#846) end to end: the native relay runs in this
//! process, and two or three cores, each with its own library of the same show,
//! create, join, follow each other and leave.

mod common;
mod fixtures;

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anibeam_core::events::Collector;
use anibeam_core::*;

const WAIT: Duration = Duration::from_secs(15);

/// The relay on a port of its own, alive as long as this is.
struct Relay {
    _rt: tokio::runtime::Runtime,
    url: String,
}

fn relay() -> Relay {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let addr = listener.local_addr().unwrap();
    rt.spawn(async move {
        let _ = anibeam_relay::serve(listener).await;
    });
    Relay {
        _rt: rt,
        url: format!("http://{addr}"),
    }
}

/// One person: a core whose library has Cowboy Bebop with some of its episodes.
struct Person {
    _dir: common::Dir,
    core: Arc<Core>,
    c: Arc<Collector>,
    series: u64,
    /// The file of each episode asked for, in the order asked.
    files: Vec<u64>,
}

/// `anilist` false matches the show by its MAL id alone.
fn person(relay: &Relay, name: &str, episodes: &[f64], anilist: bool) -> Person {
    let (dir, core, c) = common::open_core();
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, "/lib");
    // A show before it, so this library's ids are not the host's.
    let other = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Other", "Other");
    fixtures::insert_episode_file(&core, other, "/lib/Other/Episode 1.mkv", 1.0, now);
    let series =
        fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    let files = episodes
        .iter()
        .map(|n| {
            fixtures::insert_episode_file(
                &core,
                series,
                &format!("/lib/Bebop/Episode {n}.mkv"),
                *n,
                now,
            )
        })
        .collect();
    fixtures::media(1, "Cowboy Bebop")
        .episodes(26)
        .insert(&core);
    fixtures::match_series(&core, series, anilist.then_some(1), Some(21));
    let mut p = match core.call(Call::GetPreferences).unwrap() {
        Reply::Preferences { preferences } => preferences,
        other => panic!("{other:?}"),
    };
    p.room_name = name.into();
    p.room_relay = relay.url.clone();
    core.call(Call::SetPreferences { preferences: p }).unwrap();
    core.set_room_correction_gap(Duration::ZERO);
    Person {
        _dir: dir,
        core,
        c,
        series,
        files,
    }
}

fn open(p: &Person, file: u64) -> u64 {
    match p.core.call(Call::OpenPlayback { file }).unwrap() {
        Reply::Playback { session } => session.session,
        other => panic!("{other:?}"),
    }
}

/// Reports chapters with the opening at `opening`, and waits for the skip windows.
fn chapters(p: &Person, session: u64, opening: f64) {
    let chapters = vec![
        Chapter {
            title: "Opening".into(),
            start: opening,
        },
        Chapter {
            title: "Part A".into(),
            start: opening + 90.0,
        },
        Chapter {
            title: "Ending".into(),
            start: 1300.0,
        },
        Chapter {
            title: "Preview".into(),
            start: 1390.0,
        },
    ];
    p.core
        .call(Call::ReportChapters {
            session,
            chapters,
            duration: 1420.0,
        })
        .unwrap();
    common::wait_for(
        &p.c,
        |e| matches!(&e.body, EventBody::SkipWindowsReady { session: s, .. } if *s == session),
        WAIT,
    );
}

fn room(reply: Result<Reply, CoreError>) -> Option<RoomInfo> {
    match reply.unwrap() {
        Reply::Room { room } => room,
        other => panic!("{other:?}"),
    }
}

fn said(e: &Event, id: &str) -> bool {
    e.plain_words.as_ref().is_some_and(|w| w.id == id)
}

fn said_name(e: &Event, id: &str, name: &str) -> bool {
    e.plain_words.as_ref().is_some_and(|w| {
        w.id == id
            && w.args.get("name")
                == Some(&WordValue::Text {
                    value: name.to_string(),
                })
    })
}

fn applied(c: &Collector, session: u64, pred: impl Fn(bool, Option<f64>, f64) -> bool) -> Event {
    common::wait_for(
        c,
        |e| match &e.body {
            EventBody::RoomApply {
                session: s,
                playing,
                seek_to,
                speed,
            } => *s == session && pred(*playing, *seek_to, *speed),
            _ => false,
        },
        WAIT,
    )
}

/// The code as a person might type it: lowercase, with a space and a dash.
fn messy(code: &str) -> String {
    let lower = code.to_lowercase();
    format!(" {} {}-{} ", &lower[..2], &lower[2..4], &lower[4..])
}

fn status(p: &Person) -> Option<RoomInfo> {
    room(p.core.call(Call::RoomStatus))
}

fn service_code(err: CoreError) -> String {
    match err {
        CoreError::Service { code, .. } => code,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_room_keeps_two_players_together() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[1.0, 2.0], true);
    let ben = person(&relay, "Ben", &[2.0, 1.0], true);

    // Ann plays episode 1, whose opening is at 90 seconds, and starts a room.
    let ann_s = open(&ann, ann.files[0]);
    chapters(&ann, ann_s, 90.0);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    assert_eq!(made.code.len(), 6);
    assert_eq!(made.link, format!("{}/{}", relay.url, made.code));
    assert!(made.host);
    assert!(made.connected);
    assert_eq!(made.session, Some(ann_s));
    assert_eq!(made.members.len(), 1);
    assert_eq!(made.episode.as_ref().unwrap().anilist_id, Some(1));
    assert_eq!(made.episode.as_ref().unwrap().mal_id, Some(21));
    assert_eq!(made.episode.as_ref().unwrap().episode_key, "1");
    assert_eq!(made.episode.as_ref().unwrap().series_title, "Cowboy Bebop");
    assert_eq!(made.episode.as_ref().unwrap().opening_start, Some(90.0));
    assert_eq!(made.episode.as_ref().unwrap().duration, Some(1420.0));
    common::wait_for(&ann.c, |e| said(e, "core-room-created"), WAIT);

    // Ben joins with the code typed loosely, and is told which of his files it is.
    let joined = room(ben.core.call(Call::RoomJoin {
        code: messy(&made.code),
    }))
    .unwrap();
    assert_eq!(joined.code, made.code);
    assert!(!joined.host);
    assert_eq!(joined.members.len(), 2);
    assert_ne!(joined.you, made.you);
    common::wait_for(
        &ben.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { series, file, episode }
                if *series == Some(ben.series) && *file == Some(ben.files[1]) && episode.episode_key == "1")
        },
        WAIT,
    );
    common::wait_for(&ben.c, |e| said(e, "core-room-joined"), WAIT);
    common::wait_for(
        &ann.c,
        |e| said_name(e, "core-room-member-joined", "Ben"),
        WAIT,
    );

    // Ben's copy has its opening 5 seconds later: the room suggests and applies +5,
    // and his player goes to the room's start on his file.
    let ben_s = open(&ben, ben.files[1]);
    chapters(&ben, ben_s, 95.0);
    let attached = room(ben.core.call(Call::RoomAttach { session: ben_s })).unwrap();
    assert_eq!(attached.suggested_offset, Some(5.0));
    assert_eq!(attached.offset, 5.0);
    assert_eq!(attached.session, Some(ben_s));
    applied(&ben.c, ben_s, |playing, seek, _| {
        !playing && seek == Some(5.0)
    });
    common::wait_for(
        &ann.c,
        |e| {
            matches!(&e.body, EventBody::RoomChanged { room: Some(r) }
                if r.members.iter().any(|m| m.name == "Ben" && m.ready == RoomReady::Ready))
        },
        WAIT,
    );

    // Ann plays from 100: Ben's player plays from 105 on his file.
    ann.core
        .call(Call::RoomCommand {
            action: RoomAction::Play,
            position: 100.0,
        })
        .unwrap();
    applied(&ben.c, ben_s, |playing, seek, speed| {
        playing && seek.is_some_and(|t| (105.0..110.0).contains(&t)) && speed == 1.0
    });

    // Ben pauses at 205 on his file: Ann's player pauses at 200 on hers.
    ben.core
        .call(Call::RoomCommand {
            action: RoomAction::Pause,
            position: 205.0,
        })
        .unwrap();
    applied(&ann.c, ann_s, |playing, seek, _| {
        !playing && seek == Some(200.0)
    });

    // Paused, a player that drifted half a second or more is put back.
    ben.core
        .call(Call::Tick {
            session: ben_s,
            position: 210.0,
            paused: true,
        })
        .unwrap();
    applied(&ben.c, ben_s, |playing, seek, _| {
        !playing && seek == Some(205.0)
    });

    // Playing, a player a second behind speeds up, and slows back once level.
    ann.core
        .call(Call::RoomCommand {
            action: RoomAction::Play,
            position: 300.0,
        })
        .unwrap();
    let start = applied(&ben.c, ben_s, |playing, seek, _| {
        playing && seek.is_some_and(|t| (305.0..310.0).contains(&t))
    });
    let EventBody::RoomApply {
        seek_to: Some(seek),
        ..
    } = start.body
    else {
        unreachable!()
    };
    let now = |late: f64| {
        seek + SystemTime::now()
            .duration_since(start.at)
            .unwrap_or_default()
            .as_secs_f64()
            - late
    };
    ben.core
        .call(Call::Tick {
            session: ben_s,
            position: now(1.0),
            paused: false,
        })
        .unwrap();
    applied(&ben.c, ben_s, |playing, seek, speed| {
        playing && seek.is_none() && speed == 1.05
    });
    ben.core
        .call(Call::Tick {
            session: ben_s,
            position: now(0.0),
            paused: false,
        })
        .unwrap();
    applied(&ben.c, ben_s, |playing, seek, speed| {
        playing && seek.is_none() && speed == 1.0
    });

    // An offset set by hand moves the player and is kept for the file.
    let moved = room(ben.core.call(Call::RoomSetOffset { offset: 4.5 })).unwrap();
    assert_eq!(moved.offset, 4.5);
    assert_eq!(moved.suggested_offset, Some(5.0));
    applied(&ben.c, ben_s, |playing, seek, _| {
        playing && seek.is_some_and(|t| (304.5..310.0).contains(&t))
    });
    ben.core
        .call(Call::ClosePlayback {
            session: ben_s,
            position: 306.0,
            reason: CloseReason::Stopped,
        })
        .unwrap();
    let again = open(&ben, ben.files[1]);
    let kept = room(ben.core.call(Call::RoomAttach { session: again })).unwrap();
    assert_eq!(kept.offset, 4.5, "the offset stored for the file wins");

    // Corrections never reach the activity log.
    assert!(
        ben.c
            .events()
            .iter()
            .filter(|e| matches!(e.body, EventBody::RoomApply { .. }))
            .all(|e| e.level == Level::Debug && e.plain_words.is_none())
    );
}

#[test]
fn a_missing_episode_is_said_and_the_host_moves_everyone_on() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[1.0, 2.0], true);
    let ben = person(&relay, "Ben", &[1.0, 2.0], true);
    // Cid has only episode 2, matched by MAL alone.
    let cid = person(&relay, "Cid", &[2.0], false);

    let ann_1 = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_1),
    }))
    .unwrap();

    room(cid.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }));
    common::wait_for(
        &cid.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { series, file, .. }
                if *series == Some(cid.series) && file.is_none())
        },
        WAIT,
    );
    common::wait_for(
        &ann.c,
        |e| {
            matches!(&e.body, EventBody::RoomChanged { room: Some(r) }
                if r.members.iter().any(|m| m.name == "Cid" && m.ready == RoomReady::Missing))
        },
        WAIT,
    );

    room(ben.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }));
    let ben_1 = open(&ben, ben.files[0]);
    room(ben.core.call(Call::RoomAttach { session: ben_1 }));

    // Ann's player moves on to episode 2: the room follows.
    let ann_2 = open(&ann, ann.files[1]);
    let moved = room(ann.core.call(Call::RoomAttach { session: ann_2 })).unwrap();
    assert_eq!(moved.episode.as_ref().unwrap().episode_key, "2");
    applied(&ann.c, ann_2, |playing, seek, _| {
        !playing && seek == Some(0.0)
    });
    // Ben's old episode stops, and he is told which file is episode 2.
    applied(&ben.c, ben_1, |playing, seek, _| !playing && seek.is_none());
    common::wait_for(
        &ben.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { file, episode, .. }
                if *file == Some(ben.files[1]) && episode.episode_key == "2")
        },
        WAIT,
    );
    // Cid has that one.
    common::wait_for(
        &cid.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { file, episode, .. }
                if *file == Some(cid.files[0]) && episode.episode_key == "2")
        },
        WAIT,
    );
    let ben_room = status(&ben).unwrap();
    assert_eq!(ben_room.episode.as_ref().unwrap().episode_key, "2");
    assert_eq!(ben_room.session, None);
}

#[test]
fn a_member_s_player_on_the_old_episode_does_not_take_the_new_one() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[1.0, 2.0], true);
    // Dee has episode 1 only.
    let dee = person(&relay, "Dee", &[1.0], true);
    let ann_1 = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_1),
    }))
    .unwrap();
    room(dee.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }));
    let dee_1 = open(&dee, dee.files[0]);
    room(dee.core.call(Call::RoomAttach { session: dee_1 }));

    // Ann moves on to episode 2, which Dee lacks.
    let ann_2 = open(&ann, ann.files[1]);
    room(ann.core.call(Call::RoomAttach { session: ann_2 })).unwrap();
    common::wait_for(
        &dee.c,
        |e| {
            matches!(&e.body, EventBody::RoomEpisode { file, episode, .. }
                if file.is_none() && episode.episode_key == "2")
        },
        WAIT,
    );
    // Dee's player, still on episode 1, asks to attach again, as the shell can while
    // the move reaches it: the room stays on episode 2 without her.
    let after = room(dee.core.call(Call::RoomAttach { session: dee_1 })).unwrap();
    assert_eq!(after.session, None);
    assert!(after.can_fetch, "Get media stays on offer");
    common::wait_for(
        &ann.c,
        |e| {
            matches!(&e.body, EventBody::RoomChanged { room: Some(r) }
                if r.members.iter().any(|m| m.name == "Dee" && m.ready == RoomReady::Missing))
        },
        WAIT,
    );
}

#[test]
fn the_host_removes_a_member_and_their_core_leaves_the_room() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[1.0], true);
    let ben = person(&relay, "Ben", &[1.0], true);
    let cy = person(&relay, "Cy", &[1.0], true);

    let ann_s = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    let ben_in = room(ben.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }))
    .unwrap();
    room(cy.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }));
    common::wait_for(
        &ann.c,
        |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.members.len() == 3),
        WAIT,
    );

    // Only the host removes, never themselves, and only someone in the room
    let err = ben
        .core
        .call(Call::RoomKick { member: made.you })
        .unwrap_err();
    assert_eq!(service_code(err), "not_host");
    let err = ann
        .core
        .call(Call::RoomKick { member: made.you })
        .unwrap_err();
    assert_eq!(service_code(err), "not_host");
    let err = ann.core.call(Call::RoomKick { member: 99 }).unwrap_err();
    assert_eq!(service_code(err), "no_member");

    // Ann removes Ben: his core leaves and says why, Ann hears she removed him,
    // and Cy sees him go.
    room(ann.core.call(Call::RoomKick { member: ben_in.you }));
    common::wait_for(&ben.c, |e| said(e, "core-room-kicked"), WAIT);
    assert_eq!(status(&ben), None);
    // He never comes back on his own: no reconnect, no lost connection
    assert!(!ben.c.events().iter().any(|e| said(e, "core-room-lost")));
    common::wait_for(
        &ann.c,
        |e| said_name(e, "core-room-member-removed", "Ben"),
        WAIT,
    );
    common::wait_for(
        &cy.c,
        |e| said_name(e, "core-room-member-left", "Ben"),
        WAIT,
    );
    let left = status(&ann).unwrap();
    assert_eq!(left.members.len(), 2);
    assert!(left.members.iter().all(|m| m.name != "Ben"));
}

/// Holds the core's room task up when someone joins, until told to go on.
#[cfg(target_os = "linux")]
struct HeldAtJoin(std::sync::Mutex<std::sync::mpsc::Receiver<()>>);

#[cfg(target_os = "linux")]
impl EventListener for HeldAtJoin {
    fn on_event(&self, event: Event) {
        if said(&event, "core-room-member-joined") {
            let _ = self.0.lock().unwrap().recv_timeout(WAIT);
        }
    }
}

/// A member removed while their core has something to send (#1737): the write
/// fails on the closed socket, and the `closed` waiting behind it still counts.
/// Linux only: other systems may throw away what a reset connection had received.
#[cfg(target_os = "linux")]
#[test]
fn a_member_removed_as_they_send_is_not_told_the_connection_was_lost() {
    use serde_json::json;
    use tokio_tungstenite::tungstenite::{Message, accept};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = Relay {
        _rt: tokio::runtime::Runtime::new().unwrap(),
        url: format!("http://{}", listener.local_addr().unwrap()),
    };
    let ben = person(&relay, "Ben", &[1.0], true);
    let (go_on, held) = std::sync::mpsc::channel();
    let _held = ben
        .core
        .subscribe(Arc::new(HeldAtJoin(std::sync::Mutex::new(held))));

    let (joined, is_joined) = std::sync::mpsc::channel();
    let script = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        // Nothing may wait here for an ACK: the reset below would discard it
        stream.set_nodelay(true).unwrap();
        let mut ws = accept(stream).unwrap();
        ws.read().unwrap(); // the hello
        let member = |id: u32, name: &str| json!({"id": id, "name": name, "host": id == 1, "ready": "loading", "joined_ms": id});
        let mut say = |msg: serde_json::Value| ws.send(Message::text(msg.to_string())).unwrap();
        say(
            json!({"t": "welcome", "you": 2, "rejoin_key": "k", "server_ms": 0, "room": {
                "code": "K7QM2X", "host": 1, "max": 10,
                "members": [member(1, "Ann"), member(2, "Ben")],
                "state": {"playing": false, "position": 0.0, "rate": 1.0, "at_ms": 0, "rev": 0},
            }}),
        );
        // Ben's core stops at Cy joining. The pong after it asks for another
        // ping, which finds the socket closed.
        say(
            json!({"t": "members", "members": [member(1, "Ann"), member(2, "Ben"), member(3, "Cy")]}),
        );
        say(json!({"t": "pong", "c": 0, "s": 0}));
        say(json!({"t": "closed", "reason": "kicked"}));
        // `RoomJoin` must be back before he is removed, or it finds no room
        is_joined.recv_timeout(WAIT).unwrap();
        // Closing with his first ping unread resets the connection
        ws.get_ref().peek(&mut [0]).unwrap();
        drop(ws);
        go_on.send(()).unwrap();
        listener
    });

    room(ben.core.call(Call::RoomJoin {
        code: "K7QM2X".into(),
    }));
    joined.send(()).unwrap();
    let first = common::wait_for(
        &ben.c,
        |e| said(e, "core-room-kicked") || said(e, "core-room-lost"),
        WAIT,
    );
    assert!(said(&first, "core-room-kicked"), "{first:#?}");
    assert_eq!(status(&ben), None);
    script.join().unwrap();
}

/// Ann hosts episode 1 and Ben joins and opens his copy: both players are
/// attached, paused at the start.
fn two_attached(relay: &Relay) -> (Person, u64, Person, u64, RoomInfo) {
    let ann = person(relay, "Ann", &[1.0, 2.0], true);
    let ben = person(relay, "Ben", &[1.0, 2.0], true);
    let ann_s = open(&ann, ann.files[0]);
    let made = room(ann.core.call(Call::RoomCreate {
        session: Some(ann_s),
    }))
    .unwrap();
    room(ben.core.call(Call::RoomJoin {
        code: made.code.clone(),
    }));
    let ben_s = open(&ben, ben.files[0]);
    room(ben.core.call(Call::RoomAttach { session: ben_s }));
    applied(&ben.c, ben_s, |playing, _, _| !playing);
    // Ann sees Ben ready, so her first play is not held for him (#922)
    seen_ready(&ann, "Ben");
    (ann, ann_s, ben, ben_s, made)
}

/// Waits until `p` sees `name` with the episode open.
fn seen_ready(p: &Person, name: &str) {
    common::wait_for(
        &p.c,
        |e| {
            matches!(&e.body, EventBody::RoomChanged { room: Some(r) }
                if r.members.iter().any(|m| m.name == name && m.ready == RoomReady::Ready))
        },
        WAIT,
    );
}

#[test]
fn a_new_host_keeps_the_offset_stored_for_their_file() {
    let relay = relay();
    let (ann, ann_s, ben, ben_s, _) = two_attached(&relay);

    // Ben's copy runs 3 seconds later than Ann's, set by hand and kept.
    let set = room(ben.core.call(Call::RoomSetOffset { offset: 3.0 })).unwrap();
    assert_eq!(set.offset, 3.0);

    // Ann, the host, may set one too; her file is the room's timeline, so it
    // starts at nought and is not stored for later rooms.
    let ann_set = room(ann.core.call(Call::RoomSetOffset { offset: 1.0 })).unwrap();
    assert_eq!(ann_set.offset, 1.0);
    ann.core
        .call(Call::ClosePlayback {
            session: ann_s,
            position: 5.0,
            reason: CloseReason::Stopped,
        })
        .unwrap();
    let ann_again = open(&ann, ann.files[0]);
    let back = room(ann.core.call(Call::RoomAttach { session: ann_again })).unwrap();
    assert_eq!(back.offset, 1.0, "the timeline's offset lasts the room");

    // Ann leaves: Ben is the host now, on Ann's timeline still.
    room(ann.core.call(Call::RoomLeave));
    common::wait_for(
        &ben.c,
        |e| matches!(&e.body, EventBody::RoomChanged { room: Some(r) } if r.host),
        WAIT,
    );
    ben.core
        .call(Call::ClosePlayback {
            session: ben_s,
            position: 5.0,
            reason: CloseReason::Stopped,
        })
        .unwrap();
    let ben_again = open(&ben, ben.files[0]);
    let kept = room(ben.core.call(Call::RoomAttach { session: ben_again })).unwrap();
    assert!(kept.host);
    assert_eq!(
        kept.episode.as_ref().unwrap().episode_key,
        "1",
        "the room stays put"
    );
    assert_eq!(kept.offset, 3.0, "the stored offset is kept");
}

// The ready gate (#922)

// ---------------------------------------------------------------------------
// Discord presence in a room (#966), against a stand-in Discord
// ---------------------------------------------------------------------------

use anibeam_core::presence::{self, Incoming, Party};

#[derive(Clone, Debug, PartialEq)]
enum Wire {
    /// An activity set, by the party it carried and whether its payload has
    /// the link buttons.
    Set(Option<Party>, bool),
    Clear,
    Answer(String, bool),
}

#[derive(Clone, Default)]
struct Discord {
    said: Arc<std::sync::Mutex<Vec<Incoming>>>,
    wire: Arc<std::sync::Mutex<Vec<Wire>>>,
}

impl presence::Transport for Discord {
    fn connect(&mut self, _client_id: &str) -> Result<(), presence::SendError> {
        Ok(())
    }
    fn send(&mut self, activity: Option<&presence::Activity>) -> Result<(), presence::SendError> {
        self.wire.lock().unwrap().push(match activity {
            Some(a) => Wire::Set(a.party.clone(), a.to_json().get("buttons").is_some()),
            None => Wire::Clear,
        });
        Ok(())
    }
    fn poll(&mut self) -> Result<Vec<Incoming>, presence::SendError> {
        Ok(std::mem::take(&mut *self.said.lock().unwrap()))
    }
    fn answer(&mut self, user_id: &str, invite: bool) -> Result<(), presence::SendError> {
        self.wire
            .lock()
            .unwrap()
            .push(Wire::Answer(user_id.to_string(), invite));
        Ok(())
    }
    fn close(&mut self) {}
}

impl Discord {
    fn wire(&self) -> Vec<Wire> {
        self.wire.lock().unwrap().clone()
    }
}

/// `p` with Discord presence on, speaking to a stand-in.
fn on_discord(p: &Person) -> Discord {
    let d = Discord::default();
    p.core.set_presence_transport(Box::new(d.clone()));
    let mut prefs = match p.core.call(Call::GetPreferences).unwrap() {
        Reply::Preferences { preferences } => preferences,
        other => panic!("{other:?}"),
    };
    prefs.discord_presence = true;
    p.core
        .call(Call::SetPreferences { preferences: prefs })
        .unwrap();
    d
}

#[test]
fn switching_discord_on_in_a_room_shows_the_room_in_one_set() {
    let relay = relay();
    let ann = person(&relay, "Ann", &[1.0], true);
    let s = open(&ann, ann.files[0]);
    ann.core
        .call(Call::Tick {
            session: s,
            position: 3.0,
            paused: false,
        })
        .unwrap();
    let made = room(ann.core.call(Call::RoomCreate { session: Some(s) })).expect("a room");
    let discord = on_discord(&ann);
    ann.core.presence_flush();
    // Switched on mid episode in a room: the room is known before the first
    // set, so no set without the party goes out ahead of it.
    let sets: Vec<_> = discord
        .wire()
        .into_iter()
        .filter_map(|w| match w {
            Wire::Set(p, _) => Some(p),
            _ => None,
        })
        .collect();
    assert_eq!(sets.len(), 1, "{sets:#?}");
    let party = sets[0].clone().expect("a party");
    assert_eq!(
        party.secret,
        format!("{}{}", presence::ROOM_SECRET, made.code)
    );
}
