//! HTTP to the host and to AniList.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anibeam_host_api::proof::{self, DeviceKey};

use crate::address::HostAddress;
use crate::api::{self, Hello, Snapshot};

/// A poster bigger than this is not a poster.
const POSTER_LIMIT: u64 = 8 * 1024 * 1024;
/// A snapshot of a few thousand episodes is a few MB of JSON; leave room.
const SNAPSHOT_LIMIT: u64 = 64 * 1024 * 1024;

/// One agent for the life of the app, so connections and TLS sessions are reused.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        // A tailnet host that is off answers nothing at all, so the connect timeout is
        // what decides how long "offline" takes to show.
        .timeout_connect(Some(Duration::from_secs(4)))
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

/// The key each paired host showed when it paired, by base URL (#557). A hello from that
/// address with another key is someone else's computer, so the phone stops there.
static PINNED: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn pinned() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
    PINNED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Remembers that the computer at `address` paired with key `host_key`, or forgets it.
pub fn pin_host_key(address: &HostAddress, host_key: Option<&str>) {
    let base = address.base_url();
    match host_key.filter(|k| !k.is_empty()) {
        Some(k) => pinned().insert(base, k.to_ascii_lowercase()),
        None => pinned().remove(&base),
    };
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

pub struct HostClient {
    agent: ureq::Agent,
    address: HostAddress,
    key: Option<Arc<DeviceKey>>,
}

impl HostClient {
    pub fn new(agent: ureq::Agent, address: HostAddress) -> Self {
        HostClient {
            agent,
            address,
            key: DEVICE.get().cloned(),
        }
    }

    /// Signs with `key` instead of the phone's.
    #[cfg(test)]
    fn with_key(mut self, key: DeviceKey) -> Self {
        self.key = Some(Arc::new(key));
        self
    }

    /// The proof header for one request, when the host reads proofs and the phone has a
    /// key. Made afresh for every try: a nonce is good once. The hello itself goes
    /// unsigned: it is how the phone learns the host's key, and a host whose key changed
    /// would refuse a hello signed to the old one.
    fn proof(&self, method: &str, path: &str) -> Option<String> {
        if path == api::HELLO {
            return None;
        }
        let (host, ahead) = hosts().get(&self.address.base_url())?.clone();
        self.proof_to(&host, ahead, method, path)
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
        let url = format!("{}{}", self.address.base_url(), path);
        // A connection that drops before the answer gets one more try: every route is a
        // GET that changes nothing.
        let dropped = |e: &ureq::Error| {
            matches!(e, ureq::Error::Io(io) if matches!(io.kind(),
                std::io::ErrorKind::UnexpectedEof
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted))
        };
        let call = || {
            let mut request = self.agent.get(&url);
            if let Some(p) = self.proof("GET", path) {
                request = request.header(proof::HEADER, p);
            }
            request.call()
        };
        let response = match call() {
            Err(e) if dropped(&e) => call(),
            other => other,
        };
        self.answer(response, limit)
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
    fn lookup(&self) -> Result<std::net::SocketAddr, HostError> {
        use std::net::ToSocketAddrs;
        let host = self
            .address
            .host
            .trim_start_matches('[')
            .trim_end_matches(']');
        (host, self.address.port)
            .to_socket_addrs()
            .ok()
            .and_then(|mut all| all.next())
            .ok_or_else(|| {
                HostError::Unreachable(tr!("client-cannot-find", host = self.address.host.as_str()))
            })
    }

    /// Asks who is there. Cheap, and the first thing every sync does. A computer this
    /// phone paired with must still show the key it paired with.
    pub fn hello(&self) -> Result<Hello, HostError> {
        let hello = self.hello_unpinned()?;
        let want = pinned().get(&self.address.base_url()).cloned();
        if let Some(want) = want
            && !hello.key.eq_ignore_ascii_case(&want)
        {
            hosts().remove(&self.address.base_url());
            return Err(HostError::Bad(tr!(
                "client-key-changed",
                host = self.address.display()
            )));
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
            let proof = self.proof_to(&hello.key, ahead, "POST", path);
            self.post_json(path, &hello.host, proof)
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
        let url = format!("{}{}", self.address.base_url(), path);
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
        let (status, body) = self.answer(request.send_empty(), 64 * 1024)?;
        let outcome: api::PairOutcome = self.read_answer(status, &body, &path, &pairing.host)?;
        Ok(outcome.paired)
    }

    /// `POST`s a pairing step with an empty body and its `proof`, and reads a 200 answer
    /// as `T`. `host` is the computer's name, for the line that says why it refused.
    fn post_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        host: &str,
        proof: Option<String>,
    ) -> Result<T, HostError> {
        let url = format!("{}{}", self.address.base_url(), path);
        let mut request = self.agent.post(&url);
        if let Some(p) = proof {
            request = request.header(proof::HEADER, p);
        }
        let (status, body) = self.answer(request.send_empty(), 64 * 1024)?;
        self.read_answer(status, &body, path, host)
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

    fn hello_unpinned(&self) -> Result<Hello, HostError> {
        self.lookup()?;
        let (status, body) = self.fetch(api::HELLO, 64 * 1024)?;
        if status != 200 {
            // A refusal is the computer's own word; any other status on the hello route is
            // a web server that is not Anibeam.
            return Err(match refusal(status, &body) {
                Some(why) => HostError::Bad(why),
                None => HostError::NotAnibeam(tr!(
                    "client-not-anibeam-status",
                    host = self.address.display(),
                    status = status.to_string(),
                    path = api::HELLO
                )),
            });
        }
        let hello: Hello = serde_json::from_slice(&body)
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
        let base = self.address.base_url();
        if hello.features.iter().any(|f| f == api::FEATURE_PROOF) && !hello.key.is_empty() {
            hosts().insert(base, (hello.key.clone(), hello.now - crate::now()));
        } else {
            hosts().remove(&base);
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

    /// The host's address with the name looked up, for a player that resolves names on
    /// its own and may not ask the tailnet's DNS: `http://100.64.0.1:8790`.
    pub fn stream_base(&self) -> Result<String, HostError> {
        // A SocketAddr writes an IPv6 address in brackets, as a URL wants it, and one made
        // afresh drops a link's scope, which a URL cannot carry as it is.
        self.lookup()
            .map(|a| format!("http://{}", std::net::SocketAddr::new(a.ip(), a.port())))
    }

    /// `POST`s JSON and hands back the status and the answer, whatever the status.
    pub fn post(&self, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), HostError> {
        let url = format!("{}{}", self.address.base_url(), path);
        let mut request = self
            .agent
            .post(&url)
            .header("content-type", "application/json");
        if let Some(p) = self.proof("POST", path) {
            request = request.header(proof::HEADER, p);
        }
        self.answer(request.send(body), 4 * 1024 * 1024)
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

    /// A host on loopback that answers `hello` for `count` requests, each on its own
    /// connection, and hands back each request's line and proof header.
    fn host(
        hello: String,
        count: usize,
    ) -> (HostAddress, mpsc::Receiver<(String, Option<String>)>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = HostAddress::parse(&l.local_addr().unwrap().to_string()).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in l.incoming().take(count) {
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

        client.post(api::CALL, b"{}").unwrap();
        let (_, header) = seen.recv().unwrap();
        let again = proof::check(&header.unwrap(), &host_key, "POST", api::CALL, ahead).unwrap();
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
}
