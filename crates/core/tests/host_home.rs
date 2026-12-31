//! Sharing on the home network end to end through the host's real routes (#558). The
//! asking address is set with axum's `MockConnectInfo`, so a request "from" a phone on
//! the home network runs every check a real one would, on loopback, with no LAN at all.
//! A device there reaches the hello and pairing until it is paired, then everything, and
//! plays the files under a ticket bound to its address.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anibeam_core::*;
use anibeam_host_api::proof::DeviceKey;
use anibeam_host_api::{self as wire, HELLO, Hello, pair};

const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true, "UserID": 100,
                       "TailscaleIPs": ["100.64.0.2"]}
    }
}"#;

/// The phone on the home network, and another device beside it.
const PHONE: &str = "192.168.1.20";
const OTHER: &str = "192.168.1.21";

fn serve_as(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    common::serve_host(rt, core, from, false)
}

/// Served as a home network listener would be: whatever address a request
/// claims there, it came from the home network.
fn serve_home(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    common::serve_host(rt, core, from, true)
}

fn share_home(core: &Core, on: bool) {
    // A window that can show a pairing, as the desktop app has.
    core.show_pairings(true);
    let Reply::Preferences { mut preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    preferences.share_on_home_network = on;
    core.call(Call::SetPreferences { preferences }).unwrap();
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap()
}

/// The status and the body of a request, as JSON when it is, else as text.
async fn send(r: reqwest::RequestBuilder) -> (u16, serde_json::Value) {
    let r = r.send().await.unwrap();
    let status = r.status().as_u16();
    let text = r.text().await.unwrap_or_default();
    let body = serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text));
    (status, body)
}

fn get(rt: &tokio::runtime::Runtime, url: &str) -> (u16, serde_json::Value) {
    rt.block_on(send(client().get(url)))
}

fn post(rt: &tokio::runtime::Runtime, url: &str) -> (u16, serde_json::Value) {
    rt.block_on(send(client().post(url)))
}

fn error(body: &serde_json::Value) -> &str {
    body["error"].as_str().unwrap_or_default()
}

struct Device {
    key: DeviceKey,
    base: String,
    host_key: String,
    n: AtomicU32,
}

impl Device {
    fn proof(&self, method: &str, path: &str) -> String {
        let n = self.n.fetch_add(1, Ordering::Relaxed) + 1;
        self.key
            .sign(&self.host_key, now(), &format!("n{n}"), method, path)
    }

    /// `path` as the phone signs it, for the address it is sent to.
    fn sent_to(&self, path: &str) -> String {
        let at: SocketAddr = self.base.trim_start_matches("http://").parse().unwrap();
        wire::proof::with_address(path, &at)
    }

    async fn signed(&self, method: reqwest::Method, path: &str) -> (u16, serde_json::Value) {
        let path = &self.sent_to(path);
        let proof = self.proof(method.as_str(), path);
        let url = format!("{}{path}", self.base);
        send(
            client()
                .request(method, url)
                .header(wire::proof::HEADER, proof),
        )
        .await
    }

    fn get(&self, rt: &tokio::runtime::Runtime, path: &str) -> (u16, serde_json::Value) {
        rt.block_on(self.signed(reqwest::Method::GET, path))
    }

    fn post(&self, rt: &tokio::runtime::Runtime, path: &str) -> (u16, serde_json::Value) {
        rt.block_on(self.signed(reqwest::Method::POST, path))
    }

    /// `call`, signed as the phone signs it, with `sent` as the body that arrives.
    fn call(&self, rt: &tokio::runtime::Runtime, call: &Call, sent: &Call) -> u16 {
        let path = self.sent_to(wire::CALL);
        let path = wire::proof::with_body(&path, &serde_json::to_vec(call).unwrap());
        self.call_at(rt, &path, sent)
    }

    fn call_at(&self, rt: &tokio::runtime::Runtime, path: &str, sent: &Call) -> u16 {
        let request = client()
            .post(format!("{}{path}", self.base))
            .header(wire::proof::HEADER, self.proof("POST", path))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(sent).unwrap());
        rt.block_on(send(request)).0
    }

    /// The same device, asking at another address of the host.
    fn at(&self, base: &str) -> Device {
        Device {
            key: self.key.clone(),
            base: base.to_string(),
            host_key: self.host_key.clone(),
            // A proof's nonce is used once, wherever it is used.
            n: AtomicU32::new(self.n.load(Ordering::Relaxed) + 1000),
        }
    }

    fn pair(&self, rt: &tokio::runtime::Runtime, core: &Core) {
        let nonce = pair::nonce([1; 32]);
        let commit = pair::commit(&self.key.public(), &self.host_key, &nonce);
        let (status, started) = self.post(rt, &wire::pair_start_query(&commit, "Phone"));
        assert_eq!(status, 200, "{started}");
        let host_nonce = started["host_nonce"].as_str().unwrap().to_string();
        assert_eq!(self.post(rt, &wire::pair_reveal_query(&nonce)).0, 200);
        let id = match core.call(Call::GetPairRequest).unwrap() {
            Reply::PairRequest { request } => request.unwrap().id,
            other => panic!("{other:?}"),
        };
        core.call(Call::AnswerPairRequest { id, trust: true })
            .unwrap();
        let (status, outcome) = self.post(rt, &wire::pair_answer_query(&host_nonce, true));
        assert_eq!((status, outcome["paired"].as_bool()), (200, Some(true)));
    }

    fn hello(&self, rt: &tokio::runtime::Runtime) -> Hello {
        let (status, body) = self.get(rt, HELLO);
        assert_eq!(status, 200, "{body}");
        serde_json::from_value(body).unwrap()
    }
}

/// A device at `base` that learnt the host's key from the unsigned hello.
fn device(rt: &tokio::runtime::Runtime, base: &str, seed: u8) -> Device {
    let (status, hello) = get(rt, &format!("{base}{HELLO}"));
    assert_eq!(status, 200, "{hello}");
    let hello: Hello = serde_json::from_value(hello).unwrap();
    Device {
        key: DeviceKey::from_seed([seed; 32]),
        base: base.to_string(),
        host_key: hello.key,
        n: AtomicU32::new(0),
    }
}

