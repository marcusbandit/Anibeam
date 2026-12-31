//! The routes. Every one is a `GET` and reads, but for the playback calls
//! (`stream`), pairing and tickets (`pair_routes`), and an episode one of the owner's
//! devices sends here (`send`); anything else is told so in a small JSON error. The
//! snapshot is built at most once every thirty seconds however many clients ask.

use std::collections::HashMap;
use std::path::Path as FsPath;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anibeam_host_api as wire;
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::DefaultBodyLimit;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};

use super::Host;
use super::build::{self, LibraryPart};
use super::{
    PairedAs, addr, changes, convert, history, keys, peers, send, sized, stream, tickets, trust,
};
use anibeam_contract::CoreError;
use anibeam_foundation::machine::hostname;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_foundation::trust::{Asker, NOBODY, TailnetUser};

/// How long a built snapshot answers every request.
pub const CACHE_FOR: Duration = Duration::from_secs(30);
/// How long a client may keep a poster before it asks again.
const POSTER_MAX_AGE: &str = "max-age=86400";

pub struct Served {
    /// The host team, held by a `Weak` as every task of a team holds it.
    pub(super) team: Weak<Host>,
    pub(super) streams: stream::Streams,
    host: String,
    /// The built snapshot per profile, each behind its own lock, so one person's
    /// build never holds up another's cached answer (#631).
    snapshot: std::sync::Mutex<HashMap<u64, Arc<SnapshotSlot>>>,
    library: tokio::sync::Mutex<Option<(Instant, Arc<LibraryPart>)>>,
    /// The profile each person was answered as, by Tailscale user id, the owner under
    /// "": a profile never changes its person, so it is looked up once per launch.
    profiles: std::sync::Mutex<HashMap<String, u64>>,
    peers: tokio::sync::Mutex<Option<(Instant, Arc<Vec<wire::PeerHost>>)>>,
    /// The episodes on their way here from the owner's other devices (#1779).
    pub(super) inbox: send::Inbox,
    /// The library by change (#1919), and the bus listener that wakes a held answer.
    changes: changes::Changes,
    bell: Option<u64>,
}

impl Drop for Served {
    fn drop(&mut self) {
        if let (Some(id), Some(team)) = (self.bell, self.team.upgrade()) {
            team.services.bus.unsubscribe(id);
        }
    }
}

impl Served {
    /// The host team, while the core it answers for is still there: a request
    /// that lands as the core goes away is refused, as it was when the server
    /// held the core itself.
    pub(super) fn live(&self) -> Option<Arc<Host>> {
        let team = self.team.upgrade()?;
        team.front.get().is_some().then_some(team)
    }

    /// Drops every built snapshot, so the next read shows what just changed here,
    /// such as an episode another device sent (#1779).
    pub(super) async fn forget(&self) {
        recover(&self.snapshot).clear();
        *self.library.lock().await = None;
    }
}

pub fn router(team: Weak<Host>) -> Router {
    // The encoders are tried now, so the first phone to say hello hears
    // whether this machine converts.
    let _ = convert::known();
    if let Some(host) = team.upgrade() {
        send::clear_stale(&host.services.paths.receiving_dir());
    }
    let changes = changes::Changes::default();
    let bell = team
        .upgrade()
        .map(|host| host.services.bus.subscribe(changes.bell()));
    let served = Arc::new(Served {
        team,
        streams: stream::Streams::default(),
        host: hostname(),
        snapshot: std::sync::Mutex::new(HashMap::new()),
        library: tokio::sync::Mutex::new(None),
        profiles: std::sync::Mutex::new(HashMap::new()),
        peers: tokio::sync::Mutex::new(None),
        inbox: send::Inbox::default(),
        changes,
        bell,
    });
    // The episodes themselves answer only while "Stream episodes" is on.
    let streaming = Router::new()
        .route("/api/v1/files/{id}", get(stream::file))
        .route("/api/v1/files/{id}/sidecars/{index}", get(stream::sidecar))
        .route("/api/v1/files/{id}/probe", get(stream::probe))
        .route(
            "/api/v1/files/{id}/subtitles/{index}",
            get(stream::subtitle),
        )
        .route("/api/v1/files/{id}/hls/{height}/{name}", get(stream::hls))
        .route("/api/v1/files/{id}/cast/{name}", get(super::cast::piece))
        .route(wire::CALL, post(stream::call))
        .route("/api/v1/sessions/{id}/skip", get(stream::skip))
        .layer(axum::middleware::from_fn_with_state(
            served.clone(),
            streaming_on,
        ));
    let routes = Router::new()
        .route(wire::HELLO, get(hello))
        .route(wire::TICKETS, post(ticket))
        .route(wire::SNAPSHOT, get(snapshot))
        .route(wire::LIBRARY, get(library_changes))
        .route(wire::PEERS, get(peer_list))
        .route(wire::HISTORY, get(history_document))
        .route(wire::PAIR_START, post(super::pair_routes::start))
        .route(wire::PAIR_REVEAL, post(super::pair_routes::reveal))
        .route(wire::PAIR_ANSWER, post(super::pair_routes::answer))
        .route("/api/v1/posters/{id}", get(poster))
        .route("/api/v1/pictures/{name}", get(picture))
        // An episode sent here by one of the owner's devices: not streaming, so it is
        // taken whether or not the episodes are served (#1779).
        .route(wire::RECEIVE, post(send::offer))
        .route(
            "/api/v1/receive/{token}",
            put(send::put)
                .delete(send::give_up)
                .layer(DefaultBodyLimit::max(send::CHUNK + 64 * 1024)),
        )
        .merge(streaming)
        .fallback(not_found)
        .method_not_allowed_fallback(not_allowed)
        .layer(axum::middleware::from_fn_with_state(
            served.clone(),
            trusted,
        ))
        .layer(axum::middleware::from_fn_with_state(
            served.clone(),
            known_host,
        ))
        .with_state(served);
    // A ticket's prefix comes off before the routes are matched, so the file
    // routes answer under it unchanged (#558).
    Router::new()
        .fallback_service(routes)
        .layer(axum::middleware::from_fn(ticketed))
        .layer(axum::middleware::from_fn(cut_off))
}

/// A request under a ticket (`/t/<token>/...`), with the path put back as the
/// routes read it. Set by [`ticketed`] alone, so no client can claim one any
/// other way; [`trusted`] checks the token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketClaim(pub String);

/// Takes a ticket's prefix off the path: `/t/<token>/api/v1/files/7` is
/// answered as `/api/v1/files/7`, marked with the token. Anything else
/// passes as it is.
async fn ticketed(mut request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let Some(rest) = request.uri().path().strip_prefix(wire::TICKET_PREFIX) else {
        return next.run(request).await;
    };
    let (token, tail) = rest.split_once('/').unwrap_or((rest, ""));
    let token = token.to_string();
    let path = match request.uri().query() {
        Some(query) => format!("/{tail}?{query}"),
        None => format!("/{tail}"),
    };
    let mut parts = request.uri().clone().into_parts();
    let Ok(path) = path.parse() else {
        return not_found().await;
    };
    parts.path_and_query = Some(path);
    let Ok(uri) = Uri::from_parts(parts) else {
        return not_found().await;
    };
    *request.uri_mut() = uri;
    request.extensions_mut().insert(TicketClaim(token));
    next.run(request).await
}

