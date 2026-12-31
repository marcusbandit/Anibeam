//! The room state machine. Pure: no clock, no sockets, no randomness of its own.
//!
//! A relay keeps one [`Room`] per code and drives it with three calls:
//! [`Room::handle`] (or [`Room::handle_text`]) for every frame a socket sends,
//! [`Room::disconnect`] when a socket closes, and [`Room::tick`] about once a
//! second for the timers. Each returns the messages to send as [`Out`]s; the
//! relay resolves an [`Out::to`] with [`Room::targets`] right away, and closes a
//! connection after sending it a message whose [`ServerMsg::ends_connection`] is
//! true. The room serializes with serde, so the Worker can store it between
//! messages.
//!
//! A message that changes nothing goes to nobody else: a status that is already
//! set is dropped, and a command, control or episode that is already so is
//! answered to its sender alone, who waits for that answer. A relay that stores
//! its rooms asks [`Room::take_change`] what is worth storing, calls
//! [`Room::wake`] on a room it reads back, and asks [`Room::next_timer`] when to
//! call [`Room::tick`] next.

use serde::{Deserialize, Serialize};

use crate::code::hex;
use crate::limit::{self, Verdict, Window};
use crate::proto::{
    Action, ClientMsg, Control, EpisodeRef, ErrorCode, HOST_CONTROLS, MAX_KEY, MAX_MEMBERS,
    MAX_POSITION, MAX_SEALED, Member, MemberId, PROTO, PlayState, Progress, Ready, RoomView,
    SEAL_NOBODY, ServerMsg,
};
use crate::siphash::siphash24;

/// How long a dropped member keeps their place (and the host their role), in ms.
pub const GRACE_MS: u64 = 120_000;

/// How long a room with nobody in it lives, in ms.
pub const EMPTY_MS: u64 = 600_000;

pub use crate::limit::RATE_PER_SEC;

/// The longest name, in characters.
pub const NAME_MAX: usize = 32;

/// The reason in [`ServerMsg::Closed`] after a `bye`.
pub const CLOSED_BYE: &str = "bye";

/// The reason in [`ServerMsg::Closed`] when the same member connected again.
pub const CLOSED_REPLACED: &str = "replaced";

/// The reason in [`ServerMsg::Closed`] when the host removed the member, and
/// for every hello the room refuses after that (#1627).
pub const CLOSED_KICKED: &str = "kicked";

/// The most removals a room remembers. The oldest go first past it; each one
/// took a place a joiner had to fill, so a room seldom comes near it.
pub const MAX_KICKED: usize = 64;

/// How near a command's position has to be to where the room already is to
/// change nothing, in seconds. Shorter than one frame, so a step of one frame
/// is always a change.
const SAME_PLACE: f64 = 0.005;

/// What changed since a relay last asked, the least important first.
/// [`crate::limit::Budget`] says how soon each is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Change {
    /// Nothing a restart would lose.
    #[default]
    Nothing,
    /// A member dropped, or came back to their place. [`Room::wake`] finds this
    /// out again after a restart.
    Seat,
    /// A member's status, which their app sends again as it moves on.
    Status,
    /// The play state, the episode, or who controls it.
    Play,
    /// Someone new joined, someone left for good, or the host role moved.
    People,
    /// The host removed someone, or the room closed.
    Always,
}

/// The transport's handle for one connection (a socket). The protocol never
/// shows it; members are named by [`MemberId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ConnId(pub u64);

/// Who an [`Out`] goes to. `All` and `AllBut` mean the members connected now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    One(ConnId),
    All,
    AllBut(ConnId),
}

/// One message to send.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub to: To,
    pub msg: ServerMsg,
}

/// Writes the address the relay saw connection `conn` come from into the
/// welcome among `outs` that goes to it (#1615). The room itself never knows
/// addresses; each relay stamps its own welcomes.
pub fn stamp_seen(outs: &mut [Out], conn: ConnId, seen: std::net::IpAddr) {
    for out in outs.iter_mut() {
        if let (To::One(to), ServerMsg::Welcome { seen: slot, .. }) = (&out.to, &mut out.msg)
            && *to == conn
        {
            *slot = Some(seen.to_string());
        }
    }
}

