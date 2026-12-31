//! The watch together relay (#846) as a Cloudflare Worker on the free plan.
//!
//! The same routes as the native relay in `relay/server`:
//!
//! - `POST /rooms` with `{"episode": EpisodeRef}`, or `{}` for a room with
//!   nothing picked yet (#922), makes a room: `201` with
//!   `{"code", "host_key"}`.
//! - `GET /rooms/{code}/ws` joins one over WebSocket; `404` when it does not exist.
//! - `GET /` is the find page, where a code is typed; `/?code=...` goes to
//!   that room's page.
//! - `GET /{code}` is the join page a shared link opens.
//! - `GET /health` answers `ok`.
//!
//! Each room is one SQLite-backed Durable Object named by its code, holding one
//! [`anibeam_room::Room`]. Sockets use the WebSocket Hibernation API, so a room
//! nobody is talking in is evicted from memory and costs nothing. Eviction loses
//! memory, so everything that changed is in one of two places before an event is
//! over:
//!
//! - Storage, where every write is a row of the daily allowance.
//!   [`anibeam_room::limit::Budget`] says which change is worth a row, and when.
//! - The sockets' attachments ([`Note`]), which cost nothing and last as long as
//!   the sockets do. Each carries the whole room as it is.
//!
//! Each socket carries its [`ConnId`] as a tag. The room's timers (the 120 s
//! grace and the 10 minute empty close) run on a Durable Object alarm. Setting
//! one is a row too, so an alarm is only ever moved forward: one that fires
//! early finds nothing to do and sets the next.
//!
//! Each socket may send 20 messages a second, member or not; its counts live in
//! memory only, since an object is evicted only when its sockets are quiet. A
//! socket that has not said hello within 10 s is closed: each socket carries
//! when it opened as a second tag, every message checks it, and an alarm set for
//! those still silent after [`SILENT_MS`] sweeps the rest.
//!
//! What an address may use of the relay is in [`meter`].

mod meter;

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::IpAddr;
use std::rc::Rc;
use std::time::Duration;

use anibeam_room::limit::{self, Budget, HELLO_MS, Step, Unsaved, Verdict, Window};
use anibeam_room::proto::{CreateRoom, CreatedRoom, EpisodeRef, RoomView};
use anibeam_room::{Change, ConnId, Out, Room, code, page, stamp_seen};
use meter::{DOORS, TALK};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use worker::{
    Context, Date, Delay, DurableObject, Env, Method, Request, RequestInit, Response, Result,
    ScheduledTime, State, WebSocket, WebSocketIncomingMessage, WebSocketPair, durable_object,
    event, js_sys,
};

/// The Durable Object namespace binding in `wrangler.toml`.
const ROOMS: &str = "ROOMS";

/// The rate limit binding for room creations, per address a minute. The others
/// are in [`meter`].
const CREATE_LIMIT: &str = "CREATE_LIMIT";

/// The largest `POST /rooms` body and the largest WebSocket message.
const MAX_BODY: usize = 16 * 1024;

/// How many codes `POST /rooms` tries before giving up.
const CODE_TRIES: usize = 32;

/// The storage key the room lives under.
const KEY: &str = "room";

/// The soonest an alarm is set for, so a timer that is already due runs once.
const ALARM_MIN_MS: u64 = 1_000;

/// How long a socket may be silent before an alarm is set for its hello
/// deadline. The apps say hello as soon as they are connected.
const SILENT_MS: u64 = 1_500;

/// How many messages may still come on one socket the relay has closed.
const LATE_MESSAGES: u32 = 100;

/// Set by `smoke.sh`, which counts the rows a room writes from the log.
const COUNT_ROWS: &str = "COUNT_ROWS";

/// `WebSocket.OPEN`.
const WS_OPEN: u16 = 1;

/// The host the Worker uses for its own requests to a room object.
const INTERNAL: &str = "https://room.internal";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = crypto, js_name = getRandomValues)]
    fn get_random_values(buf: &mut [u8]);
}

fn random<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    get_random_values(&mut buf);
    buf
}

fn now_ms() -> u64 {
    Date::now().as_millis()
}

