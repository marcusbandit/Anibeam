use super::*;

const KEY: &str = "0123456789abcdef0123456789abcdef";

fn ep(key: &str) -> EpisodeRef {
    EpisodeRef {
        anilist_id: Some(1),
        mal_id: None,
        tvmaze_id: None,
        episode_key: key.into(),
        number: Some(1.0),
        series_title: "Cowboy Bebop".into(),
        episode_title: None,
        duration: None,
        opening_start: None,
        film: false,
    }
}

fn room() -> Room {
    Room::new("K7QM2X", KEY, Some(ep("e1")), 0, [9; 16])
}

fn hello(name: &str, host_key: Option<&str>, rejoin_key: Option<&str>) -> ClientMsg {
    ClientMsg::Hello {
        name: name.into(),
        proto: PROTO,
        client: "anibeam/2.5.0".into(),
        host_key: host_key.map(Into::into),
        rejoin_key: rejoin_key.map(Into::into),
        key: None,
        unpicked: true,
    }
}

/// Says hello on `conn` and returns the member id and rejoin key from the welcome.
fn join(
    room: &mut Room,
    conn: u64,
    name: &str,
    host_key: Option<&str>,
    now: u64,
) -> (MemberId, String) {
    let outs = room.handle(ConnId(conn), hello(name, host_key, None), now);
    welcome(&outs, conn)
}

fn welcome(outs: &[Out], conn: u64) -> (MemberId, String) {
    for out in outs {
        if out.to == To::One(ConnId(conn))
            && let ServerMsg::Welcome {
                you, rejoin_key, ..
            } = &out.msg
        {
            return (*you, rejoin_key.clone());
        }
    }
    panic!("no welcome for {conn} in {outs:?}");
}

fn cmd(action: Action, position: f64) -> ClientMsg {
    ClientMsg::Cmd { action, position }
}

