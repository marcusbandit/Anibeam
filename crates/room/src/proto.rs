//! The room protocol, version 1: JSON text frames, internally tagged with `"t"`,
//! snake_case.
//!
//! Times are milliseconds since the Unix epoch on the relay's clock. Positions
//! are seconds on the room's canonical timeline, which is the host's file; each
//! client converts with its own offset, `local = canonical + offset`.

use serde::{Deserialize, Serialize};

/// The protocol version a client says in [`ClientMsg::Hello`].
pub const PROTO: u32 = 1;

/// The most people a room holds.
pub const MAX_MEMBERS: u32 = 10;

/// The largest position a command may carry, in seconds (a day).
pub const MAX_POSITION: f64 = 86_400.0;

/// The longest public key a member may publish, in characters. An X25519 key in
/// base64 is 44.
pub const MAX_KEY: usize = 64;

/// The longest sealed payload one member may pass to another, in characters.
pub const MAX_SEALED: usize = 8 * 1024;

/// What the relay says to a seal for a member who is not connected, so the
/// sender can tell that refusal from any other.
pub const SEAL_NOBODY: &str = "nobody else in the room has that id";

/// What the relay says to a member's play, pause or seek while only the host
/// controls the room (#1639), so the member can tell that refusal from others.
pub const HOST_CONTROLS: &str = "only the host controls playback in this room";

/// The longest a download may still take, as a member's status says it, in
/// seconds (a week). Anything longer reads as unknown.
pub const MAX_ETA: u64 = 7 * 24 * 3600;

/// The id the protocol shows for one person in a room. Stable across a rejoin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MemberId(pub u32);

/// Which episode a room watches. It names the episode and never carries video,
/// links or infohashes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EpisodeRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mal_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tvmaze_id: Option<i64>,
    pub episode_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    pub series_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode_title: Option<String>,
    /// The host's file length, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// Where the opening starts in the host's file, in seconds. Joiners compare it
    /// with their own file's to suggest an offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening_start: Option<f64>,
    /// The host's show is a film, not a series of episodes. A client from before
    /// leaves it out, which reads as a series.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub film: bool,
}

/// The room's play state. While `playing`, the canonical position now is
/// `position + (now - at_ms) / 1000 * rate`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayState {
    pub playing: bool,
    pub position: f64,
    pub rate: f64,
    pub at_ms: u64,
    /// Goes up by one on every change, so a client can drop a stale state.
    pub rev: u64,
}

/// Whether a member has the episode open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ready {
    Ready,
    Missing,
    #[default]
    Loading,
}

/// The fastest download a member's status may say, in bytes a second (10 GB/s).
/// Anything faster reads as unknown.
pub const MAX_SPEED: u64 = 10_000_000_000;

/// The most peers a member's status may say it is connected to.
pub const MAX_PEERS: u32 = 10_000;

/// How a member is getting the episode (#1637). It names the kind of route
/// alone: never the torrent, its hash or anyone's address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// The torrent the host's copy came from, from its public swarm.
    Swarm,
    /// The same release, found on the member's own sources.
    Sources,
    /// The host's own seed, which lets in the room's members alone.
    Seed,
}

/// A route a newer client names that this one does not know reads as none,
/// rather than refusing the whole status.
fn lenient_route<'de, D>(d: D) -> Result<Option<Route>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|v| serde_json::from_value(v).ok()))
}

/// How far a member's download of the episode is. Plain on purpose: it says
/// how much, how fast and by which kind of route, never what or from where.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// From 0 to 100.
    pub percent: f64,
    /// Seconds left, when the torrent client can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eta: Option<u64>,
    /// How the member is getting it (#1637). A client from before leaves it out.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_route"
    )]
    pub route: Option<Route>,
    /// Bytes a second coming in now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    /// Peers the member's torrent client is connected to, seeds among them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peers: Option<u32>,
    /// Of those peers, the ones with the whole torrent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seeds: Option<u32>,
}