fn text(status: u16, body: &str) -> Result<Response> {
    Ok(Response::ok(body)?.with_status(status))
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();
    let method = req.method();
    if path == "/health" {
        return match method {
            Method::Get | Method::Head => Response::ok("ok"),
            _ => text(405, "method not allowed"),
        };
    }
    if path == "/rooms" {
        return match method {
            Method::Post => create(req, &env).await,
            _ => text(405, "method not allowed"),
        };
    }
    if let Some(raw) = path
        .strip_prefix("/rooms/")
        .and_then(|rest| rest.strip_suffix("/ws"))
        .filter(|raw| !raw.contains('/'))
    {
        return match method {
            Method::Get => join(req, &env, raw).await,
            _ => text(405, "method not allowed"),
        };
    }
    if path == "/" {
        return match method {
            Method::Get | Method::Head => find_page(&req),
            _ => text(405, "method not allowed"),
        };
    }
    if let Some(raw) = path.strip_prefix('/').filter(|raw| !raw.contains('/')) {
        return match method {
            Method::Get | Method::Head => join_page(req, &env, raw).await,
            _ => text(405, "method not allowed"),
        };
    }
    text(404, "not found")
}

/// The address a request came from.
fn address_of(req: &Request) -> Option<IpAddr> {
    let ip = req.headers().get("CF-Connecting-IP").ok().flatten()?;
    ip.parse().ok()
}

/// Whether an address may make one more room this minute. A missing binding or a
/// failed check lets it through.
async fn may_create(env: &Env, from: Option<IpAddr>) -> bool {
    let Ok(limiter) = env.rate_limiter(CREATE_LIMIT) else {
        return true;
    };
    let key = from.map_or("unknown".into(), |ip| limit::limit_key(ip).to_string());
    limiter.limit(key).await.map_or(true, |o| o.success)
}

/// What the Worker hands a room object to set it up.
#[derive(Serialize, Deserialize)]
struct Init {
    code: String,
    /// None for a room that has not picked an episode yet (#922).
    #[serde(default)]
    episode: Option<EpisodeRef>,
}

async fn create(mut req: Request, env: &Env) -> Result<Response> {
    let from = address_of(&req);
    if !may_create(env, from).await || !DOORS.admits(env, from).await {
        return text(429, "too many rooms, try again in a minute");
    }
    let declared = req
        .headers()
        .get("Content-Length")
        .ok()
        .flatten()
        .and_then(|len| len.parse::<usize>().ok());
    // The length is checked before the body is read.
    let Some(declared) = declared else {
        return text(411, "length required");
    };
    if declared > MAX_BODY {
        return text(413, "length limit exceeded");
    }
    let body = req.bytes().await?;
    if body.len() > MAX_BODY {
        return text(413, "length limit exceeded");
    }
    let Ok(request) = serde_json::from_slice::<CreateRoom>(&body) else {
        return text(400, "expected {} or {\"episode\": ...}");
    };
    let namespace = env.durable_object(ROOMS)?;
    for _ in 0..CODE_TRIES {
        let room_code = code::generate(random());
        let init = serde_json::to_string(&Init {
            code: room_code.clone(),
            episode: request.episode.clone(),
        })?;
        let mut options = RequestInit::new();
        options
            .with_method(Method::Post)
            .with_body(Some(JsValue::from_str(&init)));
        let internal = Request::new_with_init(&format!("{INTERNAL}/init"), &options)?;
        let stub = namespace.id_from_name(&room_code)?.get_stub()?;
        let mut answer = stub.fetch_with_request(internal).await?;
        match answer.status_code() {
            201 => {
                let created: CreatedRoom = answer.json().await?;
                return Ok(Response::from_json(&created)?.with_status(201));
            }
            // That code is taken: try another.
            409 => continue,
            status => return text(status, "the room could not be made"),
        }
    }
    text(500, "no room code")
}

async fn join(req: Request, env: &Env, raw: &str) -> Result<Response> {
    let Some(room_code) = code::normalize(raw) else {
        return text(404, "no such room");
    };
    if !DOORS.admits(env, address_of(&req)).await {
        return text(429, "too many connections");
    }
    let stub = env
        .durable_object(ROOMS)?
        .id_from_name(&room_code)?
        .get_stub()?;
    stub.fetch_with_request(req).await
}

