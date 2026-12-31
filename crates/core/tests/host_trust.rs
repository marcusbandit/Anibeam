//! Who the tailnet host answers, end to end through its real routes. The
//! asking address is set per server with axum's `MockConnectInfo`, so a
//! request "from" a tailnet phone, a switched-off device or the local network
//! runs every check a real one would, on loopback, with no tailnet at all.

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anibeam_core::*;
use axum::extract::connect_info::MockConnectInfo;

const STATUS: &[u8] = br#"{
    "Self": {"ID": "nSelf", "HostName": "desk", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
    "Peer": {
        "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true, "UserID": 100,
                       "TailscaleIPs": ["100.70.1.2", "fd7a:115c:a1e0::2"]},
        "nodekey:bb": {"ID": "nLaptop", "HostName": "laptop", "OS": "linux", "Online": false, "UserID": 100,
                       "TailscaleIPs": ["100.64.0.6"]}
    }
}"#;

/// Serves the host's router on loopback as if every request came from `from`,
/// and gives its base URL.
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

/// The status and the error text of a GET.
fn get(rt: &tokio::runtime::Runtime, url: &str) -> (u16, String) {
    rt.block_on(async {
        let r = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap()
            .get(url)
            .send()
            .await
            .unwrap();
        let status = r.status().as_u16();
        let body: serde_json::Value = r.json().await.unwrap_or_default();
        (
            status,
            body["error"].as_str().unwrap_or_default().to_string(),
        )
    })
}

fn devices_now(core: &Core) -> Vec<TailnetDevice> {
    match core.call(Call::ListTailnetDevices).unwrap() {
        Reply::TailnetDevices { devices, .. } => devices,
        other => panic!("{other:?}"),
    }
}

/// The list once the read it starts has landed: the call itself never waits
/// on `tailscale`, so the first answer can be the empty one from before.
fn devices(core: &Core) -> Vec<TailnetDevice> {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let list = devices_now(core);
        if !list.is_empty() || std::time::Instant::now() > deadline {
            return list;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn every_tailnet_device_is_answered_until_it_is_switched_off() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let hello = anibeam_host_api::HELLO;

    // Trusted by default: both devices are on, and both are answered.
    let listed = devices(&core);
    assert_eq!(
        listed
            .iter()
            .map(|d| (d.id.as_str(), d.name.as_str(), d.trusted))
            .collect::<Vec<_>>(),
        [("nLaptop", "laptop", true), ("nPhone", "pixel", true)]
    );
    let phone = serve_as(&rt, &core, "100.70.1.2");
    let phone6 = serve_as(&rt, &core, "fd7a:115c:a1e0::2");
    let laptop = serve_as(&rt, &core, "100.64.0.6");
    let stranger = serve_as(&rt, &core, "100.99.9.9");
    assert_eq!(get(&rt, &format!("{phone}{hello}")).0, 200);
    assert_eq!(get(&rt, &format!("{stranger}{hello}")).0, 200);

    // Switched off: every route refuses it, on each of its addresses, and
    // says why. The other device is still answered.
    core.call(Call::SetTailnetDeviceTrust {
        device: "nPhone".into(),
        trusted: false,
    })
    .unwrap();
    for route in [
        hello.to_string(),
        anibeam_host_api::SNAPSHOT.to_string(),
        anibeam_host_api::file_path(1),
        anibeam_host_api::hls_path(1, 720, None, None),
        anibeam_host_api::poster_path(1),
        "/no/such/route".to_string(),
    ] {
        for base in [&phone, &phone6] {
            let (status, why) = get(&rt, &format!("{base}{route}"));
            assert_eq!(status, 403, "{base}{route}");
            assert!(why.contains("switched off"), "{why}");
        }
    }
    let posted = rt.block_on(async {
        reqwest::Client::new()
            .post(format!("{phone}{}", anibeam_host_api::CALL))
            .header("content-type", "application/json")
            .body(r#"{"MarkEpisode":{"series":1,"episode":1.0}}"#)
            .send()
            .await
            .unwrap()
            .status()
            .as_u16()
    });
    assert_eq!(posted, 403, "a playback call from a switched-off device");
    assert_eq!(get(&rt, &format!("{laptop}{hello}")).0, 200);
    assert!(!devices(&core).iter().any(|d| d.id == "nPhone" && d.trusted));

    // With a device off, an address the tailnet cannot place might be it.
    assert_eq!(get(&rt, &format!("{stranger}{hello}")).0, 403);

    // A save of the whole preferences, from a page holding a copy made
    // before the switch, leaves the device off.
    let Reply::Preferences { mut preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!()
    };
    assert_eq!(preferences.tailnet_switched_off, ["nPhone"]);
    preferences.tailnet_switched_off.clear();
    core.call(Call::SetPreferences { preferences }).unwrap();
    assert_eq!(get(&rt, &format!("{phone}{hello}")).0, 403);

    // It stays off for the next core on the same data, from its first request.
    let paths = CorePaths::under(dir.path());
    let secrets = anibeam_core::trackers::Secrets::file_only(paths.secrets_path());
    let again = Core::open_with_secrets(paths, secrets).unwrap();
    again.use_own_qbittorrent(None);
    anibeam_core::host::sync(again.host());
    again.set_tailscale_status(Some(STATUS.to_vec()));
    let reopened = serve_as(&rt, &again, "100.70.1.2");
    assert_eq!(get(&rt, &format!("{reopened}{hello}")).0, 403);

    // Switched back on, it is answered again.
    core.call(Call::SetTailnetDeviceTrust {
        device: "nPhone".into(),
        trusted: true,
    })
    .unwrap();
    assert_eq!(get(&rt, &format!("{phone}{hello}")).0, 200);
    assert!(devices(&core).iter().all(|d| d.trusted));
}

#[test]
fn nothing_off_the_tailnet_is_answered_but_this_machine() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    let hello = anibeam_host_api::HELLO;
    for from in ["192.168.1.20", "10.0.2.2", "fe80::1", "8.8.8.8"] {
        let base = serve_as(&rt, &core, from);
        let (status, why) = get(&rt, &format!("{base}{hello}"));
        assert_eq!(status, 403, "{from}");
        assert!(why.contains("tailnet"), "{why}");
    }
    for from in ["127.0.0.1", "::1", "100.64.0.1"] {
        let base = serve_as(&rt, &core, from);
        assert_eq!(get(&rt, &format!("{base}{hello}")).0, 200, "{from}");
    }
}

/// #1835: what a proxy on this machine passes on arrives from this machine, whoever sent
/// it, so it is not answered as the owner's. A proxy pointed at the tailnet address
/// arrives from that address.
#[test]
fn a_request_passed_on_by_a_proxy_here_is_not_this_machines_own() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(STATUS.to_vec()));
    // The tailnet as read is what names this machine's own address.
    devices(&core);
    let ask = |method: &str, url: String, header: Option<(&str, &str)>| {
        let method = reqwest::Method::from_bytes(method.as_bytes()).unwrap();
        let mut request = reqwest::Client::new().request(method, url);
        if let Some((name, value)) = header {
            request = request.header(name, value);
        }
        rt.block_on(async {
            let r = request.send().await.unwrap();
            let status = r.status().as_u16();
            let body: serde_json::Value = r.json().await.unwrap_or_default();
            (
                status,
                body["error"].as_str().unwrap_or_default().to_string(),
            )
        })
    };
    let refused = (
        403,
        anibeam_core::i18n::tr("core-host-through-proxy", &[]).to_string(),
    );
    let file = anibeam_host_api::file_path(1);
    let ticketed = format!("{}token{file}", anibeam_host_api::TICKET_PREFIX);
    let routes = [
        ("GET", anibeam_host_api::HELLO),
        ("GET", anibeam_host_api::SNAPSHOT),
        ("GET", file.as_str()),
        ("GET", ticketed.as_str()),
        ("POST", anibeam_host_api::CALL),
        ("POST", anibeam_host_api::RECEIVE),
    ];
    for from in ["127.0.0.1", "::1", "::ffff:127.0.0.1", "100.64.0.1"] {
        let base = serve_as(&rt, &core, from);
        for header in [
            ("Forwarded", "for=198.51.100.7"),
            ("Via", "1.1 proxy.example.com"),
            ("X-Forwarded-For", "198.51.100.7"),
            ("X-Real-IP", "198.51.100.7"),
            ("Tailscale-User-Login", "friend@example.com"),
        ] {
            for (method, route) in routes {
                assert_eq!(
                    ask(method, format!("{base}{route}"), Some(header)),
                    refused,
                    "{method} {route} from {from} with {}",
                    header.0
                );
            }
        }
        // The app and the CLI here send none of them.
        for route in [anibeam_host_api::HELLO, anibeam_host_api::SNAPSHOT] {
            assert_eq!(ask("GET", format!("{base}{route}"), None).0, 200, "{from}");
        }
    }
    // Another device is answered as itself, whatever passed its request on.
    let laptop = serve_as(&rt, &core, "100.64.0.6");
    let hello = format!("{laptop}{}", anibeam_host_api::HELLO);
    let header = ("X-Forwarded-For", "198.51.100.7");
    assert_eq!(ask("GET", hello, Some(header)).0, 200);
}