fn paired(core: &Core) -> Vec<PairedDevice> {
    match core.call(Call::ListPairedDevices).unwrap() {
        Reply::PairedDevices { devices } => devices,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_device_on_the_home_network_reaches_only_the_hello_and_pairing() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let lan = serve_as(&rt, &core, PHONE);

    // Not shared: the home network is refused as anything off the tailnet is.
    let (status, body) = get(&rt, &format!("{lan}{HELLO}"));
    assert_eq!(status, 403);
    assert!(error(&body).contains("tailnet"), "{body}");

    share_home(&core, true);
    let (status, body) = get(&rt, &format!("{lan}{HELLO}"));
    assert_eq!(status, 200, "{body}");
    let hello: Hello = serde_json::from_value(body.clone()).unwrap();
    assert!(hello.limited);
    assert!(!hello.tickets, "{body}");
    assert_eq!(hello.features, [wire::FEATURE_PROOF, wire::FEATURE_PAIR]);
    assert!(!hello.key.is_empty());
    assert!(hello.profile.is_none());
    // Nothing about the library or the person, not even that streaming is off.
    let mut fields: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "api", "app", "features", "host", "key", "limited", "now", "version"
        ]
    );

    // Every other route is refused, and says to pair first.
    for path in [
        wire::SNAPSHOT.to_string(),
        wire::PEERS.to_string(),
        wire::HISTORY.to_string(),
        wire::poster_path(1),
        wire::file_path(1),
        wire::probe_path(1),
        wire::hls_path(1, 720, None, None),
        wire::skip_path(1),
        "/api/v1/nowhere".to_string(),
    ] {
        let (status, body) = get(&rt, &format!("{lan}{path}"));
        assert_eq!(status, 403, "{path}");
        assert!(error(&body).contains("Pair this device"), "{path}: {body}");
    }
    for path in [wire::CALL, wire::TICKETS] {
        assert_eq!(post(&rt, &format!("{lan}{path}")).0, 403, "{path}");
    }
    // A good proof from a key the host is not paired with opens no more.
    let phone = device(&rt, &lan, 7);
    let (status, body) = phone.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 403, "{body}");
    assert!(phone.hello(&rt).limited, "signed but unpaired");
    assert_eq!(phone.post(&rt, wire::TICKETS).0, 403);

    // The pairing routes are reached: unsigned, the route itself says why it refuses.
    let (status, body) = post(&rt, &format!("{lan}{}", wire::pair_start_query("00", "x")));
    assert_eq!(status, 403);
    assert!(error(&body).contains("newer Anibeam"), "{body}");

    // The public internet stays refused, shared or not.
    let public = serve_as(&rt, &core, "198.51.100.7");
    let (status, body) = get(&rt, &format!("{public}{HELLO}"));
    assert_eq!(status, 403);
    assert!(error(&body).contains("tailnet"), "{body}");

    // Unshared again, the home network is refused again.
    share_home(&core, false);
    assert_eq!(get(&rt, &format!("{lan}{HELLO}")).0, 403);
}

#[test]
fn a_phone_pairs_over_the_home_network_and_its_signed_hello_is_the_full_one() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let lan = serve_as(&rt, &core, PHONE);
    let phone = device(&rt, &lan, 7);

    // The whole pairing, from the home network.
    let nonce = pair::nonce([1; 32]);
    let me = phone.key.public();
    let commit = pair::commit(&me, &phone.host_key, &nonce);
    let (status, started) = phone.post(&rt, &wire::pair_start_query(&commit, "Pixel 10"));
    assert_eq!(status, 200, "{started}");
    let host_nonce = started["host_nonce"].as_str().unwrap().to_string();
    let (status, body) = phone.post(&rt, &wire::pair_reveal_query(&nonce));
    assert_eq!(status, 200, "{body}");
    let request = match core.call(Call::GetPairRequest).unwrap() {
        Reply::PairRequest { request } => request.expect("the dialog has a request"),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        request.code,
        pair::code(&me, &phone.host_key, &nonce, &host_nonce)
    );
    core.call(Call::AnswerPairRequest {
        id: request.id,
        trust: true,
    })
    .unwrap();
    let (status, outcome) = phone.post(&rt, &wire::pair_answer_query(&host_nonce, true));
    assert_eq!((status, outcome["paired"].as_bool()), (200, Some(true)));
    assert_eq!(paired(&core).len(), 1);

    // Unsigned, the hello is still the limited one; signed, it is the full one, as on
    // the tailnet, and says the files need a ticket here.
    let (_, body) = get(&rt, &format!("{lan}{HELLO}"));
    assert_eq!(body["limited"], true, "{body}");
    let hello = phone.hello(&rt);
    assert!(!hello.limited);
    assert!(hello.tickets);
    for feature in [
        wire::FEATURE_PEERS,
        wire::FEATURE_LIBRARY,
        wire::FEATURE_STREAM,
    ] {
        assert!(hello.features.iter().any(|f| f == feature), "{feature}");
    }
    // What can carry a passkey or a token is not offered over a plain connection.
    for feature in [
        wire::FEATURE_DOWNLOADS,
        wire::FEATURE_FILMS,
        wire::FEATURE_TORRENTS,
        wire::FEATURE_TRACKERS,
    ] {
        assert!(!hello.features.iter().any(|f| f == feature), "{feature}");
    }
    let (status, body) = phone.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 200, "{body}");

    // Unpaired, it is back to pairing alone.
    core.call(Call::UnpairDevice { key: me }).unwrap();
    assert!(phone.hello(&rt).limited);
    assert_eq!(phone.get(&rt, wire::SNAPSHOT).0, 403);
}

#[test]
fn the_tailnet_hello_says_nothing_of_tickets_or_limits() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    for from in ["100.64.0.2", "127.0.0.1"] {
        let base = serve_as(&rt, &core, from);
        let (status, body) = get(&rt, &format!("{base}{HELLO}"));
        assert_eq!(status, 200, "{from}: {body}");
        assert!(body.get("limited").is_none(), "{from}: {body}");
        assert!(body.get("tickets").is_none(), "{from}: {body}");
        assert_eq!(
            get(&rt, &format!("{base}{}", wire::SNAPSHOT)).0,
            200,
            "{from}"
        );
    }
}