fn error_code(outs: &[Out]) -> Option<ErrorCode> {
    outs.iter().find_map(|o| match &o.msg {
        ServerMsg::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn member_ids(room: &Room) -> Vec<u32> {
    room.members().iter().map(|m| m.id.0).collect()
}

// Hello and names

#[test]
fn a_message_before_hello_is_a_fatal_proto_error() {
    let mut r = room();
    let outs = r.handle(ConnId(1), cmd(Action::Play, 0.0), 10);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::One(ConnId(1)));
    assert_eq!(error_code(&outs), Some(ErrorCode::Proto));
    assert!(outs[0].msg.ends_connection());
    assert!(r.members().is_empty());
}

#[test]
fn bad_json_before_hello_keeps_the_connection() {
    let mut r = room();
    let outs = r.handle_text(ConnId(1), "{nope", 10);
    assert_eq!(error_code(&outs), Some(ErrorCode::BadMessage));
    assert!(!outs[0].msg.ends_connection());
    let outs = r.handle_text(ConnId(1), &hello("Ann", None, None).to_json(), 20);
    welcome(&outs, 1);
}

#[test]
fn another_protocol_version_is_refused() {
    let mut r = room();
    let msg = ClientMsg::Hello {
        name: "Ann".into(),
        proto: 2,
        client: "anibeam/9".into(),
        host_key: None,
        rejoin_key: None,
        key: None,
        unpicked: true,
    };
    let outs = r.handle(ConnId(1), msg, 0);
    assert_eq!(error_code(&outs), Some(ErrorCode::Proto));
    assert!(outs[0].msg.ends_connection());
    assert!(r.members().is_empty());
}

#[test]
fn bad_names_are_refused_and_the_hello_can_be_retried() {
    let mut r = room();
    let long = "a".repeat(NAME_MAX + 1);
    for name in ["", "   ", long.as_str(), "A\nB", "A\u{7}", "\u{0}"] {
        let outs = r.handle(ConnId(1), hello(name, None, None), 0);
        assert_eq!(error_code(&outs), Some(ErrorCode::BadName), "{name:?}");
        assert!(!outs[0].msg.ends_connection());
    }
    assert!(r.members().is_empty());
    let longest = "\u{3042}".repeat(NAME_MAX);
    join(&mut r, 1, &longest, None, 0);
    assert_eq!(r.members()[0].name, longest);
    join(&mut r, 2, "  Ann \t", None, 0);
    assert_eq!(r.members()[1].name, "Ann", "names are trimmed");
}

#[test]
fn a_second_hello_is_a_bad_message() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    let outs = r.handle(ConnId(1), hello("Bea", None, None), 5);
    assert_eq!(error_code(&outs), Some(ErrorCode::BadMessage));
    assert_eq!(r.members()[0].name, "Ann");
}

#[test]
fn welcome_carries_the_room_and_the_others_hear_of_the_joiner() {
    let mut r = room();
    let (ann, ann_key) = join(&mut r, 1, "Ann", Some(KEY), 100);
    assert_eq!(ann, MemberId(1));
    assert_eq!(ann_key.len(), 32);
    assert!(ann_key.bytes().all(|b| b.is_ascii_hexdigit()));

    let outs = r.handle(ConnId(2), hello("Bea", None, None), 200);
    assert_eq!(outs.len(), 2);
    match &outs[0] {
        Out {
            to: To::One(ConnId(2)),
            msg:
                ServerMsg::Welcome {
                    you,
                    rejoin_key,
                    room,
                    server_ms,
                    seen,
                },
        } => {
            // The room never knows addresses; each relay stamps its own welcomes
            assert_eq!(*seen, None);
            assert_eq!(*you, MemberId(2));
            assert_ne!(rejoin_key, &ann_key);
            assert_eq!(*server_ms, 200);
            assert_eq!(room.code, "K7QM2X");
            assert_eq!(room.host, Some(ann));
            assert_eq!(room.max, 10);
            assert_eq!(room.episode, Some(ep("e1")));
            assert_eq!(room.members.len(), 2);
            assert!(room.members[0].host);
            assert!(!room.members[1].host);
            assert_eq!(room.members[1].joined_ms, 200);
            assert_eq!(room.members[1].ready, Ready::Loading);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(outs[1].to, To::AllBut(ConnId(2)));
    assert!(matches!(&outs[1].msg, ServerMsg::Members { members } if members.len() == 2));
    assert_eq!(r.targets(&outs[1].to), vec![ConnId(1)]);
}

#[test]
fn the_host_key_makes_the_host_and_a_wrong_one_does_not() {
    let mut r = room();
    let (bea, _) = join(
        &mut r,
        2,
        "Bea",
        Some("ffffffffffffffffffffffffffffffff"),
        0,
    );
    assert_eq!(r.host(), None);
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 10);
    assert_eq!(r.host(), Some(ann));
    assert_ne!(bea, ann);
    let members = r.members();
    assert!(!members[0].host);
    assert!(members[1].host);
}

#[test]
fn rejoin_keys_differ_between_members_and_between_rooms() {
    let mut a = room();
    let mut b = Room::new("K7QM2X", KEY, Some(ep("e1")), 0, [10; 16]);
    let (_, a1) = join(&mut a, 1, "Ann", None, 0);
    let (_, a2) = join(&mut a, 2, "Bea", None, 0);
    let (_, b1) = join(&mut b, 1, "Ann", None, 0);
    assert_ne!(a1, a2);
    assert_ne!(a1, b1);
}

// Capacity

#[test]
fn a_member_in_grace_comes_back_to_a_full_room() {
    let mut r = room();
    let mut keys = Vec::new();
    for conn in 1..=10 {
        keys.push(join(&mut r, conn, &format!("P{conn}"), None, 0));
    }
    r.disconnect(ConnId(10), 5);
    join(&mut r, 11, "Late", None, 10);
    // P10's place was kept: the rejoin key lets them in past ten.
    let (id, key) = keys[9].clone();
    let outs = r.handle(ConnId(20), hello("P10", None, Some(&key)), 30);
    assert_eq!(welcome(&outs, 20).0, id);
    assert_eq!(r.members().len(), 11);
    // A stranger still finds it full.
    let outs = r.handle(ConnId(21), hello("Other", None, None), 40);
    assert_eq!(error_code(&outs), Some(ErrorCode::Full));
}

#[test]
fn places_in_grace_are_bounded() {
    let mut r = room();
    // Ten join and drop, ten more join and drop: twenty places in grace.
    for conn in 1..=20 {
        join(&mut r, conn, &format!("P{conn}"), None, conn);
        r.disconnect(ConnId(conn), conn);
    }
    let outs = r.handle(ConnId(30), hello("Late", None, None), 40);
    assert_eq!(error_code(&outs), Some(ErrorCode::Full));
    // Once the grace has run out, the places are free again.
    r.tick(20 + GRACE_MS);
    join(&mut r, 31, "Later", None, 20 + GRACE_MS);
}

#[test]
fn connected_and_is_member_agree_with_the_targets() {
    let mut r = room();
    let agree = |r: &Room| {
        let all = r.targets(&To::All);
        assert_eq!(r.connected(), all.len());
        for conn in 1..=4 {
            assert_eq!(r.is_member(ConnId(conn)), all.contains(&ConnId(conn)));
        }
    };
    agree(&r);
    assert_eq!(r.connected(), 0);
    join(&mut r, 1, "Ann", None, 0);
    let (_, bea_key) = join(&mut r, 2, "Bea", None, 0);
    join(&mut r, 3, "Cid", None, 0);
    agree(&r);
    assert_eq!(r.connected(), 3);
    // A drop keeps the place in grace but no longer counts.
    r.disconnect(ConnId(1), 5);
    agree(&r);
    assert_eq!(r.connected(), 2);
    // A bye frees the place.
    r.handle(ConnId(3), ClientMsg::Bye, 10);
    agree(&r);
    assert_eq!(r.connected(), 1);
    // A rejoin on a new socket replaces the old one in the same place.
    r.handle(ConnId(4), hello("Bea", None, Some(&bea_key)), 20);
    agree(&r);
    assert_eq!(r.connected(), 1);
    assert!(!r.is_member(ConnId(2)));
    assert!(r.is_member(ConnId(4)));
}

// Commands

#[test]
fn play_pause_and_seek_set_the_state_and_reach_everyone() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    let (bea, _) = join(&mut r, 2, "Bea", None, 0);

    let outs = r.handle(ConnId(2), cmd(Action::Play, 12.5), 1_000);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::All);
    assert_eq!(r.targets(&To::All), vec![ConnId(1), ConnId(2)]);
    let want = PlayState {
        playing: true,
        position: 12.5,
        rate: 1.0,
        at_ms: 1_000,
        rev: 1,
    };
    assert_eq!(
        outs[0].msg,
        ServerMsg::State {
            state: want,
            by: bea
        }
    );

    let outs = r.handle(ConnId(1), cmd(Action::Seek, 300.0), 2_000);
    let ServerMsg::State { state, by } = &outs[0].msg else {
        panic!("{outs:?}")
    };
    assert_eq!(*by, ann);
    assert!(state.playing, "seek keeps playing");
    assert_eq!(state.position, 300.0);
    assert_eq!(state.rev, 2);
    assert_eq!(state.at_ms, 2_000);

    r.handle(ConnId(1), cmd(Action::Pause, 301.0), 3_000);
    r.handle(ConnId(1), cmd(Action::Seek, 10.0), 4_000);
    let s = r.state();
    assert!(!s.playing, "seek keeps paused");
    assert_eq!(s.position, 10.0);
    assert_eq!(s.rev, 4);
    assert_eq!(s.at_ms, 4_000);
}

#[test]
fn positions_must_be_finite_and_within_a_day() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    for bad in [-0.5, 86_400.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let outs = r.handle(ConnId(1), cmd(Action::Seek, bad), 10);
        assert_eq!(error_code(&outs), Some(ErrorCode::BadMessage), "{bad}");
    }
    assert_eq!(r.state().rev, 0);
    r.handle(ConnId(1), cmd(Action::Seek, 86_400.0), 20);
    r.handle(ConnId(1), cmd(Action::Seek, 0.0), 30);
    assert_eq!(r.state().rev, 2);
    assert_eq!(r.state().position, 0.0);
}

