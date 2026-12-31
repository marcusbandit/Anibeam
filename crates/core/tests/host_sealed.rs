//! The home network over TLS pinned to the host's key, end to end (#1811), and a pairing
//! for each side (#1825). The host's real routes answer behind the real TLS listener on
//! loopback; the phone's side is the real door a phone and its player reach the host
//! through (`anibeam_host_api::tunnel`). The asking address is set with axum's
//! `MockConnectInfo`, so a request "from" the home network runs every check a real one
//! would.

mod common;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_core::*;
use anibeam_host_api::proof::{self, DeviceKey};
use anibeam_host_api::tls::{Failure, Pin};
use anibeam_host_api::tunnel::Tunnel;
use anibeam_host_api::{self as wire, HELLO, Hello, pair};

const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true,
                       "TailscaleIPs": ["100.64.0.2"]}
    }
}"#;

/// The phone on the home network.
const PHONE: &str = "192.168.1.20";
/// The phone's tailnet address.
const TAILNET_PHONE: &str = "100.64.0.2";

/// What the episode file holds: bytes a tap would know if it saw them.
fn episode_bytes() -> Vec<u8> {
    b"EPISODE-BYTES-0123456789-".repeat(400)
}

fn share_home(core: &Core) {
    core.show_pairings(true);
    let Reply::Preferences { mut preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    preferences.share_on_home_network = true;
    core.call(Call::SetPreferences { preferences }).unwrap();
}

/// A host with one show, "Tapped Show Title", whose first episode holds
/// [`episode_bytes`], shared on the home network.
fn host() -> (common::Dir, Arc<Core>) {
    let (dir, core, _) = host_heard();
    (dir, core)
}

/// [`host`], and what its core says.
fn host_heard() -> (common::Dir, Arc<Core>, Arc<anibeam_core::events::Collector>) {
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let show = dir.path().join("lib").join("Tapped Show Title");
    std::fs::create_dir_all(&show).unwrap();
    std::fs::write(
        show.join("[Group] Tapped Show Title - 01 (1080p).mkv"),
        episode_bytes(),
    )
    .unwrap();
    core.call(Call::AddSource {
        path: dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );
    share_home(&core);
    (dir, core, c)
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

async fn send(r: reqwest::RequestBuilder) -> Result<(u16, serde_json::Value), reqwest::Error> {
    let r = r.send().await?;
    let status = r.status().as_u16();
    let text = r.text().await.unwrap_or_default();
    let body = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
    Ok((status, body))
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// A device that signs its requests, as the phone does. Over TLS its `base` is the door
/// on loopback, and `at` the host's own address, which every request is signed for.
struct Device {
    key: DeviceKey,
    host_key: String,
    base: String,
    at: SocketAddr,
    n: AtomicU32,
    /// The door, kept open while the device is.
    _tunnel: Option<Tunnel>,
}

impl Device {
    fn proof(&self, method: &str, path: &str) -> String {
        let n = self.n.fetch_add(1, Ordering::Relaxed) + 1;
        self.key
            .sign(&self.host_key, now(), &format!("n{n}"), method, path)
    }

    fn signed(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let path = proof::with_address(path, &self.at);
        let proof = self.proof(method.as_str(), &path);
        client()
            .request(method, format!("{}{path}", self.base))
            .header(proof::HEADER, proof)
    }

    fn get(&self, rt: &tokio::runtime::Runtime, path: &str) -> (u16, serde_json::Value) {
        rt.block_on(send(self.signed(reqwest::Method::GET, path)))
            .unwrap()
    }

    fn post(&self, rt: &tokio::runtime::Runtime, path: &str) -> (u16, serde_json::Value) {
        rt.block_on(send(self.signed(reqwest::Method::POST, path)))
            .unwrap()
    }

    /// `call` signed as the phone signs it, with `sent` as the body that arrives.
    fn call(&self, rt: &tokio::runtime::Runtime, call: &Call, sent: &Call) -> u16 {
        let path = proof::with_address(wire::CALL, &self.at);
        let path = proof::with_body(&path, &serde_json::to_vec(call).unwrap());
        let request = client()
            .post(format!("{}{path}", self.base))
            .header(proof::HEADER, self.proof("POST", &path))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(sent).unwrap());
        rt.block_on(send(request)).unwrap().0
    }

    /// Asks to pair, reveals, and has both sides trust.
    fn pair(&self, rt: &tokio::runtime::Runtime, core: &Core) {
        let host_nonce = self.start(rt, 1).expect("started");
        self.reveal(rt, 1);
        let id = match core.call(Call::GetPairRequest).unwrap() {
            Reply::PairRequest { request } => request.unwrap().id,
            other => panic!("{other:?}"),
        };
        core.call(Call::AnswerPairRequest { id, trust: true })
            .unwrap();
        let (status, outcome) = self.post(rt, &wire::pair_answer_query(&host_nonce, true));
        assert_eq!((status, outcome["paired"].as_bool()), (200, Some(true)));
    }

    /// Starts a pairing with the nonce made of `seed`: the host's nonce, or the status
    /// that refused it.
    fn start(&self, rt: &tokio::runtime::Runtime, seed: u8) -> Result<String, u16> {
        let nonce = pair::nonce([seed; 32]);
        let commit = pair::commit(&self.key.public(), &self.host_key, &nonce);
        let (status, started) = self.post(rt, &wire::pair_start_query(&commit, "Phone"));
        if status != 200 {
            return Err(status);
        }
        Ok(started["host_nonce"].as_str().unwrap().to_string())
    }

    fn reveal(&self, rt: &tokio::runtime::Runtime, seed: u8) {
        let nonce = pair::nonce([seed; 32]);
        let (status, body) = self.post(rt, &wire::pair_reveal_query(&nonce));
        assert_eq!(status, 200, "{body}");
    }

    fn hello(&self, rt: &tokio::runtime::Runtime) -> Hello {
        let (status, body) = self.get(rt, HELLO);
        assert_eq!(status, 200, "{body}");
        serde_json::from_value(body).unwrap()
    }
}

/// The unsigned hello through a door that takes the first key shown, as a phone asks a
/// computer it has not paired with, and the key the TLS connection showed.
fn learn(rt: &tokio::runtime::Runtime, via: SocketAddr) -> (Hello, String) {
    let door = Tunnel::open(via, Pin::Learn).unwrap();
    let (status, hello) = rt
        .block_on(send(client().get(format!("{}{HELLO}", door.base()))))
        .unwrap();
    assert_eq!(status, 200, "{hello}");
    let shown = door.seen().key().expect("a key was shown");
    (serde_json::from_value(hello).unwrap(), shown)
}

/// A phone that reaches the host listening at `at` over TLS, through `via` (the host, or
/// something on the way to it), pinned to the key the host showed.
fn sealed_phone(rt: &tokio::runtime::Runtime, at: SocketAddr, via: SocketAddr, seed: u8) -> Device {
    let (hello, shown) = learn(rt, via);
    assert_eq!(
        hello.key, shown,
        "the hello names the key the connection showed"
    );
    assert!(hello.features.iter().any(|f| f == wire::FEATURE_TLS));
    let tunnel = Tunnel::open(via, Pin::Key(shown)).unwrap();
    Device {
        key: DeviceKey::from_seed([seed; 32]),
        host_key: hello.key,
        base: tunnel.base(),
        at,
        n: AtomicU32::new(0),
        _tunnel: Some(tunnel),
    }
}

/// A device on the tailnet, plain HTTP to `base`.
fn tailnet_device(rt: &tokio::runtime::Runtime, base: &str, seed: u8) -> Device {
    let (status, hello) = rt
        .block_on(send(client().get(format!("{base}{HELLO}"))))
        .unwrap();
    assert_eq!(status, 200, "{hello}");
    let hello: Hello = serde_json::from_value(hello).unwrap();
    Device {
        key: DeviceKey::from_seed([seed; 32]),
        host_key: hello.key,
        base: base.to_string(),
        at: base.trim_start_matches("http://").parse().unwrap(),
        n: AtomicU32::new(0),
        _tunnel: None,
    }
}

/// A tap on the wire: passes every connection on to `to` and keeps every byte that
/// crosses it, both ways.
struct Tap {
    at: SocketAddr,
    seen: Arc<Mutex<Vec<u8>>>,
}

fn tap(to: SocketAddr) -> Tap {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for near in l.incoming() {
            let Ok(near) = near else { return };
            let far = TcpStream::connect(to).unwrap();
            for (mut from, mut into) in [
                (near.try_clone().unwrap(), far.try_clone().unwrap()),
                (far, near),
            ] {
                let kept = kept.clone();
                std::thread::spawn(move || {
                    let mut buf = [0u8; 16 * 1024];
                    while let Ok(n) = from.read(&mut buf) {
                        if n == 0 {
                            break;
                        }
                        kept.lock().unwrap().extend_from_slice(&buf[..n]);
                        if into.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                    let _ = into.shutdown(std::net::Shutdown::Write);
                });
            }
        }
    });
    Tap { at, seen }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// The first episode's file id, from the snapshot.
fn first_file(rt: &tokio::runtime::Runtime, phone: &Device) -> u64 {
    let (status, snapshot) = phone.get(rt, wire::SNAPSHOT);
    assert_eq!(status, 200, "{snapshot}");
    let snapshot: wire::Snapshot = serde_json::from_value(snapshot).unwrap();
    snapshot.series[0].episodes[0].file.unwrap()
}

/// A ticket for `file`, and the URL a player plays it at through the phone's door.
fn ticketed(rt: &tokio::runtime::Runtime, phone: &Device, file: u64) -> (String, String) {
    let (status, ticket) = phone.post(rt, &wire::tickets_query(file));
    assert_eq!(status, 200, "{ticket}");
    let ticket: wire::Ticket = serde_json::from_value(ticket).unwrap();
    let url = format!(
        "{}{}{}",
        phone.base,
        wire::ticket_base(&ticket.token),
        wire::file_path(file)
    );
    (ticket.token, url)
}

/// A byte range of `url`, as a player asks for one: the status and the bytes.
fn range(rt: &tokio::runtime::Runtime, url: &str, from: usize, to: usize) -> (u16, Vec<u8>) {
    rt.block_on(async {
        let r = client()
            .get(url)
            .header("range", format!("bytes={from}-{to}"))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.bytes().await.unwrap().to_vec())
    })
}

#[test]
fn a_tapped_connection_shows_no_request_answer_or_ticket() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let wire_tap = tap(at);
    let phone = sealed_phone(&rt, at, wire_tap.at, 7);
    phone.pair(&rt, &core);
    assert!(!phone.hello(&rt).limited);
    let file = first_file(&rt, &phone);
    let (token, url) = ticketed(&rt, &phone, file);
    let (status, bytes) = range(&rt, &url, 0, 99);
    assert_eq!((status, &bytes[..]), (206, &episode_bytes()[..100]));
    let call = Call::ListNotInterested;
    assert_eq!(phone.call(&rt, &call, &call), 200);

    let seen = wire_tap.seen.lock().unwrap().clone();
    assert!(
        seen.len() > 2000,
        "the requests crossed the tap: {}",
        seen.len()
    );
    for needle in [
        &b"HTTP/1.1"[..],
        b"GET ",
        b"POST ",
        b"/api/v1",
        proof::HEADER.as_bytes(),
        phone.key.public().as_bytes(),
        token.as_bytes(),
        b"Tapped Show",
        b"ListNotInterested",
        b"EPISODE-BYTES",
    ] {
        assert!(
            !contains(&seen, needle),
            "{} crossed in the clear",
            String::from_utf8_lossy(needle)
        );
    }
}

#[test]
fn a_man_in_the_middle_with_another_key_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let phone = sealed_phone(&rt, at, at, 7);
    phone.pair(&rt, &core);
    // Another Anibeam answers at the address, with a key of its own.
    let (_other_dir, other) = host();
    let middle = common::serve_host_sealed(&rt, &other, PHONE);
    let door = Tunnel::open(middle, Pin::Key(phone.host_key.clone())).unwrap();
    let asked = rt.block_on(send(client().get(format!("{}{HELLO}", door.base()))));
    assert!(asked.is_err(), "{asked:?}");
    assert_eq!(door.seen().failure(), Some(Failure::OtherKey));
    assert_eq!(door.seen().key(), None, "nothing was taken from it");
    // A phone that learns the key from the hello finds a key the pairing code is made of,
    // so the code the computer shows would differ.
    let (hello, shown) = learn(&rt, middle);
    assert_eq!(hello.key, shown);
    assert_ne!(shown, phone.host_key);
    // The real host still answers through the same kind of door.
    assert!(!phone.hello(&rt).limited);
}