impl Progress {
    /// The progress with its numbers in range, or `None` when they make no sense.
    /// A speed or a peer count out of range reads as unknown; seeds never
    /// outnumber the peers.
    pub fn clean(self) -> Option<Progress> {
        if !self.percent.is_finite() || !(0.0..=100.0).contains(&self.percent) {
            return None;
        }
        let peers = self.peers.filter(|n| *n <= MAX_PEERS);
        Some(Progress {
            percent: self.percent,
            eta: self.eta.filter(|s| *s <= MAX_ETA),
            route: self.route,
            speed: self.speed.filter(|b| *b <= MAX_SPEED),
            peers,
            seeds: self.seeds.filter(|n| peers.is_some_and(|p| *n <= p)),
        })
    }
}

/// One person in a room, as everyone in it sees them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: MemberId,
    pub name: String,
    pub host: bool,
    pub ready: Ready,
    pub joined_ms: u64,
    /// The member's public key for this session (X25519, base64), which others
    /// seal payloads to. None from a client that seals nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The member is downloading the episode, this far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
}

/// Who may play, pause and seek for the whole room (#1639). The host sets it;
/// a room starts with everyone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    #[default]
    Everyone,
    Host,
}

impl Control {
    pub fn is_everyone(&self) -> bool {
        *self == Control::Everyone
    }
}

/// The whole room, as a joiner gets it in [`ServerMsg::Welcome`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomView {
    pub code: String,
    /// The host, when they are connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<MemberId>,
    pub members: Vec<Member>,
    /// What the room watches. None until the host picks something: a room can
    /// start before that (#922).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeRef>,
    pub state: PlayState,
    pub max: u32,
    /// Who controls play, pause and seek. A relay from before says nothing,
    /// which reads as everyone.
    #[serde(default, skip_serializing_if = "Control::is_everyone")]
    pub control: Control,
}

/// What a relay answers a bad or refused message with. The fatal ones
/// ([`ErrorCode::is_fatal`]) close the connection after the error is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Full,
    NotFound,
    BadName,
    BadMessage,
    NotAllowed,
    Proto,
    RateLimited,
}

impl ErrorCode {
    /// True when the relay closes the connection after sending this error.
    pub fn is_fatal(self) -> bool {
        matches!(self, Self::Full | Self::NotFound | Self::Proto)
    }
}

/// A playback command. `play` and `pause` set the position too; `seek` keeps
/// whether the room plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Play,
    Pause,
    Seek,
}

/// A message from a client to the relay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ClientMsg {
    /// The first message on every connection.
    Hello {
        name: String,
        proto: u32,
        /// The client and its version, `anibeam/2.5.0`.
        client: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_key: Option<String>,
        /// From an earlier [`ServerMsg::Welcome`]: the same member comes back.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rejoin_key: Option<String>,
        /// This member's public key for the session, base64, at most [`MAX_KEY`].
        /// A relay from before keys ignores it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        /// This client can be in a room that has no episode yet. A relay turns
        /// a client without it away from such a room with `proto`, since the
        /// welcome would carry no episode for it to read.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unpicked: bool,
    },
    /// A clock probe; `c` is the client's clock in milliseconds.
    Ping { c: u64 },
    /// Play, pause or seek, at a canonical position in seconds.
    Cmd { action: Action, position: f64 },
    /// Move the room to another episode. The host only.
    Episode { episode: EpisodeRef },
    /// Who controls play, pause and seek from now on. The host only (#1639).
    Control { control: Control },
    /// Whether this member has the episode open, and how far its download is
    /// while it is fetching it.
    Status {
        ready: Ready,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<Progress>,
    },
    /// Leaving for good: the member's rejoin key stops working at once.
    Bye,
    /// An opaque payload for one other member, at most [`MAX_SEALED`]
    /// characters. The relay passes it on as [`ServerMsg::Sealed`] and cannot
    /// read it: the members seal it to each other's keys.
    Seal { to: MemberId, data: String },
    /// Removes a member from the room for the rest of its life (#1627). The host
    /// only, and never themselves. The member hears [`ServerMsg::Closed`] with
    /// the reason `kicked`, and the relay refuses their rejoin key and any new
    /// hello from that connection from then on. A relay from before answers
    /// `bad_message`.
    Kick { member: MemberId },
}

impl ClientMsg {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a client message always serializes")
    }
}