/// #1835: before `tailscale status` has been read, this machine's addresses are known from
/// its interfaces, and a proxy's request from one of them is refused all the same.
#[test]
fn a_proxy_here_is_known_before_the_tailnet_is_read() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(b"tailscale is not running".to_vec()));
    let mine = anibeam_foundation::machine::local_addresses();
    for from in mine.iter().filter(|ip| !ip.is_loopback()) {
        let base = serve_as(&rt, &core, &from.to_string());
        let url = format!("{base}{}", anibeam_host_api::HELLO);
        let (status, body) = rt.block_on(async {
            let request = reqwest::Client::new().get(url);
            let r = request.header("X-Forwarded-For", "198.51.100.7");
            let r = r.send().await.unwrap();
            let status = r.status().as_u16();
            (status, r.json::<serde_json::Value>().await.unwrap())
        });
        assert_eq!(status, 403);
        let why = anibeam_core::i18n::tr("core-host-through-proxy", &[]);
        assert_eq!(body["error"], why.to_string());
    }
}

/// A tailnet that cannot be read is no list, not an empty one, so the phone
/// keeps what it had; and that answer is not kept, so the next ask reads again.
#[test]
fn a_tailnet_that_cannot_be_read_gives_no_list_and_is_not_kept() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, core, _c) = common::open_core();
    core.set_tailscale_status(Some(b"tailscale is not running".to_vec()));
    let base = serve_as(&rt, &core, "127.0.0.1");
    let peers = format!("{base}{}", anibeam_host_api::PEERS);
    let (status, why) = get(&rt, &peers);
    assert_eq!(status, 503);
    assert!(why.contains("tailnet"), "{why}");

    // No device online, so nothing off this machine is asked.
    let alone = br#"{"Self": {"ID": "nSelf", "TailscaleIPs": ["100.64.0.1"]}, "Peer": {}}"#;
    core.set_tailscale_status(Some(alone.to_vec()));
    assert_eq!(get(&rt, &peers).0, 200);
}