// Control (#1639)

fn control(control: Control) -> ClientMsg {
    ClientMsg::Control { control }
}

#[test]
fn only_the_host_chooses_who_controls_and_everyone_hears() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    assert_eq!(r.control(), Control::Everyone);

    let outs = r.handle(ConnId(2), control(Control::Host), 10);
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    assert_eq!(outs[0].to, To::One(ConnId(2)));
    assert_eq!(r.control(), Control::Everyone);

    let outs = r.handle(ConnId(1), control(Control::Host), 20);
    assert_eq!(
        outs,
        vec![Out {
            to: To::All,
            msg: ServerMsg::Control {
                control: Control::Host,
                by: ann
            }
        }]
    );
    assert_eq!(r.view().control, Control::Host);
    // A joiner learns it from the welcome
    let outs = r.handle(ConnId(3), hello("Cy", None, None), 30);
    let Some(ServerMsg::Welcome { room, .. }) = outs.iter().map(|o| &o.msg).next() else {
        panic!("{outs:?}")
    };
    assert_eq!(room.control, Control::Host);

    // And back to everyone
    r.handle(ConnId(1), control(Control::Everyone), 40);
    assert_eq!(r.control(), Control::Everyone);
}

#[test]
fn under_host_control_a_members_command_is_refused() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), control(Control::Host), 10);
    for action in [Action::Play, Action::Pause, Action::Seek] {
        let outs = r.handle(ConnId(2), cmd(action, 50.0), 20);
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].to, To::One(ConnId(2)));
        assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed), "{action:?}");
    }
    assert_eq!(r.state().rev, 0, "nothing moved");

    // The host still controls it
    let outs = r.handle(ConnId(1), cmd(Action::Play, 50.0), 30);
    assert!(matches!(outs[0].msg, ServerMsg::State { by, .. } if by == ann));
    assert!(r.state().playing);

    // Everyone again: the member's command goes through
    r.handle(ConnId(1), control(Control::Everyone), 40);
    let outs = r.handle(ConnId(2), cmd(Action::Pause, 60.0), 50);
    assert_eq!(error_code(&outs), None);
    assert!(!r.state().playing);
}

// Episode

#[test]
fn only_the_host_changes_the_episode() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), cmd(Action::Play, 500.0), 10);
    r.handle(
        ConnId(2),
        ClientMsg::Status {
            ready: Ready::Ready,
            progress: None,
        },
        11,
    );

    let outs = r.handle(ConnId(2), ClientMsg::Episode { episode: ep("e2") }, 20);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::One(ConnId(2)));
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    assert_eq!(r.episode(), Some(&ep("e1")));

    let outs = r.handle(ConnId(1), ClientMsg::Episode { episode: ep("e2") }, 30);
    assert_eq!(r.episode(), Some(&ep("e2")));
    let want = PlayState {
        playing: false,
        position: 0.0,
        rate: 1.0,
        at_ms: 30,
        rev: 2,
    };
    assert_eq!(r.state(), want);
    assert_eq!(
        outs[0],
        Out {
            to: To::All,
            msg: ServerMsg::Episode {
                episode: ep("e2"),
                state: want,
                by: ann
            }
        }
    );
    assert!(matches!(&outs[1].msg, ServerMsg::Members { .. }));
    assert!(r.members().iter().all(|m| m.ready == Ready::Loading));
}

// Leaving and rejoining

#[test]
fn a_rejoin_within_the_grace_gets_the_same_id_and_host_flag() {
    let mut r = room();
    let (ann, key) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.disconnect(ConnId(1), 1_000);
    assert_eq!(r.host(), None, "the view shows no host while they are away");
    r.tick(1_000 + GRACE_MS - 1);
    let outs = r.handle(
        ConnId(3),
        hello("Annie", None, Some(&key)),
        1_000 + GRACE_MS - 1,
    );
    let (id, again) = welcome(&outs, 3);
    assert_eq!(id, ann);
    assert_eq!(again, key);
    assert_eq!(r.host(), Some(ann));
    assert_eq!(r.members()[0].name, "Annie");
    assert_eq!(r.members()[0].joined_ms, 0);
    // No handover happens later either: the host is back.
    assert!(r.tick(1_000 + GRACE_MS + 5).is_empty());
    assert_eq!(r.host(), Some(ann));
}

#[test]
fn a_late_rejoin_is_refused_even_before_the_tick() {
    let mut r = room();
    join(&mut r, 2, "Bea", None, 0);
    let (ann, key) = join(&mut r, 1, "Ann", None, 0);
    r.disconnect(ConnId(1), 1_000);
    let outs = r.handle(ConnId(3), hello("Ann", None, Some(&key)), 1_000 + GRACE_MS);
    let (id, _) = welcome(&outs, 3);
    assert_ne!(id, ann);
}

#[test]
fn a_rejoin_on_a_new_socket_closes_the_old_one() {
    let mut r = room();
    let (ann, key) = join(&mut r, 1, "Ann", None, 0);
    join(&mut r, 2, "Bea", None, 0);
    let outs = r.handle(ConnId(3), hello("Ann", None, Some(&key)), 50);
    assert_eq!(
        outs[0],
        Out {
            to: To::One(ConnId(1)),
            msg: ServerMsg::Closed {
                reason: CLOSED_REPLACED.into()
            }
        }
    );
    assert!(outs[0].msg.ends_connection());
    assert_eq!(welcome(&outs, 3).0, ann);
    assert!(
        r.disconnect(ConnId(1), 60).is_empty(),
        "the old socket is gone"
    );
    assert_eq!(member_ids(&r), vec![1, 2]);
    assert_eq!(r.targets(&To::All), vec![ConnId(3), ConnId(2)]);
}