#[test]
fn a_ticket_plays_its_file_from_the_address_that_asked_and_opens_nothing_else() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    common::library_show(dir.path(), &core, &c);
    share_home(&core, true);
    let lan = serve_as(&rt, &core, PHONE);
    let phone = device(&rt, &lan, 7);
    anibeam_core::host::keys::pair(
        core.host(),
        &phone.key.public(),
        "pixel",
        Some(Default::default()),
    )
    .unwrap();

    let (status, snapshot) = phone.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 200, "{snapshot}");
    let snapshot: wire::Snapshot = serde_json::from_value(snapshot).unwrap();
    let file = snapshot.series[0].episodes[0].file.expect("a file id");

    // Only a paired device's signed request gets a ticket.
    assert_eq!(post(&rt, &format!("{lan}{}", wire::TICKETS)).0, 403);
    // A ticket is for one file, named in the request.
    assert_eq!(phone.post(&rt, wire::TICKETS).0, 400);
    let (status, body) = phone.post(&rt, &wire::tickets_query(file));
    assert_eq!(status, 200, "{body}");
    let ticket: wire::Ticket = serde_json::from_value(body).unwrap();
    assert_eq!(ticket.idle_for, anibeam_core::host::tickets::IDLE.as_secs());
    assert_eq!(ticket.file, file);
    let under = format!("{lan}{}", wire::ticket_base(&ticket.token));

    // The file plays unsigned under the ticket, ranges and all.
    let (status, body) = get(&rt, &format!("{under}{}", wire::file_path(file)));
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, serde_json::Value::String("x".into()));
    let ranged = rt.block_on(async {
        client()
            .get(format!("{under}{}", wire::file_path(file)))
            .header("range", "bytes=0-0")
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    });
    assert_eq!(ranged, 206);
    // Its own file's other routes open with it; a missing sidecar is not found.
    assert_eq!(
        get(&rt, &format!("{under}{}", wire::sidecar_path(file, 99))).0,
        404
    );
    // Another file's routes do not, whether that file is there or not.
    for other in [file + 1, 999_999] {
        for path in [
            wire::file_path(other),
            wire::probe_path(other),
            wire::hls_path(other, 720, None, None),
        ] {
            let (status, body) = get(&rt, &format!("{under}{path}"));
            assert_eq!(status, 403, "{path}: {body}");
        }
    }
    // Without the ticket the same path is refused.
    assert_eq!(get(&rt, &format!("{lan}{}", wire::file_path(file))).0, 403);

    // Nothing but the file routes opens with it.
    for path in [
        wire::SNAPSHOT.to_string(),
        wire::HELLO.to_string(),
        wire::poster_path(1),
        wire::skip_path(1),
        wire::PEERS.to_string(),
        format!("{}/../../snapshot", wire::file_path(file)),
    ] {
        let (status, body) = get(&rt, &format!("{under}{path}"));
        assert_eq!(status, 403, "{path}: {body}");
    }
    assert_eq!(post(&rt, &format!("{under}{}", wire::CALL)).0, 403);
    assert_eq!(post(&rt, &format!("{under}{}", wire::TICKETS)).0, 403);

    // From another address it is refused; a made-up token is too.
    let other = serve_as(&rt, &core, OTHER);
    let elsewhere = format!("{other}{}", wire::ticket_base(&ticket.token));
    assert_eq!(
        get(&rt, &format!("{elsewhere}{}", wire::file_path(file))).0,
        403
    );
    let forged = format!("{lan}{}", wire::ticket_base(&"ab".repeat(32)));
    assert_eq!(
        get(&rt, &format!("{forged}{}", wire::file_path(file))).0,
        403
    );
    // Still good where it was asked for.
    assert_eq!(
        get(&rt, &format!("{under}{}", wire::file_path(file))).0,
        200
    );

    // Unpairing ends it.
    core.call(Call::UnpairDevice {
        key: phone.key.public(),
    })
    .unwrap();
    let (status, body) = get(&rt, &format!("{under}{}", wire::file_path(file)));
    assert_eq!(status, 403, "{body}");
}

#[test]
fn a_tailnet_address_claimed_on_the_home_network_is_not_trusted() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    // A device on the home network can send from a tailnet address. Arriving on a
    // home address, it is judged as off the tailnet, like a home address there:
    // unpaired, it gets the limited hello and nothing of the library.
    for from in ["100.64.0.2", PHONE] {
        let lan = serve_home(&rt, &core, from);
        let (status, body) = get(&rt, &format!("{lan}{HELLO}"));
        assert_eq!(status, 200, "{from}: {body}");
        assert_eq!(body["limited"], true, "{from}: {body}");
        for route in [wire::SNAPSHOT, wire::HISTORY] {
            let (status, body) = get(&rt, &format!("{lan}{route}"));
            assert_eq!(status, 403, "{from} {route}: {body}");
        }
    }
    // A public address, as when a router forwards the port, reaches nothing at all.
    let public = serve_home(&rt, &core, "198.51.100.7");
    assert_eq!(get(&rt, &format!("{public}{HELLO}")).0, 403);
}

#[test]
fn a_phone_that_reaches_the_home_address_through_tailscale_pairs_and_plays() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    common::library_show(dir.path(), &core, &c);
    share_home(&core, true);
    // This machine is the phone's subnet router: a home address, from a tailnet one.
    let lan = serve_home(&rt, &core, "100.64.0.2");
    let phone = device(&rt, &lan, 7);
    phone.pair(&rt, &core);
    assert!(!phone.hello(&rt).limited);
    let (status, snapshot) = phone.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 200, "{snapshot}");
    let snapshot: wire::Snapshot = serde_json::from_value(snapshot).unwrap();
    let file = snapshot.series[0].episodes[0].file.unwrap();
    let (status, ticket) = phone.post(&rt, &wire::tickets_query(file));
    assert_eq!(status, 200, "{ticket}");
    let ticket: wire::Ticket = serde_json::from_value(ticket).unwrap();
    let played = format!(
        "{lan}{}{}",
        wire::ticket_base(&ticket.token),
        wire::file_path(file)
    );
    assert_eq!(get(&rt, &played).0, 200);
}

