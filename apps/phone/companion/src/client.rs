//! HTTP to the host and to AniList.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anibeam_host_api::proof::{self, DeviceKey};
use anibeam_host_api::tls::{Failure, Pin};
use anibeam_host_api::tunnel::Tunnel;

use crate::address::HostAddress;
use crate::api::{self, Hello, Snapshot};

/// A poster bigger than this is not a poster.
const POSTER_LIMIT: u64 = 8 * 1024 * 1024;
/// A snapshot of a few thousand episodes is a few MB of JSON; leave room.
const SNAPSHOT_LIMIT: u64 = 64 * 1024 * 1024;

/// How long a host gets to take a connection, over all its addresses: a tailnet host that is
/// off answers nothing at all, so this decides how long "offline" takes to show.
const CONNECT: Duration = Duration::from_secs(4);

/// One agent for the life of the app, so connections and TLS sessions are reused.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT))
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .user_agent(concat!("Anibeam-Android/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// How long a Trust waits on the computer before its connection counts as dead: past the
/// pairing's own end, so the computer always answers first while it can, and short enough
/// that the computer still knows how the pairing ended when it is asked again.
pub const PAIR_ANSWER_WAITS: Duration = Duration::from_secs(150);
const _: () = assert!(
    PAIR_ANSWER_WAITS.as_secs() > api::PAIR_LASTS_SECS
        && PAIR_ANSWER_WAITS.as_secs() * 2 <= api::PAIR_KEPT_SECS
);

#[derive(Debug, Clone, PartialEq)]
pub enum HostError {
    /// Nothing answered: off, asleep, not sharing, or the tailnet is down.
    Unreachable(String),
    /// Something answered, but it is not Anibeam. Holds the whole sentence, worded in the
    /// language the app spoke when it happened.
    NotAnibeam(String),
    /// An Anibeam that speaks a newer API than this app reads.
    TooNew(u32),
    /// Anibeam answered with an error or something unreadable.
    Bad(String),
    /// The pairing asked about is not under way there: it ended, or never was.
    Gone(String),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Unreachable(why)
            | HostError::NotAnibeam(why)
            | HostError::Bad(why)
            | HostError::Gone(why) => f.write_str(why),
            HostError::TooNew(api) => f.write_str(&tr!(
                "client-too-new",
                host_api = *api,
                app_api = api::API_VERSION
            )),
        }
    }
}

/// Plain words for a failed request.
pub(crate) fn describe(error: &ureq::Error, host: &str) -> String {
    match error {
        ureq::Error::HostNotFound => tr!("client-not-found", host = host),
        ureq::Error::Timeout(_) => tr!("client-timeout", host = host),
        ureq::Error::ConnectionFailed => tr!("client-connect-failed", host = host),
        ureq::Error::Io(io) => match io.kind() {
            std::io::ErrorKind::ConnectionRefused => tr!("client-refused", host = host),
            std::io::ErrorKind::TimedOut => tr!("client-timeout", host = host),
            std::io::ErrorKind::NetworkUnreachable | std::io::ErrorKind::HostUnreachable => {
                tr!("client-no-route", host = host)
            }
            // What connect() says on Android for an address it will not even try.
            std::io::ErrorKind::InvalidInput => tr!("client-invalid-input", host = host),
            _ => tr!("client-unreachable", host = host, why = io.to_string()),
        },
        other => tr!("client-unreachable", host = host, why = other.to_string()),
    }
}

/// The phone's key, set once at start ([`use_device_key`]), that every client signs with.
static DEVICE: OnceLock<Arc<DeviceKey>> = OnceLock::new();

/// Signs every request to a host that reads proofs with `key` from now on (#555).
pub fn use_device_key(key: DeviceKey) {
    let _ = DEVICE.set(Arc::new(key));
}

/// Each host's key and how far its clock is ahead of the phone's, by base URL, once its
/// hello said it reads proofs. Shared, so a client made for one fetch signs too.
static HOSTS: OnceLock<Mutex<HashMap<String, (String, i64)>>> = OnceLock::new();

fn hosts() -> std::sync::MutexGuard<'static, HashMap<String, (String, i64)>> {
    HOSTS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The hosts whose last hello said the file routes need a ticket (#558), by base URL:
/// the phone is off their tailnet, on the home network.
static TICKETED: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();

fn ticketed() -> std::sync::MutexGuard<'static, std::collections::HashSet<String>> {
    TICKETED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The key each paired host showed when it paired, by base URL (#557). A hello from that
/// address with another key is someone else's computer, so the phone stops there.
static PINNED: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn pinned() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
    PINNED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The key of every computer this phone paired with, whatever address it has now. An
/// address changed or forgotten leaves its key here, so the same computer at another
/// address is still the one this phone paired with, and nobody else is (#1811). Kept on
/// disk by `Store::keep_paired_key`.
static PAIRED: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();

fn paired() -> std::sync::MutexGuard<'static, std::collections::HashSet<String>> {
    PAIRED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Remembers that the computer at `address` paired with key `host_key`, or forgets which
/// key that address takes. The key itself stays paired either way ([`remember_paired`]).
pub fn pin_host_key(address: &HostAddress, host_key: Option<&str>) {
    let base = address.base_url();
    match host_key.filter(|k| !k.is_empty()) {
        Some(k) => {
            remember_paired(k);
            pinned().insert(base, k.to_ascii_lowercase())
        }
        None => pinned().remove(&base),
    };
}

/// Counts the computer whose key is `key` as one this phone paired with, at any address.
pub fn remember_paired(key: &str) {
    if !key.is_empty() {
        paired().insert(key.to_ascii_lowercase());
    }
}

/// Whether this phone paired with the computer whose key is `key`, at any address.
fn paired_with(key: &str) -> bool {
    paired().contains(&key.to_ascii_lowercase())
}

/// Forgets `key` for this run only, as an app restart does before the store is read.
#[cfg(test)]
pub(crate) fn forget_paired_for_test(key: &str) {
    paired().remove(&key.to_ascii_lowercase());
    pinned().retain(|_, k| !k.eq_ignore_ascii_case(key));
}

/// The address an Android emulator reaches the machine it runs on at. The emulator's own
/// build (the `emulator` feature, never a phone's) reaches it in plain HTTP, as this
/// device's own loopback, so a host bound to every address answers it as before.
#[cfg(feature = "emulator")]
fn emulator_host(ip: IpAddr) -> bool {
    ip.to_canonical() == IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 2, 2))
}

#[cfg(not(feature = "emulator"))]
fn emulator_host(_: IpAddr) -> bool {
    false
}

/// A pairing under way (#557): the code to show, and what the answer needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    /// The six digits the computer shows too.
    pub code: String,
    /// The computer's key, kept once both sides trusted.
    pub host_key: String,
    /// The computer's name, from its hello.
    pub host: String,
    /// How long the computer still waited for both answers when the code came.
    pub lasts: Duration,
    host_nonce: String,
    /// How far the computer's clock is ahead of this phone's, from its hello.
    ahead: i64,
}

impl Pairing {
    /// The code as people read it: "123 456".
    pub fn shown(&self) -> String {
        if self.code.len() == 6 {
            format!("{} {}", &self.code[..3], &self.code[3..])
        } else {
            self.code.clone()
        }
    }
}

/// The address each host last answered at, by base URL, unless that is this device's own.
/// Every later request goes there, so a ticket is asked for where the player will play, and
/// each names it to the host, on the tailnet too: only then does the host take the request
/// for this phone's own and not one passed on (#558).
static REACHED: OnceLock<Mutex<HashMap<String, SocketAddr>>> = OnceLock::new();

fn reached() -> std::sync::MutexGuard<'static, HashMap<String, SocketAddr>> {
    REACHED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// An address Tailscale gives out, where the connection itself is encrypted.
fn on_tailnet(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1]),
        IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

fn is_off_tailnet(at: SocketAddr) -> bool {
    !on_tailnet(at.ip())
}

/// The doors to computers off the tailnet (#1811), by address and the key each takes. Each
/// stays open for the life of the app, so a player and every later request share it.
static TUNNELS: OnceLock<Mutex<Doors>> = OnceLock::new();

/// Each open door, by the address it goes to and the key it takes.
type Doors = HashMap<(SocketAddr, String), Arc<Tunnel>>;

/// The door to the computer at `at` that takes only `key`.
fn tunnel_to(at: SocketAddr, key: &str) -> Result<Arc<Tunnel>, HostError> {
    let key = key.to_ascii_lowercase();
    let mut tunnels = TUNNELS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // A door whose listener died, as a phone's OS may make it while the app sleeps, is
    // replaced.
    if let Some(tunnel) = tunnels.get(&(at, key.clone()))
        && tunnel.is_open()
    {
        return Ok(tunnel.clone());
    }
    let tunnel = Arc::new(open_tunnel(at, Pin::Key(key.clone()))?);
    tunnels.insert((at, key), tunnel.clone());
    Ok(tunnel)
}

fn open_tunnel(at: SocketAddr, pin: Pin) -> Result<Tunnel, HostError> {
    Tunnel::open(at, pin)
        .map_err(|e| HostError::Bad(tr!("client-pair-failed", why = e.to_string())))
}

/// `sent`, a request through `tunnel`. A connection refused there came from the door's own
/// port on loopback, as the host's side of a door only ever drops: the door is gone, so it
/// is closed and [`tunnel_to`] opens another.
fn mark_gone<T>(tunnel: Option<&Tunnel>, sent: Result<T, ureq::Error>) -> Result<T, ureq::Error> {
    if let (Some(tunnel), Err(ureq::Error::Io(e))) = (tunnel, &sent)
        && e.kind() == std::io::ErrorKind::ConnectionRefused
    {
        tunnel.close();
    }
    sent
}