/// Refuses a request whose `Host` names somewhere other than this machine,
/// so a web page that rebinds its own domain to a tailnet or home address
/// cannot read the library. An address, the machine's name, that name under
/// `.local`, a tailnet name or localhost passes (`host_allowed`).
async fn known_host(
    State(st): State<Arc<Served>>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let dns_name = st.live().and_then(|team| team.dns_name());
    if host_allowed_as(host, &hostname(), dns_name.as_deref()) {
        next.run(request).await
    } else {
        error(StatusCode::MISDIRECTED_REQUEST, "unknown host")
    }
}

/// One profile's cached snapshot.
type SnapshotSlot = tokio::sync::Mutex<Option<(Instant, Bytes)>>;

/// The profile a request is answered as (#631), set by [`trusted`] before any
/// route runs. [`NOBODY`] while the host does not know whose computer it is (#1830): a
/// route that shows the owner's own records or changes anything refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile(pub u64);

/// The person a request is answered as, as the tailnet names them right now, set beside
/// [`Profile`] (#633). None when the tailnet does not say, as on a tagged machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person(pub Option<TailnetUser>);

/// The sentence a phone shows when it asks for an episode here while
/// streaming is off.
pub const STREAMING_OFF: &str =
    "Streaming is off on that computer. Turn on Stream episodes there, under Settings, Phone app.";

/// Refuses the episode routes while "Stream episodes" is off. The playback
/// calls that only keep Not interested the same on both sides still pass.
async fn streaming_on(
    State(st): State<Arc<Served>>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let on = st.live().is_some_and(|team| team.streaming());
    if on || request.uri().path() == wire::CALL {
        next.run(request).await
    } else {
        error(StatusCode::FORBIDDEN, STREAMING_OFF)
    }
}

/// What [`trusted`] made of a request.
enum Judged {
    /// Refused, and what the device is told.
    Refused(String),
    /// From the home network and not a paired device: the hello and pairing
    /// alone (#558).
    Limited,
    /// Answered as this profile, for this person as the tailnet names them.
    Answered(u64, Option<TailnetUser>, Way),
    /// Refused until the tailnet can be read, and what the device is told (#1830).
    Waits(String),
    /// Trusted, but the host cannot tell whose device it is.
    Nobody,
}

/// What a request [`trusted`] answers is known by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// Its tailnet address.
    Tailnet,
    /// The key it is signed with, on the tailnet, which cannot say whose it is (#1830).
    Key,
    /// The same, from an address that could be a switched-off device's, so nothing it does
    /// not sign is answered there without a ticket.
    Unplaced,
    /// The key it is signed with, from off the tailnet.
    Outside,
}

/// What a device that must pair first is told, from the home network.
fn pair_first() -> String {
    anibeam_contract::i18n::tr("core-host-pair-first", &[])
}

/// What a request a proxy on this machine passed on is told.
fn through_proxy() -> String {
    anibeam_contract::i18n::tr("core-host-through-proxy", &[])
}

/// What a request under a ticket that does not open it is told.
fn ticket_refused() -> String {
    anibeam_contract::i18n::tr("core-host-ticket-refused", &[])
}