/// The owner (user 100) has this machine and a phone; a friend (user 200) has a tablet.
const PEOPLE: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.64.0.2"]},
        "nodekey:bb": {"ID": "nTablet", "HostName": "tab", "UserID": 200, "TailscaleIPs": ["100.64.0.3"]}
    },
    "User": {
        "100": {"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"},
        "200": {"ID": 200, "LoginName": "friend@example.com", "DisplayName": "Friend"}
    }
}"#;

fn is_owners(hello: &Hello) -> bool {
    hello.profile.as_ref().is_none_or(|p| p.name != "Friend")
}

#[test]
fn a_friends_paired_device_stays_the_friends_on_the_home_network() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let tailnet = serve_as(&rt, &core, "100.64.0.3");
    let lan = serve_home(&rt, &core, OTHER);

    // Paired over the tailnet, where the host knows whose it is.
    let tablet = device(&rt, &tailnet, 5);
    tablet.pair(&rt, &core);
    let hello = tablet.hello(&rt);
    assert!(!is_owners(&hello));
    let home = tablet.at(&lan);
    let there = home.hello(&rt);
    assert!(!there.limited && !is_owners(&there), "{there:?}");
    assert_eq!(there.profile, hello.profile);
    assert_eq!(there.profile.unwrap().name, "Friend");
    // Pairing again from the home network does not make it the owner's.
    home.pair(&rt, &core);
    assert!(!is_owners(&home.hello(&rt)));

    // The owner's own phone is the owner's on both.
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    assert!(is_owners(
        &phone.at(&serve_home(&rt, &core, PHONE)).hello(&rt)
    ));
}

#[test]
fn a_device_paired_at_home_turns_out_to_be_the_friends_once_the_tailnet_says_so() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let lan = serve_home(&rt, &core, OTHER);
    let tablet = device(&rt, &lan, 5);
    tablet.pair(&rt, &core);
    assert!(is_owners(&tablet.hello(&rt)), "nothing says otherwise yet");
    let tailnet = tablet.at(&serve_as(&rt, &core, "100.64.0.3"));
    assert_eq!(tailnet.get(&rt, wire::SNAPSHOT).0, 200);
    assert!(!is_owners(&tablet.hello(&rt)));
}

#[test]
fn a_device_switched_off_is_off_on_the_home_network_too() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    common::library_show(dir.path(), &core, &c);
    share_home(&core, true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    let lan = serve_home(&rt, &core, PHONE);
    let home = phone.at(&lan);
    let (status, snapshot) = home.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 200, "{snapshot}");
    let snapshot: wire::Snapshot = serde_json::from_value(snapshot).unwrap();
    let file = snapshot.series[0].episodes[0].file.unwrap();
    let (_, ticket) = home.post(&rt, &wire::tickets_query(file));
    let ticket: wire::Ticket = serde_json::from_value(ticket).unwrap();
    let played = format!(
        "{lan}{}{}",
        wire::ticket_base(&ticket.token),
        wire::file_path(file)
    );
    assert_eq!(get(&rt, &played).0, 200);

    let trust = |on: bool| {
        core.call(Call::SetTailnetDeviceTrust {
            device: "nPhone".into(),
            trusted: on,
        })
        .unwrap();
    };
    trust(false);
    for path in [HELLO, wire::SNAPSHOT] {
        let (status, body) = home.get(&rt, path);
        assert_eq!(status, 403, "{path}: {body}");
        assert!(error(&body).contains("switched off"), "{path}: {body}");
    }
    assert_eq!(home.post(&rt, &wire::tickets_query(file)).0, 403);
    assert_eq!(get(&rt, &played).0, 403, "nor its ticket");
    trust(true);
    assert_eq!(home.get(&rt, wire::SNAPSHOT).0, 200);
    assert_eq!(get(&rt, &played).0, 200);
}

#[test]
fn pairing_again_while_the_tailnet_is_not_read_keeps_the_home_network() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(b"{}".to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    phone.pair(&rt, &core);
    assert!(!phone.hello(&rt).limited);
    // Over the tailnet, whose devices this machine cannot name now.
    phone
        .at(&serve_as(&rt, &core, "100.64.0.2"))
        .pair(&rt, &core);
    assert!(!phone.hello(&rt).limited);
    assert_eq!(phone.get(&rt, wire::SNAPSHOT).0, 200);
}

#[test]
fn a_key_paired_before_the_host_kept_whose_it_is_waits_for_the_tailnet() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let lan = serve_home(&rt, &core, OTHER);
    let tablet = device(&rt, &lan, 5);
    anibeam_core::host::keys::pair(core.host(), &tablet.key.public(), "tab", None).unwrap();
    assert!(tablet.hello(&rt).limited);
    assert_eq!(tablet.get(&rt, wire::SNAPSHOT).0, 403);
    let tailnet = tablet.at(&serve_as(&rt, &core, "100.64.0.3"));
    assert_eq!(tailnet.get(&rt, wire::SNAPSHOT).0, 200);
    let hello = tablet.hello(&rt);
    assert!(!hello.limited && !is_owners(&hello));
}

#[test]
fn a_call_swapped_on_the_home_network_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let lan = serve_home(&rt, &core, PHONE);
    let phone = device(&rt, &lan, 7);
    phone.pair(&rt, &core);
    let asked = Call::ListNotInterested;
    let swapped = Call::OpenPlayback { file: 1 };
    assert_eq!(phone.call(&rt, &asked, &asked), 200);
    assert_eq!(phone.call(&rt, &asked, &swapped), 403);
    // Nor does a body whose hash was never signed get in.
    assert_eq!(phone.call_at(&rt, wire::CALL, &asked), 403);
    // On the tailnet the connection itself is encrypted, and an older phone signs
    // the path alone.
    let tailnet = phone.at(&serve_as(&rt, &core, "100.64.0.2"));
    assert_eq!(tailnet.call_at(&rt, wire::CALL, &asked), 200);
}