/// The find page, or the room page a script-less form asked for.
fn find_page(req: &Request) -> Result<Response> {
    let query = req.url()?.query().map(str::to_owned);
    match page::code_from_query(query.as_deref()) {
        Ok(Some(room_code)) => {
            let mut res = Response::empty()?.with_status(303);
            res.headers_mut()
                .set("Location", &format!("/{room_code}"))?;
            Ok(res)
        }
        Ok(None) => Response::from_html(page::find_html(None)),
        Err(typed) => Ok(Response::from_html(page::find_html(Some(&typed)))?.with_status(400)),
    }
}

async fn join_page(req: Request, env: &Env, raw: &str) -> Result<Response> {
    // Only a path that reads as a code is counted, and only one within the
    // limit wakes a room object.
    let Some(room_code) = code::normalize(raw) else {
        return text(404, "not found");
    };
    if !DOORS.admits(env, address_of(&req)).await {
        return text(429, "too many pages, try again in a minute");
    }
    let stub = env
        .durable_object(ROOMS)?
        .id_from_name(&room_code)?
        .get_stub()?;
    let mut answer = stub.fetch_with_str(&format!("{INTERNAL}/view")).await?;
    let view = if answer.status_code() == 200 {
        answer.json::<RoomView>().await.ok()
    } else {
        None
    };
    let status = if view.is_some() { 200 } else { 404 };
    Ok(Response::from_html(page::join_html(&room_code, view.as_ref()))?.with_status(status))
}

/// What a room object keeps in storage.
#[derive(Serialize, Deserialize)]
struct Stored {
    room: Room,
    /// When the room's timer next has work. Only read by the version of this
    /// Worker before the budget, which a rollback would bring back.
    #[serde(default)]
    deadlines: Vec<u64>,
    /// The alarm that is set, for that version too.
    #[serde(default)]
    alarm: Option<u64>,
    /// What the room may still write.
    #[serde(default)]
    budget: Budget,
    /// Counts the stored rooms and the notes, so the latest of them is known.
    #[serde(default)]
    seq: u64,
}

/// What each socket carries of its room, for when the object wakes.
#[derive(Serialize, Deserialize)]
struct Note {
    seq: u64,
    budget: Budget,
    room: Room,
    /// What of it storage does not have.
    unsaved: Unsaved,
}

#[derive(Default)]
struct Cache {
    /// True once storage has been read since the object woke.
    loaded: bool,
    /// `None` for a code with no room.
    stored: Option<Stored>,
    /// The alarm that is set.
    alarm: Option<u64>,
    /// What storage does not have yet.
    unsaved: Unsaved,
    /// The address the most important of that came from, which pays for it.
    payer: Option<IpAddr>,
    /// Until when a message is waiting to store the room.
    waiting: Option<u64>,
    /// Each socket's message counts. Memory only: an object is evicted only
    /// once its sockets are quiet, and a fresh count then is harmless.
    windows: HashMap<ConnId, Window>,
    /// The messages that came on each socket after the relay closed it.
    late: HashMap<ConnId, u32>,
}

impl Cache {
    fn add(&mut self, change: Change, from: Option<IpAddr>) {
        if change == Change::Play || (change != Change::Nothing && change >= self.unsaved.change())
        {
            self.payer = from;
        }
        self.unsaved.add(change);
    }
}

/// One room. Its memory is a cache of what storage and the sockets hold.
#[durable_object]
pub struct RoomObject {
    relay: Rc<Relay>,
}

struct Relay {
    state: State,
    env: Env,
    cache: RefCell<Cache>,
}

impl DurableObject for RoomObject {
    fn new(state: State, env: Env) -> Self {
        Self {
            relay: Rc::new(Relay {
                state,
                env,
                cache: RefCell::new(Cache::default()),
            }),
        }
    }