/// Refuses a request from a device the person has not trusted: one switched
/// off in Settings, one the host cannot place on the tailnet while any is,
/// and anything off the tailnet (`trust::decide`). A request may also carry
/// a proof of the device that sent it (`keys`): one that does not check out
/// is refused wherever it comes from, and one from a paired device is
/// answered from off the tailnet too. With the home network shared, a device
/// there that is not paired reaches the hello and pairing alone
/// (`trust::limited`). A request under a ticket is the ticket's to open
/// (`tickets`). One a proxy on this machine passed on is refused before any of
/// that (`trust::forwarded`). It runs before every route.
async fn trusted(
    State(st): State<Arc<Served>>,
    ConnectInfo(from): ConnectInfo<std::net::SocketAddr>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    // Passed on by a proxy here, it is not this machine's own, and nothing it carries
    // says whose it is (#1835).
    if trust::forwarded(request.headers()) && team.is_here(from.ip()) {
        tracing::debug!("host refused {from}: passed on by a proxy on this machine");
        return error(StatusCode::FORBIDDEN, &through_proxy());
    }
    if let Some(TicketClaim(token)) = request.extensions().get::<TicketClaim>().cloned() {
        return under_ticket(team, from, token, request, next).await;
    }
    let header = request
        .headers()
        .get(wire::proof::HEADER)
        .map(|h| h.to_str().unwrap_or_default().to_string());
    let method = request.method().as_str().to_string();
    let path = request.uri().path_and_query().map_or_else(
        || request.uri().path().to_string(),
        |p| p.as_str().to_string(),
    );
    let route = request.uri().path().to_string();
    let home = team.home_network();
    let listening = request.extensions().get::<Listening>().cloned();
    let home_listener = listening.as_ref().is_some_and(|l| l.home);
    // Whether the device signed this request for the address it came to. One that
    // was not may have been sent to another machine, which passed it on here.
    let sent_here = listening
        .as_ref()
        .is_some_and(|l| l.signed_for(request.uri().query()));
    // Reading the tailnet can run `tailscale`, and the key the keyring, so
    // both stay off the async threads.
    let served = st.clone();
    let host = team.clone();
    let judged = tokio::task::spawn_blocking(move || {
        team.keys.mine(&team.services.paths.device_key_path());
        let verdict = verdict_for(&team, from.ip(), home_listener);
        let outside = verdict == trust::Verdict::Outside;
        // Off the tailnet a request can be read on the way, and the nonces this core
        // has seen say nothing of what was answered before it started. The same goes on
        // the tailnet while the key may be all that says who asks (#1830).
        let by_key = !outside && team.unsaid();
        let up = (outside || by_key).then(|| team.keys.up());
        let proof = team
            .keys
            .judge(header.as_deref(), &method, &path, time::now_secs(), up);
        let mut asker = None;
        // Whose device this is, for a pairing it starts and to keep beside the key
        // of one already paired (#558). Off the tailnet that is what was kept; on it,
        // what the tailnet says now, also of a device switched off there.
        let mut whose = None;
        let mut way = if outside { Way::Outside } else { Way::Tailnet };
        if outside {
            if let keys::Proof::Paired { key, .. } = &proof {
                match team.paired_as(key) {
                    Some(PairedAs::SwitchedOff) => {
                        let off = trust::Verdict::SwitchedOff(String::new());
                        let why = trust::refusal(&off).unwrap_or_default().to_string();
                        return Ok((proof, whose, Judged::Refused(why)));
                    }
                    Some(PairedAs::Asker(who, me)) => asker = Some((who, me)),
                    // Paired before whose it is was kept. It pairs again, or says
                    // so over the tailnet.
                    None => {}
                }
            }
            whose = Some(keys::Whose::default());
        } else if matches!(
            verdict,
            trust::Verdict::Serve | trust::Verdict::SwitchedOff(_)
        ) && !matches!(proof, keys::Proof::None | keys::Proof::Refused(_))
        {
            asker = Some(team.asker(from.ip()));
            // A request passed on says nothing of whose device signed it, only of
            // who passed it on.
            whose = team.whose(from.ip()).filter(|_| sent_here);
            if let (keys::Proof::Paired { key, .. }, Some(whose)) = (&proof, &whose) {
                // Kept for the home network. The request itself does not need it, and
                // the next one tries again.
                if let Err(e) = keys::learn(&team, key, whose.clone()) {
                    tracing::warn!("host: whose device a paired key is was not kept: {e}");
                }
            }
            // Nothing on a computer whose Tailscale cannot be read says whose a device
            // is: one that pairs is then taken as on the home network, until the tailnet
            // says more. Only its pairing goes by this, so it is not kept above. Not where
            // an owner was ever named: the tailnet will say whose the device is.
            if whose.is_none() && sent_here && team.unsaid() && team.owner_id().is_none() {
                whose = Some(keys::Whose::default());
            }
            // The tailnet does not say whose device this is or whose this machine is, but
            // a paired one that signed this request for here is who its key says, as off
            // the tailnet (#1830). On a tagged machine nobody owns yet that says no more.
            if let (Some((Asker::Undecided, _)), keys::Proof::Paired { key, .. }) = (&asker, &proof)
                && sent_here
                && by_key
                && team.unsaid()
                && let Some(PairedAs::Asker(who, me)) = team.paired_unplaced(key)
                && who != Asker::Unknown
            {
                asker = Some((who, me));
                way = Way::Key;
            }
        } else if let (trust::Verdict::Unknown, keys::Proof::Paired { key, .. }) =
            (&verdict, &proof)
            && sent_here
            && by_key
        {
            // Some device is switched off, and the tailnet cannot say which this is. A key
            // it was once seen with there can (#1830).
            match team.paired_placed(key) {
                Some(PairedAs::SwitchedOff) => {
                    let off = trust::Verdict::SwitchedOff(String::new());
                    let why = trust::refusal(&off).unwrap_or_default().to_string();
                    return Ok((proof, whose, Judged::Refused(why)));
                }
                Some(PairedAs::Asker(who, me)) if who != Asker::Unknown => {
                    asker = Some((who, me));
                    way = Way::Unplaced;
                }
                _ => {}
            }
        }
        // A paired proof opens only an address off the tailnet, or one on it while the
        // tailnet cannot be read. One the host cannot place there otherwise might be the
        // device the person switched off, so it stays refused whatever key it holds.
        let refused = match (&verdict, &proof) {
            (_, keys::Proof::Refused(why)) => Some((*why).to_string()),
            (trust::Verdict::Outside | trust::Verdict::Unknown, keys::Proof::Paired { .. })
                if asker.is_some() =>
            {
                None
            }
            // The home network, shared, reaches pairing and nothing else (#558).
            _ if trust::limited(from.ip(), &verdict, home) => {
                let judged = if trust::limited_route(&route) {
                    Judged::Limited
                } else {
                    Judged::Refused(pair_first())
                };
                return Ok((proof, whose, judged));
            }
            _ => trust::refusal(&verdict).map(str::to_string),
        };
        if let Some(why) = refused {
            tracing::debug!("host refused {from}: {verdict:?}, {proof:?}");
            // Which device it is comes with the next read of the tailnet, so it keeps what
            // it sent for then.
            let waits = by_key
                && verdict == trust::Verdict::Unknown
                && !matches!(proof, keys::Proof::Refused(_));
            let judged = if waits {
                Judged::Waits(why)
            } else {
                Judged::Refused(why)
            };
            return Ok((proof, whose, judged));
        }
        // Who asks (#631): a tailnet device is its Tailscale user's, on the tailnet
        // and, once paired, off it too.
        let (asker, me) = asker.unwrap_or_else(|| team.asker(from.ip()));
        // Who it is, as the tailnet names them now, for the hello (#633). The profile
        // id below is cached for the launch; the name is read fresh with every request.
        let who = match &asker {
            Asker::Owner => me.clone(),
            Asker::Person(user) => Some(user.clone()),
            Asker::Unknown | Asker::Undecided => None,
        };
        let key = match &asker {
            Asker::Owner => String::new(),
            Asker::Person(user) => user.id.clone(),
            Asker::Undecided => {
                return Ok((proof, whose, Judged::Answered(NOBODY, None, way)));
            }
            Asker::Unknown => return Ok((proof, whose, Judged::Nobody)),
        };
        let known = recover(&served.profiles).get(&key).copied();
        if let Some(id) = known {
            return Ok((proof, whose, Judged::Answered(id, who, way)));
        }
        let now = time::now_secs();
        let learned = me.is_some();
        let profile = team
            .services
            .store
            .write(move |c| anibeam_foundation::profiles::resolve(c, &asker, me.as_ref(), now))?;
        // The owner is remembered only once their Tailscale user is known, so
        // profile 1 learns it from the first request that can tell.
        if let Some(id) = profile
            && (!key.is_empty() || learned)
        {
            recover(&served.profiles).insert(key, id);
        }
        Ok::<_, CoreError>((
            proof,
            whose,
            profile.map_or(Judged::Nobody, |id| Judged::Answered(id, who, way)),
        ))
    })
    .await;
    let (proof, whose, judged) = match judged {
        Ok(Ok(judged)) => judged,
        Ok(Err(e)) => return failed(&e),
        Err(_) => (
            keys::Proof::None,
            None,
            Judged::Refused(
                trust::refusal(&trust::Verdict::Unknown)
                    .unwrap_or_default()
                    .to_string(),
            ),
        ),
    };
    let mut request = request;
    match judged {
        Judged::Refused(why) => return error(StatusCode::FORBIDDEN, &why),
        Judged::Waits(why) => return wait_for_owner(why),
        Judged::Nobody => {
            tracing::debug!("host refused {from}: no person for it on the tailnet");
            // Not while this computer cannot tell its own owner either: a device paired
            // while nobody was picked is somebody's once one is (#1830).
            if host.owner_id().is_none() {
                return wait_for_owner(trust::UNKNOWN_PERSON.to_string());
            }
            return error(StatusCode::FORBIDDEN, trust::UNKNOWN_PERSON);
        }
        Judged::Limited => {
            request.extensions_mut().insert(Limited);
        }
        Judged::Answered(profile, who, way) => {
            if way == Way::Outside {
                // A request signed for another address was passed on by what answers there.
                if !sent_here {
                    tracing::debug!("host refused {from}: signed for another address");
                    return error(StatusCode::FORBIDDEN, SIGNED_ELSEWHERE);
                }
                request.extensions_mut().insert(OffTailnet);
            }
            if way == Way::Unplaced {
                request.extensions_mut().insert(Unplaced);
            }
            // The key alone says who asks, so it has to have signed all of the request.
            if way != Way::Tailnet {
                request = match signed_body(request).await {
                    Ok(request) => request,
                    Err(refused) => return *refused,
                };
            }
            // By the tailnet the asker was just judged by: an episode is taken only
            // from a device known to be the owner's (#1779), and the history given only
            // to one (#561), and never through the home network's listener, whatever
            // address it shows there.
            let receives = if home_listener {
                trust::Receives::Outside
            } else {
                trust::receives(from.ip(), host.tailnet_now().as_deref())
            };
            request.extensions_mut().insert(Receives(receives));
            request.extensions_mut().insert(Profile(profile));
            request.extensions_mut().insert(Person(who));
        }
    }
    match proof {
        keys::Proof::Paired { key, .. } => {
            request.extensions_mut().insert(Signed(key.clone()));
            request.extensions_mut().insert(PairedKey(key));
        }
        keys::Proof::Unpaired { key } => {
            request.extensions_mut().insert(Signed(key));
        }
        _ => {}
    }
    if let Some(whose) = whose {
        request.extensions_mut().insert(DeviceOf(whose));
    }
    next.run(request).await
}