#[test]
fn a_request_signed_for_another_address_is_not_the_hosts_to_answer() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    phone.pair(&rt, &core);
    assert_eq!(phone.get(&rt, wire::SNAPSHOT).0, 200);

    // Another device got the phone to ask it, and passes the signed request on here
    // from its own address.
    let relayed = |path: &str| {
        let elsewhere: SocketAddr = "192.168.1.66:8790".parse().unwrap();
        let path = wire::proof::with_address(path, &elsewhere);
        let proof = phone.proof("GET", &path);
        let request = client()
            .get(format!("{}{path}", phone.base))
            .header(wire::proof::HEADER, proof);
        rt.block_on(send(request))
    };
    for path in [wire::SNAPSHOT, HELLO] {
        let (status, body) = relayed(path);
        assert_eq!(status, 403, "{path}: {body}");
        assert!(error(&body).contains("another address"), "{path}: {body}");
    }
    // Nor one that names no address, as a phone signs over the tailnet.
    let bare = client()
        .get(format!("{}{}", phone.base, wire::SNAPSHOT))
        .header(wire::proof::HEADER, phone.proof("GET", wire::SNAPSHOT));
    assert_eq!(rt.block_on(send(bare)).0, 403);
}

#[test]
fn a_friend_cannot_take_over_the_owners_phone_with_a_request_it_passed_on() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    let home = phone.at(&serve_home(&rt, &core, PHONE));
    assert!(is_owners(&home.hello(&rt)));

    // The owner's phone signed this, and the friend's tablet sends it. It is answered as
    // the friend's, as anything from there, and changes nothing about the phone.
    let relayed = home.at(&serve_as(&rt, &core, "100.64.0.3"));
    assert!(!is_owners(&relayed.hello(&rt)));
    assert!(is_owners(&home.hello(&rt)));
}

#[test]
fn a_phone_paired_at_home_stays_the_owners_when_a_friend_passes_its_request_on() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    // Never seen on the tailnet, so nothing says yet whose it is.
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    phone.pair(&rt, &core);
    let friends = phone.at(&serve_as(&rt, &core, "100.64.0.3"));
    // Signed for the friend's own machine, or by a phone that names no address.
    let elsewhere: SocketAddr = "100.64.0.3:8790".parse().unwrap();
    for path in [
        wire::proof::with_address(wire::SNAPSHOT, &elsewhere),
        wire::SNAPSHOT.to_string(),
    ] {
        let request = client()
            .get(format!("{}{path}", friends.base))
            .header(wire::proof::HEADER, friends.proof("GET", &path));
        assert_eq!(rt.block_on(send(request)).0, 200);
        assert!(is_owners(&phone.hello(&rt)), "{path}");
    }
}

#[test]
fn a_request_passed_on_to_the_tailnet_address_from_the_home_network_is_refused() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    phone.pair(&rt, &core);
    // A device on the Wi-Fi can reach the computer's tailnet address through its home one.
    let there = phone.at(&serve_as(&rt, &core, OTHER));
    let passed_on = client()
        .get(format!("{}{}", there.base, wire::SNAPSHOT))
        .header(wire::proof::HEADER, there.proof("GET", wire::SNAPSHOT));
    let (status, body) = rt.block_on(send(passed_on));
    assert_eq!(status, 403, "{body}");
    assert!(error(&body).contains("another address"), "{body}");
    assert_eq!(there.get(&rt, wire::SNAPSHOT).0, 200, "signed for it");
}

#[test]
fn a_friends_device_is_not_kept_as_the_owners_while_nobody_is_picked() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    // The computer is tagged, so until somebody is picked no device is anybody's.
    let people = String::from_utf8(PEOPLE.to_vec()).unwrap();
    let tagged = people.replacen("\"UserID\": 100", "\"Tags\": [\"tag:host\"]", 1);
    core.set_tailscale_status(Some(tagged.clone().into_bytes()));
    share_home(&core, true);
    let tablet = device(&rt, &serve_as(&rt, &core, "100.64.0.3"), 5);
    tablet.pair(&rt, &core);
    let nobodys = |hello: Hello| {
        assert!(!hello.limited && hello.profile.is_none(), "{hello:?}");
        assert!(!hello.features.iter().any(|f| f == wire::FEATURE_HISTORY));
    };
    nobodys(tablet.hello(&rt));
    let home = tablet.at(&serve_home(&rt, &core, OTHER));
    nobodys(home.hello(&rt));
    assert_eq!(home.get(&rt, wire::HISTORY).0, 403, "as on the tailnet");

    // The tablet left the tailnet: only what was kept says whose it is.
    let gone = tagged.replace("nTablet", "nOther");
    core.set_tailscale_status(Some(gone.into_bytes()));
    core.host().tailnet(true);
    let (status, body) = home.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 403, "{body}");
    // Under the code that has a phone keep what it sent until somebody is picked.
    assert_eq!(body["core"]["Service"]["code"], wire::UNDECIDED, "{body}");
    // It is not promised the library, which it does not get either.
    assert_eq!(error(&body), anibeam_core::host::trust::unknown_person());
    core.call(Call::SetTailnetOwner { user: "100".into() })
        .unwrap();
    let hello = home.hello(&rt);
    assert_eq!(hello.profile.unwrap().name, "Friend");
}

/// #1830: a computer whose tailnet names nobody knows a paired device by its key, so the
/// person's own phone is not locked out of it.
#[test]
fn a_paired_phone_is_known_by_its_key_while_the_tailnet_names_nobody() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    core.show_pairings(true);
    let mut paired = Vec::new();
    for (at, seed) in [("100.64.0.2", 7), ("100.64.0.3", 5)] {
        let one = device(&rt, &serve_as(&rt, &core, at), seed);
        one.pair(&rt, &core);
        paired.push(one);
    }
    let [phone, tablet] = &paired[..] else {
        unreachable!()
    };
    let stopped = br#"{"BackendState": "Stopped", "Self": {"ID": "", "UserID": 0}}"#;
    core.set_tailscale_status(Some(stopped.to_vec()));
    core.host().tailnet(true);
    let mine = phone.hello(&rt);
    assert!(mine.features.iter().any(|f| f == wire::FEATURE_EDITS));
    let asked = Call::ListNotInterested;
    assert_eq!(phone.call(&rt, &asked, &asked), 200);
    assert_eq!(tablet.hello(&rt).profile.unwrap().name, "Friend");
    // Without its key it is a device like any other.
    let bare = client()
        .post(format!("{}{}", phone.base, wire::CALL))
        .json(&asked);
    assert_eq!(rt.block_on(send(bare)).0, 403);
}

