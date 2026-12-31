//! Who the host answers. Tailscale is a trusted network: every device on the tailnet is
//! trusted by default, and the person can switch any one of them off in Settings > Phone
//! app (#313). This machine itself is always trusted. Anything else gets nothing.
//!
//! The decision is a pure function of the asking address, the switched-off devices and
//! what `tailscale status --json` says the tailnet holds, so every case is tested without
//! a network. The host asks it for every request, before any route runs.
//!
//! Who asks follows the device too (#631): a device belongs to a Tailscale user, and the
//! host answers that person's own profile ([`asker`]). This machine and the devices of the
//! person it belongs to are the owner's. While the host does not know whose this machine
//! is, no other device is taken for the owner's (#1830): it reads the library and no more.
//!
//! With "Share on home network" on (#558), a device on this machine's home network is
//! answered as far as pairing and no further ([`limited`]): its hello and the pairing
//! routes. Once paired, its signed requests are answered as a paired device's anywhere.
//!
//! Trust follows the address a request comes from, as Tailscale delivers it. A device that
//! forwards other traffic onto the tailnet (a subnet router that rewrites the source, a
//! proxy on a trusted device) makes that traffic look like its own, so it is trusted as
//! that device is.
//!
//! No proxy may sit in front of the host port on this machine: what it passes on arrives
//! from this machine, which is the owner, whoever sent it (#1835). A request from here that
//! says it was passed on ([`forwarded`]) is refused. A proxy that adds none of the headers
//! looked for, such as a plain TCP forward or an nginx `proxy_pass` that does not set one
//! of them, cannot be told from the app or the CLI here, and whoever is behind it is
//! answered as the owner.

use std::net::IpAddr;

use super::addr;
use anibeam_foundation::trust::{Asker, TailnetUser};
use axum::http::HeaderMap;

/// A device on the tailnet, as `tailscale status --json` names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Peer {
    /// Tailscale's stable node id, which outlives a changed address or name.
    pub id: String,
    /// The machine's own name ("pixel-10").
    pub name: String,
    /// The operating system Tailscale reports ("android", "linux").
    pub os: String,
    pub online: bool,
    pub ips: Vec<IpAddr>,
    /// Talking to this machine now with no direct address and a home relay:
    /// Tailscale carries it through DERP. An idle device has no direct
    /// address either, so it is not counted.
    pub relayed: bool,
    /// The Tailscale user the device belongs to, by Tailscale's user id.
    pub user: Option<String>,
    /// Tagged in the tailnet's ACLs: such a device belongs to the tailnet, not to a person.
    pub tagged: bool,
}

/// This machine's tailnet addresses and every other device on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tailnet {
    pub me: Vec<IpAddr>,
    pub peers: Vec<Peer>,
    /// The Tailscale user this machine belongs to. None for a tagged machine, which
    /// belongs to no person, so the host cannot tell whose computer it is, until the
    /// person names the user that is theirs ([`Tailnet::owned_by`], #663).
    pub me_user: Option<String>,
    /// This machine is tagged in the tailnet's ACLs, so the status names no person
    /// as its own.
    pub me_tagged: bool,
    /// Every user the status names, by id.
    pub users: Vec<TailnetUser>,
    /// Tailscale is up, so a device the status does not list is not on the tailnet.
    pub running: bool,
}

impl Tailnet {
    pub fn peer(&self, ip: IpAddr) -> Option<&Peer> {
        self.peers.iter().find(|p| p.ips.contains(&ip))
    }

    pub fn user(&self, id: &str) -> Option<&TailnetUser> {
        self.users.iter().find(|u| u.id == id)
    }

    /// Whether the status says whose this machine is: a person's, or tagged. A stopped
    /// or signed out Tailscale says neither.
    pub fn says_whose(&self) -> bool {
        self.me_user.is_some() || self.me_tagged
    }

    /// Whether the device with the id `node` is on this tailnet no more.
    pub fn lacks(&self, node: &str) -> bool {
        self.running && self.says_whose() && self.peers.iter().all(|p| p.id != node)
    }

    /// The person this machine belongs to, when the status names them.
    pub fn owner(&self) -> Option<&TailnetUser> {
        self.me_user.as_deref().and_then(|id| self.user(id))
    }