#[test]
fn a_changed_body_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let phone = sealed_phone(&rt, at, at, 7);
    phone.pair(&rt, &core);
    let signed = Call::ListNotInterested;
    let swapped = Call::SetNotInterested {
        anilist_id: 1,
        not_interested: true,
    };
    assert_eq!(phone.call(&rt, &signed, &swapped), 403);
    assert_eq!(phone.call(&rt, &signed, &signed), 200);
    // On the tailnet too, a body that names its hash must be the one signed.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let device = tailnet_device(&rt, &tailnet, 7);
    assert_eq!(device.call(&rt, &signed, &swapped), 403);
    assert_eq!(device.call(&rt, &signed, &signed), 200);
}

#[test]
fn a_replayed_request_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let phone = sealed_phone(&rt, at, at, 7);
    phone.pair(&rt, &core);
    let path = proof::with_address(wire::SNAPSHOT, &phone.at);
    let header = phone.proof("GET", &path);
    let again = || {
        rt.block_on(send(
            client()
                .get(format!("{}{path}", phone.base))
                .header(proof::HEADER, header.clone()),
        ))
        .unwrap()
    };
    assert_eq!(again().0, 200);
    let (status, body) = again();
    assert_eq!(status, 403, "{body}");
}

#[test]
fn a_video_range_plays_through_the_encrypted_path() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let phone = sealed_phone(&rt, at, at, 7);
    phone.pair(&rt, &core);
    let file = first_file(&rt, &phone);
    let (_, url) = ticketed(&rt, &phone, file);
    let all = episode_bytes();
    for (from, to) in [(0, 0), (4, 11), (5000, 9999)] {
        let (status, bytes) = range(&rt, &url, from, to);
        assert_eq!(status, 206);
        assert_eq!(bytes, all[from..=to], "{from}-{to}");
    }
    let whole = rt.block_on(async { client().get(&url).send().await.unwrap().bytes().await });
    assert_eq!(whole.unwrap().to_vec(), all);
}