/// Whether the asking device is known to be the owner's, so an episode is taken from it
/// (#1779) and the history given to it (#561). Set by [`trusted`].
#[derive(Clone, Copy, Debug)]
pub struct Receives(pub trust::Receives);

/// What a device is told when its request was not signed for the address it came to.
const SIGNED_ELSEWHERE: &str =
    "That request was signed for another address than this one. Update Anibeam there.";

/// The most a signed request's body may be: the calls are small JSON.
const SIGNED_BODY_MAX: usize = 2 * 1024 * 1024;

/// `request` when its body is the one its proof was made for. Off the tailnet
/// the connection is plain HTTP, so a device on the way could keep a proof and
/// swap the call under it; there the signed query must hold the body's hash
/// (`proof::with_body`). So it must on the tailnet when only the key says who asks.
async fn signed_body(
    request: axum::extract::Request,
) -> Result<axum::extract::Request, Box<Response>> {
    let (parts, body) = request.into_parts();
    let Ok(body) = axum::body::to_bytes(body, SIGNED_BODY_MAX).await else {
        return Err(Box::new(error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "that request is too big",
        )));
    };
    if !wire::proof::body_matches(parts.uri.query(), &body) {
        return Err(Box::new(error(
            StatusCode::FORBIDDEN,
            "That request is not the one that device signed. Update Anibeam there.",
        )));
    }
    Ok(axum::extract::Request::from_parts(parts, Body::from(body)))
}

/// A request under a ticket: answered as the ticket's profile when the ticket
/// is good from this address and the path is a file route. A tailnet device
/// switched off, or one the host cannot place on a tailnet it can read, stays
/// refused whatever it holds, as with a paired proof, and so does the ticket of a device switched
/// off since. The ticket counts as used until the answer is sent.
async fn under_ticket(
    team: Arc<Host>,
    from: std::net::SocketAddr,
    token: String,
    mut request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let home_listener = on_home_listener(&request);
    let path = request.uri().path().to_string();
    let weak = Arc::downgrade(&team);
    let opened = tokio::task::spawn_blocking(move || {
        let verdict = verdict_for(&team, from.ip(), home_listener);
        // An address nothing names while the tailnet cannot be read: the ticket's key says
        // which device it was given to, as it did for the ticket itself (#1830).
        let unplaced = verdict == trust::Verdict::Unknown && team.unsaid();
        if verdict != trust::Verdict::Outside && !unplaced && trust::refusal(&verdict).is_some() {
            return None;
        }
        let mine = team.keys.mine(&team.services.paths.device_key_path())?;
        team.tickets.check(
            &mine.seed(),
            &token,
            from.ip(),
            &path,
            Instant::now(),
            time::now_secs(),
            |key| team.lets_in(key) && (!unplaced || team.paired_placed(key).is_some()),
            |profile, file| {
                let front = team.front.get();
                front.is_some_and(|front| front.is_open(profile, file))
            },
        )
    })
    .await
    .ok()
    .flatten();
    let Some((profile, key, in_use)) = opened else {
        tracing::debug!("host refused {from}: a ticket that does not open this");
        return error(StatusCode::FORBIDDEN, &ticket_refused());
    };
    request.extensions_mut().insert(Profile(profile));
    request.extensions_mut().insert(Person(None));
    // One answer can be a whole episode, so whether the device is still let in is
    // asked again while it is sent.
    let mut asked = Instant::now();
    next.run(request).await.map(|body| {
        Body::new(Held {
            body,
            ends: Box::new(move || {
                let _held = &in_use;
                if asked.elapsed() < ASK_AGAIN {
                    return false;
                }
                asked = Instant::now();
                !weak.upgrade().is_some_and(|team| team.lets_in(&key))
            }),
        })
    })
}

/// How often an answer under a ticket checks that its device is still let in.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// Ends the answers still being sent once their listener is cut off: a server
/// that stops leaves them running, and one can last as long as the episode.
async fn cut_off(request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let cut = request
        .extensions()
        .get::<Listening>()
        .map(|l| l.cut.clone());
    let response = next.run(request).await;
    match cut {
        None => response,
        Some(cut) => response.map(|body| {
            Body::new(Held {
                body,
                ends: Box::new(move || cut.is_cancelled()),
            })
        }),
    }
}

/// An answer's body that breaks off once `ends` says so, asked before each
/// piece of it. What `ends` holds is let go when the answer is sent or dropped.
struct Held {
    body: Body,
    ends: Box<dyn FnMut() -> bool + Send + Sync>,
}

impl http_body::Body for Held {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Bytes>, axum::Error>>> {
        if (self.ends)() {
            let over = std::io::Error::from(std::io::ErrorKind::ConnectionAborted);
            return std::task::Poll::Ready(Some(Err(axum::Error::new(over))));
        }
        std::pin::Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.body.size_hint()
    }
}

/// The key a request's proof checked out for, set by [`trusted`]: what the
/// pairing routes pair with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed(pub String);

/// The key of the paired device whose proof a request carries, set by
/// [`trusted`]: what a ticket is made for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairedKey(pub String);

/// Whose device sent a request, as far as this machine can tell, set by
/// [`trusted`]: what the pairing routes keep beside the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceOf(pub keys::Whose);

/// The listener a request arrived on, set on every request (#558).
#[derive(Clone, Debug)]
pub struct Listening {
    /// Its address, which a paired device's request must be signed for.
    at: std::net::SocketAddr,
    /// Whether it is a home network address. Anyone on that network can send
    /// from a tailnet source address, so a request there is judged as off the
    /// tailnet whatever its source.
    home: bool,
    /// Cancelled when what it still sends must end.
    pub(super) cut: tokio_util::sync::CancellationToken,
}

impl Listening {
    pub fn new(at: std::net::SocketAddr, home: bool) -> Listening {
        Listening {
            at,
            home,
            cut: tokio_util::sync::CancellationToken::new(),
        }
    }

    /// Whether the signed `query` names this listener's address. One on every
    /// address, which only `ANIBEAM_HOST_BIND` makes, goes by any of this machine's.
    fn signed_for(&self, query: Option<&str>) -> bool {
        let named = |ip| {
            let at = std::net::SocketAddr::new(ip, self.at.port());
            wire::proof::address_matches(query, &at)
        };
        if self.at.ip().is_unspecified() {
            let mut mine = anibeam_foundation::machine::local_addresses().into_iter();
            mine.any(named)
        } else {
            named(self.at.ip())
        }
    }
}

fn on_home_listener(request: &axum::extract::Request) -> bool {
    let listening = request.extensions().get::<Listening>();
    listening.is_some_and(|l| l.home)
}

/// Set by [`trusted`] on a request it answers from off the tailnet, where the
/// connection is not encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OffTailnet;

/// Set by [`trusted`] on a request from a tailnet address nothing names while some device
/// is switched off: its key let it in, which a video player's requests do not carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unplaced;