/// #1830: on a computer whose Tailscale cannot be read, pairing is the way in: a phone that
/// pairs over the tailnet is the owner's there, as one that pairs at home is.
#[test]
fn a_phone_that_pairs_while_the_tailnet_cannot_be_read_is_known_by_its_key() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(b"not a status".to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    let asked = Call::ListNotInterested;
    assert_eq!(phone.call(&rt, &asked, &asked), 403);
    phone.pair(&rt, &core);
    assert_eq!(phone.call(&rt, &asked, &asked), 200);
    // The phone's first hello goes unsigned and is nobody's; asked again signed, the
    // computer offers it all that is the owner's.
    let (_, bare) = get(&rt, &format!("{}{HELLO}", phone.base));
    let offers = |features: &[String], f: &str| features.iter().any(|x| x == f);
    let bare: Hello = serde_json::from_value(bare).unwrap();
    assert!(bare.profile.is_none() && !offers(&bare.features, wire::FEATURE_TRACKERS));
    let signed = phone.hello(&rt).features;
    for f in [
        wire::FEATURE_TRACKERS,
        wire::FEATURE_EDITS,
        wire::FEATURE_PICTURES,
        wire::FEATURE_DOWNLOADS,
    ] {
        assert!(offers(&signed, f), "{f}: {signed:?}");
    }
    // A proof from before this core started may have been answered then.
    let path = phone.sent_to(wire::SNAPSHOT);
    let old = phone
        .key
        .sign(&phone.host_key, now() - 60, "old", "GET", &path);
    let request = client()
        .get(format!("{}{path}", phone.base))
        .header(wire::proof::HEADER, old);
    assert_eq!(rt.block_on(send(request)).0, 403);
    // The key alone says who asks, so another call under its proof is refused, and so is
    // one whose body was never signed.
    let swapped = Call::OpenPlayback { file: 1 };
    assert_eq!(phone.call(&rt, &asked, &swapped), 403);
    assert_eq!(phone.call_at(&rt, &phone.sent_to(wire::CALL), &asked), 403);
    // One paired before whose it is was kept is no worse off.
    let old = Device {
        key: DeviceKey::from_seed([5; 32]),
        ..phone.at(&phone.base)
    };
    anibeam_core::host::keys::pair(core.host(), &old.key.public(), "old", None).unwrap();
    assert_eq!(old.call(&rt, &asked, &asked), 200);

    // Once the tailnet can be read it says whose each is, and that stays when it stops.
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    core.host().tailnet(true);
    let tablet = old.at(&serve_as(&rt, &core, "100.64.0.3"));
    let friends = |hello: Hello| assert_eq!(hello.profile.unwrap().name, "Friend");
    friends(tablet.hello(&rt));
    let stopped = br#"{"BackendState": "Stopped", "Self": {"ID": "", "UserID": 0}}"#;
    core.set_tailscale_status(Some(stopped.to_vec()));
    core.host().tailnet(true);
    friends(tablet.hello(&rt));
    // A key never placed is not the owner's now: this computer's owner has been named.
    let third = Device {
        key: DeviceKey::from_seed([9; 32]),
        ..phone.at(&phone.base)
    };
    anibeam_core::host::keys::pair(core.host(), &third.key.public(), "third", None).unwrap();
    assert_eq!(third.call(&rt, &asked, &asked), 403);
    // Nor is one that pairs now, here or on the home network, until the tailnet says.
    third.pair(&rt, &core);
    assert_eq!(third.call(&rt, &asked, &asked), 403);
    assert!(core.host().keys.whose(&third.key.public()).is_none());
}