#[test]
fn an_older_peer_over_tailscale_still_works() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    // An Anibeam from before: plain HTTP, no proof, over the tailnet.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let (status, hello) = rt
        .block_on(send(client().get(format!("{tailnet}{HELLO}"))))
        .unwrap();
    assert_eq!(status, 200, "{hello}");
    let hello: Hello = serde_json::from_value(hello).unwrap();
    assert_eq!(hello.api, wire::API_VERSION);
    assert!(!hello.limited && !hello.tickets);
    for feature in [
        wire::FEATURE_STREAM,
        wire::FEATURE_PROOF,
        wire::FEATURE_PAIR,
    ] {
        assert!(hello.features.iter().any(|f| f == feature), "{feature}");
    }
    let (status, _) = rt
        .block_on(send(client().get(format!("{tailnet}{}", wire::SNAPSHOT))))
        .unwrap();
    assert_eq!(status, 200);
}

#[test]
fn plain_http_off_the_tailnet_is_refused_with_what_to_do() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let said = i18n::tr("core-host-update-for-home", &[]);
    // An older phone asks the home network's TLS listener in plain HTTP: one refusal, in
    // the shape it shows.
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let (status, body) = rt
        .block_on(send(client().get(format!("http://{at}{HELLO}"))))
        .unwrap();
    assert_eq!(status, 403);
    assert_eq!(body["error"], said.as_str());
    // A device off the tailnet that reached the tailnet address, in plain HTTP, paired or
    // not, reaches nothing either.
    let tailnet = common::serve_host(&rt, &core, PHONE, false);
    let (status, body) = rt
        .block_on(send(client().get(format!("{tailnet}{HELLO}"))))
        .unwrap();
    assert_eq!(status, 403);
    assert_eq!(body["error"], said.as_str());
}