#[test]
fn bye_leaves_for_good() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    let (_, key) = join(&mut r, 2, "Bea", None, 0);
    let outs = r.handle(ConnId(2), ClientMsg::Bye, 10);
    assert_eq!(
        outs[0],
        Out {
            to: To::One(ConnId(2)),
            msg: ServerMsg::Closed {
                reason: CLOSED_BYE.into()
            }
        }
    );
    assert!(outs[0].msg.ends_connection());
    assert_eq!(r.targets(&outs[1].to), vec![ConnId(1)]);
    assert!(matches!(&outs[1].msg, ServerMsg::Members { members } if members.len() == 1));
    let outs = r.handle(ConnId(3), hello("Bea", None, Some(&key)), 20);
    assert_eq!(welcome(&outs, 3).0, MemberId(3), "the rejoin key is spent");
}

// The host role

#[test]
fn a_dropped_host_hands_over_after_the_grace_to_the_longest_present() {
    let mut r = room();
    join(&mut r, 3, "Cid", None, 0);
    join(&mut r, 1, "Ann", Some(KEY), 10);
    join(&mut r, 2, "Bea", None, 20);
    // Cid joined first, but left and came back as a new member: Bea has been
    // present longest.
    r.handle(ConnId(3), ClientMsg::Bye, 30);
    join(&mut r, 4, "Cid", None, 40);

    r.disconnect(ConnId(1), 1_000);
    assert!(r.tick(1_000 + GRACE_MS - 1).is_empty());
    assert_eq!(r.host(), None);

    let outs = r.tick(1_000 + GRACE_MS);
    assert_eq!(r.host(), Some(MemberId(3)), "Bea is member 3");
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::All);
    let ServerMsg::Members { members } = &outs[0].msg else {
        panic!("{outs:?}")
    };
    assert_eq!(members.iter().filter(|m| m.host).count(), 1);
    assert!(members.iter().find(|m| m.name == "Bea").unwrap().host);
    assert!(
        r.tick(1_000 + GRACE_MS + 1).is_empty(),
        "the handover happens once"
    );
}

#[test]
fn the_host_key_takes_the_role_back() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    r.tick(GRACE_MS);
    assert_eq!(r.host(), Some(MemberId(1)));
    let (owner, _) = join(&mut r, 2, "Own", Some(KEY), GRACE_MS + 10);
    assert_eq!(r.host(), Some(owner));
    let hosts: Vec<_> = r.members().into_iter().filter(|m| m.host).collect();
    assert_eq!(hosts.len(), 1);
}

#[test]
fn nobody_connected_means_no_handover() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.disconnect(ConnId(1), 10);
    r.disconnect(ConnId(2), 20);
    assert!(r.tick(10 + GRACE_MS).is_empty());
    assert_eq!(r.host(), None);
    // Bea's grace has run out too by the time Cid arrives; Cid gets the role.
    join(&mut r, 3, "Cid", None, 20 + GRACE_MS);
    assert_eq!(r.host(), Some(MemberId(3)));
}

// Expiry

#[test]
fn the_empty_clock_starts_when_the_last_one_leaves() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    r.tick(EMPTY_MS * 2);
    assert!(!r.is_closed(), "someone is in it");
    r.disconnect(ConnId(1), EMPTY_MS * 2);
    r.tick(EMPTY_MS * 3 - 1);
    assert!(!r.is_closed());
    r.tick(EMPTY_MS * 3);
    assert!(r.is_closed());
}

#[test]
fn a_closed_room_refuses_everything() {
    let mut r = room();
    r.tick(EMPTY_MS);
    let outs = r.handle(ConnId(1), hello("Ann", None, None), EMPTY_MS + 1);
    assert_eq!(error_code(&outs), Some(ErrorCode::NotFound));
    assert!(outs[0].msg.ends_connection());
    assert!(r.tick(EMPTY_MS * 2).is_empty());
}

// Rate limit

#[test]
fn twenty_messages_a_second_then_rate_limited() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    for i in 0..RATE_PER_SEC {
        let outs = r.handle(ConnId(1), ClientMsg::Ping { c: u64::from(i) }, 1_000);
        assert!(matches!(outs[0].msg, ServerMsg::Pong { .. }), "message {i}");
    }
    let outs = r.handle(ConnId(1), cmd(Action::Play, 5.0), 1_500);
    assert_eq!(error_code(&outs), Some(ErrorCode::RateLimited));
    assert!(!outs[0].msg.ends_connection());
    assert_eq!(r.state().rev, 0, "the message is dropped");
    assert!(
        r.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 1_999)
            .is_empty()
    );
    let outs = r.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 2_000);
    assert!(
        matches!(outs[0].msg, ServerMsg::Pong { .. }),
        "a new second"
    );
}

#[test]
fn a_bye_past_the_rate_still_leaves_and_hands_the_host_over() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    for _ in 0..=RATE_PER_SEC {
        r.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 1_000);
    }
    let outs = r.handle(ConnId(1), ClientMsg::Bye, 1_000);
    assert!(
        outs.iter()
            .any(|o| matches!(o.msg, ServerMsg::Closed { .. })),
        "the bye is handled, not dropped"
    );
    assert_eq!(r.host(), Some(MemberId(2)), "Bea is host at once");
}

#[test]
fn the_rate_is_per_member() {
    let mut r = room();
    join(&mut r, 1, "Ann", None, 0);
    join(&mut r, 2, "Bea", None, 0);
    for _ in 0..=RATE_PER_SEC {
        r.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 1_000);
    }
    let outs = r.handle(ConnId(2), ClientMsg::Ping { c: 0 }, 1_000);
    assert!(matches!(outs[0].msg, ServerMsg::Pong { .. }));
}

// Storage and views