    /// This tailnet with a tagged machine's owner taken from `picked`, the Tailscale
    /// user id the person named as theirs (#663), so profiles work there as on an
    /// untagged one. An untagged machine reads its user from the status and keeps it;
    /// an empty pick leaves a tagged one with nobody.
    pub fn owned_by(mut self, picked: &str) -> Tailnet {
        if self.me_tagged {
            self.me_user = Some(picked.to_string()).filter(|id| !id.is_empty());
        }
        self
    }
}

/// Who is asking from `from`. `tailnet` is None when `tailscale status` has never been
/// read: the host then does not know whose computer it is, so nobody but this machine is
/// the owner. The same goes for a status that names no user for this machine.
pub fn asker(from: IpAddr, tailnet: Option<&Tailnet>) -> Asker {
    let from = canonical(from);
    if from.is_loopback() {
        return Asker::Owner;
    }
    let Some(t) = tailnet else {
        return Asker::Undecided;
    };
    if t.me.contains(&from) {
        return Asker::Owner;
    }
    whose(t, t.peer(from))
}

/// Whose profile a device of the tailnet is answered with: the asker it makes, by the
/// rules of [`asker`]. Settings lists each device under that person (#633).
pub fn whose(t: &Tailnet, peer: Option<&Peer>) -> Asker {
    let Some(me) = t.me_user.as_deref() else {
        return Asker::Undecided;
    };
    // A tagged device belongs to the tailnet rather than to anyone: the owner's.
    if peer.is_some_and(|p| p.tagged) {
        return Asker::Owner;
    }
    match peer.and_then(|p| p.user.as_deref()) {
        Some(user) if user == me => Asker::Owner,
        Some(user) => Asker::Person(t.user(user).cloned().unwrap_or(TailnetUser {
            id: user.to_string(),
            ..TailnetUser::default()
        })),
        None => Asker::Unknown,
    }
}

/// Whether a device is known to be the owner's, and why not. An episode it sends (#1779)
/// writes a file, and the watch history computers exchange (#561) is the owner's own, so
/// unlike [`asker`], which counts a tagged device as the owner's, this takes only what the
/// tailnet says is theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receives {
    /// This machine, or a device of the person it belongs to.
    Yes,
    /// The tailnet has the device as someone else's, or as nobody's (a tagged one).
    NotOwners,
    /// Nobody is known to own this machine: it is tagged, and no owner is picked.
    NoOwner,
    /// `tailscale status` has never been read.
    Unread,
    /// Not on the tailnet. A proof signs the path and not the body, and off the tailnet
    /// nothing else protects the body on the way.
    Outside,
}

/// Whether the tailnet has `peer` as a device of the person this machine belongs to: never
/// a tagged one, and none while nobody is known to own this machine.
pub fn owners(t: &Tailnet, peer: &Peer) -> bool {
    !peer.tagged && t.me_user.is_some() && peer.user == t.me_user
}

/// Whether `from` is known to be the owner's, by the tailnet as last read.
pub fn receives(from: IpAddr, tailnet: Option<&Tailnet>) -> Receives {
    let from = canonical(from);
    if from.is_loopback() {
        return Receives::Yes;
    }
    if !addr::is_tailscale(&from) {
        return Receives::Outside;
    }
    let Some(t) = tailnet else {
        return Receives::Unread;
    };
    if t.me.contains(&from) {
        return Receives::Yes;
    }
    if t.me_user.is_none() {
        return Receives::NoOwner;
    }
    match t.peer(from) {
        Some(p) if owners(t, p) => Receives::Yes,
        _ => Receives::NotOwners,
    }
}

/// What a device is told that asks for more than the library while the host does not know
/// whose computer it is (#1830): a tagged one waits for its owner to be picked, and any
/// other for its tailnet to be read.
pub fn undecided(tailnet: Option<&Tailnet>) -> String {
    let id = if tailnet.is_some_and(|t| t.me_tagged) {
        "core-host-no-owner"
    } else {
        "core-host-owner-unread"
    };
    anibeam_contract::i18n::tr(id, &[])
}