#[test]
fn downloads_and_trackers_are_offered_over_tls() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let phone = sealed_phone(&rt, at, at, 7);
    phone.pair(&rt, &core);
    let hello = phone.hello(&rt);
    for feature in [
        wire::FEATURE_DOWNLOADS,
        wire::FEATURE_TRACKERS,
        wire::FEATURE_TLS,
    ] {
        assert!(hello.features.iter().any(|f| f == feature), "{feature}");
    }
    let call = Call::GetTrackers;
    assert_eq!(phone.call(&rt, &call, &call), 200);
}

#[test]
fn a_device_rerolling_pairings_on_the_home_network_does_not_hold_up_the_tailnet() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let stranger = sealed_phone(&rt, at, at, 9);
    // It starts, never reveals, and starts over with a new nonce: the home network waits.
    stranger.start(&rt, 1).expect("the first start");
    assert_eq!(
        stranger.start(&rt, 2),
        Err(429),
        "starting over costs the wait"
    );
    // It holds a pairing open again once it may, and keeps it.
    // Meanwhile the owner's phone pairs over Tailscale as if nothing happened.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let owners = tailnet_device(&rt, &tailnet, 7);
    owners.pair(&rt, &core);
    // And the home network still waits as long as it did.
    assert_eq!(stranger.start(&rt, 3), Err(429));
}

#[test]
fn a_stranger_holding_the_home_pairing_open_leaves_the_tailnet_free() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core) = host();
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let stranger = sealed_phone(&rt, at, at, 9);
    stranger.start(&rt, 1).expect("the first start");
    // Another device on the home network is told it is busy there.
    let other = sealed_phone(&rt, at, at, 8);
    assert_eq!(other.start(&rt, 1), Err(409));
    // Over Tailscale it is not.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    tailnet_device(&rt, &tailnet, 7).pair(&rt, &core);
}