/// The verdict for a request from `from`, which arrived on a home network
/// address when `home_listener`.
fn verdict_for(team: &Host, from: std::net::IpAddr, home_listener: bool) -> trust::Verdict {
    if home_listener {
        trust::Verdict::Outside
    } else {
        team.verdict(from)
    }
}

/// Set by [`trusted`] on a request it answers only as far as pairing (#558).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limited;

/// The domains a home router names its devices under that no public DNS can
/// hand out: `.local` is mDNS, `.home.arpa` and `.internal` are set aside
/// for private networks, and `.lan`, `.home` and `.localdomain` are not
/// delegated. An outside site cannot point such a name at this machine, so
/// the name is safe to take. Routers that use
/// a real domain, such as `.fritz.box`, are not here: someone can own that.
const HOME_DOMAINS: &[&str] = &[
    "local",
    "lan",
    "home",
    "home.arpa",
    "internal",
    "localdomain",
];

/// Whether `host`, a request's `Host` header, names this machine `machine`:
/// an address, the machine's name, that name under one of [`HOME_DOMAINS`],
/// a tailnet name under `.ts.net`, or localhost. Anything else is some other
/// site's name, and the request is refused.
pub fn host_allowed(host: &str, machine: &str) -> bool {
    host_allowed_as(host, machine, None)
}

/// [`host_allowed`], and also the tailnet name Tailscale gave this machine,
/// `dns_name`, whatever its domain: a Headscale tailnet's names do not end
/// in `.ts.net`.
pub fn host_allowed_as(host: &str, machine: &str, dns_name: Option<&str>) -> bool {
    let name = match host.strip_prefix('[') {
        Some(v6) => {
            let Some((ip, rest)) = v6.split_once(']') else {
                return false;
            };
            let port = rest.is_empty()
                || rest
                    .strip_prefix(':')
                    .is_some_and(|p| p.parse::<u16>().is_ok());
            return port && ip.parse::<std::net::Ipv6Addr>().is_ok();
        }
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    }
    .trim_end_matches('.')
    .to_ascii_lowercase();
    if name.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    if name == "localhost" || name.ends_with(".ts.net") {
        return true;
    }
    if dns_name.is_some_and(|d| {
        let d = d.trim_end_matches('.');
        !d.is_empty() && d.eq_ignore_ascii_case(&name)
    }) {
        return true;
    }
    let machine = machine.trim_end_matches('.').to_ascii_lowercase();
    let short = machine.split('.').next().unwrap_or_default();
    !short.is_empty()
        && (name == machine
            || name == short
            || HOME_DOMAINS.iter().any(|d| name == format!("{short}.{d}")))
}

pub(crate) fn error(status: StatusCode, message: &str) -> Response {
    let body = serde_json::json!({ "error": message }).to_string();
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// The answer to a request for more than the library, while this host does not know whose
/// computer it is (#1830).
pub(super) fn undecided(team: &Host) -> Response {
    wait_for_owner(trust::undecided(team.tailnet_now().as_deref()))
}

/// A refusal, as `why`, that ends once this host knows whose computer it is or which
/// device asks: under a code of its own, so a device keeps what it sent for later.
fn wait_for_owner(why: String) -> Response {
    let core = CoreError::service("host", wire::UNDECIDED, why.clone());
    let body = serde_json::json!({ "error": why, "core": core }).to_string();
    (
        StatusCode::FORBIDDEN,
        [(header::CONTENT_TYPE, "application/json")],
        body,
    )
        .into_response()
}

async fn not_found() -> Response {
    error(StatusCode::NOT_FOUND, "not found")
}

async fn not_allowed() -> Response {
    error(
        StatusCode::METHOD_NOT_ALLOWED,
        "this host answers GET, POST for playback calls and pairing, and PUT for an episode sent to it",
    )
}

pub(super) fn json_body(body: Bytes) -> Response {
    json(body)
}

fn json(body: Bytes) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        Body::from(body),
    )
        .into_response()
}

fn failed(e: &CoreError) -> Response {
    tracing::warn!("host request failed: {e}");
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "could not read the library",
    )
}

// Each argument is an axum extractor the hello reads.
#[allow(clippy::too_many_arguments)]
async fn hello(
    State(st): State<Arc<Served>>,
    ConnectInfo(from): ConnectInfo<std::net::SocketAddr>,
    profile: Option<axum::Extension<Profile>>,
    person: Option<axum::Extension<Person>>,
    receives: Option<axum::Extension<Receives>>,
    limited: Option<axum::Extension<Limited>>,
    listening: Option<axum::Extension<Listening>>,
    unplaced: Option<axum::Extension<Unplaced>>,
    uri: Uri,
) -> Response {
    let receives = receives.is_some_and(|r| r.0.0 == trust::Receives::Yes);
    // Downloads are offered only to the owner's devices, the only ones the call route
    // takes them from (#733).
    let owner = profile
        .as_ref()
        .is_some_and(|p| p.0.0 == anibeam_foundation::trust::OWNER);
    let known = profile.as_ref().is_some_and(|p| p.0.0 != NOBODY);
    let team = st.live();
    // `trusted` read the key before this route, so this only takes it.
    let key = team
        .as_ref()
        .and_then(|team| team.keys.mine(&team.services.paths.device_key_path()));
    if limited.is_some() {
        return send(&sealed(
            limited_hello(&st.host, key.as_ref().map(|k| k.public())),
            key.as_deref(),
            &uri,
        ));
    }
    let streaming = team.as_ref().is_some_and(|team| team.streaming());
    let relayed = team
        .as_ref()
        .is_some_and(|team| super::relayed(team, from.ip()));
    // Whose progress this device gets (#633): named as the tailnet names them now, or as
    // the profile was last seen when the tailnet does not say.
    let id = profile.map(|p| p.0.0);
    let fresh = person
        .and_then(|p| p.0.0)
        .zip(id)
        .and_then(|(user, id)| anibeam_foundation::profiles::shown(&user, id));
    let named = match (fresh, team, id) {
        (Some(named), _, _) => Some(named),
        (None, Some(team), Some(id)) => tokio::task::spawn_blocking(move || {
            team.services
                .store
                .read(|c| anibeam_foundation::profiles::named(c, id))
        })
        .await
        .ok()
        .and_then(Result::ok)
        .flatten(),
        _ => None,
    };
    let away = listening.is_some_and(|l| l.home) || off_tailnet(from.ip());
    let hello = wire::Hello {
        app: wire::APP.to_string(),
        api: wire::API_VERSION,
        version: anibeam_net::VERSION.to_string(),
        host: st.host.clone(),
        now: time::now_secs(),
        features: features(Offers {
            streaming,
            keyed: key.is_some(),
            known,
            owner,
            away,
            receives: owner && receives && !away,
        }),
        key: key.as_ref().map(|k| k.public()).unwrap_or_default(),
        streaming_off: !streaming,
        relayed,
        profile: named,
        limited: false,
        tickets: away || unplaced.is_some(),
        seal: String::new(),
    };
    send(&sealed(hello, key.as_deref(), &uri))
}