#[test]
fn a_room_survives_a_trip_through_json() {
    let mut r = room();
    let (_, key) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), cmd(Action::Play, 3.0), 10);
    r.disconnect(ConnId(1), 20);
    let json = serde_json::to_string(&r).unwrap();
    let mut back: Room = serde_json::from_str(&json).unwrap();
    // What there is to store is not stored itself
    assert_eq!(r.take_change(), Change::People);
    assert_eq!(back.take_change(), Change::Nothing);
    assert_eq!(back, r);
    // The restored room keeps working, rejoin keys included.
    let outs = back.handle(ConnId(7), hello("Ann", None, Some(&key)), 30);
    assert_eq!(welcome(&outs, 7).0, MemberId(1));
    assert_eq!(back.host(), Some(MemberId(1)));
    assert_eq!(back.state().position, 3.0);
}

/// A room as the Worker stored it before #1220, written by that code: Ann
/// joined at 0 and sent 20 pings at 1500.
const STORED_BEFORE: &str = r#"{"code":"K7QM2X","host_key":"0123456789abcdef0123456789abcdef","secret":[9,9,9,9,9,9,9,9,9,9,9,9,9,9,9,9],"keys_made":1,"episode":{"anilist_id":1,"episode_key":"e1","number":1.0,"series_title":"Cowboy Bebop"},"state":{"playing":false,"position":0.0,"rate":1.0,"at_ms":0,"rev":0},"max":10,"slots":[{"id":1,"name":"Ann","ready":"loading","joined_ms":0,"conn":1,"left_ms":null,"rejoin_key":"33ff6dd9a414ccdf67d02cef08a6f0ad","window_ms":1500,"window_count":20,"key":null,"progress":null}],"next_id":2,"host":1,"handover_ms":null,"empty_ms":null,"closed":false}"#;

#[test]
fn a_room_stored_before_reads_back_and_keeps_counting() {
    let mut back: Room = serde_json::from_str(STORED_BEFORE).unwrap();
    assert_eq!(back.control(), Control::Everyone);
    let outs = back.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 1_600);
    assert_eq!(error_code(&outs), Some(ErrorCode::RateLimited));
    let outs = back.handle(ConnId(1), ClientMsg::Ping { c: 0 }, 2_500);
    assert_eq!(error_code(&outs), None, "a new second");
}

// What is sent on and what is worth storing

fn status(ready: Ready, percent: Option<f64>) -> ClientMsg {
    ClientMsg::Status {
        ready,
        progress: percent.map(|percent| Progress {
            percent,
            ..Default::default()
        }),
    }
}

/// The only message in `outs`, which goes to `conn` alone.
fn only_to(outs: &[Out], conn: u64) -> &ServerMsg {
    assert_eq!(outs.len(), 1, "{outs:?}");
    assert_eq!(outs[0].to, To::One(ConnId(conn)));
    &outs[0].msg
}

#[test]
fn a_status_already_set_goes_nowhere_and_stores_nothing() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    r.take_change();
    assert_eq!(r.handle(ConnId(1), status(Ready::Loading, None), 10), []);
    assert_eq!(r.take_change(), Change::Nothing);
    let outs = r.handle(ConnId(1), status(Ready::Missing, Some(4.0)), 20);
    assert_eq!(outs[0].to, To::All);
    assert_eq!(r.take_change(), Change::Status);
    assert_eq!(
        r.handle(ConnId(1), status(Ready::Missing, Some(4.0)), 30),
        []
    );
    // Ready drops the progress, so this is the same status twice
    r.handle(ConnId(1), status(Ready::Ready, None), 40);
    r.take_change();
    assert_eq!(r.handle(ConnId(1), status(Ready::Ready, Some(9.0)), 50), []);
    assert_eq!(r.take_change(), Change::Nothing);
}

#[test]
fn a_command_that_changes_nothing_is_answered_to_its_sender_alone() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), cmd(Action::Pause, 60.0), 1_000);
    r.take_change();
    let state = r.state();
    for action in [Action::Pause, Action::Seek] {
        let outs = r.handle(ConnId(1), cmd(action, 60.0), 5_000);
        assert_eq!(only_to(&outs, 1), &ServerMsg::State { state, by: ann });
    }
    assert_eq!(r.state(), state);
    assert_eq!(r.take_change(), Change::Nothing);

    // One frame on is a change, however short the frame
    let outs = r.handle(ConnId(1), cmd(Action::Seek, 60.0 + 1.0 / 120.0), 5_000);
    assert_eq!(outs[0].to, To::All);
    assert_eq!(r.take_change(), Change::Play);

    // While it plays, the place moves with the clock
    r.handle(ConnId(1), cmd(Action::Play, 100.0), 10_000);
    r.take_change();
    let outs = r.handle(ConnId(2), cmd(Action::Play, 103.0), 13_000);
    assert!(matches!(only_to(&outs, 2), ServerMsg::State { .. }));
    let outs = r.handle(ConnId(2), cmd(Action::Play, 100.0), 13_000);
    assert_eq!(outs[0].to, To::All, "back to where it started");
}

#[test]
fn the_same_control_or_episode_again_is_answered_to_the_host_alone() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.take_change();
    let outs = r.handle(ConnId(1), control(Control::Everyone), 10);
    assert!(matches!(only_to(&outs, 1), ServerMsg::Control { .. }));
    let same = ClientMsg::Episode { episode: ep("e1") };
    let outs = r.handle(ConnId(1), same.clone(), 20);
    assert!(matches!(only_to(&outs, 1), ServerMsg::Episode { .. }));
    assert_eq!(r.take_change(), Change::Nothing);

    let outs = r.handle(ConnId(1), control(Control::Host), 30);
    assert_eq!(outs[0].to, To::All);
    assert_eq!(r.take_change(), Change::Play);
    // The same episode from the start is a change once someone has it open
    r.handle(ConnId(2), status(Ready::Ready, None), 40);
    let outs = r.handle(ConnId(1), same, 50);
    assert_eq!(outs[0].to, To::All);
    assert!(r.members().iter().all(|m| m.ready == Ready::Loading));
}