/// One member's place in the room. Kept through a dropped socket for
/// [`GRACE_MS`] so a rejoin gets the same id back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Slot {
    id: MemberId,
    name: String,
    ready: Ready,
    joined_ms: u64,
    conn: Option<ConnId>,
    left_ms: Option<u64>,
    rejoin_key: String,
    /// The member's rate window, kept as its two numbers so the stored
    /// layout stays the room's own.
    window_ms: u64,
    window_count: u32,
    /// The public key the member's hello carried. A room stored before keys
    /// reads with none.
    #[serde(default)]
    key: Option<String>,
    /// How far the member's download of the episode is, while it runs.
    #[serde(default)]
    progress: Option<Progress>,
}

/// A watch together room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    code: String,
    host_key: String,
    /// Keys the rejoin keys; never leaves the relay.
    secret: [u8; 16],
    keys_made: u64,
    /// None until the host picks something (#922). A room stored before reads
    /// with its episode.
    #[serde(default)]
    episode: Option<EpisodeRef>,
    state: PlayState,
    max: u32,
    /// Members in the order they first joined.
    slots: Vec<Slot>,
    next_id: u32,
    host: Option<MemberId>,
    /// When the host role passes to the longest present member, while nobody
    /// connected holds it.
    handover_ms: Option<u64>,
    /// Since when nobody is connected.
    empty_ms: Option<u64>,
    closed: bool,
    /// Who controls play, pause and seek (#1639). A room stored before reads
    /// as everyone.
    #[serde(default)]
    control: Control,
    /// The rejoin keys of the members the host removed, and the connections
    /// they were on (#1627): a hello with either is refused for the rest of
    /// the room. A room stored before reads with none.
    #[serde(default)]
    kicked_keys: Vec<String>,
    #[serde(default)]
    kicked_conns: Vec<ConnId>,
    /// What changed since [`Room::take_change`]. Never stored.
    #[serde(skip)]
    change: Change,
}

impl Room {
    /// A new room, paused at 0 on `episode`, or on nothing yet when it is None.
    /// Whoever says hello with `host_key` becomes the host. `secret` is 16
    /// random bytes the room makes rejoin keys from; the caller supplies them
    /// because this crate has no randomness.
    pub fn new(
        code: impl Into<String>,
        host_key: impl Into<String>,
        episode: Option<EpisodeRef>,
        now_ms: u64,
        secret: [u8; 16],
    ) -> Room {
        Room {
            code: code.into(),
            host_key: host_key.into(),
            secret,
            keys_made: 0,
            episode,
            state: paused(now_ms, 0),
            max: MAX_MEMBERS,
            slots: Vec::new(),
            next_id: 1,
            host: None,
            handover_ms: Some(now_ms + GRACE_MS),
            empty_ms: Some(now_ms),
            closed: false,
            control: Control::Everyone,
            kicked_keys: Vec::new(),
            kicked_conns: Vec::new(),
            change: Change::Nothing,
        }
    }

    /// What changed since the last call, by how soon it has to be stored.
    pub fn take_change(&mut self) -> Change {
        std::mem::take(&mut self.change)
    }

    fn changed(&mut self, change: Change) {
        self.change = self.change.max(change);
    }

    /// When [`Room::tick`] next has something to do that others notice: the host
    /// role passing on, or the empty room closing. `None` while nothing waits.
    pub fn next_timer(&self) -> Option<u64> {
        if self.closed {
            None
        } else if self.connected() == 0 {
            self.empty_ms.map(|t| t + EMPTY_MS)
        } else if self.host().is_none() {
            Some(self.handover_ms.unwrap_or(0))
        } else {
            None
        }
    }