/// `hello` with its clock signed by this machine's `key` over the nonce the
/// client sent, when it sent one ([`wire::hello_query`]).
fn sealed(mut hello: wire::Hello, key: Option<&wire::proof::DeviceKey>, uri: &Uri) -> wire::Hello {
    let nonce = uri
        .query()
        .unwrap_or_default()
        .split('&')
        .find_map(|pair| pair.strip_prefix("nonce="));
    if let Some((key, nonce)) = key.zip(nonce) {
        hello.seal = key.seal_hello(nonce, hello.now).unwrap_or_default();
    }
    hello
}

fn send<T: serde::Serialize>(value: &T) -> Response {
    match serde_json::to_vec(value) {
        Ok(body) => json(Bytes::from(body)),
        Err(e) => failed(&e.into()),
    }
}

/// The hello a device on the home network gets before it is paired (#558):
/// who answers, its key and the proof and pair features, so the device can
/// pair, and nothing about the library or the person.
fn limited_hello(host: &str, key: Option<String>) -> wire::Hello {
    let features = if key.is_some() {
        vec![
            wire::FEATURE_PROOF.to_string(),
            wire::FEATURE_PAIR.to_string(),
        ]
    } else {
        Vec::new()
    };
    wire::Hello {
        app: wire::APP.to_string(),
        api: wire::API_VERSION,
        version: anibeam_net::VERSION.to_string(),
        host: host.to_string(),
        now: time::now_secs(),
        features,
        key: key.unwrap_or_default(),
        streaming_off: false,
        relayed: false,
        profile: None,
        limited: true,
        tickets: false,
        seal: String::new(),
    }
}

/// Whether `from` is off the tailnet and this machine, so a player there
/// needs a ticket for the files.
fn off_tailnet(from: std::net::IpAddr) -> bool {
    let from = trust::canonical(from);
    !from.is_loopback() && !addr::is_tailscale(&from)
}

/// `POST` [`wire::TICKETS`]: a ticket for the file routes, for a paired
/// device's signed request only, bound to the address it asks from and the
/// profile it is answered as (#558).
async fn ticket(
    State(st): State<Arc<Served>>,
    ConnectInfo(from): ConnectInfo<std::net::SocketAddr>,
    uri: axum::http::Uri,
    profile: Option<axum::Extension<Profile>>,
    paired: Option<axum::Extension<PairedKey>>,
) -> Response {
    let (Some(axum::Extension(Profile(profile))), Some(axum::Extension(PairedKey(key)))) =
        (profile, paired)
    else {
        return error(StatusCode::FORBIDDEN, &pair_first());
    };
    // A ticket names its file, so a token that leaks opens one episode at most.
    let Some(file) = ticket_file(uri.query()) else {
        return error(
            StatusCode::BAD_REQUEST,
            "a ticket is for one file: ?file=<id>",
        );
    };
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    // `trusted` read the key to check this request's proof, so it is here.
    let token = team.keys.mine_now().and_then(|mine| {
        let asked = tickets::Asked {
            file,
            profile,
            key: &key,
            ip: from.ip(),
        };
        team.tickets.issue(
            &mine.seed(),
            &asked,
            rand::random(),
            Instant::now(),
            time::now_secs(),
        )
    });
    let Some(token) = token else {
        return error(StatusCode::FORBIDDEN, &pair_first());
    };
    send(&wire::Ticket {
        token,
        file,
        idle_for: tickets::IDLE.as_secs(),
    })
}

/// The file a ticket request asks for: `file=<id>`, given once.
fn ticket_file(query: Option<&str>) -> Option<u64> {
    let mut files = query?
        .split('&')
        .filter_map(|pair| pair.strip_prefix("file="));
    let file = files.next()?.parse().ok()?;
    files.next().is_none().then_some(file)
}

/// What [`features`] goes by.
struct Offers {
    streaming: bool,
    /// Whether this machine has its key.
    keyed: bool,
    /// Whether the device is answered as somebody, not as [`NOBODY`].
    known: bool,
    /// Whether that is the owner.
    owner: bool,
    /// Whether it asks from off the tailnet.
    away: bool,
    receives: bool,
}

/// What this host serves past the snapshot: the list of other Anibeams always, since it
/// is not streaming; downloads to the owner's devices, the only ones that may send them;
/// episodes sent here, and this one's history, to those the tailnet says are the owner's
/// ([`Receives`]); request proofs while it has its key; streaming while its switch is on;
/// converting too when ffmpeg and an encoder work here, which the first
/// hello starts finding out rather than waits for, so hello stays quick.
/// Downloads and trackers are left out off the tailnet (`away`), where the call
/// route refuses them. A show's edits go to the owner's devices, paired ones off the
/// tailnet too, since they carry no keys (#1979). A device answered as nobody is not
/// offered trackers, which it would be refused (#1830).
fn features(to: Offers) -> Vec<String> {
    let Offers {
        streaming,
        keyed,
        known,
        owner,
        away,
        receives,
    } = to;
    let mut out = vec![
        wire::FEATURE_PEERS.to_string(),
        wire::FEATURE_LIBRARY.to_string(),
        wire::FEATURE_ONCE.to_string(),
    ];
    if known && !away {
        out.push(wire::FEATURE_TRACKERS.to_string());
    }
    if owner {
        out.push(wire::FEATURE_EDITS.to_string());
        out.push(wire::FEATURE_PICTURES.to_string());
    }
    if owner && !away {
        out.push(wire::FEATURE_DOWNLOADS.to_string());
        out.push(wire::FEATURE_FILMS.to_string());
        out.push(wire::FEATURE_TORRENTS.to_string());
    }
    if receives {
        out.push(wire::FEATURE_RECEIVE.to_string());
        out.push(wire::FEATURE_HISTORY.to_string());
    }
    if keyed {
        out.push(wire::FEATURE_PROOF.to_string());
        out.push(wire::FEATURE_PAIR.to_string());
    }
    if !streaming {
        return out;
    }
    out.push(wire::FEATURE_STREAM.to_string());
    if convert::known() == Some(true) {
        out.push(wire::FEATURE_CONVERT.to_string());
    }
    out
}

/// The other Anibeams on the tailnet. Asking them all takes a moment, so the
/// list answers every request for `CACHE_FOR`; the slot stays locked while it
/// is made, so a burst of clients waits for one round of hellos. A tailnet
/// that cannot be read gives no list rather than an empty one, and nothing is
/// kept, so the next request asks again.
async fn peer_list(
    State(st): State<Arc<Served>>,
    ConnectInfo(from): ConnectInfo<std::net::SocketAddr>,
) -> Response {
    let mut slot = st.peers.lock().await;
    let fresh = slot
        .as_ref()
        .filter(|(at, _)| at.elapsed() < CACHE_FOR)
        .map(|(_, hosts)| hosts.clone());
    let hosts = match fresh {
        Some(hosts) => hosts,
        None => {
            let Some(team) = st.live() else {
                return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
            };
            let asked = tokio::task::spawn_blocking(move || {
                let tailnet = team.tailnet(false)?;
                Some(peers::candidates(
                    &tailnet,
                    &team.switched_off(),
                    wire::DEFAULT_PORT,
                ))
            })
            .await
            .ok()
            .flatten();
            let Some(asked) = asked else {
                return error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "this computer cannot read its tailnet right now",
                );
            };
            let hosts = Arc::new(peers::find(asked).await);
            *slot = Some((Instant::now(), hosts.clone()));
            hosts
        }
    };
    drop(slot);
    let list = wire::Peers {
        hosts: peers::others(&hosts, from.ip()),
    };
    match serde_json::to_vec(&list) {
        Ok(body) => json(Bytes::from(body)),
        Err(e) => failed(&e.into()),
    }
}