/// A message from the relay to a client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum ServerMsg {
    /// The answer to a hello: who you are and the whole room.
    Welcome {
        you: MemberId,
        rejoin_key: String,
        room: RoomView,
        server_ms: u64,
        /// The address the relay saw this connection come from, when it says
        /// (#1615): where the room's other members can reach this one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seen: Option<String>,
    },
    /// The play state changed.
    State {
        state: PlayState,
        by: MemberId,
    },
    /// Someone joined, left, or changed their ready state.
    Members {
        members: Vec<Member>,
    },
    /// The host moved the room to another episode; the state starts paused at 0.
    Episode {
        episode: EpisodeRef,
        state: PlayState,
        by: MemberId,
    },
    /// The host changed who controls play, pause and seek (#1639). A client
    /// from before skips it, as it skips any message it cannot read.
    Control {
        control: Control,
        by: MemberId,
    },
    /// The answer to a ping: the client's `c` back and the relay's clock.
    Pong {
        c: u64,
        s: u64,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
    /// The relay is closing this connection on purpose.
    Closed {
        reason: String,
    },
    /// Another member's [`ClientMsg::Seal`], passed on as it came.
    Sealed {
        from: MemberId,
        data: String,
    },
}

impl ServerMsg {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a server message always serializes")
    }

    /// True when the relay closes the connection right after sending this.
    pub fn ends_connection(&self) -> bool {
        match self {
            Self::Closed { .. } => true,
            Self::Error { code, .. } => code.is_fatal(),
            _ => false,
        }
    }
}

/// The body of `POST /rooms`. `{}` makes a room that has not picked an
/// episode yet (#922). Any other field is refused, so a malformed body or a
/// misspelt `episode` never makes an empty room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRoom {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeRef>,
}