#[test]
fn each_change_says_what_it_is() {
    let mut r = room();
    let (_, ann) = join(&mut r, 1, "Ann", Some(KEY), 0);
    assert_eq!(r.take_change(), Change::People, "a join");
    join(&mut r, 2, "Bea", None, 0);
    join(&mut r, 3, "Cid", None, 0);
    r.take_change();
    r.handle(ConnId(1), ClientMsg::Ping { c: 1 }, 10);
    r.handle(ConnId(2), kick(3), 10);
    r.handle_text(ConnId(2), "{nope", 10);
    r.handle(ConnId(9), hello("", None, None), 10);
    r.tick(20);
    assert_eq!(r.take_change(), Change::Nothing, "pings and refusals");
    r.handle(ConnId(1), kick(3), 30);
    assert_eq!(r.take_change(), Change::Always, "a removal");
    r.disconnect(ConnId(1), 40);
    assert_eq!(r.take_change(), Change::Seat, "a drop");
    r.handle(ConnId(4), hello("Ann", Some(KEY), Some(&ann)), 45);
    assert_eq!(r.take_change(), Change::Seat, "back in their place");
    r.disconnect(ConnId(4), 50);
    r.handle(ConnId(2), cmd(Action::Play, 5.0), 50);
    r.tick(50 + GRACE_MS);
    assert_eq!(r.take_change(), Change::People, "a handover, over a play");
    r.disconnect(ConnId(2), 60 + GRACE_MS);
    r.handle(ConnId(5), hello("Dot", None, None), 70 + GRACE_MS);
    r.take_change();
    r.handle(ConnId(5), ClientMsg::Bye, 80 + GRACE_MS);
    assert_eq!(r.take_change(), Change::People, "a bye");
    r.tick(80 + GRACE_MS + EMPTY_MS);
    assert_eq!(r.take_change(), Change::Always, "closed");
}

#[test]
fn the_first_one_back_into_an_empty_room_is_worth_storing() {
    let mut r = room();
    let (_, ann) = join(&mut r, 1, "Ann", Some(KEY), 0);
    r.disconnect(ConnId(1), 10);
    r.take_change();
    r.handle(ConnId(2), hello("Ann", None, Some(&ann)), 20);
    assert_eq!(r.take_change(), Change::People);
}

/// `r` as storage or a socket gives it back.
fn read_back(r: &Room) -> Room {
    serde_json::from_str(&serde_json::to_string(r).unwrap()).unwrap()
}

#[test]
fn a_room_read_back_beside_its_sockets_has_nothing_to_store() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), cmd(Action::Play, 7.0), 10);
    let mut back = read_back(&r);
    // A socket that has not said hello changes nothing either
    let outs = back.wake(&[ConnId(1), ConnId(2), ConnId(8)], 50_000);
    assert_eq!(outs, []);
    back.tick(50_000);
    back.handle(ConnId(2), ClientMsg::Ping { c: 1 }, 50_000);
    assert_eq!(back.take_change(), Change::Nothing);
    assert_eq!(back.view(), r.view());
}

#[test]
fn a_socket_that_went_while_the_room_slept_is_a_drop() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    let (bea, _) = join(&mut r, 2, "Bea", None, 0);
    let mut back = read_back(&r);
    let outs = back.wake(&[ConnId(2)], 50_000);
    assert_eq!(outs[0].to, To::All);
    assert_eq!(back.members().len(), 1);
    assert_eq!(back.take_change(), Change::Seat);
    assert_eq!(back.next_timer(), Some(50_000 + GRACE_MS));
    back.tick(50_000 + GRACE_MS);
    assert_eq!(back.host(), Some(bea));
}

#[test]
fn after_a_restart_everyone_has_the_whole_grace() {
    let mut r = room();
    let (ann, ann_key) = join(&mut r, 1, "Ann", Some(KEY), 0);
    let (bea, bea_key) = join(&mut r, 2, "Bea", None, 0);
    // Stored while Ann was away. She came back, which is not stored by itself.
    r.disconnect(ConnId(1), 1_000);
    let mut back = read_back(&r);
    let now = 3_600_000;
    back.wake(&[], now);
    back.tick(now);
    back.handle(ConnId(11), hello("Bea", None, Some(&bea_key)), now + 1_000);
    assert_eq!(back.host(), None, "Ann may still come");
    let outs = back.handle(ConnId(12), hello("Ann", None, Some(&ann_key)), now + 2_000);
    assert_eq!(welcome(&outs, 12).0, ann);
    assert_eq!(back.host(), Some(ann));
    assert!(back.members().iter().any(|m| m.id == bea));
}

#[test]
fn the_next_timer_is_the_handover_or_the_empty_close() {
    let mut r = room();
    assert_eq!(r.next_timer(), Some(EMPTY_MS));
    join(&mut r, 2, "Bea", None, 1_000);
    assert_eq!(r.next_timer(), Some(GRACE_MS), "the host never came");
    join(&mut r, 1, "Ann", Some(KEY), 2_000);
    assert_eq!(r.next_timer(), None);
    r.disconnect(ConnId(1), 3_000);
    assert_eq!(r.next_timer(), Some(3_000 + GRACE_MS));
    r.tick(3_000 + GRACE_MS);
    assert_eq!(r.next_timer(), None, "Bea is the host");
    r.disconnect(ConnId(2), 200_000);
    assert_eq!(r.next_timer(), Some(200_000 + EMPTY_MS));
    r.tick(200_000 + EMPTY_MS);
    assert!(r.is_closed());
    assert_eq!(r.next_timer(), None);
}

// Sealed payloads, keys and download progress (#889)

fn hello_keyed(name: &str, key: &str) -> ClientMsg {
    ClientMsg::Hello {
        name: name.into(),
        proto: PROTO,
        client: "anibeam/2.5.0".into(),
        host_key: None,
        rejoin_key: None,
        key: Some(key.into()),
        unpicked: true,
    }
}

fn seal(to: MemberId, data: &str) -> ClientMsg {
    ClientMsg::Seal {
        to,
        data: data.into(),
    }
}