    async fn fetch(&self, req: Request) -> Result<Response> {
        let path = req.path();
        match (req.method(), path.as_str()) {
            (Method::Post, "/init") => self.relay.init(req).await,
            (Method::Get, "/view") => self.relay.view().await,
            (Method::Get, p) if p.ends_with("/ws") => self.relay.open(req).await,
            _ => text(404, "not found"),
        }
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        message: WebSocketIncomingMessage,
    ) -> Result<()> {
        // Nothing is heard from a socket the relay has closed, even while its
        // connection is still ending.
        if ws.as_ref().ready_state() != WS_OPEN {
            return self.relay.hear_late(&ws).await;
        }
        // Heard before it is counted, so messages stay in order.
        self.relay.hear(&ws, message).await?;
        let from = seen_of(&self.relay.state, &ws);
        if !TALK.hears(&self.relay.env, from).await {
            let _ = ws.close(Some(1008), Some("too many messages"));
            return self.relay.closed(ws).await;
        }
        self.relay.settle().await
    }

    async fn websocket_close(
        &self,
        ws: WebSocket,
        _code: usize,
        _reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        self.relay.closed(ws).await
    }

    async fn websocket_error(&self, ws: WebSocket, _error: worker::Error) -> Result<()> {
        self.relay.closed(ws).await
    }

    async fn alarm(&self) -> Result<Response> {
        self.relay.ring().await?;
        Response::ok("")
    }
}

impl Relay {
    /// Reads the room once after the object wakes: what the sockets carry when
    /// that is later than what is stored.
    async fn load(&self) -> Result<()> {
        if self.cache.borrow().loaded {
            return Ok(());
        }
        let storage = self.state.storage();
        let raw: Option<String> = storage.get(KEY).await?;
        self.log("read room");
        let stored = match raw {
            Some(raw) => match serde_json::from_str::<Stored>(&raw) {
                Ok(stored) => Some(stored),
                Err(err) => {
                    worker::console_error!("a stored room did not read back: {err}");
                    None
                }
            },
            None => None,
        };
        let alarm = match stored {
            Some(_) => storage.get_alarm().await?,
            None => None,
        };
        {
            let mut cache = self.cache.borrow_mut();
            let cache = &mut *cache;
            if cache.loaded {
                return Ok(());
            }
            cache.loaded = true;
            cache.alarm = alarm.and_then(|at| u64::try_from(at).ok());
            let Some(mut stored) = stored else {
                return Ok(());
            };
            let sockets = self.state.get_websockets();
            let latest = sockets
                .iter()
                .filter_map(|ws| ws.deserialize_attachment::<String>().ok().flatten())
                .filter_map(|raw| serde_json::from_str::<Note>(&raw).ok())
                .max_by_key(|note| note.seq);
            if let Some(note) = latest.filter(|note| note.seq > stored.seq) {
                stored.seq = note.seq;
                stored.budget = note.budget;
                stored.room = note.room;
                cache.unsaved = note.unsaved.read_back();
            }
            let live: Vec<ConnId> = sockets.iter().filter_map(|ws| self.conn_of(ws)).collect();
            let outs = stored.room.wake(&live, now_ms());
            self.send(&stored.room, outs);
            let change = stored.room.take_change();
            cache.stored = Some(stored);
            if change == Change::Nothing {
                return Ok(());
            }
            cache.add(change, None);
        }
        self.arm().await?;
        self.carry();
        Ok(())
    }

    /// Takes one message in and sends what follows from it.
    async fn hear(&self, ws: &WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let Some(conn) = self.conn_of(ws) else {
            let _ = ws.close(Some(1011), Some("unknown socket"));
            return Ok(());
        };
        // The protocol is text only; anything else gets bad_message.
        let text = match message {
            WebSocketIncomingMessage::String(text) => text,
            WebSocketIncomingMessage::Binary(_) => String::new(),
        };
        let now = now_ms();
        let verdict = self
            .cache
            .borrow_mut()
            .windows
            .entry(conn)
            .or_insert_with(|| Window::new(now))
            .hit(now);
        if verdict != Verdict::Pass && !limit::is_bye(&text) {
            if verdict == Verdict::Refuse {
                let _ = ws.send_with_str(limit::refusal().to_json());
            }
            return Ok(());
        }
        if text.len() > MAX_BODY {
            let _ = ws.close(Some(1009), Some("message too big"));
            return Ok(());
        }
        self.load().await?;
        let mut cache = self.cache.borrow_mut();
        let Some(stored) = cache.stored.as_mut() else {
            drop(cache);
            let _ = ws.close(Some(1000), Some("closed"));
            return Ok(());
        };
        if !stored.room.is_member(conn) && hello_overdue(&self.state, ws, now) {
            drop(cache);
            refuse_late(ws);
            return Ok(());
        }
        let mut outs = stored.room.handle_text(conn, &text, now);
        let from = seen_of(&self.state, ws);
        if let Some(seen) = from {
            stamp_seen(&mut outs, conn, seen);
        }
        self.send(&stored.room, outs);
        let change = stored.room.take_change();
        cache.add(change, from);
        Ok(())
    }