    /// Puts a room read back from storage or a socket in step with the sockets
    /// there are: a member whose connection is not among `live` dropped now.
    /// When the room remembers people and none of them is left, the relay itself
    /// restarted, and everyone who had a place, the host too, gets the whole
    /// grace to come back.
    pub fn wake(&mut self, live: &[ConnId], now_ms: u64) -> Vec<Out> {
        let gone: Vec<ConnId> = self.conns().filter(|c| !live.contains(c)).collect();
        let mut outs = Vec::new();
        for conn in gone {
            outs = self.disconnect(conn, now_ms);
        }
        if !outs.is_empty() && self.connected() == 0 {
            for slot in &mut self.slots {
                slot.left_ms = Some(now_ms);
            }
            self.handover_ms = Some(now_ms + GRACE_MS);
        }
        outs
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// What the room watches, once the host has picked it.
    pub fn episode(&self) -> Option<&EpisodeRef> {
        self.episode.as_ref()
    }

    pub fn state(&self) -> PlayState {
        self.state
    }

    /// Who controls play, pause and seek.
    pub fn control(&self) -> Control {
        self.control
    }

    /// The host, while they are connected.
    pub fn host(&self) -> Option<MemberId> {
        self.host.filter(|h| self.is_connected(*h))
    }

    /// Whether `conn` has said hello and is connected now: false again once
    /// it says bye, drops, or a rejoin moves its place to another socket.
    /// The same answer as `targets(&To::All).contains(&conn)`, without the `Vec`.
    pub fn is_member(&self, conn: ConnId) -> bool {
        self.slot_of(conn).is_some()
    }

    /// How many members are connected now, the length of
    /// `targets(&To::All)` without collecting it.
    pub fn connected(&self) -> usize {
        self.conns().count()
    }

    /// The members connected now, in the order they first joined.
    pub fn members(&self) -> Vec<Member> {
        self.present()
            .map(|s| Member {
                id: s.id,
                name: s.name.clone(),
                host: self.host == Some(s.id),
                ready: s.ready,
                joined_ms: s.joined_ms,
                key: s.key.clone(),
                progress: s.progress,
            })
            .collect()
    }

    /// The whole room, as a joiner sees it.
    pub fn view(&self) -> RoomView {
        RoomView {
            code: self.code.clone(),
            host: self.host(),
            members: self.members(),
            episode: self.episode.clone(),
            state: self.state,
            max: self.max,
            control: self.control,
        }
    }

    /// True once the room has been empty for [`EMPTY_MS`]; the relay drops it.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The connections an [`Out`] goes to, as the room stands now. `One` is
    /// always its connection, member or not.
    pub fn targets(&self, to: &To) -> Vec<ConnId> {
        match *to {
            To::One(conn) => vec![conn],
            To::All => self.conns().collect(),
            To::AllBut(but) => self.conns().filter(|c| *c != but).collect(),
        }
    }

    /// A text frame from `conn`. Text that is not a client message gets
    /// `bad_message` and the connection stays open.
    pub fn handle_text(&mut self, conn: ConnId, text: &str, now_ms: u64) -> Vec<Out> {
        match ClientMsg::parse(text) {
            Ok(msg) => self.handle(conn, msg, now_ms),
            Err(err) => {
                if let Some(i) = self.slot_of(conn)
                    && let Some(outs) = self.over_limit(i, conn, now_ms)
                {
                    return outs;
                }
                vec![error(conn, ErrorCode::BadMessage, err.to_string())]
            }
        }
    }

    /// A message from `conn`.
    pub fn handle(&mut self, conn: ConnId, msg: ClientMsg, now_ms: u64) -> Vec<Out> {
        if self.closed {
            return vec![error(conn, ErrorCode::NotFound, "the room has closed")];
        }
        let Some(i) = self.slot_of(conn) else {
            return self.hello(conn, msg, now_ms);
        };
        // Leaving is never dropped: a lost bye would hold the seat, and the
        // host role, for the whole grace.
        if !matches!(msg, ClientMsg::Bye)
            && let Some(outs) = self.over_limit(i, conn, now_ms)
        {
            return outs;
        }
        let id = self.slots[i].id;
        match msg {
            ClientMsg::Hello { .. } => {
                vec![error(conn, ErrorCode::BadMessage, "hello was already sent")]
            }
            ClientMsg::Ping { c } => vec![one(conn, ServerMsg::Pong { c, s: now_ms })],
            ClientMsg::Cmd { action, position } => {
                if !position.is_finite() || !(0.0..=MAX_POSITION).contains(&position) {
                    return vec![error(
                        conn,
                        ErrorCode::BadMessage,
                        "the position must be from 0 to 86400 seconds",
                    )];
                }
                if self.control == Control::Host && self.host != Some(id) {
                    return vec![error(conn, ErrorCode::NotAllowed, HOST_CONTROLS)];
                }
                let playing = match action {
                    Action::Play => true,
                    Action::Pause => false,
                    Action::Seek => self.state.playing,
                };
                if playing == self.state.playing
                    && (position - self.position(now_ms)).abs() < SAME_PLACE
                {
                    return vec![one(
                        conn,
                        ServerMsg::State {
                            state: self.state,
                            by: id,
                        },
                    )];
                }
                self.changed(Change::Play);
                self.state.playing = playing;
                self.state.position = position;
                self.state.at_ms = now_ms;
                self.state.rev += 1;
                vec![all(ServerMsg::State {
                    state: self.state,
                    by: id,
                })]
            }
            ClientMsg::Episode { episode } => {
                if self.host != Some(id) {
                    return vec![error(
                        conn,
                        ErrorCode::NotAllowed,
                        "only the host changes the episode",
                    )];
                }
                let at_start = !self.state.playing
                    && self.state.position == 0.0
                    && self
                        .slots
                        .iter()
                        .all(|s| s.ready == Ready::Loading && s.progress.is_none());
                if at_start && self.episode.as_ref() == Some(&episode) {
                    return vec![one(
                        conn,
                        ServerMsg::Episode {
                            episode,
                            state: self.state,
                            by: id,
                        },
                    )];
                }
                self.changed(Change::Play);
                self.episode = Some(episode.clone());
                self.state = paused(now_ms, self.state.rev + 1);
                for slot in &mut self.slots {
                    slot.ready = Ready::Loading;
                    slot.progress = None;
                }
                vec![
                    all(ServerMsg::Episode {
                        episode,
                        state: self.state,
                        by: id,
                    }),
                    all(self.members_msg()),
                ]
            }
            ClientMsg::Control { control } => {
                if self.host != Some(id) {
                    return vec![error(
                        conn,
                        ErrorCode::NotAllowed,
                        "only the host chooses who controls playback",
                    )];
                }
                let msg = ServerMsg::Control { control, by: id };
                if self.control == control {
                    return vec![one(conn, msg)];
                }
                self.changed(Change::Play);
                self.control = control;
                vec![all(msg)]
            }
            ClientMsg::Status { ready, progress } => {
                // Only someone without the episode is fetching it
                let progress = progress
                    .filter(|_| ready != Ready::Ready)
                    .and_then(Progress::clean);
                let slot = &mut self.slots[i];
                if slot.ready == ready && slot.progress == progress {
                    return Vec::new();
                }
                slot.ready = ready;
                slot.progress = progress;
                self.changed(Change::Status);
                vec![all(self.members_msg())]
            }
            ClientMsg::Bye => self.bye(i, conn, now_ms),
            ClientMsg::Seal { to, data } => self.seal(id, conn, to, data),
            ClientMsg::Kick { member } => self.kick(id, conn, member, now_ms),
        }
    }

    /// `conn` closed. Its member keeps their place for [`GRACE_MS`]; everyone
    /// else gets the new member list.
    pub fn disconnect(&mut self, conn: ConnId, now_ms: u64) -> Vec<Out> {
        let Some(i) = self.slot_of(conn) else {
            return Vec::new();
        };
        let slot = &mut self.slots[i];
        slot.conn = None;
        slot.left_ms = Some(now_ms);
        if self.host == Some(slot.id) {
            self.handover_ms = Some(now_ms + GRACE_MS);
        }
        self.note_if_empty(now_ms);
        self.changed(Change::Seat);
        vec![all(self.members_msg())]
    }

    /// The timers: members gone for [`GRACE_MS`] are dropped, the host role
    /// moves on when its holder has been gone that long, and a room empty for
    /// [`EMPTY_MS`] closes.
    pub fn tick(&mut self, now_ms: u64) -> Vec<Out> {
        if self.closed {
            return Vec::new();
        }
        self.prune(now_ms);
        let mut outs = Vec::new();
        if self.hand_over_if_due(now_ms) {
            outs.push(all(self.members_msg()));
        }
        if self.connected() == 0 && self.empty_ms.is_some_and(|t| now_ms >= t + EMPTY_MS) {
            self.closed = true;
            self.changed(Change::Always);
        }
        outs
    }

    /// The first message from `conn`, which has to be a hello.
    fn hello(&mut self, conn: ConnId, msg: ClientMsg, now_ms: u64) -> Vec<Out> {
        let ClientMsg::Hello {
            name,
            proto,
            host_key,
            client: _,
            rejoin_key,
            key,
            unpicked,
        } = msg
        else {
            return vec![error(conn, ErrorCode::Proto, "hello must come first")];
        };
        // Someone the host removed stays out: their rejoin key, and any new
        // hello on the connection they were on
        let removed = self.kicked_conns.contains(&conn)
            || rejoin_key
                .as_deref()
                .is_some_and(|key| self.kicked_keys.iter().any(|k| same(k, key)));
        if removed {
            return vec![kicked(conn)];
        }
        if proto != PROTO {
            return vec![error(
                conn,
                ErrorCode::Proto,
                format!("this relay speaks protocol {PROTO}"),
            )];
        }
        // A client from before #922 cannot read a welcome without an episode
        if self.episode.is_none() && !unpicked {
            return vec![error(
                conn,
                ErrorCode::Proto,
                "this room has not picked an episode yet; update the app to join it",
            )];
        }
        let Some(name) = clean_name(&name) else {
            return vec![error(
                conn,
                ErrorCode::BadName,
                format!("a name is 1 to {NAME_MAX} characters"),
            )];
        };
        self.prune(now_ms);
        let mut outs = Vec::new();
        let rejoined = rejoin_key
            .as_deref()
            .and_then(|key| self.slots.iter().position(|s| same(&s.rejoin_key, key)));
        let i = match rejoined {
            Some(i) => {
                let slot = &mut self.slots[i];
                if let Some(old) = slot.conn.replace(conn)
                    && old != conn
                {
                    outs.push(one(
                        old,
                        ServerMsg::Closed {
                            reason: CLOSED_REPLACED.into(),
                        },
                    ));
                }
                slot.left_ms = None;
                slot.name = name;
                slot.key = clean_key(key);
                slot.window_ms = now_ms;
                slot.window_count = 0;
                self.changed(Change::Seat);
                i
            }
            None => {
                // Only the people connected count toward `max`, as the view
                // shows only them. A member in their grace comes back with the
                // rejoin key above even when that takes the room past `max`:
                // their place was kept. Twice `max` places in all bounds the
                // room however its members come and go.
                if self.connected() >= self.max as usize
                    || self.slots.len() >= 2 * self.max as usize
                {
                    return vec![error(conn, ErrorCode::Full, "the room is full")];
                }
                self.changed(Change::People);
                let id = MemberId(self.next_id);
                self.next_id += 1;
                let rejoin_key = self.make_key();
                self.slots.push(Slot {
                    id,
                    name,
                    ready: Ready::Loading,
                    joined_ms: now_ms,
                    conn: Some(conn),
                    left_ms: None,
                    rejoin_key,
                    window_ms: now_ms,
                    window_count: 0,
                    key: clean_key(key),
                    progress: None,
                });
                self.slots.len() - 1
            }
        };
        let id = self.slots[i].id;
        if host_key.is_some_and(|k| same(&self.host_key, &k)) && self.host != Some(id) {
            self.host = Some(id);
            self.changed(Change::People);
        }
        if self.host == Some(id) {
            self.handover_ms = None;
        }
        // A stored room that says it is empty would close on its timer
        if self.empty_ms.take().is_some() {
            self.changed(Change::People);
        }
        self.hand_over_if_due(now_ms);
        outs.push(one(
            conn,
            ServerMsg::Welcome {
                you: id,
                rejoin_key: self.slots[i].rejoin_key.clone(),
                room: self.view(),
                server_ms: now_ms,
                seen: None,
            },
        ));
        outs.push(Out {
            to: To::AllBut(conn),
            msg: self.members_msg(),
        });
        outs
    }

    /// Passes a sealed payload from member `from` to member `to`, unread. Too
    /// large, or for nobody connected but the sender, it goes nowhere and the
    /// sender hears why; neither closes the connection.
    fn seal(&mut self, from: MemberId, conn: ConnId, to: MemberId, data: String) -> Vec<Out> {
        if data.len() > MAX_SEALED {
            return vec![error(
                conn,
                ErrorCode::BadMessage,
                format!("a sealed payload is at most {MAX_SEALED} characters"),
            )];
        }
        let target = self
            .present()
            .find(|s| s.id == to && s.id != from)
            .and_then(|s| s.conn);
        match target {
            Some(target) => vec![one(target, ServerMsg::Sealed { from, data })],
            None => vec![error(conn, ErrorCode::NotAllowed, SEAL_NOBODY)],
        }
    }

    /// The host removes `member` for the rest of the room (#1627). Anyone else,
    /// the host themselves, or an id nobody in the room has is refused and
    /// changes nothing. A member in their grace can be removed too: their place
    /// goes, and their rejoin key with it.
    fn kick(&mut self, from: MemberId, conn: ConnId, member: MemberId, now_ms: u64) -> Vec<Out> {
        if self.host != Some(from) {
            return vec![error(
                conn,
                ErrorCode::NotAllowed,
                "only the host removes a member",
            )];
        }
        if member == from {
            return vec![error(
                conn,
                ErrorCode::NotAllowed,
                "the host cannot remove themselves; leave instead",
            )];
        }
        let Some(j) = self.slots.iter().position(|s| s.id == member) else {
            return vec![error(
                conn,
                ErrorCode::NotAllowed,
                "nobody in the room has that id",
            )];
        };
        self.changed(Change::Always);
        let slot = self.slots.remove(j);
        remember(&mut self.kicked_keys, slot.rejoin_key);
        let mut outs = Vec::new();
        if let Some(gone) = slot.conn {
            remember(&mut self.kicked_conns, gone);
            outs.push(kicked(gone));
        }
        self.note_if_empty(now_ms);
        outs.push(all(self.members_msg()));
        outs
    }

    fn bye(&mut self, i: usize, conn: ConnId, now_ms: u64) -> Vec<Out> {
        self.changed(Change::People);
        let slot = self.slots.remove(i);
        if self.host == Some(slot.id) {
            self.host = None;
            self.handover_ms = Some(now_ms);
            self.hand_over_if_due(now_ms);
        }
        self.note_if_empty(now_ms);
        vec![
            one(
                conn,
                ServerMsg::Closed {
                    reason: CLOSED_BYE.into(),
                },
            ),
            all(self.members_msg()),
        ]
    }

    /// Gives the host role to the longest present connected member when nobody
    /// connected holds it and the handover is due. True when it moved.
    fn hand_over_if_due(&mut self, now_ms: u64) -> bool {
        if self.host.is_some_and(|h| self.is_connected(h)) {
            return false;
        }
        if self.handover_ms.is_some_and(|t| now_ms < t) {
            return false;
        }
        let Some(next) = self
            .present()
            .min_by_key(|s| (s.joined_ms, s.id))
            .map(|s| s.id)
        else {
            return false;
        };
        self.host = Some(next);
        self.handover_ms = None;
        self.changed(Change::People);
        true
    }

    /// Counts a message against the member's rate. `None` lets it through;
    /// otherwise the message is dropped and these go out instead (one
    /// `rate_limited` per second at most).
    fn over_limit(&mut self, i: usize, conn: ConnId, now_ms: u64) -> Option<Vec<Out>> {
        let slot = &mut self.slots[i];
        let mut window = Window::from_parts(slot.window_ms, slot.window_count);
        let verdict = window.hit(now_ms);
        (slot.window_ms, slot.window_count) = window.parts();
        match verdict {
            Verdict::Pass => None,
            Verdict::Refuse => Some(vec![one(conn, limit::refusal())]),
            Verdict::Drop => Some(Vec::new()),
        }
    }

    fn make_key(&mut self) -> String {
        let n = self.keys_made;
        self.keys_made += 1;
        let mut out = [0u8; 16];
        for half in 0..2u8 {
            let mut msg = [0u8; 9];
            msg[..8].copy_from_slice(&n.to_le_bytes());
            msg[8] = half;
            let h = siphash24(self.secret, &msg).to_le_bytes();
            out[usize::from(half) * 8..usize::from(half) * 8 + 8].copy_from_slice(&h);
        }
        hex(&out)
    }

    /// Drops members gone for [`GRACE_MS`], and the host role with them.
    fn prune(&mut self, now_ms: u64) {
        self.slots
            .retain(|s| s.left_ms.is_none_or(|t| now_ms < t + GRACE_MS));
        if let Some(h) = self.host
            && !self.slots.iter().any(|s| s.id == h)
        {
            self.host = None;
        }
    }

    fn note_if_empty(&mut self, now_ms: u64) {
        if self.connected() == 0 {
            self.empty_ms = Some(now_ms);
        }
    }

    /// Where the room is at `now_ms`, on its own timeline.
    fn position(&self, now_ms: u64) -> f64 {
        let s = &self.state;
        if s.playing {
            s.position + now_ms.saturating_sub(s.at_ms) as f64 / 1000.0 * s.rate
        } else {
            s.position
        }
    }

    fn members_msg(&self) -> ServerMsg {
        ServerMsg::Members {
            members: self.members(),
        }
    }

    fn slot_of(&self, conn: ConnId) -> Option<usize> {
        self.slots.iter().position(|s| s.conn == Some(conn))
    }

    /// The slots with a socket, the one place that decides who is present.
    fn present(&self) -> impl Iterator<Item = &Slot> {
        self.slots.iter().filter(|s| s.conn.is_some())
    }

    /// The sockets of the members present.
    fn conns(&self) -> impl Iterator<Item = ConnId> {
        self.slots.iter().filter_map(|s| s.conn)
    }

    fn is_connected(&self, id: MemberId) -> bool {
        self.present().any(|s| s.id == id)
    }
}

/// A name trimmed, or `None` when it is empty, too long or has a control
/// character in it. The core checks a name with this before it says hello.
pub fn clean_name(name: &str) -> Option<String> {
    let name = name.trim();
    let len = name.chars().count();
    if len == 0 || len > NAME_MAX || name.chars().any(char::is_control) {
        return None;
    }
    Some(name.to_owned())
}

/// A public key as the room keeps it: base64 characters, at most [`MAX_KEY`].
/// Anything else is no key, so a bad one cannot reach the other members.
fn clean_key(key: Option<String>) -> Option<String> {
    key.filter(|k| {
        !k.is_empty()
            && k.len() <= MAX_KEY
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
    })
}

/// What a removed member hears, on the connection they were on or any hello
/// after (#1627). It ends the connection.
fn kicked(conn: ConnId) -> Out {
    one(
        conn,
        ServerMsg::Closed {
            reason: CLOSED_KICKED.into(),
        },
    )
}

/// Adds `item` to a removal list, dropping the oldest past [`MAX_KICKED`].
fn remember<T>(list: &mut Vec<T>, item: T) {
    list.push(item);
    if list.len() > MAX_KICKED {
        list.remove(0);
    }
}

/// Compares two keys without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The room paused at 0, as a new room or a new episode starts.
fn paused(at_ms: u64, rev: u64) -> PlayState {
    PlayState {
        playing: false,
        position: 0.0,
        rate: 1.0,
        at_ms,
        rev,
    }
}

fn one(conn: ConnId, msg: ServerMsg) -> Out {
    Out {
        to: To::One(conn),
        msg,
    }
}

fn all(msg: ServerMsg) -> Out {
    Out { to: To::All, msg }
}

fn error(conn: ConnId, code: ErrorCode, message: impl Into<String>) -> Out {
    one(
        conn,
        ServerMsg::Error {
            code,
            message: message.into(),
        },
    )
}

#[cfg(test)]
mod tests;