async fn snapshot(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
) -> Response {
    match snapshot_body(&st, profile).await {
        Ok(body) => json(body),
        Err(e) => failed(&e),
    }
}

/// The cached snapshot of one profile, or a fresh one. The slots stay locked
/// while one is built, so a burst of clients waits for one build instead of
/// starting many.
async fn snapshot_body(st: &Served, profile: u64) -> Result<Bytes, CoreError> {
    let slot = recover(&st.snapshot).entry(profile).or_default().clone();
    let mut slot = slot.lock().await;
    if let Some((at, body)) = slot.as_ref()
        && at.elapsed() < CACHE_FOR
    {
        return Ok(body.clone());
    }
    let team = st
        .live()
        .ok_or_else(|| CoreError::internal("core is shutting down"))?;
    let (snapshot, library) = build::snapshot(&team, &st.host, profile).await?;
    let body = Bytes::from(serde_json::to_vec(&snapshot)?);
    // The posters are everyone's; the owner's read keeps their table fresh.
    if profile == anibeam_foundation::trust::OWNER {
        *st.library.lock().await = Some((Instant::now(), Arc::new(library)));
    }
    *slot = Some((Instant::now(), body.clone()));
    Ok(body)
}

/// What changed in the library since the revision the client names (#1919), held while
/// nothing did for as long as it asks to wait.
async fn library_changes(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    listening: Option<axum::Extension<Listening>>,
    uri: Uri,
) -> Response {
    let query = uri.query().unwrap_or("");
    let since = wire::query_value(query, "since").filter(|r| wire::is_rev(r));
    let wait = wire::query_value(query, "wait")
        .and_then(|w| w.parse::<u32>().ok())
        .unwrap_or(0)
        .min(wire::LIBRARY_WAIT_MAX);
    let Some(team) = st.live() else {
        return failed(&CoreError::internal("core is shutting down"));
    };
    let ask = changes::Ask {
        profile,
        hostname: &st.host,
        since: since.as_deref(),
        wait: Duration::from_secs(u64::from(wait)),
    };
    let cut = listening.map(|l| l.0.cut.clone());
    match changes::answer(&team, &st.changes, ask, cut).await {
        Ok((answer, fresh)) => {
            // The posters are everyone's; the owner's read keeps their table fresh.
            if let Some(part) = fresh
                && profile == anibeam_foundation::trust::OWNER
            {
                *st.library.lock().await = Some((Instant::now(), Arc::new(part)));
            }
            let kind = if answer.gzip {
                wire::LIBRARY_GZIP
            } else {
                "application/json"
            };
            (
                [
                    (header::CONTENT_TYPE, kind),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                Body::from(answer.body),
            )
                .into_response()
        }
        Err(e) => failed(&e),
    }
}

/// The library half alone, for a poster request that comes before any
/// snapshot, or long after the last one.
async fn library(st: &Served) -> Result<Arc<LibraryPart>, CoreError> {
    let mut slot = st.library.lock().await;
    if let Some((at, part)) = slot.as_ref()
        && at.elapsed() < CACHE_FOR
    {
        return Ok(part.clone());
    }
    let team = st
        .live()
        .ok_or_else(|| CoreError::internal("core is shutting down"))?;
    let part = tokio::task::spawn_blocking(move || {
        build::library_part(&team.services, anibeam_foundation::trust::OWNER)
    })
    .await
    .map_err(|e| CoreError::internal(format!("library read: {e}")))??;
    let part = Arc::new(part);
    *slot = Some((Instant::now(), part.clone()));
    Ok(part)
}

/// The poster of one series. The id picks a file out of the table the last
/// snapshot made; no part of the request is ever used as a path.
async fn poster(
    State(st): State<Arc<Served>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let Ok(id) = id.parse::<u64>() else {
        return not_found().await;
    };
    let part = match library(&st).await {
        Ok(part) => part,
        Err(e) => return failed(&e),
    };
    let Some(poster) = part.posters.get(&id) else {
        return not_found().await;
    };
    // Asked for at a width (#1919): scaled once and kept, or as it is when it is no wider.
    // Either way what answers for one width has its own tag.
    let cache_dir = st_cache(&st);
    let width = uri
        .query()
        .and_then(|q| wire::query_value(q, "w"))
        .and_then(|w| sized::width(&w))
        .filter(|_| !cache_dir.is_empty());
    let etag = match width {
        Some(width) => format!("\"{}-{width}\"", poster.tag),
        None => format!("\"{}\"", poster.tag),
    };
    let cache = [
        (header::ETAG, etag.clone()),
        (header::CACHE_CONTROL, POSTER_MAX_AGE.to_string()),
    ];
    let matches = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(',')
                .any(|t| t.trim().trim_start_matches("W/") == etag)
        });
    if matches {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    if let Some(width) = width {
        let dir = std::path::PathBuf::from(cache_dir);
        let (path, tag) = (poster.path.clone(), poster.tag.clone());
        let scaled = tokio::task::spawn_blocking(move || sized::scaled(&dir, &path, &tag, width))
            .await
            .ok()
            .flatten();
        if let Some(bytes) = scaled {
            return (
                [
                    (header::CONTENT_TYPE, "image/jpeg".to_string()),
                    (header::ETAG, etag),
                    (header::CACHE_CONTROL, POSTER_MAX_AGE.to_string()),
                ],
                Body::from(bytes),
            )
                .into_response();
        }
    }
    let Ok(bytes) = tokio::fs::read(&poster.path).await else {
        return not_found().await;
    };
    let kind = content_type(&poster.path, &bytes);
    (
        [
            (header::CONTENT_TYPE, kind.to_string()),
            (header::ETAG, etag),
            (header::CACHE_CONTROL, POSTER_MAX_AGE.to_string()),
        ],
        Body::from(bytes),
    )
        .into_response()
}

/// A picture one of this computer's show pages names (#2008), to the owner's devices, which
/// alone read those pages. The name is a hash and an extension ([`wire::picture_name`]), so
/// it reaches no file but an image or a frame this host cached.
async fn picture(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    Path(name): Path<String>,
) -> Response {
    if profile != anibeam_foundation::trust::OWNER || wire::picture_name(&name) != Some(&name) {
        return not_found().await;
    }
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    // A frame's hash is the shorter one, and frames are kept in one flat folder.
    let paths = &team.services.paths;
    let path = if name.len() > 64 {
        paths.images_dir().join(&name[..2]).join(&name)
    } else {
        paths.frames_dir().join(&name)
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return not_found().await;
    };
    let kind = content_type(&path, &bytes);
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, POSTER_MAX_AGE),
        ],
        Body::from(bytes),
    )
        .into_response()
}

/// The cache folder, where scaled posters are kept.
fn st_cache(st: &Served) -> String {
    st.live()
        .map(|team| team.services.paths.cache_dir.clone())
        .unwrap_or_default()
}