/// Where a request goes, as [`HostClient::dial_with`] worked it out.
struct Dialed {
    /// What the path goes after.
    base: String,
    /// The path, with the address it is signed for once there is one.
    path: String,
    /// The door it goes through off the tailnet.
    tunnel: Option<Arc<Tunnel>>,
}

/// Whether `call`, the JSON of a `Call`, is one the host takes on a connection anyone could
/// read: a playback call, and nothing else.
fn is_plain(call: &[u8]) -> bool {
    let call = serde_json::from_slice::<serde_json::Value>(call).ok();
    let name = match &call {
        Some(serde_json::Value::String(name)) => Some(name.as_str()),
        Some(serde_json::Value::Object(call)) => call.keys().next().map(String::as_str),
        _ => None,
    };
    name.is_some_and(|name| api::PLAYER_CALLS.contains(&name))
}

/// The addresses to ask one by one for a host whose name looks up to `all`: its tailnet
/// ones, then those it listens on with home network sharing (#558), private IPv4 before
/// unique-local IPv6, then the rest. A name such as desk.local can also give an address the
/// computer no longer has, or a global one it does not listen on. Empty when all of them
/// are this device's own: such a host is asked by its name. The one it `last` answered at
/// goes first among its like, but not before a tailnet one: a phone back on the tailnet
/// uses it.
fn ways_in(all: &[SocketAddr], last: Option<SocketAddr>) -> Vec<SocketAddr> {
    if all.iter().all(|a| a.ip().to_canonical().is_loopback()) {
        return Vec::new();
    }
    let mut ways: Vec<SocketAddr> = Vec::new();
    for a in all {
        // Made afresh, which drops a link's scope: a URL cannot carry it as it is.
        let a = SocketAddr::new(a.ip().to_canonical(), a.port());
        if !ways.contains(&a) {
            ways.push(a);
        }
    }
    ways.sort_by_key(|a| {
        let group = match a.ip() {
            ip if on_tailnet(ip) => 0,
            _ if Some(*a) == last => 1,
            IpAddr::V4(v4) if v4.is_private() => 2,
            IpAddr::V6(v6) if (v6.segments()[0] & 0xfe00) == 0xfc00 => 3,
            _ => 4,
        };
        (group, Some(*a) != last)
    });
    ways
}

/// What `ask` got from the first of `ways` that gave an answer, and that way. Otherwise
/// the first error from something that did answer, or the last one. Each is told how long
/// it may take to connect: an even share of what is left of [`CONNECT`], so a host that is
/// off takes no longer to show with many addresses than with one.
fn first_way<T>(
    ways: &[SocketAddr],
    mut ask: impl FnMut(SocketAddr, Duration) -> Result<T, HostError>,
) -> Option<Result<(SocketAddr, T), HostError>> {
    let mut failed: Option<HostError> = None;
    let start = Instant::now();
    for (i, &at) in ways.iter().enumerate() {
        let left = CONNECT.saturating_sub(start.elapsed());
        let share = left / (ways.len() - i) as u32;
        match ask(at, share.max(Duration::from_millis(100))) {
            Ok(got) => return Some(Ok((at, got))),
            Err(e) => {
                if failed
                    .as_ref()
                    .is_none_or(|f| matches!(f, HostError::Unreachable(_)))
                {
                    failed = Some(e);
                }
            }
        }
    }
    failed.map(Err)
}

/// `http://192.168.1.5:8790`, an IPv6 address in brackets, as a URL wants it.
fn base_of(at: SocketAddr) -> String {
    format!("http://{}", SocketAddr::new(at.ip(), at.port()))
}

fn hello_path(nonce: Option<&str>) -> String {
    nonce.map_or_else(|| api::HELLO.to_string(), api::hello_query)
}

/// The time to date proofs by, from a hello that answered `nonce`. Off the tailnet anyone
/// on the way can answer in the computer's place, and with a clock set ahead it would
/// collect proofs that are good later. So there the computer's clock counts only when its
/// key signed it, and otherwise the phone goes by its own.
fn clock(hello: &Hello, nonce: Option<&str>) -> i64 {
    match nonce {
        Some(n) if !proof::hello_sealed(&hello.key, n, hello.now, &hello.seal) => crate::now(),
        _ => hello.now,
    }
}

/// The hello out of what asking `base` one address at a time gave, with the address that
/// answered kept for every later request. None when there was none to ask, and `base` is
/// asked by its name. When all failed the last one stays: an episode playing goes on
/// asking there, and the next hello that is answered replaces it.
fn keep_way<T>(
    base: &str,
    asked: Option<Result<(SocketAddr, T), HostError>>,
) -> Option<Result<T, HostError>> {
    match &asked {
        Some(Ok((at, _))) => {
            reached().insert(base.to_string(), *at);
        }
        Some(Err(_)) => {}
        None => {
            reached().remove(base);
        }
    }
    asked.map(|answer| answer.map(|(_, got)| got))
}

pub struct HostClient {
    agent: ureq::Agent,
    address: HostAddress,
    key: Option<Arc<DeviceKey>>,
    /// Whether a loopback address counts as off the tailnet and goes through TLS, for a
    /// test with a computer on loopback.
    seal_loopback: bool,
}

impl HostClient {
    pub fn new(agent: ureq::Agent, address: HostAddress) -> Self {
        HostClient {
            agent,
            address,
            key: DEVICE.get().cloned(),
            seal_loopback: false,
        }
    }

    /// Reaches a computer on loopback as one off the tailnet, over TLS.
    #[cfg(test)]
    fn sealing_loopback(mut self) -> Self {
        self.seal_loopback = true;
        self
    }

    /// Whether `at` is reached over TLS pinned to the computer's key (#1811): every
    /// address but a tailnet one, which WireGuard covers, and this device's own.
    fn sealed(&self, at: SocketAddr) -> bool {
        !on_tailnet(at.ip()) && !self.own(at.ip())
    }

    /// Whether `ip` is this device's own, which nobody else reads on the way.
    fn own(&self, ip: IpAddr) -> bool {
        (!self.seal_loopback && ip.to_canonical().is_loopback()) || emulator_host(ip)
    }

    /// The address the computer answered at, for a request about to go there. Before the
    /// first hello nothing says it yet: a name that may lead off the tailnet is said hello
    /// to first, so nothing ever goes there in plain HTTP or to a computer not checked
    /// (#1811). None when every address it has is on the tailnet or this device's own.
    fn reach(&self) -> Result<Option<SocketAddr>, HostError> {
        if let Some(at) = self.last_reached() {
            return Ok(Some(at));
        }
        let all = self.lookup_all()?;
        if all
            .iter()
            .all(|at| on_tailnet(at.ip()) || self.own(at.ip()))
        {
            return Ok(None);
        }
        self.hello()?;
        match self.last_reached() {
            Some(at) => Ok(Some(at)),
            // Answered at this device's own address, which is never kept.
            None => Ok(None),
        }
    }

    /// Signs with `key` instead of the phone's.
    #[cfg(test)]
    fn with_key(mut self, key: DeviceKey) -> Self {
        self.key = Some(Arc::new(key));
        self
    }

    /// The proof header for one request, when the host reads proofs and the phone has a
    /// key. Made afresh for every try: a nonce is good once.
    fn proof(&self, method: &str, path: &str) -> Option<String> {
        let (host, ahead) = hosts().get(&self.address.base_url())?.clone();
        self.proof_to(&host, ahead, method, path)
    }

    /// Where a request for `path` to `at` goes: the base, and the path with the address in
    /// it once the host answered at one, for the proof to sign ([`reached`]). Off the
    /// tailnet the base is a door to it ([`Tunnel`]) that takes only `key`. With None, only a
    /// computer this phone paired with is reached off the tailnet: the key it pinned for
    /// this address, or the one the last hello named when the phone paired with that key
    /// at another address. Any other computer is not sent a call, link or login.
    fn dial_with(
        &self,
        at: Option<SocketAddr>,
        key: Option<&str>,
        path: &str,
    ) -> Result<Dialed, HostError> {
        let Some(at) = at else {
            return Ok(Dialed {
                base: self.address.base_url(),
                path: path.to_string(),
                tunnel: None,
            });
        };
        let path = proof::with_address(path, &at);
        if !self.sealed(at) {
            return Ok(Dialed {
                base: base_of(at),
                path,
                tunnel: None,
            });
        }
        let key = match key {
            Some(key) => key.to_string(),
            None => self
                .paired_key()
                .ok_or_else(|| HostError::Bad(tr!("core-host-pair-first")))?,
        };
        let tunnel = tunnel_to(at, &key)?;
        Ok(Dialed {
            base: tunnel.base(),
            path,
            tunnel: Some(tunnel),
        })
    }

    /// The key of the computer at this address, when this phone paired with it.
    fn paired_key(&self) -> Option<String> {
        let base = self.address.base_url();
        if let Some(pin) = pinned().get(&base) {
            return Some(pin.clone());
        }
        hosts()
            .get(&base)
            .map(|(key, _)| key.clone())
            .filter(|key| paired_with(key))
    }

    fn not_proven(&self) -> HostError {
        HostError::Bad(tr!("client-not-proven", host = self.address.display()))
    }

    /// `error`, from a request that went through `tunnel`, in the words of why the door
    /// could not reach the computer: another key, an older Anibeam, or the connection.
    fn through(&self, tunnel: Option<&Tunnel>, error: HostError) -> HostError {
        let (Some(tunnel), HostError::Unreachable(_)) = (tunnel, &error) else {
            return error;
        };
        let host = self.address.display();
        match tunnel.seen().failure() {
            Some(Failure::OtherKey) => self.not_proven(),
            Some(Failure::Plain) => HostError::Bad(tr!("client-not-sealed", host = host)),
            Some(Failure::Unreachable(kind, why)) => HostError::Unreachable(describe(
                &ureq::Error::Io(std::io::Error::new(kind, why)),
                &host,
            )),
            None => error,
        }
    }

