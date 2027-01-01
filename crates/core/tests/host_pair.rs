//! Pairing end to end through the host's real routes (#557): a device on the
//! tailnet asks, both sides see the same code, and the key is kept only once
//! both trusted.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anibeam_core::*;
use anibeam_host_api::proof::DeviceKey;
use anibeam_host_api::{self as api, HELLO, Hello, pair};
use axum::extract::connect_info::MockConnectInfo;

const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true, "UserID": 100,
                       "TailscaleIPs": ["100.64.0.2"]}
    }
}"#;

fn serve_as(rt: &tokio::runtime::Runtime, core: &Arc<Core>, from: &str) -> String {
    let from: SocketAddr = format!("{from}:40000").parse().unwrap();
    let app = core.host_router().layer(MockConnectInfo(from));
    rt.block_on(async {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await });
        format!("http://{at}")
    })
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[derive(Clone)]
struct Device {
    key: DeviceKey,
    base: String,
    host_key: String,
    /// Counts the proofs' nonces, shared by its clones: each is good once.
    n: Arc<AtomicU32>,
}

impl Device {
    /// The device's Trust, held open until the pairing ends.
    async fn trust(self, host_nonce: String) -> (u16, serde_json::Value) {
        self.post(&api::pair_answer_query(&host_nonce, true)).await
    }

    /// A signed `POST` of `path`: the status and the JSON answer.
    async fn post(&self, path: &str) -> (u16, serde_json::Value) {
        let n = self.n.fetch_add(1, Ordering::Relaxed) + 1;
        let proof = self
            .key
            .sign(&self.host_key, now(), &format!("n{n}"), "POST", path);
        let r = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap()
            .post(format!("{}{path}", self.base))
            .header(api::proof::HEADER, proof)
            .send()
            .await
            .unwrap();
        let status = r.status().as_u16();
        (status, r.json().await.unwrap_or_default())
    }
}

fn device(rt: &tokio::runtime::Runtime, base: &str, seed: u8) -> Device {
    let hello: Hello = rt.block_on(async {
        reqwest::get(format!("{base}{HELLO}"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    });
    assert!(hello.features.iter().any(|f| f == api::FEATURE_PAIR));
    Device {
        key: DeviceKey::from_seed([seed; 32]),
        base: base.to_string(),
        host_key: hello.key,
        n: Arc::default(),
    }
}

/// Starts and reveals. Answers the device's code and the host nonce.
async fn ask(d: &Device, nonce_seed: u8) -> (String, String) {
    let nonce = pair::nonce([nonce_seed; 32]);
    let me = d.key.public();
    let commit = pair::commit(&me, &d.host_key, &nonce);
    let (status, started) = d.post(&api::pair_start_query(&commit, "Pixel 10")).await;
    assert_eq!(status, 200, "{started}");
    let host_nonce = started["host_nonce"].as_str().unwrap().to_string();
    let (status, body) = d.post(&api::pair_reveal_query(&nonce)).await;
    assert_eq!(status, 200, "{body}");
    (
        pair::code(&me, &d.host_key, &nonce, &host_nonce),
        host_nonce,
    )
}

fn request(core: &Core) -> Option<PairRequest> {
    match core.call(Call::GetPairRequest).unwrap() {
        Reply::PairRequest { request } => request,
        other => panic!("{other:?}"),
    }
}

fn paired(core: &Core) -> Vec<PairedDevice> {
    match core.call(Call::ListPairedDevices).unwrap() {
        Reply::PairedDevices { devices } => devices,
        other => panic!("{other:?}"),
    }
}

#[test]
fn both_sides_see_one_code_and_trusting_on_both_keeps_the_key() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);

    let (code, host_nonce) = rt.block_on(ask(&phone, 1));
    let shown = request(&core).expect("the dialog has a request");
    assert_eq!(shown.code, code, "the computer shows the phone's code");
    assert_eq!(shown.name, "Pixel 10");
    common::wait_for(
        &events,
        |e| matches!(e.body, EventBody::PairRequested { .. }),
        Duration::from_secs(5),
    );

    // The phone trusts and waits; the person here trusts a moment later.
    let waiting = rt.spawn(phone.clone().trust(host_nonce));
    std::thread::sleep(Duration::from_millis(300));
    assert!(paired(&core).is_empty(), "nothing kept on one side's word");
    core.call(Call::AnswerPairRequest {
        id: shown.id,
        trust: true,
    })
    .unwrap();
    let (status, outcome) = rt.block_on(waiting).unwrap();
    assert_eq!((status, outcome["paired"].as_bool()), (200, Some(true)));
    let kept = paired(&core);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].key, phone.key.public());
    assert_eq!(kept[0].name, "Pixel 10");
    assert!(request(&core).is_none());

    // Unpairing forgets it.
    core.call(Call::UnpairDevice {
        key: phone.key.public(),
    })
    .unwrap();
    assert!(paired(&core).is_empty());
}

