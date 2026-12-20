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
use axum::extract::connect_info::MockConnectInfo;

const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true,
                       "TailscaleIPs": ["100.64.0.2"]}
    }
}"#;

/// The phone on the home network, and another device beside it.
const PHONE: &str = "192.168.1.20";
const OTHER: &str = "192.168.1.21";

fn serve_as(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    let from: SocketAddr = format!("{from}:40000")
        .parse()
        .or_else(|_| format!("[{from}]:40000").parse())
        .unwrap();
    let app = core.host_router().layer(MockConnectInfo(from));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

/// Served as a home network listener would be: whatever address a request
/// claims there, it came from the home network.
fn serve_home(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    let from: SocketAddr = format!("{from}:40000").parse().unwrap();
    let app = core
        .host_router()
        .layer(axum::Extension(anibeam_host::server::HomeListener))
        .layer(MockConnectInfo(from));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

fn share_home(core: &Core, on: bool) {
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

    async fn signed(&self, method: reqwest::Method, path: &str) -> (u16, serde_json::Value) {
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
        wire::FEATURE_HISTORY,
        wire::FEATURE_DOWNLOADS,
        wire::FEATURE_STREAM,
    ] {
        assert!(hello.features.iter().any(|f| f == feature), "{feature}");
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
    anibeam_core::host::keys::pair(core.host(), &phone.key.public(), "pixel").unwrap();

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
    // home address, it is judged as off the tailnet: unpaired, it is refused.
    let spoofed = serve_home(&rt, &core, "100.64.0.2");
    for route in [HELLO, wire::SNAPSHOT, wire::HISTORY] {
        let (status, body) = get(&rt, &format!("{spoofed}{route}"));
        assert_eq!(status, 403, "{route}: {body}");
    }
    // A home address there still gets the limited hello, and says tickets once paired.
    let lan = serve_home(&rt, &core, PHONE);
    let (status, body) = get(&rt, &format!("{lan}{HELLO}"));
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["limited"], true, "{body}");
    assert_eq!(get(&rt, &format!("{lan}{}", wire::SNAPSHOT)).0, 403);
}