#[test]
fn a_sealed_payload_goes_to_its_member_only_unread() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    let (bea, _) = join(&mut r, 2, "Bea", None, 0);
    join(&mut r, 3, "Cy", None, 0);
    let data = "bm90IGZvciB0aGUgcmVsYXk=";
    let outs = r.handle(ConnId(2), seal(ann, data), 10);
    assert_eq!(
        outs,
        vec![Out {
            to: To::One(ConnId(1)),
            msg: ServerMsg::Sealed {
                from: bea,
                data: data.into()
            }
        }]
    );
}

#[test]
fn a_sealed_payload_over_the_cap_goes_nowhere() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    let outs = r.handle(ConnId(2), seal(ann, &"A".repeat(MAX_SEALED)), 10);
    assert!(matches!(outs[0].msg, ServerMsg::Sealed { .. }));
    let outs = r.handle(ConnId(2), seal(ann, &"A".repeat(MAX_SEALED + 1)), 20);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::One(ConnId(2)));
    assert_eq!(error_code(&outs), Some(ErrorCode::BadMessage));
    assert!(!outs[0].msg.ends_connection());
}

#[test]
fn a_sealed_payload_to_nobody_or_to_oneself_is_refused() {
    let mut r = room();
    let (ann, _) = join(&mut r, 1, "Ann", Some(KEY), 0);
    let (bea, _) = join(&mut r, 2, "Bea", None, 0);
    for to in [bea, MemberId(99)] {
        let outs = r.handle(ConnId(2), seal(to, "eA=="), 10);
        assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed), "{to:?}");
        assert!(!outs[0].msg.ends_connection());
    }
    // Someone who dropped is passed nothing while away, and the sender hears the
    // words it tells this refusal apart by
    r.disconnect(ConnId(1), 20);
    let outs = r.handle(ConnId(2), seal(ann, "eA=="), 30);
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    assert!(matches!(&outs[0].msg, ServerMsg::Error { message, .. } if message == SEAL_NOBODY));
}

#[test]
fn keys_show_in_the_member_list_and_bad_ones_do_not() {
    let mut r = room();
    let key = "A".repeat(43) + "=";
    let outs = r.handle(ConnId(1), hello_keyed("Ann", &key), 0);
    welcome(&outs, 1);
    r.handle(ConnId(2), hello_keyed("Bea", "not a key!"), 0);
    r.handle(ConnId(3), hello_keyed("Cy", &"A".repeat(MAX_KEY + 1)), 0);
    let keys: Vec<Option<String>> = r.members().into_iter().map(|m| m.key).collect();
    assert_eq!(keys, vec![Some(key), None, None]);
}

#[test]
fn download_progress_shows_for_everyone_until_ready() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    let progress = Progress {
        percent: 40.0,
        eta: Some(75),
        route: Some(crate::proto::Route::Seed),
        speed: Some(800_000),
        peers: Some(3),
        seeds: Some(1),
    };
    let status = |ready, progress| ClientMsg::Status { ready, progress };
    let outs = r.handle(ConnId(2), status(Ready::Missing, Some(progress)), 10);
    assert_eq!(outs[0].to, To::All);
    let ServerMsg::Members { members } = &outs[0].msg else {
        panic!("{outs:?}")
    };
    assert_eq!(members[1].progress, Some(progress));
    // Nonsense is dropped rather than shown
    let silly = Progress {
        percent: 400.0,
        eta: None,
        ..Default::default()
    };
    r.handle(ConnId(2), status(Ready::Missing, Some(silly)), 20);
    assert_eq!(r.members()[1].progress, None);
    // Ready carries none, whatever the status said
    r.handle(ConnId(2), status(Ready::Ready, Some(progress)), 30);
    assert_eq!(r.members()[1].progress, None);
}

// Rooms that start before an episode is picked (#922)

fn old_hello(name: &str) -> ClientMsg {
    ClientMsg::Hello {
        name: name.into(),
        proto: PROTO,
        client: "anibeam/2.5.0".into(),
        host_key: None,
        rejoin_key: None,
        key: None,
        unpicked: false,
    }
}