#[test]
fn a_refusal_here_keeps_nothing_and_a_second_device_waits_its_turn() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let base = serve_as(&rt, &core, "100.64.0.2");
    let phone = device(&rt, &base, 7);
    let other = device(&rt, &base, 8);

    let (_, host_nonce) = rt.block_on(ask(&phone, 1));
    // Someone else asking meanwhile is told to wait.
    let nonce = pair::nonce([3; 32]);
    let commit = pair::commit(&other.key.public(), &other.host_key, &nonce);
    let (status, _) = rt.block_on(other.post(&api::pair_start_query(&commit, "Other")));
    assert_eq!(status, 409);
    // Nor can it answer for the phone's pairing.
    let (status, _) = rt.block_on(other.post(&api::pair_answer_query(&host_nonce, true)));
    assert_eq!(status, 410);

    let id = request(&core).unwrap().id;
    core.call(Call::AnswerPairRequest { id, trust: false })
        .unwrap();
    let (status, _) = rt.block_on(phone.post(&api::pair_answer_query(&host_nonce, true)));
    assert_eq!(status, 410, "the pairing is over");
    assert!(paired(&core).is_empty());
}

#[test]
fn an_unsigned_request_cannot_pair() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let base = serve_as(&rt, &core, "100.64.0.2");
    let status = rt.block_on(async {
        reqwest::Client::new()
            .post(format!("{base}{}", api::pair_start_query("00", "x")))
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    });
    assert_eq!(status, 403);
}

/// Waits until the pairing is over, and answers whether it paired.
fn ended(events: &events::Collector) -> bool {
    let e = common::wait_for(
        events,
        |e| matches!(e.body, EventBody::PairRequestEnded { .. }),
        Duration::from_secs(5),
    );
    matches!(e.body, EventBody::PairRequestEnded { paired: true, .. })
}

#[test]
fn a_device_takes_its_trust_back_while_the_computer_has_not_answered() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    let (_, host_nonce) = rt.block_on(ask(&phone, 1));
    let id = request(&core).unwrap().id;

    let waiting = rt.spawn(phone.clone().trust(host_nonce.clone()));
    std::thread::sleep(Duration::from_millis(300));
    let (status, outcome) = rt.block_on(phone.post(&api::pair_answer_query(&host_nonce, false)));
    assert_eq!((status, outcome["paired"].as_bool()), (200, Some(false)));
    let (status, outcome) = rt.block_on(waiting).unwrap();
    assert_eq!((status, outcome["paired"].as_bool()), (200, Some(false)));
    assert!(!ended(&events));
    assert!(
        core.call(Call::AnswerPairRequest { id, trust: true })
            .is_err()
    );
    assert!(paired(&core).is_empty());
}

#[test]
fn a_device_that_hangs_up_after_its_trust_is_not_paired() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    let (_, host_nonce) = rt.block_on(ask(&phone, 1));
    let id = request(&core).unwrap().id;

    let waiting = rt.spawn(phone.clone().trust(host_nonce));
    std::thread::sleep(Duration::from_millis(300));
    assert!(request(&core).is_some(), "held, so it still waits");
    waiting.abort();
    assert!(!ended(&events), "the dialog closes as the device goes");
    assert!(request(&core).is_none());
    assert!(
        core.call(Call::AnswerPairRequest { id, trust: true })
            .is_err()
    );
    assert!(paired(&core).is_empty());

    // It counts as a pairing that failed: the next one waits.
    let nonce = pair::nonce([2; 32]);
    let commit = pair::commit(&phone.key.public(), &phone.host_key, &nonce);
    let (status, _) = rt.block_on(phone.post(&api::pair_start_query(&commit, "Pixel 10")));
    assert_eq!(status, 429);
}

#[test]
fn a_device_unpaired_before_its_retry_is_not_told_it_paired() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    core.show_pairings(true);
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    let (_, host_nonce) = rt.block_on(ask(&phone, 1));
    let id = request(&core).unwrap().id;
    let waiting = rt.spawn(phone.clone().trust(host_nonce.clone()));
    std::thread::sleep(Duration::from_millis(300));
    core.call(Call::AnswerPairRequest { id, trust: true })
        .unwrap();
    rt.block_on(waiting).unwrap();

    // A device that lost that answer asks again and hears it, until it is unpaired.
    let (status, outcome) = rt.block_on(phone.clone().trust(host_nonce.clone()));
    assert_eq!((status, outcome["paired"].as_bool()), (200, Some(true)));
    core.call(Call::UnpairDevice {
        key: phone.key.public(),
    })
    .unwrap();
    let (status, _) = rt.block_on(phone.clone().trust(host_nonce));
    assert_eq!(status, 410);
    assert!(paired(&core).is_empty());
}

#[test]
fn a_computer_with_no_window_open_refuses_a_pairing_at_once() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _events) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let phone = device(&rt, &serve_as(&rt, &core, "100.64.0.2"), 7);
    let nonce = pair::nonce([3; 32]);
    let commit = pair::commit(&phone.key.public(), &phone.host_key, &nonce);
    for _ in 0..2 {
        let (status, body) = rt.block_on(phone.post(&api::pair_start_query(&commit, "Pixel 10")));
        assert_eq!(status, api::PAIR_NO_WINDOW, "{body}");
        assert_eq!(
            body["error"].as_str(),
            Some(i18n::tr("core-pair-no-window", &[]).as_str())
        );
    }
    assert!(request(&core).is_none());

    // Refused is not failed: with a window open the same device pairs at once.
    core.show_pairings(true);
    rt.block_on(ask(&phone, 1));
    assert!(request(&core).is_some());
}