/// #1830: a tagged computer nobody owns is still that while its Tailscale cannot be read, so
/// a friend's phone that pairs then is not taken for the owner's.
#[test]
fn a_phone_that_pairs_with_a_computer_known_to_be_nobodys_waits_for_the_tailnet() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    let people = String::from_utf8(PEOPLE.to_vec()).unwrap();
    let tagged = people.replacen("\"UserID\": 100", "\"Tags\": [\"tag:host\"]", 1);
    core.set_tailscale_status(Some(tagged.into_bytes()));
    core.host().tailnet(true);
    core.set_tailscale_status(Some(b"not a status".to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.3"), 7);
    phone.pair(&rt, &core);
    let asked = Call::ListNotInterested;
    assert_eq!(phone.call(&rt, &asked, &asked), 403);
    assert!(core.host().keys.whose(&phone.key.public()).is_none());
    assert!(phone.hello(&rt).profile.is_none());
}

/// #1830: with a device switched off, an address the tailnet cannot name might be that one.
/// A paired phone is still known by its key, and any other device is told to wait.
#[test]
fn a_paired_phone_is_known_by_its_key_while_another_device_is_switched_off() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    common::library_show(dir.path(), &core, &c);
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    let tablet = device(&rt, &serve_as(&rt, &core, "100.64.0.3"), 5);
    tablet.pair(&rt, &core);
    // Paired where the tailnet said nothing of it: it could be the tablet.
    let unplaced = Device {
        key: DeviceKey::from_seed([9; 32]),
        ..phone.at(&phone.base)
    };
    let home = Some(anibeam_core::host::keys::Whose::default());
    anibeam_core::host::keys::pair(core.host(), &unplaced.key.public(), "old", home).unwrap();
    core.call(Call::SetTailnetDeviceTrust {
        device: "nTablet".into(),
        trusted: false,
    })
    .unwrap();
    let stopped = br#"{"BackendState": "Stopped", "Self": {"ID": "", "UserID": 0}}"#;
    core.set_tailscale_status(Some(stopped.to_vec()));
    core.host().tailnet(true);

    let asked = Call::ListNotInterested;
    assert_eq!(phone.call(&rt, &asked, &asked), 200);
    let swapped = Call::OpenPlayback { file: 1 };
    assert_eq!(phone.call(&rt, &asked, &swapped), 403, "another body");
    // Its video player signs nothing, so it plays under a ticket here too.
    let hello = phone.hello(&rt);
    assert!(hello.tickets && hello.features.iter().any(|f| f == wire::FEATURE_EDITS));
    let (_, snapshot) = phone.get(&rt, wire::SNAPSHOT);
    let snapshot: wire::Snapshot = serde_json::from_value(snapshot).unwrap();
    let file = snapshot.series[0].episodes[0].file.unwrap();
    let (status, ticket) = phone.post(&rt, &wire::tickets_query(file));
    assert_eq!(status, 200, "{ticket}");
    let ticket: wire::Ticket = serde_json::from_value(ticket).unwrap();
    let plain = wire::file_path(file);
    let under = format!("{}{plain}", wire::ticket_base(&ticket.token));
    assert_eq!(get(&rt, &format!("{}{under}", phone.base)).0, 200);
    assert_eq!(get(&rt, &format!("{}{plain}", phone.base)).0, 403);
    assert_eq!(get(&rt, &format!("{}{under}", tablet.base)).0, 403);
    assert_eq!(tablet.post(&rt, &wire::tickets_query(file)).0, 403);
    let (status, body) = tablet.get(&rt, wire::SNAPSHOT);
    assert_eq!(status, 403);
    assert!(error(&body).contains("switched off"), "{body}");
    let bare = get(&rt, &format!("{}{}", phone.base, wire::SNAPSHOT));
    for (status, body) in [unplaced.get(&rt, wire::SNAPSHOT), bare] {
        assert_eq!(status, 403, "{body}");
        assert_eq!(body["core"]["Service"]["code"], wire::UNDECIDED, "{body}");
    }
    // Switched off itself, its ticket ends with it.
    core.call(Call::SetTailnetDeviceTrust {
        device: "nPhone".into(),
        trusted: false,
    })
    .unwrap();
    assert_eq!(get(&rt, &format!("{}{under}", phone.base)).0, 403);
}

#[test]
fn a_former_owners_phone_is_not_the_new_owners() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    let people = String::from_utf8(PEOPLE.to_vec()).unwrap();
    let tagged = people.replacen("\"UserID\": 100", "\"Tags\": [\"tag:host\"]", 1);
    core.set_tailscale_status(Some(tagged.clone().into_bytes()));
    core.host().tailnet(true);
    share_home(&core, true);
    let pick = |user: &str| {
        core.call(Call::SetTailnetOwner { user: user.into() })
            .unwrap();
    };
    pick("100");
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    let home = phone.at(&serve_home(&rt, &core, PHONE));
    assert!(home.hello(&rt).profile.unwrap().owner);

    // The computer is the friend's now, and the phone has left the tailnet.
    pick("200");
    let tablet = device(&rt, &serve_as(&rt, &core, "100.64.0.3"), 5);
    let friend = tablet.hello(&rt).profile.unwrap();
    assert!(friend.owner && friend.name == "Friend", "{friend:?}");
    core.set_tailscale_status(Some(tagged.replace("nPhone", "nOther").into_bytes()));
    core.host().tailnet(true);
    let there = home.hello(&rt).profile.unwrap();
    assert!(!there.owner && there.name == "Owner", "{there:?}");
}

#[test]
fn a_computer_that_was_tagged_does_not_go_by_its_old_pick() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, _c) = common::open_core();
    let people = String::from_utf8(PEOPLE.to_vec()).unwrap();
    let tagged = people.replacen("\"UserID\": 100", "\"Tags\": [\"tag:host\"]", 1);
    core.set_tailscale_status(Some(tagged.into_bytes()));
    core.host().tailnet(true);
    share_home(&core, true);
    core.call(Call::SetTailnetOwner { user: "200".into() })
        .unwrap();
    let tablet = device(&rt, &serve_as(&rt, &core, "100.64.0.3"), 5);
    tablet.pair(&rt, &core);
    assert!(tablet.hello(&rt).profile.unwrap().owner);

    // Signed in as the owner now, which the tailnet says once.
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    core.host().tailnet(true);
    // Then Tailscale is stopped: it runs, and names nobody.
    let stopped = br#"{"BackendState": "Stopped", "Self": {"ID": "", "UserID": 0}}"#;
    core.set_tailscale_status(Some(stopped.to_vec()));
    core.host().tailnet(true);
    let friends = |hello: Hello| {
        let profile = hello.profile.unwrap();
        assert!(!profile.owner && profile.name == "Friend", "{profile:?}");
    };
    friends(tablet.at(&serve_home(&rt, &core, OTHER)).hello(&rt));

    // After a restart that cannot read it at all, too.
    drop(core);
    let paths = anibeam_core::CorePaths::under(dir.path());
    let secrets = anibeam_core::trackers::Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_secrets(paths, secrets).unwrap();
    core.use_own_qbittorrent(None);
    core.set_tailscale_status(Some(b"{}".to_vec()));
    anibeam_core::host::sync(core.host());
    friends(tablet.at(&serve_home(&rt, &core, OTHER)).hello(&rt));
}

#[test]
fn a_phone_that_moved_to_another_account_with_the_computer_is_still_the_owners() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    let home = phone.at(&serve_home(&rt, &core, PHONE));
    let is_owner = |d: &Device| d.hello(&rt).profile.is_none_or(|p| p.owner);
    assert!(is_owner(&home));

    // Both are in another tailnet now, where each has a new id and a new user.
    let moved = |phone: &str| {
        let status = format!(
            r#"{{"Self": {{"ID": "nSelf2", "UserID": 300, "TailscaleIPs": ["100.64.0.1"]}},
                "Peer": {{"nodekey:cc": {{"ID": "{phone}", "HostName": "pixel", "UserID": 300,
                    "TailscaleIPs": ["100.64.0.9"]}}}},
                "User": {{"300": {{"ID": 300, "LoginName": "new@example.com", "DisplayName": "New"}}}}}}"#
        );
        core.set_tailscale_status(Some(status.into_bytes()));
        core.host().tailnet(true);
    };
    moved("nPhone2");
    // One request over the new tailnet tells the computer.
    let tailnet = home.at(&serve_as(&rt, &core, "100.64.0.9"));
    assert!(is_owner(&tailnet));
    assert!(is_owner(&home));

    // Moved again, and only ever at home since: pairing there does it.
    moved("nPhone3");
    home.pair(&rt, &core);
    assert!(is_owner(&home));
}