#[test]
fn a_room_without_an_episode_takes_people_and_then_the_hosts_pick() {
    let mut r = Room::new("K7QM2X", KEY, None, 0, [9; 16]);
    assert_eq!(r.episode(), None);
    let outs = r.handle(ConnId(1), hello("Ann", Some(KEY), None), 10);
    let room = outs
        .iter()
        .find_map(|o| match &o.msg {
            ServerMsg::Welcome { room, .. } => Some(room.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(room.episode, None);
    join(&mut r, 2, "Ben", None, 20);
    assert_eq!(member_ids(&r), vec![1, 2]);
    // An app from before cannot read a room without an episode: refused, and told why
    let outs = r.handle(ConnId(3), old_hello("Cid"), 30);
    assert_eq!(error_code(&outs), Some(ErrorCode::Proto));
    assert!(outs[0].msg.ends_connection());
    assert_eq!(member_ids(&r), vec![1, 2]);
    // The host picks: everyone hears it, and the room is paused at nought
    let outs = r.handle(ConnId(1), ClientMsg::Episode { episode: ep("e3") }, 40);
    assert!(outs.iter().any(|o| o.to == To::All
        && matches!(&o.msg, ServerMsg::Episode { episode, state, .. }
            if *episode == ep("e3") && !state.playing && state.position == 0.0)));
    assert_eq!(r.episode(), Some(&ep("e3")));
    // And changes their mind
    r.handle(ConnId(1), ClientMsg::Episode { episode: ep("e4") }, 50);
    assert_eq!(r.episode(), Some(&ep("e4")));
    // The older app comes in now that there is an episode
    let outs = r.handle(ConnId(3), old_hello("Cid"), 60);
    welcome(&outs, 3);
}

#[test]
fn a_relay_stamps_the_address_into_its_own_welcome_only() {
    let mut outs = vec![
        Out {
            to: To::One(ConnId(1)),
            msg: ServerMsg::Welcome {
                you: MemberId(1),
                rejoin_key: "k".into(),
                room: Room::new("K7QM2X", KEY, None, 0, [1; 16]).view(),
                server_ms: 0,
                seen: None,
            },
        },
        Out {
            to: To::One(ConnId(2)),
            msg: ServerMsg::Welcome {
                you: MemberId(2),
                rejoin_key: "k".into(),
                room: Room::new("K7QM2X", KEY, None, 0, [1; 16]).view(),
                server_ms: 0,
                seen: None,
            },
        },
    ];
    crate::stamp_seen(&mut outs, ConnId(1), "198.51.100.7".parse().unwrap());
    let seen: Vec<Option<String>> = outs
        .iter()
        .map(|o| match &o.msg {
            ServerMsg::Welcome { seen, .. } => seen.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(seen, vec![Some("198.51.100.7".into()), None]);
}

// Removing a member (#1627)

fn kick(member: u32) -> ClientMsg {
    ClientMsg::Kick {
        member: MemberId(member),
    }
}

fn closed_kicked(conn: u64) -> Out {
    Out {
        to: To::One(ConnId(conn)),
        msg: ServerMsg::Closed {
            reason: CLOSED_KICKED.into(),
        },
    }
}

#[test]
fn the_host_removes_a_member_and_everyone_else_hears_it() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    join(&mut r, 3, "Cid", None, 0);
    let outs = r.handle(ConnId(1), kick(2), 10);
    assert_eq!(outs[0], closed_kicked(2));
    assert!(outs[0].msg.ends_connection());
    assert_eq!(r.targets(&outs[1].to), vec![ConnId(1), ConnId(3)]);
    let ServerMsg::Members { members } = &outs[1].msg else {
        panic!("no member list in {outs:?}")
    };
    let ids: Vec<u32> = members.iter().map(|m| m.id.0).collect();
    assert_eq!(ids, vec![1, 3]);
    assert!(!r.is_member(ConnId(2)));
    assert_eq!(r.host(), Some(MemberId(1)));
}

#[test]
fn only_the_host_removes_and_never_themselves() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    join(&mut r, 3, "Cid", None, 0);
    // A member who is not the host
    let outs = r.handle(ConnId(2), kick(3), 10);
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].to, To::One(ConnId(2)));
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    assert!(!outs[0].msg.ends_connection());
    // The host, on themselves and on nobody
    let outs = r.handle(ConnId(1), kick(1), 20);
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    let outs = r.handle(ConnId(1), kick(42), 30);
    assert_eq!(error_code(&outs), Some(ErrorCode::NotAllowed));
    assert_eq!(member_ids(&r), vec![1, 2, 3]);
    assert!(r.kicked_keys.is_empty() && r.kicked_conns.is_empty());
}

#[test]
fn a_removed_member_s_rejoin_key_is_refused_for_good() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    let (_, key) = join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), kick(2), 10);
    // On a new connection, at once and long after the grace
    for (conn, now) in [(5, 20), (6, GRACE_MS * 3)] {
        let outs = r.handle(ConnId(conn), hello("Bea", None, Some(&key)), now);
        assert_eq!(outs, vec![closed_kicked(conn)]);
        assert!(outs[0].msg.ends_connection());
        assert!(!r.is_member(ConnId(conn)));
    }
    assert_eq!(member_ids(&r), vec![1]);
}

#[test]
fn a_new_hello_on_the_removed_connection_is_refused() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), kick(2), 10);
    // Before the relay closes it, the same socket tries again without a key
    let outs = r.handle(ConnId(2), hello("Bea again", None, None), 20);
    assert_eq!(outs, vec![closed_kicked(2)]);
    assert_eq!(member_ids(&r), vec![1]);
    // Anyone else still joins
    assert_eq!(join(&mut r, 3, "Cid", None, 30).0, MemberId(3));
}

#[test]
fn a_member_in_their_grace_can_be_removed() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    let (_, key) = join(&mut r, 2, "Bea", None, 0);
    r.disconnect(ConnId(2), 10);
    let outs = r.handle(ConnId(1), kick(2), 20);
    // Nobody to tell but the others
    assert_eq!(outs.len(), 1);
    assert!(matches!(outs[0].msg, ServerMsg::Members { .. }));
    let outs = r.handle(ConnId(3), hello("Bea", None, Some(&key)), 30);
    assert_eq!(outs, vec![closed_kicked(3)]);
}

#[test]
fn removals_survive_a_trip_through_json_and_old_rooms_read_with_none() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    let (_, key) = join(&mut r, 2, "Bea", None, 0);
    r.handle(ConnId(1), kick(2), 10);
    // What there is to store is not stored itself
    assert_eq!(r.take_change(), Change::Always);
    let mut back: Room = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    let outs = back.handle(ConnId(4), hello("Bea", None, Some(&key)), 20);
    assert_eq!(outs, vec![closed_kicked(4)]);
    // A room stored before removals existed
    let mut v = serde_json::to_value(room()).unwrap();
    let map = v.as_object_mut().unwrap();
    map.remove("kicked_keys");
    map.remove("kicked_conns");
    let old: Room = serde_json::from_value(v).unwrap();
    assert!(old.kicked_keys.is_empty() && old.kicked_conns.is_empty());
}

#[test]
fn the_removal_lists_are_bounded() {
    let mut r = room();
    join(&mut r, 1, "Ann", Some(KEY), 0);
    let mut first = None;
    for n in 0..(MAX_KICKED as u64 + 5) {
        // A second apart, inside the host's rate
        let now = n * 1_000;
        let (id, key) = join(&mut r, 100 + n, "Bea", None, now);
        first.get_or_insert(key);
        r.handle(ConnId(1), kick(id.0), now);
    }
    assert_eq!(r.kicked_keys.len(), MAX_KICKED);
    assert_eq!(r.kicked_conns.len(), MAX_KICKED);
    // The oldest fell off; the newest still holds
    let outs = r.handle(ConnId(9_000), hello("Bea", None, first.as_deref()), 100_000);
    welcome(&outs, 9_000);
}