    fn last_reached(&self) -> Option<SocketAddr> {
        reached().get(&self.address.base_url()).copied()
    }

    /// Whether the last hello was answered off the tailnet on a connection that is not
    /// encrypted, where the host takes no downloads. Since TLS (#1811) only this device's
    /// own address is such a one.
    pub fn off_tailnet(&self) -> bool {
        self.last_reached()
            .is_some_and(|at| is_off_tailnet(at) && !self.sealed(at))
    }

    /// A proof for the computer with key `host`, whose clock is `ahead`.
    fn proof_to(&self, host: &str, ahead: i64, method: &str, path: &str) -> Option<String> {
        let key = self.key.as_ref()?;
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).ok()?;
        Some(key.sign(
            host,
            crate::now() + ahead,
            &proof::hex(&nonce),
            method,
            path,
        ))
    }

    /// One `GET`, whatever status came back: the status and the body.
    fn fetch(&self, path: &str, limit: u64) -> Result<(u16, Vec<u8>), HostError> {
        self.with_door(self.reach()?, None, path, |d| {
            let tunnel = d.tunnel.as_deref();
            self.fetch_signed(&d.base, &d.path, limit, CONNECT, tunnel, || {
                self.proof("GET", &d.path)
            })
        })
    }

    /// What `send` makes of the way [`Self::dial_with`] gives to `at`. When it failed
    /// because the door it went through is gone ([`mark_gone`]), it is sent once more
    /// through a new one: nothing reached the computer the first time.
    fn with_door<T>(
        &self,
        at: Option<SocketAddr>,
        key: Option<&str>,
        path: &str,
        send: impl Fn(&Dialed) -> Result<T, HostError>,
    ) -> Result<T, HostError> {
        let d = self.dial_with(at, key, path)?;
        let sent = send(&d);
        let gone = d.tunnel.as_ref().is_some_and(|t| !t.is_open());
        if sent.is_err() && gone {
            return send(&self.dial_with(at, key, path)?);
        }
        sent
    }

    /// [`Self::fetch`] of `path` as it is at `base`, which gets `connect` to take the
    /// connection, through `tunnel` off the tailnet, with the proof `sign` makes for each
    /// try.
    fn fetch_signed(
        &self,
        base: &str,
        path: &str,
        limit: u64,
        connect: Duration,
        tunnel: Option<&Tunnel>,
        sign: impl Fn() -> Option<String>,
    ) -> Result<(u16, Vec<u8>), HostError> {
        if let Some(tunnel) = tunnel {
            tunnel.set_connect(connect);
        }
        let url = format!("{base}{path}");
        // A connection that drops before the answer gets one more try: every route is a
        // GET that changes nothing.
        let dropped = |e: &ureq::Error| {
            matches!(e, ureq::Error::Io(io) if matches!(io.kind(),
                std::io::ErrorKind::UnexpectedEof
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted))
        };
        let call = || {
            let request = self.agent.get(&url).config();
            let mut request = request.timeout_connect(Some(connect)).build();
            if let Some(p) = sign() {
                request = request.header(proof::HEADER, p);
            }
            request.call()
        };
        // Through the door, a connection it closed because the computer could not be
        // reached looks dropped too; that is said once, not tried again.
        let unreached = || tunnel.is_some_and(|t| t.seen().failure().is_some());
        let response = match mark_gone(tunnel, call()) {
            Err(e) if dropped(&e) && !unreached() => call(),
            other => other,
        };
        self.answer(response, limit)
            .map_err(|e| self.through(tunnel, e))
    }

    /// The status and the body of an answer, up to `limit` bytes of it.
    fn answer(
        &self,
        response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
        limit: u64,
    ) -> Result<(u16, Vec<u8>), HostError> {
        let mut response =
            response.map_err(|e| HostError::Unreachable(describe(&e, &self.address.display())))?;
        let body = response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| {
                HostError::Bad(tr!(
                    "client-broke-off",
                    host = self.address.display(),
                    why = e.to_string()
                ))
            })?;
        Ok((response.status().as_u16(), body))
    }

    /// The answer to a `GET` that came back 200.
    fn get(&self, path: &str, limit: u64) -> Result<Vec<u8>, HostError> {
        let (status, body) = self.fetch(path, limit)?;
        if status != 200 {
            if let Some(why) = refusal(status, &body) {
                return Err(HostError::Bad(why));
            }
            return Err(HostError::Bad(tr!(
                "client-answered",
                host = self.address.display(),
                status = status.to_string(),
                path = path
            )));
        }
        Ok(body)
    }

    /// The host's first address, with the name looked up. A hello looks it up first,
    /// because a failed lookup reaches ureq as a bare "Invalid argument" on Android.
    fn lookup(&self) -> Result<SocketAddr, HostError> {
        self.lookup_all().map(|all| all[0])
    }

    /// Every address the host's name looks up to, in the order the resolver gave them;
    /// never empty.
    fn lookup_all(&self) -> Result<Vec<SocketAddr>, HostError> {
        use std::net::ToSocketAddrs;
        let host = self
            .address
            .host
            .trim_start_matches('[')
            .trim_end_matches(']');
        (host, self.address.port)
            .to_socket_addrs()
            .ok()
            .map(Iterator::collect::<Vec<_>>)
            .filter(|all| !all.is_empty())
            .ok_or_else(|| {
                HostError::Unreachable(tr!("client-cannot-find", host = self.address.host.as_str()))
            })
    }

    /// Asks who is there. Cheap, and the first thing every sync does. A computer this
    /// phone paired with must still show the key it paired with. One that answers only
    /// as far as pairing, as it does on the home network (#558), is asked again signed
    /// to its key, so it sees this is a phone it paired with and answers in full. That
    /// needs no pin: one is kept per address, and this may be a new address of a computer
    /// this phone paired with at another.
    pub fn hello(&self) -> Result<Hello, HostError> {
        let mut hello = self.hello_unpinned()?;
        let want = pinned().get(&self.address.base_url()).cloned();
        if hello.limited
            && self.key.is_some()
            && !hello.key.is_empty()
            && want
                .as_ref()
                .is_none_or(|want| hello.key.eq_ignore_ascii_case(want))
        {
            let ahead = hello.now - crate::now();
            hello = self.hello_signed(&hello.key, ahead)?;
        }
        if let Some(want) = want
            && !hello.key.eq_ignore_ascii_case(&want)
        {
            hosts().remove(&self.address.base_url());
            return Err(HostError::Bad(tr!(
                "client-key-changed",
                host = self.address.display()
            )));
        }
        // Still limited: this phone is not paired there, or no longer is. Pairing is
        // the way on, not an update.
        if hello.limited {
            return Err(HostError::Bad(tr!("core-host-pair-first")));
        }
        Ok(hello)
    }

    /// Asks the computer to pair (#557), as `name`. Hands back the code both sides show
    /// once the computer has it too.
    ///
    /// `go` is asked once the computer said hello, before it hears of the pairing. On None
    /// it never does, and this hands back None. What `go` returns is held until the
    /// computer has the whole request, so a lock in it keeps two of them in order.
    pub fn pair_start<G>(
        &self,
        name: &str,
        go: impl FnOnce() -> Option<G>,
    ) -> Result<Option<Pairing>, HostError> {
        use anibeam_host_api::pair;
        let hello = self.hello_unpinned()?;
        let pairs = hello.features.iter().any(|f| f == api::FEATURE_PAIR);
        if !pairs || hello.key.is_empty() || self.key.is_none() {
            return Err(HostError::Bad(tr!(
                "client-cannot-pair",
                host = hello.host.as_str(),
                version = hello.version.as_str()
            )));
        }
        let me = self.key.as_ref().map(|k| k.public()).unwrap_or_default();
        let mut random = [0u8; 32];
        getrandom::fill(&mut random)
            .map_err(|e| HostError::Bad(tr!("client-pair-failed", why = e.to_string())))?;
        let nonce = pair::nonce(random);
        let commit = pair::commit(&me, &hello.key, &nonce);
        // Both signed to the key this hello showed, as the answer is: a sync meanwhile may
        // drop what the shared map holds for a computer whose pin no longer matches.
        let ahead = hello.now - crate::now();
        let step = |path: &str| {
            let sign = |path: &str| self.proof_to(&hello.key, ahead, "POST", path);
            self.post_json(path, Some(&hello.key), &hello.host, sign)
        };
        let Some(_turn) = go() else {
            return Ok(None);
        };
        let started: api::PairStarted = step(&api::pair_start_query(&commit, name))?;
        // What the computer answers the reveal is the same nonce again; the code comes
        // from what it said first, before it could know this phone's nonce.
        let revealed: api::PairStarted = step(&api::pair_reveal_query(&nonce))?;
        if !pair::is_nonce(&started.host_nonce) {
            return Err(HostError::Bad(tr!(
                "client-pair-failed",
                why = "bad nonce".to_string()
            )));
        }
        Ok(Some(Pairing {
            code: pair::code(&me, &hello.key, &nonce, &started.host_nonce),
            host_key: hello.key,
            host: hello.host,
            lasts: Duration::from_secs(revealed.expires_in.min(api::PAIR_LASTS_SECS)),
            host_nonce: started.host_nonce,
            ahead,
        }))
    }

    /// This phone's answer to `pairing`. Trusting waits until the person at the computer
    /// answers too, up to the two minutes a pairing lasts; true once both trusted.
    pub fn pair_answer(&self, pairing: &Pairing, trust: bool) -> Result<bool, HostError> {
        let path = api::pair_answer_query(&pairing.host_nonce, trust);
        let key = Some(pairing.host_key.as_str());
        self.with_door(self.reach()?, key, &path, |d| {
            let (path, url) = (d.path.clone(), format!("{}{}", d.base, d.path));
            let mut request = self
                .agent
                .post(&url)
                .config()
                .timeout_global(Some(PAIR_ANSWER_WAITS))
                .build();
            // Signed to the key this pairing started with, not the pinned one: a sync
            // meanwhile may have dropped a pin that no longer matches this computer.
            if let Some(p) = self.proof_to(&pairing.host_key, pairing.ahead, "POST", &path) {
                request = request.header(proof::HEADER, p);
            }
            let tunnel = d.tunnel.as_deref();
            let (status, body) = self
                .answer(mark_gone(tunnel, request.send_empty()), 64 * 1024)
                .map_err(|e| self.through(tunnel, e))?;
            let outcome: api::PairOutcome =
                self.read_answer(status, &body, &path, &pairing.host)?;
            Ok(outcome.paired)
        })
    }

    /// `POST`s `path` with an empty body and the proof `sign` makes for it as it is sent,
    /// the address in it, and reads a 200 answer as `T`. Off the tailnet the computer must
    /// show `key`, or the one its last hello named. `host` is the computer's name, for the
    /// line that says why it refused.
    fn post_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        key: Option<&str>,
        host: &str,
        sign: impl Fn(&str) -> Option<String>,
    ) -> Result<T, HostError> {
        self.with_door(self.reach()?, key, path, |d| {
            let path = d.path.as_str();
            let url = format!("{}{path}", d.base);
            let mut request = self.agent.post(&url);
            if let Some(p) = sign(path) {
                request = request.header(proof::HEADER, p);
            }
            let tunnel = d.tunnel.as_deref();
            let (status, body) = self
                .answer(mark_gone(tunnel, request.send_empty()), 64 * 1024)
                .map_err(|e| self.through(tunnel, e))?;
            self.read_answer(status, &body, path, host)
        })
    }

    fn read_answer<T: serde::de::DeserializeOwned>(
        &self,
        status: u16,
        body: &[u8],
        path: &str,
        host: &str,
    ) -> Result<T, HostError> {
        if status == 410 {
            return Err(HostError::Gone(tr!("pair-gone", host = host)));
        }
        // The refusals a pairing knows, in this phone's language.
        let known = match status {
            409 => Some(tr!("pair-busy", host = host)),
            429 => Some(tr!("pair-too-soon", host = host)),
            api::PAIR_NO_WINDOW => Some(tr!("pair-no-window", host = host)),
            _ => None,
        };
        if let Some(why) = known {
            return Err(HostError::Bad(why));
        }
        if status != 200 {
            // Pairing refusals (busy, too soon, over) say why in the same shape.
            let why = serde_json::from_slice::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_string))
                .filter(|s| !s.is_empty());
            return Err(HostError::Bad(why.unwrap_or_else(|| {
                tr!(
                    "client-answered",
                    host = self.address.display(),
                    status = status.to_string(),
                    path = path.split('?').next().unwrap_or(path)
                )
            })));
        }
        serde_json::from_slice(body)
            .map_err(|e| HostError::Bad(tr!("client-pair-failed", why = e.to_string())))
    }

    /// The hello itself goes unsigned: it is how the phone learns the host's key, and a
    /// host whose key changed would refuse a hello signed to the old one.
    fn hello_unpinned(&self) -> Result<Hello, HostError> {
        let base = self.address.base_url();
        let last = reached().get(&base).copied();
        let all = self.lookup_all()?;
        let ways = if self.seal_loopback {
            all
        } else {
            ways_in(&all, last)
        };
        let answer = first_way(&ways, |at, connect| {
            let nonce = self.hello_nonce(at)?;
            let path = hello_path(nonce.as_deref());
            if !self.sealed(at) {
                return self.hello_at(&base_of(at), &path, nonce.as_deref(), connect, None, || {
                    None
                });
            }
            // Through a door of its own that takes whichever key the computer shows, which
            // the hello must then name (#1811). A pairing compares codes made of that key.
            let tunnel = open_tunnel(at, Pin::Learn)?;
            let base = tunnel.base();
            self.hello_at(
                &base,
                &path,
                nonce.as_deref(),
                connect,
                Some(&tunnel),
                || None,
            )
        });
        keep_way(&base, answer)
            .unwrap_or_else(|| self.hello_at(&base, api::HELLO, None, CONNECT, None, || None))
    }

    /// The hello signed to `host_key`, whose clock is `ahead`: the one hello the phone
    /// signs, for a computer that answered the unsigned one only as far as pairing.
    fn hello_signed(&self, host_key: &str, ahead: i64) -> Result<Hello, HostError> {
        let at = reached().get(&self.address.base_url()).copied();
        let nonce = at.map(|at| self.hello_nonce(at)).transpose()?.flatten();
        self.with_door(at, Some(host_key), &hello_path(nonce.as_deref()), |d| {
            let tunnel = d.tunnel.as_deref();
            self.hello_at(&d.base, &d.path, nonce.as_deref(), CONNECT, tunnel, || {
                self.proof_to(host_key, ahead, "GET", &d.path)
            })
        })
    }

    /// A nonce for the computer at `at` to sign its clock over, off the tailnet.
    fn hello_nonce(&self, at: SocketAddr) -> Result<Option<String>, HostError> {
        if on_tailnet(at.ip()) {
            return Ok(None);
        }
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|e| HostError::Bad(e.to_string()))?;
        Ok(Some(proof::hex(&nonce)))
    }

    /// One hello, from `path` at `base`, through `tunnel` off the tailnet, which asks the
    /// computer to sign its clock over `nonce` when there is one, with the proof `sign`
    /// makes.
    fn hello_at(
        &self,
        base: &str,
        path: &str,
        nonce: Option<&str>,
        connect: Duration,
        tunnel: Option<&Tunnel>,
        sign: impl Fn() -> Option<String>,
    ) -> Result<Hello, HostError> {
        let (status, body) = self.fetch_signed(base, path, 64 * 1024, connect, tunnel, sign)?;
        let shown = tunnel.map(|t| t.seen().key().unwrap_or_default());
        self.read_hello(status, &body, nonce, shown.as_deref())
    }

    /// The hello in `body`. `shown` is the key the computer showed when it came over TLS
    /// (#1811), which the hello must name: only then is what it says the computer's own.
    fn read_hello(
        &self,
        status: u16,
        body: &[u8],
        nonce: Option<&str>,
        shown: Option<&str>,
    ) -> Result<Hello, HostError> {
        if status != 200 {
            // A refusal is the computer's own word; any other status on the hello route is
            // a web server that is not Anibeam.
            return Err(match refusal(status, body) {
                Some(why) => HostError::Bad(why),
                None => HostError::NotAnibeam(tr!(
                    "client-not-anibeam-status",
                    host = self.address.display(),
                    status = status.to_string(),
                    path = api::HELLO
                )),
            });
        }
        let mut hello: Hello = serde_json::from_slice(body)
            .map_err(|_| HostError::NotAnibeam(tr!("client-not-anibeam-hello")))?;
        if hello.app != api::APP {
            return Err(HostError::NotAnibeam(tr!(
                "client-not-anibeam-name",
                name = hello.app.as_str()
            )));
        }
        if hello.api > api::API_VERSION {
            return Err(HostError::TooNew(hello.api));
        }
        if shown.is_some_and(|shown| shown.is_empty() || !shown.eq_ignore_ascii_case(&hello.key)) {
            return Err(self.not_proven());
        }
        hello.now = clock(&hello, nonce);
        // Asked for off the tailnet, where a call that hands over a download or a tracker
        // login goes only to a computer this phone paired with, over TLS to the key it
        // paired with. Anyone else's computer may offer what it likes.
        if nonce.is_some() && !shown.is_some_and(paired_with) {
            hello
                .features
                .retain(|f| f != api::FEATURE_DOWNLOADS && f != api::FEATURE_TRACKERS);
        }
        let base = self.address.base_url();
        // A key other than the one pinned here is kept nowhere, so nothing is signed or
        // sent to it before the hello is refused.
        let pin = pinned().get(&base).cloned();
        let pinned_other = pin.is_some_and(|pin| !pin.eq_ignore_ascii_case(&hello.key));
        if pinned_other {
            hosts().remove(&base);
        } else if hello.features.iter().any(|f| f == api::FEATURE_PROOF) && !hello.key.is_empty() {
            hosts().insert(base.clone(), (hello.key.clone(), hello.now - crate::now()));
        } else {
            hosts().remove(&base);
        }
        // The limited hello says nothing of tickets. It comes before every full one on
        // the home network, and another thread may be asking for a ticket meanwhile.
        if hello.tickets {
            ticketed().insert(base);
        } else if !hello.limited {
            ticketed().remove(&base);
        }
        Ok(hello)
    }

    pub fn snapshot(&self) -> Result<Snapshot, HostError> {
        let body = self.get(api::SNAPSHOT, SNAPSHOT_LIMIT)?;
        serde_json::from_slice(&body)
            .map_err(|e| HostError::Bad(tr!("client-snapshot-unreadable", why = e.to_string())))
    }

    /// The body of any `GET` on the host, up to 1 MB.
    pub fn get_bytes(&self, path: &str) -> Result<Vec<u8>, HostError> {
        self.get(path, 1024 * 1024)
    }

    /// What is in one of the host's episode files.
    pub fn probe(&self, file: u64) -> Result<api::Probe, HostError> {
        let body = self.get(&api::probe_path(file), 1024 * 1024)?;
        serde_json::from_slice(&body)
            .map_err(|e| HostError::Bad(tr!("client-probe-unreadable", why = e.to_string())))
    }

    /// Where a player finds `file` and its other routes, with the name looked up, for a
    /// player that resolves names on its own and may not ask the tailnet's DNS:
    /// `http://100.64.0.1:8790`. When the last hello said the files need a ticket (#558),
    /// a fresh one for `file` goes on the end, so a player that cannot sign its requests
    /// plays it: `http://192.168.1.5:8790/t/<token>`. Put [`api::file_path`] of the same
    /// file, or a path under it, after the base.
    ///
    /// Off the tailnet the base is the door on this device's loopback that carries the
    /// player's requests on over TLS pinned to the computer's key (#1811):
    /// `http://127.0.0.1:41234/t/<token>`.
    pub fn stream_base(&self, file: u64) -> Result<String, HostError> {
        let host = self.address.base_url();
        let at = self.reach()?;
        if !ticketed().contains(&host) {
            // Where the hello was answered, which may not be the first address the name
            // has.
            return match at {
                Some(at) if self.sealed(at) => self.live_door(at),
                Some(at) => Ok(base_of(at)),
                None => self.lookup().map(base_of),
            };
        }
        // Asked for at the address the player will use, so it is bound to the source
        // address the phone uses for it. The ticket goes through the door first, so a
        // door found gone on the way is replaced before the player is given one.
        let ticket = self.ticket(file)?;
        let base = self.dial_with(at, None, "")?.base;
        Ok(format!("{base}{}", api::ticket_base(&ticket.token)))
    }

    /// The base of a door to `at` that takes a connection now, for a player.
    fn live_door(&self, at: SocketAddr) -> Result<String, HostError> {
        let d = self.dial_with(Some(at), None, "")?;
        match d.tunnel {
            Some(tunnel) if !tunnel.answers() => Ok(self.dial_with(Some(at), None, "")?.base),
            _ => Ok(d.base),
        }
    }

    /// A ticket for `file`'s routes, asked for with a signed request (#558).
    fn ticket(&self, file: u64) -> Result<api::Ticket, HostError> {
        let path = api::tickets_query(file);
        let ticket: api::Ticket = self.post_json(&path, None, &self.address.display(), |path| {
            self.proof("POST", path)
        })?;
        // The token goes into a path as it is, so anything but hex is not a ticket.
        if ticket.token.is_empty() || !ticket.token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(HostError::Bad(tr!(
                "client-answered",
                host = self.address.display(),
                status = "200".to_string(),
                path = api::TICKETS
            )));
        }
        Ok(ticket)
    }

    /// `POST`s JSON and hands back the status and the answer, whatever the status. The
    /// body's hash goes in the signed path, so nobody on the way can swap the body. A call
    /// that can carry a key or a login is not sent off the tailnet on a connection that is
    /// not encrypted: the host's refusal would come after everyone there could read it.
    pub fn post(&self, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), HostError> {
        let at = self.reach()?;
        let plain = at.is_some_and(|at| is_off_tailnet(at) && !self.sealed(at));
        if path == api::CALL && plain && !is_plain(body) {
            return Err(HostError::Bad(tr!(
                "client-tailscale-only",
                host = self.address.host.as_str()
            )));
        }
        self.with_door(at, None, path, |d| {
            let path = &proof::with_body(&d.path, body);
            let url = format!("{}{path}", d.base);
            let mut request = self
                .agent
                .post(&url)
                .header("content-type", "application/json");
            if let Some(p) = self.proof("POST", path) {
                request = request.header(proof::HEADER, p);
            }
            let tunnel = d.tunnel.as_deref();
            self.answer(mark_gone(tunnel, request.send(body)), 4 * 1024 * 1024)
                .map_err(|e| self.through(tunnel, e))
        })
    }

    /// The other Anibeams the host sees on the tailnet.
    pub fn peers(&self) -> Result<Vec<api::PeerHost>, HostError> {
        let body = self.get(api::PEERS, 256 * 1024)?;
        serde_json::from_slice::<api::Peers>(&body)
            .map(|p| p.hosts)
            .map_err(|e| HostError::Bad(tr!("client-peers-unreadable", why = e.to_string())))
    }

    /// The image's bytes.
    pub fn poster(&self, series_id: u64) -> Result<Vec<u8>, HostError> {
        self.get(&api::poster_path(series_id), POSTER_LIMIT)
    }

    /// A picture a show's page names, by its [`api::picture_name`].
    pub fn picture(&self, name: &str) -> Result<Vec<u8>, HostError> {
        self.get(&api::picture_path(name), POSTER_LIMIT)
    }
}