/// The `201` answer to `POST /rooms`. Whoever hellos with `host_key` is the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CreatedRoom {
    pub code: String,
    pub host_key: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn episode() -> EpisodeRef {
        EpisodeRef {
            anilist_id: Some(21),
            mal_id: None,
            tvmaze_id: None,
            episode_key: "e5".into(),
            number: Some(5.0),
            series_title: "One Piece".into(),
            episode_title: None,
            duration: Some(1440.0),
            opening_start: Some(30.5),
            film: false,
        }
    }

    #[test]
    fn hello_reads_the_wire_form() {
        let msg = ClientMsg::parse(
            r#"{"t":"hello","name":"Ann","proto":1,"client":"anibeam/2.5.0","host_key":"ab"}"#,
        )
        .unwrap();
        assert_eq!(
            msg,
            ClientMsg::Hello {
                name: "Ann".into(),
                proto: 1,
                client: "anibeam/2.5.0".into(),
                host_key: Some("ab".into()),
                rejoin_key: None,
                key: None,
                unpicked: false,
            }
        );
    }

    #[test]
    fn client_messages_round_trip() {
        let all = [
            ClientMsg::Hello {
                name: "Ann".into(),
                proto: PROTO,
                client: "anibeam/2.5.0".into(),
                host_key: None,
                rejoin_key: Some("k".into()),
                key: Some("a2V5".into()),
                unpicked: true,
            },
            ClientMsg::Ping { c: 12 },
            ClientMsg::Cmd {
                action: Action::Seek,
                position: 61.25,
            },
            ClientMsg::Episode { episode: episode() },
            ClientMsg::Status {
                ready: Ready::Missing,
                progress: None,
            },
            ClientMsg::Status {
                ready: Ready::Missing,
                progress: Some(Progress {
                    percent: 42.5,
                    eta: Some(90),
                    ..Default::default()
                }),
            },
            ClientMsg::Status {
                ready: Ready::Missing,
                progress: Some(Progress {
                    percent: 42.5,
                    eta: Some(90),
                    route: Some(Route::Seed),
                    speed: Some(2_500_000),
                    peers: Some(4),
                    seeds: Some(1),
                }),
            },
            ClientMsg::Bye,
            ClientMsg::Seal {
                to: MemberId(2),
                data: "c2VhbGVk".into(),
            },
            ClientMsg::Control {
                control: Control::Host,
            },
            ClientMsg::Kick {
                member: MemberId(3),
            },
        ];
        for msg in all {
            assert_eq!(ClientMsg::parse(&msg.to_json()).unwrap(), msg);
        }
    }

    #[test]
    fn tags_and_enums_are_snake_case() {
        let cmd = ClientMsg::Cmd {
            action: Action::Play,
            position: 3.0,
        };
        let v: serde_json::Value = serde_json::from_str(&cmd.to_json()).unwrap();
        assert_eq!(v, json!({"t": "cmd", "action": "play", "position": 3.0}));
        assert_eq!(ClientMsg::Bye.to_json(), r#"{"t":"bye"}"#);
        assert_eq!(
            ClientMsg::Kick {
                member: MemberId(2)
            }
            .to_json(),
            r#"{"t":"kick","member":2}"#
        );
        let err = ServerMsg::Error {
            code: ErrorCode::RateLimited,
            message: "slow down".into(),
        };
        let v: serde_json::Value = serde_json::from_str(&err.to_json()).unwrap();
        assert_eq!(
            v,
            json!({"t": "error", "code": "rate_limited", "message": "slow down"})
        );
        let status = ClientMsg::parse(r#"{"t":"status","ready":"loading"}"#).unwrap();
        assert_eq!(
            status,
            ClientMsg::Status {
                ready: Ready::Loading,
                progress: None,
            }
        );
    }

    #[test]
    fn control_reads_and_writes_snake_case() {
        let msg = ClientMsg::Control {
            control: Control::Host,
        };
        let v: serde_json::Value = serde_json::from_str(&msg.to_json()).unwrap();
        assert_eq!(v, json!({"t": "control", "control": "host"}));
        assert_eq!(
            ClientMsg::parse(r#"{"t":"control","control":"everyone"}"#).unwrap(),
            ClientMsg::Control {
                control: Control::Everyone
            }
        );
        assert!(ClientMsg::parse(r#"{"t":"control","control":"nobody"}"#).is_err());
    }

    #[test]
    fn integer_positions_read_as_seconds() {
        let msg = ClientMsg::parse(r#"{"t":"cmd","action":"pause","position":90}"#).unwrap();
        assert_eq!(
            msg,
            ClientMsg::Cmd {
                action: Action::Pause,
                position: 90.0
            }
        );
    }

    #[test]
    fn unknown_tags_and_missing_fields_fail_to_parse() {
        assert!(ClientMsg::parse(r#"{"t":"dance"}"#).is_err());
        assert!(ClientMsg::parse(r#"{"t":"cmd","action":"play"}"#).is_err());
        assert!(ClientMsg::parse(r#"{"t":"cmd","action":"rewind","position":1}"#).is_err());
        assert!(ClientMsg::parse("not json").is_err());
    }

    #[test]
    fn episode_ref_leaves_out_what_it_does_not_know() {
        let e = EpisodeRef {
            anilist_id: None,
            mal_id: None,
            tvmaze_id: None,
            episode_key: "k".into(),
            number: None,
            series_title: "S".into(),
            episode_title: None,
            duration: None,
            opening_start: None,
            film: false,
        };
        let v: serde_json::Value = serde_json::to_value(&e).unwrap();
        assert_eq!(v, json!({"episode_key": "k", "series_title": "S"}));
        let back: EpisodeRef = serde_json::from_value(v).unwrap();
        assert_eq!(back, e);
    }

    #[test]
    fn a_room_without_an_episode_leaves_it_out() {
        let view = RoomView {
            code: "K7QM2X".into(),
            host: None,
            members: Vec::new(),
            episode: None,
            state: PlayState {
                playing: false,
                position: 0.0,
                rate: 1.0,
                at_ms: 0,
                rev: 0,
            },
            max: MAX_MEMBERS,
            control: Control::Everyone,
        };
        let v = serde_json::to_value(&view).unwrap();
        assert!(v.get("episode").is_none());
        assert!(v.get("control").is_none(), "everyone is the old wire form");
        assert_eq!(serde_json::from_value::<RoomView>(v).unwrap(), view);
        // A hello from before #922 reads as one that cannot take such a room
        let Ok(ClientMsg::Hello { unpicked, .. }) =
            ClientMsg::parse(r#"{"t":"hello","name":"Ann","proto":1,"client":"anibeam/2.5.0"}"#)
        else {
            panic!("hello did not read")
        };
        assert!(!unpicked);
        let film = serde_json::to_value(EpisodeRef {
            film: true,
            ..episode()
        })
        .unwrap();
        assert_eq!(film["film"], json!(true));
        assert!(
            serde_json::to_value(episode())
                .unwrap()
                .get("film")
                .is_none()
        );
    }

    #[test]
    fn server_messages_round_trip() {
        let state = PlayState {
            playing: true,
            position: 12.5,
            rate: 1.0,
            at_ms: 1_000,
            rev: 3,
        };
        let member = Member {
            id: MemberId(1),
            name: "Ann".into(),
            host: true,
            ready: Ready::Ready,
            joined_ms: 5,
            key: None,
            progress: None,
        };
        let all = [
            ServerMsg::Welcome {
                you: MemberId(1),
                rejoin_key: "r".into(),
                room: RoomView {
                    code: "K7QM2X".into(),
                    host: Some(MemberId(1)),
                    members: vec![member.clone()],
                    episode: Some(episode()),
                    state,
                    max: MAX_MEMBERS,
                    control: Control::Host,
                },
                server_ms: 9,
                seen: Some("203.0.113.7".into()),
            },
            ServerMsg::State {
                state,
                by: MemberId(2),
            },
            ServerMsg::Members {
                members: vec![member],
            },
            ServerMsg::Episode {
                episode: episode(),
                state,
                by: MemberId(1),
            },
            ServerMsg::Control {
                control: Control::Host,
                by: MemberId(1),
            },
            ServerMsg::Pong { c: 1, s: 2 },
            ServerMsg::Error {
                code: ErrorCode::Full,
                message: "full".into(),
            },
            ServerMsg::Closed {
                reason: "bye".into(),
            },
            ServerMsg::Sealed {
                from: MemberId(1),
                data: "c2VhbGVk".into(),
            },
        ];
        for msg in all {
            assert_eq!(ServerMsg::parse(&msg.to_json()).unwrap(), msg);
        }
    }

    #[test]
    fn members_with_keys_and_progress_read_and_old_ones_still_do() {
        let v = json!({"t": "members", "members": [{
            "id": 3, "name": "Cy", "host": false, "ready": "missing", "joined_ms": 1,
            "key": "a2V5", "progress": {"percent": 12.5, "eta": 40}
        }]});
        let Ok(ServerMsg::Members { members }) = serde_json::from_value(v) else {
            panic!("members did not read")
        };
        assert_eq!(members[0].key.as_deref(), Some("a2V5"));
        assert_eq!(
            members[0].progress,
            Some(Progress {
                percent: 12.5,
                eta: Some(40),
                ..Default::default()
            })
        );
        let old = json!({"t": "members", "members": [{
            "id": 3, "name": "Cy", "host": false, "ready": "missing", "joined_ms": 1
        }]});
        let Ok(ServerMsg::Members { members }) = serde_json::from_value(old) else {
            panic!("old members did not read")
        };
        assert_eq!((members[0].key.clone(), members[0].progress), (None, None));
        // What a client from before writes still reads
        assert_eq!(
            ClientMsg::parse(r#"{"t":"status","ready":"ready"}"#).unwrap(),
            ClientMsg::Status {
                ready: Ready::Ready,
                progress: None
            }
        );
        assert_eq!(
            ClientMsg::Status {
                ready: Ready::Ready,
                progress: None
            }
            .to_json(),
            r#"{"t":"status","ready":"ready"}"#
        );
    }

    #[test]
    fn progress_out_of_range_is_dropped() {
        let p = |percent, eta| {
            Progress {
                percent,
                eta,
                ..Default::default()
            }
            .clean()
        };
        assert_eq!(
            p(50.0, Some(10)),
            Some(Progress {
                percent: 50.0,
                eta: Some(10),
                ..Default::default()
            })
        );
        assert_eq!(p(101.0, None), None);
        assert_eq!(p(-1.0, None), None);
        assert_eq!(p(f64::NAN, None), None);
        assert_eq!(
            p(5.0, Some(MAX_ETA + 1)),
            Some(Progress {
                percent: 5.0,
                eta: None,
                ..Default::default()
            })
        );
    }

    #[test]
    fn a_route_speed_and_peers_round_trip_and_stay_out_when_unknown() {
        let full = Progress {
            percent: 30.0,
            eta: Some(60),
            route: Some(Route::Sources),
            speed: Some(1_048_576),
            peers: Some(7),
            seeds: Some(3),
        };
        let v = serde_json::to_value(full).unwrap();
        assert_eq!(
            v,
            json!({"percent": 30.0, "eta": 60, "route": "sources",
                   "speed": 1_048_576, "peers": 7, "seeds": 3})
        );
        assert_eq!(serde_json::from_value::<Progress>(v).unwrap(), full);
        // Without them, the wire form is the one a client from before writes
        let bare = Progress {
            percent: 30.0,
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(bare).unwrap(),
            json!({"percent": 30.0})
        );
        // Every route has its plain name
        for (route, name) in [
            (Route::Swarm, "swarm"),
            (Route::Sources, "sources"),
            (Route::Seed, "seed"),
        ] {
            assert_eq!(serde_json::to_value(route).unwrap(), json!(name));
        }
        // A route this client does not know reads as none; the status still reads
        let newer = ClientMsg::parse(
            r#"{"t":"status","ready":"missing","progress":{"percent":5,"route":"pigeon"}}"#,
        )
        .unwrap();
        let ClientMsg::Status {
            progress: Some(p), ..
        } = newer
        else {
            panic!("{newer:?}")
        };
        assert_eq!((p.percent, p.route), (5.0, None));
    }

    #[test]
    fn a_speed_or_peer_count_out_of_range_reads_as_unknown() {
        let p = Progress {
            percent: 1.0,
            speed: Some(MAX_SPEED + 1),
            peers: Some(MAX_PEERS + 1),
            seeds: Some(2),
            route: Some(Route::Swarm),
            ..Default::default()
        }
        .clean()
        .unwrap();
        assert_eq!((p.speed, p.peers, p.seeds), (None, None, None));
        assert_eq!(p.route, Some(Route::Swarm));
        // Seeds never outnumber the peers
        let p = Progress {
            percent: 1.0,
            peers: Some(2),
            seeds: Some(3),
            ..Default::default()
        }
        .clean()
        .unwrap();
        assert_eq!((p.peers, p.seeds), (Some(2), None));
    }

    #[test]
    fn fatal_errors_and_closed_end_the_connection() {
        let fatal = [ErrorCode::Full, ErrorCode::NotFound, ErrorCode::Proto];
        let kept = [
            ErrorCode::BadName,
            ErrorCode::BadMessage,
            ErrorCode::NotAllowed,
            ErrorCode::RateLimited,
        ];
        for code in fatal {
            let msg = ServerMsg::Error {
                code,
                message: String::new(),
            };
            assert!(msg.ends_connection(), "{code:?}");
        }
        for code in kept {
            let msg = ServerMsg::Error {
                code,
                message: String::new(),
            };
            assert!(!msg.ends_connection(), "{code:?}");
        }
        assert!(
            ServerMsg::Closed {
                reason: "bye".into()
            }
            .ends_connection()
        );
        assert!(!ServerMsg::Pong { c: 0, s: 0 }.ends_connection());
    }

    #[test]
    fn create_room_bodies_read_and_write() {
        let body: CreateRoom = serde_json::from_value(json!({
            "episode": {"episode_key": "k", "series_title": "S", "anilist_id": 5}
        }))
        .unwrap();
        assert_eq!(body.episode.unwrap().anilist_id, Some(5));
        let empty: CreateRoom = serde_json::from_value(json!({})).unwrap();
        assert_eq!(empty.episode, None);
        assert_eq!(serde_json::to_value(&empty).unwrap(), json!({}));
        // Anything but an episode is refused, a misspelt one included
        for bad in [
            json!({"nope": 1}),
            json!({"epsiode": {"episode_key": "k", "series_title": "S"}}),
        ] {
            assert!(serde_json::from_value::<CreateRoom>(bad).is_err());
        }
        let created = CreatedRoom {
            code: "K7QM2X".into(),
            host_key: "00".into(),
        };
        let v = serde_json::to_value(&created).unwrap();
        assert_eq!(v, json!({"code": "K7QM2X", "host_key": "00"}));
    }
}