/// By extension first; a file whose extension says nothing is read by its
/// first bytes.
pub fn content_type(path: &FsPath, bytes: &[u8]) -> &'static str {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        _ if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) => "image/jpeg",
        _ if bytes.starts_with(&[0x89, b'P', b'N', b'G']) => "image/png",
        _ if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" => "image/webp",
        _ if bytes.starts_with(b"GIF8") => "image/gif",
        _ if bytes.len() > 12 && matches!(&bytes[4..12], b"ftypavif" | b"ftypavis") => "image/avif",
        _ => "application/octet-stream",
    }
}

/// What a device not known to be the owner's is told when it asks for the history.
const HISTORY_OWNER_ONLY: &str =
    "Only the devices of the person this computer belongs to can read its watch history.";

/// This computer's series and history, for another Anibeam of the owner's to
/// merge (`history`). The asker is pulled from in turn, so two computers that
/// see each other both end up with everything. While this one does not know whose it is, a
/// device is told that instead (#1830).
async fn history_document(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    ConnectInfo(from): ConnectInfo<std::net::SocketAddr>,
    receives: Option<axum::Extension<Receives>>,
) -> Response {
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    if profile == NOBODY {
        return undecided(&team);
    }
    if receives.is_none_or(|r| r.0.0 != trust::Receives::Yes) {
        return error(StatusCode::FORBIDDEN, HISTORY_OWNER_ONLY);
    }
    let built = tokio::task::spawn_blocking(move || {
        let doc = history::document(&team.services);
        history::pull_back(&team, from.ip());
        doc
    })
    .await;
    match built {
        Ok(Ok(doc)) => match serde_json::to_vec(&doc) {
            Ok(body) => json(Bytes::from(body)),
            Err(e) => failed(&e.into()),
        },
        Ok(Err(e)) => failed(&e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{host_allowed, host_allowed_as, limited_hello, off_tailnet, ticket_file};
    use anibeam_host_api as wire;

    #[test]
    fn a_ticket_request_names_one_file() {
        assert_eq!(ticket_file(Some("file=7")), Some(7));
        assert_eq!(ticket_file(Some("x=1&file=42")), Some(42));
        assert_eq!(ticket_file(None), None);
        assert_eq!(ticket_file(Some("")), None);
        assert_eq!(ticket_file(Some("file=")), None);
        assert_eq!(ticket_file(Some("file=seven")), None);
        assert_eq!(ticket_file(Some("file=-1")), None);
        assert_eq!(ticket_file(Some("file=7&file=8")), None, "one file only");
        assert_eq!(ticket_file(Some("myfile=7")), None);
    }

    #[test]
    fn the_host_check_takes_addresses_this_machine_its_local_name_tailnet_names_and_localhost() {
        for host in [
            // Address literals, with and without a port.
            "192.168.1.5",
            "192.168.1.5:8790",
            "100.64.0.2",
            "[fd12::1]",
            "[fd12::5]:8790",
            "[::1]:8790",
            // The machine's exact name, in any case, with a trailing dot.
            "desk",
            "DESK:8790",
            "desk.",
            // Its name under .local, as mDNS gives it.
            "desk.local",
            "Desk.Local.:8790",
            // And under the names a home router gives, which no public DNS hands out.
            "desk.lan",
            "DESK.LAN:8790",
            "desk.home.arpa",
            "desk.internal.",
            "desk.home",
            "desk.localdomain:8790",
            // Any tailnet name.
            "desk.example-tailnet.ts.net:8790",
            "other.example-tailnet.ts.net",
            "localhost",
            "localhost:8790",
        ] {
            assert!(host_allowed(host, "desk"), "{host}");
        }
        for host in [
            "",
            "evil.example:8790",
            // The machine's name as the first label of someone else's domain.
            "desk.evil.example",
            "desk.local.evil.example",
            "desk.lan.evil.example",
            "desk.home.arpa.evil.example",
            // Home router domains that are real, ownable names.
            "desk.fritz.box",
            "desk.arpa",
            "laptop.lan",
            "deskx",
            "xdesk.local",
            "localhost.evil.example",
            "ts.net",
            "desk.example-tailnet.ts.net.evil.example",
            "[not-an-address]:8790",
            "[::1]junk",
            "[::1]:notaport",
            "[192.168.1.5]",
        ] {
            assert!(!host_allowed(host, "desk"), "{host}");
        }
        // The tailnet name Tailscale gave this machine passes whatever its domain,
        // as on a Headscale tailnet; another machine's name there does not.
        let dns = Some("desk.tail.example.");
        assert!(host_allowed_as("desk.tail.example:8790", "desk", dns));
        assert!(host_allowed_as("DESK.tail.example.", "desk", dns));
        assert!(!host_allowed_as("laptop.tail.example", "desk", dns));
        assert!(!host_allowed_as("desk.tail.example", "desk", None));
        // A machine named with a domain also answers to its short name.
        assert!(host_allowed("desk.home.example", "desk.home.example"));
        assert!(host_allowed("desk", "desk.home.example"));
        assert!(host_allowed("desk.local", "desk.home.example"));
        assert!(host_allowed("desk.lan", "desk.home.example"));
        assert!(!host_allowed("desk.other.example", "desk.home.example"));
        // A machine with no name passes only addresses, tailnet names and localhost.
        assert!(!host_allowed("desk", ""));
        assert!(!host_allowed(".local", ""));
        assert!(host_allowed("192.168.1.5", ""));
    }

    #[test]
    fn a_limited_hello_names_the_host_and_its_key_and_nothing_more() {
        let hello = limited_hello("desk", Some("ab12".into()));
        assert!(hello.limited);
        assert!(!hello.tickets && !hello.streaming_off && !hello.relayed);
        assert_eq!(
            (hello.app.as_str(), hello.api),
            (wire::APP, wire::API_VERSION)
        );
        assert_eq!(hello.host, "desk");
        assert_eq!(hello.key, "ab12");
        assert_eq!(hello.features, [wire::FEATURE_PROOF, wire::FEATURE_PAIR]);
        assert!(hello.profile.is_none());
        // Without a key there is nothing to pair with.
        let keyless = limited_hello("desk", None);
        assert!(keyless.features.is_empty() && keyless.key.is_empty());
    }

    #[test]
    fn only_an_asker_off_the_tailnet_needs_tickets() {
        for from in ["192.168.1.20", "10.0.0.2", "fd12::5", "198.51.100.7"] {
            assert!(off_tailnet(from.parse().unwrap()), "{from}");
        }
        let tailscale_v6 = std::net::IpAddr::from(std::net::Ipv6Addr::new(
            0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 2,
        ));
        assert!(!off_tailnet(tailscale_v6));
        for from in ["100.64.0.2", "::ffff:100.64.0.2", "127.0.0.1", "::1"] {
            assert!(!off_tailnet(from.parse().unwrap()), "{from}");
        }
    }

    #[test]
    fn only_this_machine_or_an_address_passes_the_host_check() {
        assert!(host_allowed("100.64.0.2:8790", "desk"));
        assert!(host_allowed("[fd7a:115c:a1e0::1]:8790", "desk"));
        assert!(host_allowed("desk.example-tailnet.ts.net:8790", "desk"));
        assert!(host_allowed("desk:8790", "desk"));
        assert!(!host_allowed("evil.example:8790", "desk"));
        assert!(!host_allowed("", "desk"));
    }
}