    /// A message on a socket the relay has closed. Nothing of it is heard, but the
    /// connection only ends when its client ends it too. For one that sends on
    /// and on, the object restarts, which ends every connection: the others come
    /// back to their places as after a restart of the relay.
    async fn hear_late(&self, ws: &WebSocket) -> Result<()> {
        let Some(conn) = self.conn_of(ws) else {
            return Ok(());
        };
        let count = {
            let mut cache = self.cache.borrow_mut();
            let count = cache.late.entry(conn).or_default();
            *count += 1;
            *count
        };
        if count % LATE_MESSAGES != 0 {
            return Ok(());
        }
        self.load().await?;
        // What only the sockets carry would go with them
        if self.cache.borrow().unsaved.change() > Change::Seat {
            self.save().await?;
        }
        self.state.storage().sync().await?;
        self.log("restart");
        let state: &JsValue = self.state.as_raw().as_ref();
        let abort: js_sys::Function = js_sys::Reflect::get(state, &"abort".into())?.dyn_into()?;
        // It cuts off whatever runs, so it runs by itself
        let abort = abort.bind1(state, &"a closed socket kept sending".into());
        queue_microtask(abort.unchecked_ref());
        Ok(())
    }

    /// Has everything that changed stored or carried by the sockets before the
    /// event ends, so the object may leave memory after it.
    async fn settle(&self) -> Result<()> {
        loop {
            let now = now_ms();
            let step = {
                let mut cache = self.cache.borrow_mut();
                let cache = &mut *cache;
                let Some(stored) = cache.stored.as_mut() else {
                    return Ok(());
                };
                let step = cache.unsaved.step(&mut stored.budget, now);
                if let Step::Store(wait @ 1..) = step {
                    // The message that waits already stores this too.
                    if cache.waiting.is_some_and(|until| now < until) {
                        return Ok(());
                    }
                    cache.waiting = Some(now + 2 * wait);
                }
                step
            };
            match step {
                Step::Done => return Ok(()),
                Step::Carry if self.carry() => return Ok(()),
                // Only storage is left to hold it.
                Step::Carry => {
                    if self.paid().await {
                        self.save().await?;
                    }
                    return Ok(());
                }
                Step::Store(0) => {
                    if self.paid().await {
                        return self.save().await;
                    }
                    self.carry();
                    return Ok(());
                }
                Step::Store(wait) => {
                    Delay::from(Duration::from_millis(wait)).await;
                    self.cache.borrow_mut().waiting = None;
                }
            }
        }
    }

    /// Counts a row against the address that caused it. False when it has none
    /// left, unless the change cannot wait.
    async fn paid(&self) -> bool {
        let (change, payer) = {
            let cache = self.cache.borrow();
            (cache.unsaved.change(), cache.payer)
        };
        TALK.admits(&self.env, payer).await || change == Change::Always
    }

    /// Has every socket carry the room as it is. False when one could not.
    fn carry(&self) -> bool {
        let mut cache = self.cache.borrow_mut();
        let cache = &mut *cache;
        let Some(stored) = cache.stored.as_mut() else {
            return true;
        };
        stored.seq += 1;
        let note = Note {
            seq: stored.seq,
            budget: stored.budget,
            room: stored.room.clone(),
            unsaved: cache.unsaved,
        };
        let Ok(raw) = serde_json::to_string(&note) else {
            return false;
        };
        // An attachment holds 16 KiB, and a string outside Latin-1 takes two
        // bytes a character.
        let raw = ascii(&raw);
        let mut sockets = self.state.get_websockets();
        sockets.retain(|ws| ws.as_ref().ready_state() == WS_OPEN);
        let kept = if sockets.is_empty() {
            // Nobody to carry it, which a drop can do without (`Room::wake`).
            note.unsaved.change() <= Change::Seat
        } else {
            // Every socket takes it, whether or not an earlier one did.
            sockets
                .iter()
                .filter(|ws| ws.serialize_attachment(&raw).is_err())
                .count()
                == 0
        };
        if kept {
            cache.unsaved.carried();
        }
        kept
    }