#[test]
fn a_stranger_revealing_on_the_home_network_never_replaces_the_owners_request() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, heard) = host_heard();
    let on_screen = || match core.call(Call::GetPairRequest).unwrap() {
        Reply::PairRequest { request } => request.map(|r| r.id),
        other => panic!("{other:?}"),
    };
    let told = |id: u64| move |e: &Event| matches!(&e.body, EventBody::PairRequested { request } if request.id == id);
    // The owner's phone asks over Tailscale, and its code is on screen.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let owners = tailnet_device(&rt, &tailnet, 7);
    owners.start(&rt, 1).expect("started");
    owners.reveal(&rt, 1);
    let owner = on_screen().expect("the owner's request");
    common::wait_for(&heard, told(owner), Duration::from_secs(5));
    // A device on the Wi-Fi reveals just then.
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let stranger = sealed_phone(&rt, at, at, 9);
    stranger.start(&rt, 1).expect("started");
    stranger.reveal(&rt, 1);
    assert_eq!(on_screen(), Some(owner), "the owner's stays on screen");
    let others = |events: Vec<Event>| {
        events
            .into_iter()
            .filter(
                |e| matches!(&e.body, EventBody::PairRequested { request } if request.id != owner),
            )
            .count()
    };
    assert_eq!(others(heard.events()), 0, "the shell heard of no other");
    // Once the owner's ends, the one waiting comes up.
    let answered = core
        .call(Call::AnswerPairRequest {
            id: owner,
            trust: false,
        })
        .unwrap();
    // The reply never carries the next one, so a second press of the same button has
    // nothing under it: the next comes up as news of its own.
    assert!(
        matches!(answered, Reply::PairRequest { request: None }),
        "{answered:?}"
    );
    let next = on_screen().expect("the one waiting");
    assert_ne!(next, owner);
    common::wait_for(&heard, told(next), Duration::from_secs(5));
}

#[test]
fn closing_a_request_brings_up_the_one_waiting_behind_it() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, heard) = host_heard();
    let on_screen = || match core.call(Call::GetPairRequest).unwrap() {
        Reply::PairRequest { request } => request.map(|r| r.id),
        other => panic!("{other:?}"),
    };
    // A device on the Wi-Fi's code is on screen, and the owner's phone asks behind it.
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let stranger = sealed_phone(&rt, at, at, 9);
    stranger.start(&rt, 1).expect("started");
    stranger.reveal(&rt, 1);
    let strangers = on_screen().expect("on screen");
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let owners = tailnet_device(&rt, &tailnet, 7);
    owners.start(&rt, 1).expect("started");
    owners.reveal(&rt, 1);
    assert_eq!(on_screen(), Some(strangers));
    // The owner closes it with the x: their own comes up at once.
    core.call(Call::HidePairRequest { id: strangers }).unwrap();
    let owner = on_screen().expect("the owner's");
    assert_ne!(owner, strangers);
    common::wait_for(
        &heard,
        move |e: &Event| matches!(&e.body, EventBody::PairRequested { request } if request.id == owner),
        Duration::from_secs(5),
    );
}

#[test]
fn a_request_from_the_tailnet_never_replaces_one_already_on_screen() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, heard) = host_heard();
    let on_screen = || match core.call(Call::GetPairRequest).unwrap() {
        Reply::PairRequest { request } => request.map(|r| r.id),
        other => panic!("{other:?}"),
    };
    // A device on the Wi-Fi's code is on screen.
    let at = common::serve_host_sealed(&rt, &core, PHONE);
    let first = sealed_phone(&rt, at, at, 9);
    first.start(&rt, 1).expect("started");
    first.reveal(&rt, 1);
    let shown = on_screen().expect("on screen");
    // A phone asks over Tailscale meanwhile: what is on screen stays, so a tap there
    // answers the code the person compared.
    let tailnet = common::serve_host(&rt, &core, TAILNET_PHONE, false);
    let second = tailnet_device(&rt, &tailnet, 7);
    second.start(&rt, 1).expect("started");
    second.reveal(&rt, 1);
    assert_eq!(on_screen(), Some(shown));
    let told_of = |events: Vec<Event>| {
        events
            .into_iter()
            .filter_map(|e| match e.body {
                EventBody::PairRequested { request } => Some(request.id),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(told_of(heard.events()), [shown]);
}