/// What a device the host cannot tie to a person is told.
pub const UNKNOWN_PERSON: &str =
    "That computer cannot tell whose device this is on the tailnet, so it does not answer.";

/// Whether a node carries ACL tags.
fn tagged(node: &serde_json::Value) -> bool {
    node["Tags"].as_array().is_some_and(|t| !t.is_empty())
}

/// A user id as the status writes it: a number, or a string in some builds.
fn user_id(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
    .filter(|id| id != "0")
}

/// The tailnet out of `tailscale status --json`. None when it is not that document.
pub fn read_status(json: &[u8]) -> Option<Tailnet> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let ips = |node: &serde_json::Value| -> Vec<IpAddr> {
        node["TailscaleIPs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|ip| ip.as_str()?.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    let me = ips(v.get("Self")?);
    let mut peers: Vec<Peer> = v["Peer"]
        .as_object()
        .map(|all| {
            all.values()
                .filter_map(|p| {
                    let id = p["ID"].as_str().filter(|s| !s.is_empty())?.to_string();
                    let name = p["HostName"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            p["DNSName"]
                                .as_str()
                                .and_then(|d| d.split('.').next())
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        })
                        .unwrap_or_else(|| id.clone());
                    Some(Peer {
                        id,
                        name,
                        os: p["OS"].as_str().unwrap_or_default().to_string(),
                        online: p["Online"].as_bool().unwrap_or(false),
                        ips: ips(p),
                        relayed: p["Active"].as_bool().unwrap_or(false)
                            && p["CurAddr"].as_str().unwrap_or_default().is_empty()
                            && !p["Relay"].as_str().unwrap_or_default().is_empty(),
                        user: user_id(&p["UserID"]),
                        tagged: tagged(p),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    peers.sort_by_key(|p| p.name.to_lowercase());
    let mut users: Vec<TailnetUser> = v["User"]
        .as_object()
        .map(|all| {
            all.iter()
                .filter_map(|(key, u)| {
                    let id = user_id(&u["ID"]).or_else(|| Some(key.clone()))?;
                    Some(TailnetUser {
                        id,
                        login: u["LoginName"].as_str().unwrap_or_default().to_string(),
                        name: u["DisplayName"].as_str().unwrap_or_default().to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    users.sort_by(|a, b| a.id.cmp(&b.id));
    // A tagged machine reports Tailscale's shared tagged-devices user, which is no person.
    let me_tagged = tagged(&v["Self"]);
    let me_user = if me_tagged {
        None
    } else {
        user_id(&v["Self"]["UserID"])
    };
    Some(Tailnet {
        me,
        peers,
        me_user,
        me_tagged,
        users,
        running: v["BackendState"].as_str().is_none_or(|s| s == "Running"),
    })
}

/// The tailnet as far as this machine alone can tell, for before `tailscale status` has
/// ever been read: its own tailnet addresses, from its interfaces, and no other device.
pub fn local_tailnet(all: &[IpAddr]) -> Tailnet {
    Tailnet {
        me: addr::pick(all),
        ..Tailnet::default()
    }
}

/// What the host does with one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// This machine, or a trusted device on the tailnet.
    Serve,
    /// A tailnet device the person switched off, by its name.
    SwitchedOff(String),
    /// A tailnet address the host cannot place while some device is switched off: it
    /// might be that device, so it is refused.
    Unknown,
    /// Not on the tailnet at all.
    Outside,
}

/// Whether to answer a request from `from`. `off` holds the ids of the switched-off
/// devices; `tailnet` is None when `tailscale status` could not be read.
pub fn decide(from: IpAddr, off: &[String], tailnet: Option<&Tailnet>) -> Verdict {
    let from = canonical(from);
    if from.is_loopback() {
        return Verdict::Serve;
    }
    if !addr::is_tailscale(&from) {
        return Verdict::Outside;
    }
    if let Some(t) = tailnet {
        if t.me.contains(&from) {
            return Verdict::Serve;
        }
        if let Some(p) = t.peer(from) {
            return if off.contains(&p.id) {
                Verdict::SwitchedOff(p.name.clone())
            } else {
                Verdict::Serve
            };
        }
    }
    if off.is_empty() {
        // Every device on the tailnet is trusted, so one the status has not named yet is
        // too: it reached a tailnet address.
        Verdict::Serve
    } else {
        Verdict::Unknown
    }
}

/// Whether deciding on `from` needs the tailnet read at all: only a tailnet
/// address while some device is off does. This machine, anything off the
/// tailnet, and the whole tailnet while nothing is off are decided by the
/// address alone, so they never wait on `tailscale`.
pub fn needs_tailnet(from: IpAddr, off: &[String]) -> bool {
    let from = canonical(from);
    !off.is_empty() && !from.is_loopback() && addr::is_tailscale(&from)
}

/// Whether a proxy says it passed the request on, by a header it adds: the standard
/// `Forwarded` and `Via`, the `X-Forwarded-*` family and `X-Real-IP` that reverse proxies
/// send, and the `Tailscale-*` ones of `tailscale serve` and `funnel`. No Anibeam sends any.
pub fn forwarded(headers: &HeaderMap) -> bool {
    // A `HeaderName` is always lower case.
    headers.keys().any(|name| {
        let name = name.as_str();
        ["forwarded", "via", "x-real-ip"].contains(&name)
            || name.starts_with("x-forwarded-")
            || name.starts_with("tailscale-")
    })
}

/// An IPv4 address that arrived mapped into IPv6 (`::ffff:100.64.0.1`), as itself.
pub(crate) fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        v4 => v4,
    }
}

/// Whether a request from `from`, judged `verdict`, may reach the routes a device needs
/// to pair and no others (#558): only with the home network shared, and only from a
/// private address of it, or from a tailnet one, as when this machine is the subnet
/// router a device on Tailscale reaches the home network through. A paired device's proof
/// opens everything before this is asked; anything else off the tailnet stays refused.
pub fn limited(from: IpAddr, verdict: &Verdict, home_network: bool) -> bool {
    let from = canonical(from);
    home_network
        && *verdict == Verdict::Outside
        && (addr::is_home(&from) || addr::is_tailscale(&from))
}

/// The routes a [`limited`] asker reaches: the hello and the three pairing steps.
pub fn limited_route(path: &str) -> bool {
    use anibeam_host_api as wire;
    [
        wire::HELLO,
        wire::PAIR_START,
        wire::PAIR_REVEAL,
        wire::PAIR_ANSWER,
    ]
    .contains(&path)
}

/// What a refused device is told.
pub fn refusal(v: &Verdict) -> Option<&'static str> {
    match v {
        Verdict::Serve => None,
        Verdict::SwitchedOff(_) => Some(
            "This device is switched off on that computer. Turn it back on there, under Settings, Phone app.",
        ),
        Verdict::Unknown => Some(
            "That computer cannot tell which device this is on the tailnet, so it does not answer.",
        ),
        Verdict::Outside => Some("This computer answers only devices on your tailnet."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn words(id: &str) -> String {
        let said = anibeam_contract::i18n::tr(id, &[]);
        assert_ne!(said, id, "no such message");
        said
    }

    /// #631: a status with people in it. The phone is the owner's, the tablet a
    /// friend's, and the laptop names no user.
    const PEOPLE: &[u8] = br#"{
        "Self": {"ID": "nSelf", "UserID": 100, "TailscaleIPs": ["100.64.0.1"]},
        "Peer": {
            "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.64.0.102"]},
            "nodekey:bb": {"ID": "nTablet", "HostName": "tab", "UserID": 200, "TailscaleIPs": ["100.64.0.103"]},
            "nodekey:cc": {"ID": "nLaptop", "HostName": "lap", "TailscaleIPs": ["100.64.0.104"]}
        },
        "User": {
            "100": {"ID": 100, "LoginName": "owner@example.com", "DisplayName": "Owner"},
            "200": {"ID": 200, "LoginName": "friend@example.com", "DisplayName": "Friend"}
        }
    }"#;

    #[test]
    fn each_device_is_asked_for_by_the_person_it_belongs_to() {
        let t = read_status(PEOPLE).unwrap();
        assert_eq!(t.owner().map(|u| u.name.as_str()), Some("Owner"));
        assert_eq!(asker(ip("127.0.0.1"), Some(&t)), Asker::Owner);
        assert_eq!(
            asker(ip("100.64.0.1"), Some(&t)),
            Asker::Owner,
            "this machine"
        );
        assert_eq!(
            asker(ip("100.64.0.102"), Some(&t)),
            Asker::Owner,
            "the owner's phone"
        );
        assert_eq!(
            asker(ip("100.64.0.103"), Some(&t)),
            Asker::Person(TailnetUser {
                id: "200".into(),
                login: "friend@example.com".into(),
                name: "Friend".into(),
            })
        );
        assert_eq!(
            asker(ip("100.64.0.104"), Some(&t)),
            Asker::Unknown,
            "no user named"
        );
        assert_eq!(
            asker(ip("100.99.9.9"), Some(&t)),
            Asker::Unknown,
            "not in the status"
        );
    }

    /// Review of #661: a tagged machine reports Tailscale's tagged-devices user as its
    /// own, which is nobody, so the host cannot tell whose computer it is and takes no
    /// device for the owner's (#1830). On a machine with an owner a tagged peer is theirs.
    #[test]
    fn a_machine_that_does_not_know_its_owner_takes_no_device_for_theirs() {
        let status = br#"{
            "Self": {"ID": "nSelf", "UserID": 9, "Tags": ["tag:server"], "TailscaleIPs": ["100.64.0.1"]},
            "Peer": {
                "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "UserID": 100, "TailscaleIPs": ["100.64.0.102"]},
                "nodekey:bb": {"ID": "nTv", "HostName": "tv", "UserID": 9, "Tags": ["tag:tv"], "TailscaleIPs": ["100.64.0.105"]}
            }
        }"#;
        let t = read_status(status).unwrap();
        assert_eq!(t.me_user, None);
        for from in ["100.64.0.102", "100.64.0.105", "100.64.0.199"] {
            assert_eq!(asker(ip(from), Some(&t)), Asker::Undecided, "{from}");
        }
        for from in ["127.0.0.1", "100.64.0.1", "::ffff:100.64.0.1"] {
            assert_eq!(asker(ip(from), Some(&t)), Asker::Owner, "{from}");
        }
        // Never read.
        assert_eq!(asker(ip("100.64.0.103"), None), Asker::Undecided);
        assert_eq!(asker(ip("127.0.0.1"), None), Asker::Owner);
        assert_eq!(undecided(Some(&t)), words("core-host-no-owner"));
        assert_eq!(undecided(None), words("core-host-owner-unread"));
        let t = read_status(PEOPLE).unwrap();
        let mut t = t;
        t.peers.push(Peer {
            id: "nTv".into(),
            name: "tv".into(),
            os: String::new(),
            online: true,
            ips: vec![ip("100.64.0.105")],
            relayed: false,
            user: Some("9".into()),
            tagged: true,
        });
        assert_eq!(asker(ip("100.64.0.105"), Some(&t)), Asker::Owner);
        assert_eq!(
            receives(ip("100.64.0.105"), Some(&t)),
            Receives::NotOwners,
            "a tagged device is nobody's, so it sends nothing here"
        );
    }

    /// An episode is taken only from a device known to be the owner's.
    #[test]
    fn an_episode_is_taken_only_from_a_known_owner() {
        let t = read_status(PEOPLE).unwrap();
        for (from, want) in [
            ("127.0.0.1", Receives::Yes),
            ("100.64.0.1", Receives::Yes),
            ("100.64.0.102", Receives::Yes),
            ("::ffff:100.64.0.102", Receives::Yes),
            ("100.64.0.103", Receives::NotOwners),
            ("100.64.0.104", Receives::NotOwners),
            ("100.64.0.199", Receives::NotOwners),
            ("198.51.100.9", Receives::Outside),
        ] {
            assert_eq!(receives(ip(from), Some(&t)), want, "{from}");
        }
        assert_eq!(receives(ip("100.64.0.102"), None), Receives::Unread);
        assert_eq!(receives(ip("127.0.0.1"), None), Receives::Yes);

        let tagged = |picked: &str| {
            Tailnet {
                me_user: None,
                me_tagged: true,
                ..t.clone()
            }
            .owned_by(picked)
        };
        let nobody = tagged("");
        assert_eq!(asker(ip("100.64.0.103"), Some(&nobody)), Asker::Undecided);
        for from in ["100.64.0.102", "100.64.0.103", "100.64.0.104"] {
            assert_eq!(receives(ip(from), Some(&nobody)), Receives::NoOwner);
        }
        assert_eq!(receives(ip("100.64.0.1"), Some(&nobody)), Receives::Yes);
        let picked = tagged("200");
        assert_eq!(receives(ip("100.64.0.103"), Some(&picked)), Receives::Yes);
        assert_eq!(
            receives(ip("100.64.0.102"), Some(&picked)),
            Receives::NotOwners
        );
    }

    #[test]
    fn a_proxy_is_known_by_the_headers_it_adds() {
        let with = |name: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert("host", "desk:8790".parse().unwrap());
            headers.insert(name, "x".parse().unwrap());
            forwarded(&headers)
        };
        for name in [
            "forwarded",
            "via",
            "x-real-ip",
            "x-forwarded-for",
            "x-forwarded-host",
            "x-forwarded-proto",
            "tailscale-user-login",
            "tailscale-funnel-request",
        ] {
            assert!(with(name), "{name}");
        }
        for name in ["user-agent", "range", "x-forward", "x-viable", "accept"] {
            assert!(!with(name), "{name}");
        }
        assert!(!forwarded(&HeaderMap::new()));
    }

    const STATUS: &[u8] = br#"{
        "Self": {"ID": "nSelf", "HostName": "desk", "TailscaleIPs": ["100.64.0.1", "fd7a:115c:a1e0::9"]},
        "Peer": {
            "nodekey:aa": {"ID": "nPhone", "HostName": "pixel", "OS": "android", "Online": true,
                           "TailscaleIPs": ["100.64.0.102", "fd7a:115c:a1e0::2"]},
            "nodekey:bb": {"ID": "nLaptop", "HostName": "", "DNSName": "laptop.example-tailnet.ts.net.",
                           "OS": "linux", "Online": false, "TailscaleIPs": ["100.64.0.6"]},
            "nodekey:cc": {"HostName": "no-id", "TailscaleIPs": ["100.90.0.1"]}
        }
    }"#;

    #[test]
    fn the_status_names_every_device_with_an_id() {
        let t = read_status(STATUS).unwrap();
        assert_eq!(t.me, vec![ip("100.64.0.1"), ip("fd7a:115c:a1e0::9")]);
        let names: Vec<_> = t.peers.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["laptop", "pixel"]);
        let phone = t.peer(ip("fd7a:115c:a1e0::2")).unwrap();
        assert_eq!(
            (phone.id.as_str(), phone.os.as_str(), phone.online),
            ("nPhone", "android", true)
        );
        assert_eq!(read_status(b"not json"), None);
        assert_eq!(read_status(b"{}"), None);
        // A stopped Tailscale says neither whose this is nor who has left.
        let stopped = read_status(br#"{"BackendState": "Stopped", "Self": {"UserID": 0}}"#);
        let stopped = stopped.unwrap();
        assert!(!stopped.says_whose() && !stopped.lacks("nPhone"));
    }

    #[test]
    fn this_machines_own_addresses_are_known_without_a_status_read() {
        let mine = local_tailnet(&[ip("192.168.1.5"), ip("100.64.0.1"), ip("::1")]);
        assert_eq!(mine.me, vec![ip("100.64.0.1")]);
        assert!(mine.peers.is_empty());
        let off = vec!["nPhone".to_string()];
        assert_eq!(decide(ip("100.64.0.1"), &off, Some(&mine)), Verdict::Serve);
        assert_eq!(decide(ip("127.0.0.1"), &off, None), Verdict::Serve);
        assert_eq!(decide(ip("::1"), &off, Some(&mine)), Verdict::Serve);
        // Anyone else is still unplaceable while a device is off.
        assert_eq!(
            decide(ip("100.64.0.102"), &off, Some(&mine)),
            Verdict::Unknown
        );
    }

    #[test]
    fn a_switched_off_device_is_refused_on_every_address_it_has() {
        let t = read_status(STATUS).unwrap();
        let off = vec!["nPhone".to_string()];
        let refused = Verdict::SwitchedOff("pixel".into());
        assert_eq!(decide(ip("100.64.0.102"), &off, Some(&t)), refused);
        assert_eq!(decide(ip("fd7a:115c:a1e0::2"), &off, Some(&t)), refused);
        assert_eq!(decide(ip("::ffff:100.64.0.102"), &off, Some(&t)), refused);
        // The others stay trusted.
        assert_eq!(decide(ip("100.64.0.6"), &off, Some(&t)), Verdict::Serve);
        // With nothing switched off, every tailnet device is served, status or not.
        assert_eq!(decide(ip("100.64.0.102"), &[], Some(&t)), Verdict::Serve);
        assert_eq!(decide(ip("100.64.0.102"), &[], None), Verdict::Serve);
    }

    #[test]
    fn an_address_that_cannot_be_placed_is_refused_once_any_device_is_off() {
        let t = read_status(STATUS).unwrap();
        let off = vec!["nPhone".to_string()];
        assert_eq!(decide(ip("100.99.9.9"), &off, Some(&t)), Verdict::Unknown);
        assert_eq!(decide(ip("100.64.0.102"), &off, None), Verdict::Unknown);
        // A device without an id cannot be switched off, so it cannot be told apart.
        assert_eq!(decide(ip("100.90.0.1"), &off, Some(&t)), Verdict::Unknown);
    }

    #[test]
    fn nothing_outside_the_tailnet_is_served() {
        let t = read_status(STATUS).unwrap();
        for from in [
            "192.168.1.20",
            "10.0.2.2",
            "8.8.8.8",
            "fe80::1",
            "::ffff:192.168.1.20",
        ] {
            assert_eq!(decide(ip(from), &[], Some(&t)), Verdict::Outside, "{from}");
            assert_eq!(decide(ip(from), &[], None), Verdict::Outside, "{from}");
        }
    }

    #[test]
    fn only_the_home_network_is_limited_and_only_when_it_is_shared() {
        let outside = Verdict::Outside;
        for from in [
            "192.168.1.20",
            "10.0.2.2",
            "172.17.0.4",
            "fd12::5",
            "::ffff:192.168.1.20",
            // Through a subnet router, on a home address of this machine.
            "100.64.0.2",
        ] {
            assert!(limited(ip(from), &outside, true), "{from}");
            assert!(!limited(ip(from), &outside, false), "{from} unshared");
        }
        // The public internet and link-local stay refused even when shared.
        for from in ["198.51.100.7", "8.8.8.8", "fe80::1", "169.254.0.9"] {
            assert!(!limited(ip(from), &outside, true), "{from}");
        }
        // What the tailnet serves and this machine are never limited: judged as before.
        assert!(!limited(ip("100.64.0.2"), &Verdict::Serve, true));
        assert!(!limited(ip("127.0.0.1"), &Verdict::Serve, true));
        let off = Verdict::SwitchedOff("pixel".into());
        assert!(!limited(ip("100.64.0.2"), &off, true));
    }

    #[test]
    fn a_limited_asker_reaches_the_hello_and_pairing_alone() {
        use anibeam_host_api as wire;
        for path in [
            wire::HELLO,
            wire::PAIR_START,
            wire::PAIR_REVEAL,
            wire::PAIR_ANSWER,
        ] {
            assert!(limited_route(path), "{path}");
        }
        for path in [
            wire::SNAPSHOT,
            wire::PEERS,
            wire::HISTORY,
            wire::CALL,
            wire::TICKETS,
            "/api/v1/posters/1",
            "/api/v1/files/1",
            "/api/v1/hello/",
            "/",
        ] {
            assert!(!limited_route(path), "{path}");
        }
    }

    #[test]
    fn only_a_tailnet_address_with_a_device_off_waits_on_the_status() {
        let off = vec!["nPhone".to_string()];
        assert!(needs_tailnet(ip("100.64.0.102"), &off));
        assert!(needs_tailnet(ip("::ffff:100.64.0.102"), &off));
        assert!(!needs_tailnet(ip("100.64.0.102"), &[]));
        assert!(!needs_tailnet(ip("127.0.0.1"), &off));
        assert!(!needs_tailnet(ip("192.168.1.20"), &off));
    }
}