    /// Writes the room to storage and sets the alarm for its next timer. A
    /// closed room is deleted instead, alarm included.
    async fn save(&self) -> Result<()> {
        let storage = self.state.storage();
        let now = now_ms();
        let alarm = self.next_alarm(now);
        let (raw, unsaved) = {
            let mut cache = self.cache.borrow_mut();
            let cache = &mut *cache;
            let unsaved = cache.unsaved;
            let Some(stored) = cache.stored.as_mut() else {
                return Ok(());
            };
            if stored.room.is_closed() {
                *cache = Cache {
                    loaded: true,
                    ..Cache::default()
                };
                (None, unsaved)
            } else {
                // Another event stored it while this one was counted.
                if unsaved.change() == Change::Nothing {
                    return Ok(());
                }
                stored.seq += 1;
                stored.budget.stored(unsaved.change(), now);
                if alarm.is_some() {
                    stored.budget.alarm();
                    cache.alarm = alarm;
                }
                stored.deadlines = stored.room.next_timer().into_iter().collect();
                stored.alarm = cache.alarm;
                let raw = serde_json::to_string(stored)?;
                cache.unsaved.stored();
                (Some(raw), unsaved)
            }
        };
        let Some(raw) = raw else {
            for ws in self.state.get_websockets() {
                let _ = ws.close(Some(1000), Some("closed"));
            }
            // Takes the alarm along.
            self.log("row delete");
            return storage.delete_all().await;
        };
        self.log("row put");
        if let Err(err) = storage.put(KEY, raw).await {
            {
                let mut cache = self.cache.borrow_mut();
                cache.unsaved.restore(unsaved);
                if alarm.is_some() {
                    cache.alarm = None;
                }
            }
            self.carry();
            return Err(err);
        }
        match alarm {
            Some(at) => self.set_alarm(at).await,
            None => Ok(()),
        }
    }

    /// When the alarm has to be set for, if not already: the room's next timer,
    /// or the time a silent socket has left to say hello.
    fn next_alarm(&self, now: u64) -> Option<u64> {
        let mut cache = self.cache.borrow_mut();
        let cache = &mut *cache;
        let stored = cache.stored.as_mut()?;
        let silent = stored.budget.has_alarm(now).then(|| {
            self.state
                .get_websockets()
                .iter()
                .filter(|ws| ws.as_ref().ready_state() == WS_OPEN)
                .filter(|ws| {
                    self.conn_of(ws)
                        .is_some_and(|conn| !stored.room.is_member(conn))
                })
                .filter_map(|ws| opened_of(&self.state, ws))
                .filter(|at| now >= at + SILENT_MS && now < at + HELLO_MS)
                .map(|at| at + HELLO_MS)
                .min()
        });
        let next = stored
            .room
            .next_timer()
            .into_iter()
            .chain(silent.flatten())
            .min()?;
        let at = next.max(now + ALARM_MIN_MS);
        cache.alarm.is_none_or(|set| set > at).then_some(at)
    }

    /// Sets the alarm for the next timer. One that is set for sooner stays.
    async fn arm(&self) -> Result<()> {
        let Some(at) = self.next_alarm(now_ms()) else {
            return Ok(());
        };
        {
            let mut cache = self.cache.borrow_mut();
            cache.alarm = Some(at);
            if let Some(stored) = cache.stored.as_mut() {
                stored.budget.alarm();
            }
            // The sockets take the budget along.
            cache.add(Change::Seat, None);
        }
        self.set_alarm(at).await
    }