/// What a computer that refuses this device says: its `{"error": ...}` on a 403, the
/// answer every route gives a device switched off there.
fn refusal(status: u16, body: &[u8]) -> Option<String> {
    if status != 403 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    v["error"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod refusal_tests {
    use super::refusal;

    #[test]
    fn a_refusal_reads_as_what_the_computer_said() {
        let body = br#"{"error":"This device is switched off on that computer."}"#;
        assert_eq!(
            refusal(403, body).as_deref(),
            Some("This device is switched off on that computer.")
        );
        assert_eq!(refusal(404, body), None);
        assert_eq!(refusal(403, b"<html>"), None);
        assert_eq!(refusal(403, br#"{"error":""}"#), None);
    }
}

#[cfg(test)]
mod proof_tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use anibeam_host_api::proof::{self, DeviceKey};

    use super::*;

    /// A playback call's JSON, which goes to the host wherever it is reached.
    const LISTED: &[u8] = br#""ListNotInterested""#;

    /// A host on loopback that answers `hello` for `count` requests, each on its own
    /// connection, and hands back each request's line and proof header.
    fn host(
        hello: String,
        count: usize,
    ) -> (HostAddress, mpsc::Receiver<(String, Option<String>)>) {
        host_answering(vec![hello; count])
    }

    /// [`host`], answering each request in turn with the next of `answers`.
    fn host_answering(
        answers: Vec<String>,
    ) -> (HostAddress, mpsc::Receiver<(String, Option<String>)>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (stream, hello) in l.incoming().zip(answers) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut proof = None;
                let mut length = 0usize;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    let header = header.trim_end();
                    if header.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(": ") {
                        if name.eq_ignore_ascii_case(proof::HEADER) {
                            proof = Some(value.to_string());
                        } else if name.eq_ignore_ascii_case("content-length") {
                            length = value.parse().unwrap();
                        }
                    }
                }
                // Read the body before answering: closing on unread bytes resets the
                // connection, and a POST, unlike a GET, is not retried.
                std::io::Read::read_exact(&mut reader, &mut vec![0u8; length]).unwrap();
                tx.send((line.trim_end().to_string(), proof)).unwrap();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{hello}",
                    hello.len()
                );
            }
        });
        (address, rx)
    }

    fn hello(features: &[&str], key: &str, now: i64) -> String {
        serde_json::json!({
            "app": "anibeam", "api": 1, "version": "2.5.0", "host": "desktop",
            "now": now, "features": features, "key": key,
        })
        .to_string()
    }

    #[test]
    fn requests_carry_a_proof_the_host_can_check_once_it_reads_them() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]);
        // The host's clock is an hour ahead: the proof is made on the host's time.
        let ahead = crate::now() + 3600;
        let (address, seen) = host(hello(&[api::FEATURE_PROOF], &host_key, ahead), 5);
        let client = HostClient::new(agent(), address.clone()).with_key(phone.clone());

        client.hello().unwrap();
        assert_eq!(
            seen.recv().unwrap().1,
            None,
            "nothing to sign to before the hello"
        );

        client.get_bytes("/api/v1/posters/3?x=1").unwrap();
        let (line, header) = seen.recv().unwrap();
        assert!(line.starts_with("GET /api/v1/posters/3?x=1 "), "{line}");
        let proven = proof::check(
            &header.unwrap(),
            &host_key,
            "GET",
            "/api/v1/posters/3?x=1",
            ahead,
        )
        .unwrap();
        assert_eq!(proven.key, phone.public());

        client.post(api::CALL, LISTED).unwrap();
        let (_, header) = seen.recv().unwrap();
        let call = proof::with_body(api::CALL, LISTED);
        let again = proof::check(&header.unwrap(), &host_key, "POST", &call, ahead).unwrap();
        assert_ne!(again.nonce, proven.nonce, "a nonce is used once");

        // A client made for one fetch, which never says hello itself, signs too.
        let fresh = HostClient::new(agent(), address).with_key(phone.clone());
        fresh.get_bytes("/api/v1/posters/4").unwrap();
        let (_, header) = seen.recv().unwrap();
        assert!(
            proof::check(
                &header.unwrap(),
                &host_key,
                "GET",
                "/api/v1/posters/4",
                ahead
            )
            .is_ok()
        );

        // Another hello goes unsigned, so a host whose key changed is heard again.
        client.hello().unwrap();
        assert_eq!(seen.recv().unwrap().1, None);
    }

    /// #558: a computer on the home network answers a hello only as far as pairing.
    fn limited(key: &str, now: i64) -> String {
        serde_json::json!({
            "app": "anibeam", "api": 1, "version": "2.7.0", "host": "desktop",
            "now": now, "features": [api::FEATURE_PROOF, api::FEATURE_PAIR], "key": key,
            "limited": true,
        })
        .to_string()
    }

    #[test]
    fn a_limited_hello_is_asked_again_signed_to_the_key_this_phone_paired_with() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]);
        let ahead = crate::now() + 3600;
        let full = hello(&[api::FEATURE_PROOF, api::FEATURE_STREAM], &host_key, ahead);
        let (address, seen) = host_answering(vec![limited(&host_key, ahead), full]);
        pin_host_key(&address, Some(&host_key));
        let client = HostClient::new(agent(), address).with_key(phone.clone());

        let hello = client.hello().unwrap();
        assert!(!hello.limited, "the signed hello is the full one");
        assert!(hello.features.iter().any(|f| f == api::FEATURE_STREAM));
        let (line, first) = seen.recv().unwrap();
        assert!(line.starts_with("GET /api/v1/hello "), "{line}");
        assert_eq!(first, None, "the first hello goes unsigned");
        let (line, header) = seen.recv().unwrap();
        assert!(line.starts_with("GET /api/v1/hello "), "{line}");
        let proven = proof::check(&header.unwrap(), &host_key, "GET", api::HELLO, ahead).unwrap();
        assert_eq!(proven.key, phone.public());
    }

    /// A pin belongs to one address. The phone paired with this computer at another.
    #[test]
    fn a_paired_computer_at_a_new_address_answers_in_full() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let now = crate::now();
        let full = hello(&[api::FEATURE_PROOF, api::FEATURE_STREAM], &host_key, now);
        let (address, _seen) = host_answering(vec![limited(&host_key, now), full]);
        let client = HostClient::new(agent(), address).with_key(DeviceKey::from_seed([7; 32]));
        assert!(!client.hello().unwrap().limited);
    }

    /// Another thread may be between its hello and its ticket when this one starts.
    #[test]
    fn a_limited_hello_leaves_what_the_last_full_one_said_of_tickets() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let now = crate::now();
        let (address, _seen) = host_answering(vec![limited(&host_key, now)]);
        let base = address.base_url();
        ticketed().insert(base.clone());
        HostClient::new(agent(), address).hello_unpinned().unwrap();
        assert!(ticketed().contains(&base));
    }

    #[test]
    fn a_limited_hello_from_a_computer_not_paired_here_says_to_pair_first() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let other = DeviceKey::from_seed([3; 32]).public();
        let now = crate::now();
        // Never paired with this one: asked again signed, it still answers no further.
        let (address, seen) = host_answering(vec![limited(&host_key, now); 2]);
        let client = HostClient::new(agent(), address).with_key(DeviceKey::from_seed([7; 32]));
        match client.hello() {
            Err(HostError::Bad(why)) => assert_eq!(why, tr!("core-host-pair-first")),
            other => panic!("{other:?}"),
        }
        assert_eq!(seen.recv().unwrap().1, None);
        assert!(seen.recv().unwrap().1.is_some());

        // Paired with another key at that address: that is someone else's computer.
        let (address, seen) = host_answering(vec![limited(&host_key, now)]);
        pin_host_key(&address, Some(&other));
        let client = HostClient::new(agent(), address).with_key(DeviceKey::from_seed([7; 32]));
        assert!(matches!(client.hello(), Err(HostError::Bad(_))));
        assert_eq!(seen.recv().unwrap().1, None);
        assert!(
            seen.try_recv().is_err(),
            "nothing signed to a key that changed"
        );
    }

    #[test]
    fn a_host_off_the_tailnet_is_asked_first_where_it_listens() {
        use std::net::Ipv6Addr;
        let at = |ip: IpAddr| SocketAddr::new(ip, 8790);
        let global6 = at(IpAddr::from(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 5)));
        let local6 = at("fd12::5".parse().unwrap());
        let tailnet6 = at(IpAddr::from(Ipv6Addr::new(
            0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 5,
        )));
        let tailnet = at("100.64.0.1".parse().unwrap());
        let (old, home) = (
            at("192.168.1.4".parse().unwrap()),
            at("192.168.1.5".parse().unwrap()),
        );
        let public4 = at("198.51.100.5".parse().unwrap());
        // A dual-stack name: the global IPv6 address comes first, the home ones are asked first.
        assert_eq!(
            ways_in(&[global6, local6, old, home, old], None),
            [old, home, local6, global6]
        );
        assert_eq!(
            ways_in(&[public4, home, tailnet], None),
            [tailnet, home, public4]
        );
        // On the tailnet too, so the request can name the address it goes to.
        assert_eq!(ways_in(&[tailnet, tailnet6], None), [tailnet, tailnet6]);
        assert!(ways_in(&[at("127.0.0.1".parse().unwrap())], None).is_empty());

        // A lease the computer no longer has is passed over, and what answers is kept.
        let gone = || HostError::Unreachable("gone".into());
        let ask = |a: SocketAddr, _| if a == home { Ok("desk") } else { Err(gone()) };
        assert_eq!(
            first_way(&[old, home, local6], ask),
            Some(Ok((home, "desk")))
        );
        // Something else answering there says more than nothing answering elsewhere.
        let router = HostError::NotAnibeam("router".into());
        let none = first_way(&[old, home, local6], |a, _| {
            Err::<(), _>(if a == home { router.clone() } else { gone() })
        });
        assert_eq!(none, Some(Err(router)));
        assert_eq!(first_way(&[], |_, _| Ok(())), None);
    }

    #[test]
    fn the_address_that_answered_last_goes_first_but_a_tailnet_one_before_it() {
        let at = |ip: &str| SocketAddr::new(ip.parse().unwrap(), 8790);
        let (old, home) = (at("192.168.1.4"), at("192.168.1.5"));
        let (tailnet, tailnet2) = (at("100.64.0.1"), at("100.64.0.2"));
        assert_eq!(ways_in(&[old, home], Some(home)), [home, old]);
        assert_eq!(
            ways_in(&[tailnet, tailnet2], Some(tailnet2)),
            [tailnet2, tailnet]
        );
        assert_eq!(
            ways_in(&[old, home, tailnet], Some(home)),
            [tailnet, home, old]
        );
    }

    #[test]
    fn a_host_that_is_off_takes_no_longer_to_show_with_many_addresses() {
        let at = |n: u8| SocketAddr::from(([192, 168, 1, n], 8790));
        let off = |shares: &mut Vec<Duration>, share: Duration| {
            shares.push(share);
            Err::<(), _>(HostError::Unreachable("off".into()))
        };
        let mut shares = Vec::new();
        first_way(&[at(1), at(2)], |_, share| off(&mut shares, share));
        // The first refused at once, so the second has the rest to itself.
        assert!(shares[0] <= CONNECT / 2, "{shares:?}");
        assert!(
            shares[1] > CONNECT / 2 && shares[1] <= CONNECT,
            "{shares:?}"
        );
        let mut shares = Vec::new();
        first_way(&[at(1)], |_, share| off(&mut shares, share));
        assert!(shares[0] > CONNECT / 2, "one address has it all");
    }

    #[test]
    fn a_download_is_never_sent_where_anyone_could_read_it() {
        let (address, seen) = host_answering(vec!["{}".into(), "{}".into()]);
        let client = HostClient::new(agent(), address.clone());
        // As if the last hello had been answered on the home network.
        let at: SocketAddr = format!("127.0.0.1:{}", address.port).parse().unwrap();
        reached().insert(address.base_url(), at);
        assert!(client.off_tailnet());
        for call in api::DOWNLOAD_CALLS.iter().chain(api::TRACKER_CALLS) {
            for body in [
                serde_json::json!({ *call: { "url": "secret" } }),
                (*call).into(),
            ] {
                let body = serde_json::to_vec(&body).unwrap();
                let refused = client.post(api::CALL, &body);
                assert!(matches!(refused, Err(HostError::Bad(_))), "{call}");
            }
        }
        assert!(seen.try_recv().is_err(), "nothing left the phone");
        client.post(api::CALL, LISTED).unwrap();
        // By its name it is this device, or not asked yet.
        reached().remove(&address.base_url());
        client
            .post(api::CALL, br#"{"Subscribe":{"url":"secret"}}"#)
            .unwrap();
    }

    #[test]
    fn a_failed_hello_keeps_the_address_the_host_last_answered_at() {
        let base = "http://desk.example:8790";
        let at: SocketAddr = "192.168.1.5:8790".parse().unwrap();
        assert_eq!(keep_way(base, Some(Ok((at, 1)))), Some(Ok(1)));
        let gone = HostError::Unreachable("gone".into());
        let failed: Option<Result<(SocketAddr, u8), _>> = Some(Err(gone.clone()));
        assert_eq!(keep_way(base, failed), Some(Err(gone)));
        assert_eq!(reached().get(base), Some(&at));
        assert_eq!(keep_way::<u8>(base, None), None);
        assert_eq!(reached().get(base), None);
    }

    #[test]
    fn a_player_goes_where_the_hello_was_answered_with_or_without_a_ticket() {
        // The name looks up to another address first.
        let address = HostAddress::parse("127.0.0.1:8791").unwrap();
        let client = HostClient::new(agent(), address.clone());
        assert_eq!(client.stream_base(7).unwrap(), "http://127.0.0.1:8791");
        reached().insert(address.base_url(), "100.64.0.1:8791".parse().unwrap());
        assert_eq!(client.stream_base(7).unwrap(), "http://100.64.0.1:8791");
    }

    #[test]
    fn nobody_off_the_tailnet_can_offer_to_take_a_download_or_a_tracker() {
        let address = HostAddress::parse("127.0.0.1:8792").unwrap();
        let client = HostClient::new(agent(), address);
        let offers = [
            api::FEATURE_STREAM,
            api::FEATURE_DOWNLOADS,
            api::FEATURE_TRACKERS,
        ];
        let said = hello(&offers, "", crate::now());
        let read = |nonce| {
            client
                .read_hello(200, said.as_bytes(), nonce, None)
                .unwrap()
        };
        assert_eq!(read(Some("n1")).features, [api::FEATURE_STREAM]);
        assert_eq!(read(None).features, offers, "on the tailnet, as it says");
    }

    #[test]
    fn off_the_tailnet_only_a_clock_the_host_signed_counts() {
        let host_key = DeviceKey::from_seed([9; 32]);
        let ahead = crate::now() + 3600;
        let mut said: Hello =
            serde_json::from_str(&hello(&[api::FEATURE_PROOF], &host_key.public(), ahead)).unwrap();
        let own = |t: i64| t.abs_diff(crate::now()) < 60;
        // On the tailnet, as it says.
        assert_eq!(clock(&said, None), ahead);
        assert!(own(clock(&said, Some("n1"))), "nothing signed");
        said.seal = host_key.seal_hello("n1", ahead).unwrap();
        assert_eq!(clock(&said, Some("n1")), ahead);
        assert!(own(clock(&said, Some("n2"))), "signed for another hello");
        said.now += 3600;
        assert!(own(clock(&said, Some("n1"))), "changed on the way");
        // Signed by whoever answers, under the computer's key.
        said.seal = DeviceKey::from_seed([1; 32])
            .seal_hello("n1", said.now)
            .unwrap();
        assert!(own(clock(&said, Some("n1"))));
    }

    #[test]
    fn a_request_off_the_tailnet_is_signed_for_the_address_it_goes_to() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let now = crate::now();
        let ticket = serde_json::json!({ "token": "ab", "file": 7, "idle_for": 600 }).to_string();
        let plain = hello(&[api::FEATURE_PROOF], &host_key, now);
        let (address, seen) = host_answering(vec![plain, "{}".into(), "{}".into(), ticket]);
        let client =
            HostClient::new(agent(), address.clone()).with_key(DeviceKey::from_seed([7; 32]));
        client.hello().unwrap();
        seen.recv().unwrap();
        // As if the name had looked up to an address on the home network.
        let at: SocketAddr = format!("127.0.0.1:{}", address.port).parse().unwrap();
        reached().insert(address.base_url(), at);
        ticketed().insert(address.base_url());

        client.get_bytes("/api/v1/posters/3").unwrap();
        client.post(api::CALL, LISTED).unwrap();
        let base = client.stream_base(7).unwrap();
        assert_eq!(base, format!("http://{at}/t/ab"));
        for (method, path) in [
            ("GET", proof::with_address("/api/v1/posters/3", &at)),
            (
                "POST",
                proof::with_body(&proof::with_address(api::CALL, &at), LISTED),
            ),
            ("POST", proof::with_address(&api::tickets_query(7), &at)),
        ] {
            let (line, header) = seen.recv().unwrap();
            assert!(line.starts_with(&format!("{method} {path} ")), "{line}");
            proof::check(&header.unwrap(), &host_key, method, &path, now).unwrap();
        }
    }

    #[test]
    fn a_hello_that_says_tickets_plays_the_files_under_a_fresh_ticket() {
        let host_key = DeviceKey::from_seed([9; 32]).public();
        let phone = DeviceKey::from_seed([7; 32]);
        let now = crate::now();
        let mut hello_json: serde_json::Value =
            serde_json::from_str(&hello(&[api::FEATURE_PROOF], &host_key, now)).unwrap();
        hello_json["tickets"] = true.into();
        let token = "ab".repeat(32);
        let ticket = serde_json::json!({ "token": token, "file": 7, "idle_for": 600 }).to_string();
        let (address, seen) = host_answering(vec![hello_json.to_string(), ticket]);
        let client = HostClient::new(agent(), address.clone()).with_key(phone.clone());
        client.hello().unwrap();
        seen.recv().unwrap();

        let base = client.stream_base(7).unwrap();
        assert_eq!(base, format!("{}/t/{token}", address.base_url()));
        let (line, header) = seen.recv().unwrap();
        assert!(line.starts_with("POST /api/v1/tickets?file=7 "), "{line}");
        let proven = proof::check(
            &header.unwrap(),
            &host_key,
            "POST",
            &api::tickets_query(7),
            now,
        )
        .unwrap();
        assert_eq!(proven.key, phone.public());

        // On the tailnet the hello says nothing of tickets, and the base is the address.
        let (address, seen) = host_answering(vec![hello(&[api::FEATURE_PROOF], &host_key, now)]);
        let client = HostClient::new(agent(), address.clone()).with_key(phone);
        client.hello().unwrap();
        seen.recv().unwrap();
        assert_eq!(client.stream_base(7).unwrap(), address.base_url());
        assert!(seen.try_recv().is_err(), "no ticket asked for");
    }
}