/// Opens `path` at `base` and reads the first bytes of the answer.
fn start_reading(base: &str, path: &str) -> std::net::TcpStream {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(base.trim_start_matches("http://")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
    let mut first = [0u8; 12];
    s.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"HTTP/1.1 200");
    s
}

/// How many more bytes come until the answer ends or breaks off.
fn rest(mut s: std::net::TcpStream) -> u64 {
    let mut buf = vec![0u8; 1 << 20];
    let mut all = 0;
    while let Ok(n) = std::io::Read::read(&mut s, &mut buf) {
        if n == 0 {
            break;
        }
        all += n as u64;
    }
    all
}

/// An episode far bigger than what two sockets hold, so its answer is still being sent.
const EPISODE: u64 = 512 << 20;

fn big_episode(dir: &std::path::Path, core: &Core, c: &events::Collector) {
    let show = common::library_show(dir, core, c);
    for file in std::fs::read_dir(show).unwrap() {
        let file = std::fs::File::options()
            .write(true)
            .open(file.unwrap().path());
        file.unwrap().set_len(EPISODE).unwrap();
    }
}

#[test]
fn an_episode_still_playing_ends_when_its_phone_is_unpaired() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    big_episode(dir.path(), &core, &c);
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    phone.pair(&rt, &core);
    let (_, ticket) = phone.post(&rt, &wire::tickets_query(1));
    let ticket: wire::Ticket = serde_json::from_value(ticket).unwrap();
    let path = format!("{}{}", wire::ticket_base(&ticket.token), wire::file_path(1));
    let playing = start_reading(&phone.base, &path);
    let key = phone.key.public();
    core.call(Call::UnpairDevice { key }).unwrap();
    // The answer asks again once a second.
    std::thread::sleep(Duration::from_millis(1200));
    let sent = rest(playing);
    assert!(sent < EPISODE / 2, "{sent} bytes after it was unpaired");
}

#[test]
fn an_episode_still_playing_ends_when_sharing_is_switched_off() {
    let (dir, core, c) = common::open_core();
    big_episode(dir.path(), &core, &c);
    core.set_host_bind(Some("127.0.0.1:0".into()));
    let share = |on: bool| {
        let Reply::Preferences { mut preferences } = core.call(Call::GetPreferences).unwrap()
        else {
            panic!()
        };
        preferences.share_over_tailscale = on;
        core.call(Call::SetPreferences { preferences }).unwrap();
    };
    share(true);
    let start = std::time::Instant::now();
    let base = loop {
        if let Some(url) = core.host().status().urls.first() {
            break url.clone();
        }
        assert!(start.elapsed() < Duration::from_secs(10), "never served");
        std::thread::sleep(Duration::from_millis(20));
    };
    let playing = start_reading(&base, &wire::file_path(1));
    share(false);
    // What stops gets two seconds to finish what it was sending.
    std::thread::sleep(Duration::from_secs(3));
    let sent = rest(playing);
    assert!(sent < EPISODE / 2, "{sent} bytes after it was switched off");
}

#[test]
fn the_hello_signs_its_clock_over_the_nonce_it_was_asked_with() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    let ask = |phone: &Device| -> Hello {
        serde_json::from_value(phone.get(&rt, &wire::hello_query("n1")).1).unwrap()
    };
    let signed = |h: &Hello, nonce: &str| wire::proof::hello_sealed(&h.key, nonce, h.now, &h.seal);
    let limited = ask(&phone);
    assert!(limited.limited && signed(&limited, "n1") && !signed(&limited, "n2"));
    phone.pair(&rt, &core);
    let full = ask(&phone);
    assert!(!full.limited && signed(&full, "n1"));
    assert_eq!(phone.hello(&rt).seal, "", "nothing asked, nothing signed");
}

/// The owner's own phone, paired and signing, from the address the tailnet has it at: over
/// the tailnet it is given the history, on the home network's listener only the library.
#[test]
fn the_history_is_not_given_on_the_home_network() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(PEOPLE.to_vec()));
    share_home(&core, true);
    let phone = device(&rt, &serve_home(&rt, &core, "100.64.0.2"), 7);
    phone.pair(&rt, &core);
    // This also has the tailnet read, so what follows is not refused for want of that.
    let tailnet = phone.at(&serve_as(&rt, &core, "100.64.0.2"));
    assert_eq!(tailnet.get(&rt, wire::HISTORY).0, 200);
    assert_eq!(phone.get(&rt, wire::SNAPSHOT).0, 200);
    let (status, body) = phone.get(&rt, wire::HISTORY);
    assert_eq!(status, 403, "{body}");
    assert!(error(&body).contains("watch history"), "{body}");
    let hello = phone.hello(&rt);
    assert!(!hello.features.iter().any(|f| f == wire::FEATURE_HISTORY));
}

#[test]
fn downloads_and_trackers_are_taken_over_the_tailnet_only() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    share_home(&core, true);
    let home = device(&rt, &serve_home(&rt, &core, PHONE), 7);
    home.pair(&rt, &core);
    let call = Call::GetTrackers;
    assert_eq!(home.call(&rt, &call, &call), 403);
    let tailnet = home.at(&serve_as(&rt, &core, "100.64.0.2"));
    assert_eq!(tailnet.call(&rt, &call, &call), 200);
    let hello = tailnet.hello(&rt);
    for feature in [
        wire::FEATURE_DOWNLOADS,
        wire::FEATURE_FILMS,
        wire::FEATURE_TORRENTS,
        wire::FEATURE_TRACKERS,
    ] {
        assert!(hello.features.iter().any(|f| f == feature), "{feature}");
    }
}