    async fn set_alarm(&self, at: u64) -> Result<()> {
        self.log("row alarm");
        let date = js_sys::Date::new(&JsValue::from_f64(at as f64));
        let set = self
            .state
            .storage()
            .set_alarm(ScheduledTime::new(date))
            .await;
        if set.is_err() {
            self.cache.borrow_mut().alarm = None;
        }
        set
    }

    /// The alarm: runs the room's timers and closes the sockets that never said
    /// hello.
    async fn ring(&self) -> Result<()> {
        // The alarm just fired, so none is set now.
        self.cache.borrow_mut().alarm = None;
        self.load().await?;
        let now = now_ms();
        {
            let mut cache = self.cache.borrow_mut();
            let Some(stored) = cache.stored.as_mut() else {
                return Ok(());
            };
            let outs = stored.room.tick(now);
            self.send(&stored.room, outs);
            for ws in self.state.get_websockets() {
                let late = self
                    .conn_of(&ws)
                    .is_some_and(|conn| !stored.room.is_member(conn))
                    && hello_overdue(&self.state, &ws, now);
                if late {
                    refuse_late(&ws);
                }
            }
            let change = stored.room.take_change();
            cache.add(change, None);
        }
        self.settle().await?;
        self.arm().await?;
        self.settle().await
    }

    /// Sets the alarm for a socket that has said nothing yet.
    async fn check_silent(&self, conn: ConnId) -> Result<()> {
        self.load().await?;
        let silent = self
            .cache
            .borrow()
            .stored
            .as_ref()
            .is_some_and(|stored| !stored.room.is_member(conn));
        if silent {
            self.arm().await?;
            self.settle().await?;
        }
        Ok(())
    }

    /// Logs a row about to be written, or the room read back, for the smoke
    /// test to count.
    fn log(&self, what: &str) {
        if self.env.var(COUNT_ROWS).is_ok() {
            worker::console_log!("{what}");
        }
    }

    async fn init(&self, mut req: Request) -> Result<Response> {
        self.load().await?;
        if self.cache.borrow().stored.is_some() {
            return text(409, "taken");
        }
        let Init { code, episode } = req.json().await?;
        let now = now_ms();
        let host_key = code::key(random());
        let room = Room::new(code.clone(), host_key.clone(), episode, now, random());
        {
            let mut cache = self.cache.borrow_mut();
            cache.stored = Some(Stored {
                room,
                deadlines: Vec::new(),
                alarm: None,
                budget: Budget::default(),
                seq: 0,
            });
            cache.add(Change::People, None);
        }
        self.save().await?;
        Ok(Response::from_json(&CreatedRoom { code, host_key })?.with_status(201))
    }

    async fn view(&self) -> Result<Response> {
        self.load().await?;
        let view = self
            .cache
            .borrow()
            .stored
            .as_ref()
            .map(|stored| stored.room.view());
        match view {
            Some(view) => Response::from_json(&view),
            None => text(404, "no such room"),
        }
    }

    async fn open(self: &Rc<Self>, req: Request) -> Result<Response> {
        self.load().await?;
        if self.cache.borrow().stored.is_none() {
            return text(404, "no such room");
        }
        let upgrade = req.headers().get("Upgrade").ok().flatten();
        if !upgrade.is_some_and(|u| u.eq_ignore_ascii_case("websocket")) {
            return text(426, "expected a websocket upgrade");
        }
        let now = now_ms();
        let taken: Vec<u64> = self
            .state
            .get_websockets()
            .iter()
            .filter_map(|ws| self.conn_of(ws))
            .map(|c| c.0)
            .collect();
        // A random id needs nothing written to stay unique across evictions.
        let conn = loop {
            let id = u64::from_le_bytes(random());
            if !taken.contains(&id) {
                break id;
            }
        };
        let pair = WebSocketPair::new()?;
        let tag = tag(ConnId(conn));
        let opened = format!("{OPENED}{now}");
        // The caller's address, said back in its welcome (#1615)
        let seen = address_of(&req).map(|ip| format!("{SEEN}{ip}"));
        let mut tags = vec![tag.as_str(), opened.as_str()];
        if let Some(seen) = &seen {
            tags.push(seen.as_str());
        }
        self.state.accept_websocket_with_tags(&pair.server, &tags);
        // Opening writes nothing: the hello usually follows at once.
        let relay = Rc::clone(self);
        self.state.wait_until(async move {
            Delay::from(Duration::from_millis(SILENT_MS)).await;
            if let Err(err) = relay.check_silent(ConnId(conn)).await {
                worker::console_error!("a silent socket was not checked: {err}");
            }
        });
        Response::from_websocket(pair.client)
    }