#[cfg(test)]
mod sealed_tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    use anibeam_host_api::proof::{self, DeviceKey};
    use anibeam_host_api::tls;

    use super::*;

    fn hello(key: &str) -> String {
        serde_json::json!({
            "app": "anibeam", "api": 1, "version": "3.0.0", "host": "desk",
            "now": crate::now(), "features": [api::FEATURE_PROOF, api::FEATURE_TLS],
            "key": key, "tickets": true,
        })
        .to_string()
    }

    fn reply(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// Reads one request's head off `r`, and its line and proof header.
    fn head(r: &mut impl Read) -> (String, Option<String>) {
        let mut bytes = Vec::new();
        let mut one = [0u8; 1];
        while !bytes.ends_with(b"\r\n\r\n") && r.read(&mut one).unwrap_or(0) == 1 {
            bytes.push(one[0]);
        }
        let text = String::from_utf8_lossy(&bytes).to_string();
        let line = text.lines().next().unwrap_or_default().to_string();
        let proof = text.lines().find_map(|l| {
            let (name, value) = l.split_once(": ")?;
            name.eq_ignore_ascii_case(proof::HEADER)
                .then(|| value.to_string())
        });
        (line, proof)
    }

    /// A computer on loopback that speaks TLS as `key`, answering each connection with the
    /// next of `answers`, and hands back each request's line and proof.
    fn sealed_host(
        key: DeviceKey,
        answers: Vec<String>,
    ) -> (HostAddress, mpsc::Receiver<(String, Option<String>)>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let config = tls::server_config(&key).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (tcp, answer) in l.incoming().zip(answers) {
                let conn = rustls::ServerConnection::new(config.clone()).unwrap();
                let mut tls = rustls::StreamOwned::new(conn, tcp.unwrap());
                let seen = head(&mut tls);
                let _ = tls.write_all(reply(&answer).as_bytes());
                tls.conn.send_close_notify();
                let _ = tls.flush();
                let _ = tx.send(seen);
            }
        });
        (address, rx)
    }

    #[test]
    fn a_computer_off_the_tailnet_is_reached_over_tls_pinned_to_the_key_it_showed() {
        let host = DeviceKey::from_seed([9; 32]);
        let ticket = serde_json::json!({ "token": "ab", "file": 7, "idle_for": 600 }).to_string();
        let answers = vec![hello(&host.public()), "{}".into(), ticket];
        let (address, seen) = sealed_host(host.clone(), answers);
        let at: SocketAddr = address.base_url()[7..].parse().unwrap();
        pin_host_key(&address, Some(&host.public()));
        let client = HostClient::new(agent(), address)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        let said = client.hello().unwrap();
        assert_eq!(said.key, host.public());
        assert!(!client.off_tailnet(), "over TLS a download may go");
        seen.recv().unwrap();

        client.get_bytes("/api/v1/posters/3").unwrap();
        let (line, header) = seen.recv().unwrap();
        let path = proof::with_address("/api/v1/posters/3", &at);
        assert!(line.starts_with(&format!("GET {path} ")), "{line}");
        proof::check(&header.unwrap(), &host.public(), "GET", &path, crate::now()).unwrap();

        // The player goes through the same door on loopback, never to the computer itself.
        let base = client.stream_base(7).unwrap();
        assert!(
            base.starts_with("http://127.0.0.1:") && base.ends_with("/t/ab"),
            "{base}"
        );
        assert!(!base.starts_with(&format!("http://{at}")), "{base}");
    }

    #[test]
    fn a_hello_that_names_another_key_than_the_connection_showed_is_refused() {
        let shown = DeviceKey::from_seed([9; 32]);
        let named = DeviceKey::from_seed([3; 32]).public();
        let (address, _seen) = sealed_host(shown, vec![hello(&named)]);
        let client = HostClient::new(agent(), address.clone()).sealing_loopback();
        let refused = client.hello().unwrap_err();
        assert_eq!(
            refused,
            HostError::Bad(tr!("client-not-proven", host = address.display()))
        );
    }

    #[test]
    fn an_older_computer_off_the_tailnet_is_never_asked_in_plain_http() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let (tx, heard) = mpsc::channel();
        std::thread::spawn(move || {
            for tcp in l.incoming() {
                let mut tcp = tcp.unwrap();
                let mut buf = [0u8; 4096];
                let n = tcp.read(&mut buf).unwrap_or(0);
                let _ = tx.send(buf[..n].to_vec());
                let _ = tcp.write_all(reply(&hello("")).as_bytes());
            }
        });
        let client = HostClient::new(agent(), address.clone()).sealing_loopback();
        let refused = client.hello().unwrap_err();
        assert_eq!(
            refused,
            HostError::Bad(tr!("client-not-sealed", host = address.display()))
        );
        let first = heard.recv().unwrap();
        assert_eq!(
            first.first(),
            Some(&tls::HANDSHAKE),
            "a TLS handshake, not a request"
        );
        assert!(!first.windows(4).any(|w| w == b"GET "));
    }

    /// A full hello from a computer that offers everything.
    fn generous(key: &str) -> String {
        serde_json::json!({
            "app": "anibeam", "api": 1, "version": "3.0.0", "host": "desk",
            "now": crate::now(),
            "features": [api::FEATURE_PROOF, api::FEATURE_PAIR, api::FEATURE_TLS, api::FEATURE_DOWNLOADS,
                api::FEATURE_TRACKERS],
            "key": key, "tickets": true,
        })
        .to_string()
    }

    /// Whether another request comes to a computer that has had its hello.
    fn asked_again(seen: &mpsc::Receiver<(String, Option<String>)>) -> Option<String> {
        seen.recv_timeout(Duration::from_millis(800))
            .ok()
            .map(|(line, _)| line)
            .filter(|line| !line.is_empty())
    }

    const CALL: &[u8] = br#"{"SetNotInterested":{"anilist_id":1,"not_interested":true}}"#;

    #[test]
    fn a_computer_this_phone_never_paired_with_gets_no_call_and_no_download_off_the_tailnet() {
        // Saved by name, used only over Tailscale, so nothing is pinned for it. On another
        // Wi-Fi something else answers there over TLS with a key of its own.
        let stranger = DeviceKey::from_seed([11; 32]);
        let answers = vec![generous(&stranger.public()), "{}".into(), "{}".into()];
        let (address, seen) = sealed_host(stranger, answers);
        let client = HostClient::new(agent(), address)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        let said = client.hello().unwrap();
        seen.recv().unwrap();
        assert!(
            !said
                .features
                .iter()
                .any(|f| f == api::FEATURE_DOWNLOADS || f == api::FEATURE_TRACKERS),
            "{:?}",
            said.features
        );
        assert_eq!(
            client.post(api::CALL, CALL).unwrap_err(),
            HostError::Bad(tr!("core-host-pair-first"))
        );
        assert!(client.stream_base(7).is_err(), "no link either");
        assert_eq!(asked_again(&seen), None, "nothing more was sent there");
    }

    #[test]
    fn a_key_other_than_the_pinned_one_is_kept_nowhere_and_sent_nothing() {
        let paired = DeviceKey::from_seed([12; 32]);
        let other = DeviceKey::from_seed([13; 32]);
        let answers = vec![generous(&other.public()), "{}".into(), "{}".into()];
        let (address, seen) = sealed_host(other, answers);
        pin_host_key(&address, Some(&paired.public()));
        let client = HostClient::new(agent(), address.clone())
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        // Pairing says hello without the pin, and stops before it asks.
        assert_eq!(client.pair_start("Phone", || None::<()>), Ok(None));
        seen.recv().unwrap();
        assert_eq!(
            hosts().get(&address.base_url()),
            None,
            "the other key is not kept"
        );
        assert_eq!(client.paired_key(), Some(paired.public()));
        // A call meanwhile needs the pinned key, which that computer does not show.
        assert_eq!(
            client.post(api::CALL, CALL).unwrap_err(),
            client.not_proven()
        );
        assert_eq!(asked_again(&seen), None);
    }

    #[test]
    fn nothing_goes_to_the_home_network_before_the_first_hello() {
        // The app restarts with a saved computer off the tailnet and sends a call before
        // any sync. What answers there speaks plain HTTP and keeps what it hears.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let heard = Arc::new(Mutex::new(Vec::<u8>::new()));
        let kept = heard.clone();
        std::thread::spawn(move || {
            for tcp in l.incoming() {
                let mut tcp = tcp.unwrap();
                let _ = tcp.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buf = [0u8; 4096];
                while let Ok(n) = tcp.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    kept.lock().unwrap().extend_from_slice(&buf[..n]);
                    let _ = tcp.write_all(reply("{}").as_bytes());
                }
            }
        });
        let client = HostClient::new(agent(), address)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        assert!(client.post(api::CALL, CALL).is_err());
        assert!(client.stream_base(7).is_err());
        std::thread::sleep(Duration::from_millis(600));
        let heard = heard.lock().unwrap();
        for plain in [&b"POST "[..], b"GET ", b"not_interested"] {
            assert!(!heard.windows(plain.len()).any(|w| w == plain), "{plain:?}");
        }
    }

    #[test]
    fn a_computer_that_cannot_be_reached_is_tried_once() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = count.clone();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for tcp in l.incoming() {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                held.push(tcp);
            }
        });
        let client = HostClient::new(agent(), address).sealing_loopback();
        assert!(matches!(client.hello(), Err(HostError::Unreachable(_))));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn a_door_that_died_is_opened_again() {
        let host = DeviceKey::from_seed([14; 32]);
        let (address, _seen) = sealed_host(host.clone(), Vec::new());
        let at: SocketAddr = address.base_url()[7..].parse().unwrap();
        let first = tunnel_to(at, &host.public()).unwrap();
        first.close();
        let until = Instant::now() + Duration::from_secs(5);
        while first.is_open() && Instant::now() < until {
            std::thread::yield_now();
        }
        let again = tunnel_to(at, &host.public()).unwrap();
        assert!(again.is_open());
        assert_ne!(again.base(), first.base());
    }

    /// Waits until a connection to `base`, a door's, is refused.
    fn refused(base: &str) {
        let local: SocketAddr = base.trim_start_matches("http://").parse().unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        while std::net::TcpStream::connect(local).is_ok() && Instant::now() < until {
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_door_the_os_took_without_a_word_is_opened_again_and_never_handed_to_a_player() {
        let host = DeviceKey::from_seed([16; 32]);
        let ticket = serde_json::json!({ "token": "cd", "file": 7, "idle_for": 600 }).to_string();
        let answers = vec![hello(&host.public()), "{}".into(), ticket];
        let (address, seen) = sealed_host(host.clone(), answers);
        let at: SocketAddr = address.base_url()[7..].parse().unwrap();
        pin_host_key(&address, Some(&host.public()));
        let client = HostClient::new(agent(), address)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        client.hello().unwrap();
        seen.recv().unwrap();
        // The app slept, and its door's port is gone while the door still counts as open.
        let first = tunnel_to(at, &host.public()).unwrap();
        first.lose_listener();
        refused(&first.base());
        assert!(first.is_open());
        client.get_bytes("/api/v1/posters/3").unwrap();
        assert!(seen.recv().unwrap().0.starts_with("GET "));
        let second = tunnel_to(at, &host.public()).unwrap();
        assert_ne!(second.base(), first.base(), "a new door");
        // Once more, then a player asks: it gets the door that works.
        second.lose_listener();
        refused(&second.base());
        let base = client.stream_base(7).unwrap();
        assert!(seen.recv().unwrap().0.starts_with("POST "));
        let live = tunnel_to(at, &host.public()).unwrap();
        assert_eq!(base, format!("{}/t/cd", live.base()));
        assert_ne!(live.base(), second.base());
        assert!(live.answers());
    }

    #[test]
    fn a_player_without_a_ticket_is_never_handed_a_door_that_is_gone() {
        let host = DeviceKey::from_seed([17; 32]);
        let mut said: serde_json::Value = serde_json::from_str(&hello(&host.public())).unwrap();
        said["tickets"] = false.into();
        let (address, seen) = sealed_host(host.clone(), vec![said.to_string()]);
        let at: SocketAddr = address.base_url()[7..].parse().unwrap();
        pin_host_key(&address, Some(&host.public()));
        let client = HostClient::new(agent(), address).sealing_loopback();
        client.hello().unwrap();
        seen.recv().unwrap();
        let first = tunnel_to(at, &host.public()).unwrap();
        first.lose_listener();
        refused(&first.base());
        let base = client.stream_base(7).unwrap();
        assert_ne!(base, first.base());
        assert_eq!(base, tunnel_to(at, &host.public()).unwrap().base());
    }

    #[test]
    fn a_computer_paired_at_one_address_works_at_another_after_a_restart_and_nobody_else_does() {
        use crate::store::Store;
        let host = DeviceKey::from_seed([18; 32]);
        let dir = std::env::temp_dir().join(format!("anibeam-paired-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir).unwrap();
        let old = HostAddress::parse("desk.example:8790").unwrap();
        store.save_host(&old).unwrap();
        assert!(store.keep_host_key(&old, &host.public()).unwrap());
        // The computer's address is forgotten, then saved anew where it answers now.
        let answers = vec![generous(&host.public()), "{}".into()];
        let (address, seen) = sealed_host(host.clone(), answers);
        pin_host_key(&old, None);
        store.forget_host().unwrap();
        store.save_host(&address).unwrap();
        assert_eq!(store.settings().host_key, "", "the new address took no key");
        // The app restarts: nothing paired is left in memory, and the store is read again.
        forget_paired_for_test(&host.public());
        Store::open(&dir).unwrap().pin_saved_host();
        let client = HostClient::new(agent(), address)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        let said = client.hello().unwrap();
        seen.recv().unwrap();
        assert!(said.features.iter().any(|f| f == api::FEATURE_DOWNLOADS));
        let (status, _) = client.post(api::CALL, CALL).unwrap();
        assert_eq!(status, 200);
        assert!(asked_again(&seen).is_some_and(|line| line.starts_with("POST ")));
        // Another computer at an address of its own is still nobody this phone paired with.
        let other = DeviceKey::from_seed([19; 32]);
        let (elsewhere, seen) = sealed_host(other.clone(), vec![generous(&other.public())]);
        let client = HostClient::new(agent(), elsewhere)
            .with_key(DeviceKey::from_seed([7; 32]))
            .sealing_loopback();
        client.hello().unwrap();
        seen.recv().unwrap();
        assert_eq!(
            client.post(api::CALL, CALL).unwrap_err(),
            HostError::Bad(tr!("core-host-pair-first"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_emulators_host_is_this_devices_own_only_in_the_emulators_build() {
        let client = HostClient::new(agent(), HostAddress::parse("10.0.2.2:8790").unwrap());
        let at: SocketAddr = "10.0.2.2:8790".parse().unwrap();
        assert_eq!(client.sealed(at), !cfg!(feature = "emulator"));
        assert!(client.sealed("10.0.2.3:8790".parse().unwrap()));
    }
}