    /// A socket closed or failed: its member keeps their place for the grace.
    async fn closed(&self, ws: WebSocket) -> Result<()> {
        // Answers the client's close frame; an error means it is already done.
        let _ = ws.close(Some(1000), Some(""));
        let Some(conn) = self.conn_of(&ws) else {
            return Ok(());
        };
        self.cache.borrow_mut().windows.remove(&conn);
        self.load().await?;
        let last = {
            let mut cache = self.cache.borrow_mut();
            let Some(stored) = cache.stored.as_mut() else {
                return Ok(());
            };
            // Tells nobody when it never said hello, said bye, or was replaced.
            let outs = stored.room.disconnect(conn, now_ms());
            self.send(&stored.room, outs);
            let change = stored.room.take_change();
            cache.add(change, None);
            // With the last socket goes what the sockets carry.
            cache.unsaved.change() > Change::Seat
                && self
                    .state
                    .get_websockets()
                    .iter()
                    .filter(|ws| ws.as_ref().ready_state() == WS_OPEN)
                    .all(|ws| self.conn_of(ws) == Some(conn))
        };
        if last {
            return self.save().await;
        }
        self.arm().await?;
        self.settle().await
    }

    fn conn_of(&self, ws: &WebSocket) -> Option<ConnId> {
        self.state
            .get_tags(ws)
            .iter()
            .find_map(|t| t.strip_prefix('c').and_then(|n| n.parse().ok()))
            .map(ConnId)
    }

    /// Sends each message to its sockets, and closes a socket after a message
    /// that ends its connection.
    fn send(&self, room: &Room, outs: Vec<Out>) {
        if outs.is_empty() {
            return;
        }
        let sockets: HashMap<ConnId, WebSocket> = self
            .state
            .get_websockets()
            .into_iter()
            .filter_map(|ws| self.conn_of(&ws).map(|c| (c, ws)))
            .collect();
        for out in outs {
            let text = out.msg.to_json();
            let ends = out.msg.ends_connection();
            for conn in room.targets(&out.to) {
                let Some(ws) = sockets.get(&conn) else {
                    continue;
                };
                let _ = ws.send_with_str(&text);
                if ends {
                    let _ = ws.close(Some(1000), Some(""));
                }
            }
        }
    }
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = queueMicrotask)]
    fn queue_microtask(callback: &js_sys::Function);
}

/// JSON text with everything outside ASCII escaped.
fn ascii(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

fn tag(conn: ConnId) -> String {
    format!("c{}", conn.0)
}

/// The prefix of the tag that says when a socket opened, in ms.
const OPENED: &str = "o";

/// The tag prefix of the address a socket came from.
const SEEN: &str = "ip";

/// The address `ws` came from, as its tag says.
fn seen_of(state: &State, ws: &WebSocket) -> Option<IpAddr> {
    state
        .get_tags(ws)
        .iter()
        .find_map(|t| t.strip_prefix(SEEN).and_then(|ip| ip.parse().ok()))
}

/// When `ws` opened, as its tag says.
fn opened_of(state: &State, ws: &WebSocket) -> Option<u64> {
    state
        .get_tags(ws)
        .iter()
        .find_map(|t| t.strip_prefix(OPENED).and_then(|n| n.parse().ok()))
}

/// Whether `ws` has been open past the hello deadline at `now`. A socket with
/// no open tag (from before the tag existed) counts as overdue.
fn hello_overdue(state: &State, ws: &WebSocket, now: u64) -> bool {
    opened_of(state, ws).is_none_or(|at| now >= at + HELLO_MS)
}

/// Tells a socket it was too slow to say hello, and closes it.
fn refuse_late(ws: &WebSocket) {
    let _ = ws.send_with_str(limit::no_hello().to_json());
    let _ = ws.close(Some(1008), Some("hello must come first"));
}
