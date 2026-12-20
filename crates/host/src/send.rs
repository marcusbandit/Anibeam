//! Send to host (#1779): one episode of this device goes to a host it reads. Its history
//! and resume point merge into the host's, and with a copy its file goes too, so it then
//! lives in both places.
//!
//! The device sends; the host never reaches back. The sender posts an [`wire::Offer`]:
//! an `anibeam-export` document holding the episode's series and that episode's history
//! alone, the file's place under its series folder and its size. The host answers with a
//! one-shot token, and the sender puts the file to it in chunks over the same direct
//! tailnet connection the call route uses, so a device that does not share its own
//! library sends all the same and nothing passes through anibeam.app or a relay. Only the
//! owner's devices may send, as with downloads (#733).
//!
//! Nothing is deleted on either side: the history merges by the export's own rules, the
//! newer of each row winning, so no finish is taken back here or there (#651).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::paths::normalise;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::OptionalExtension;

use crate::Host;
use crate::history;
use crate::server::{Profile, Served, error};
use crate::transfer::format::{self, Completed, Document, History, ResumeEntry, View};

/// One chunk of a file on its way. Small enough that a chunk is one quick request and
/// the job can stop between two, big enough that the requests are few.
pub const CHUNK: usize = 8 * 1024 * 1024;
/// How long the offer may take: the host merges the history before it answers.
const OFFER_FOR: Duration = Duration::from_secs(60);
/// How long one chunk may take over a slow path.
const CHUNK_FOR: Duration = Duration::from_secs(120);
/// How long the last chunk may take: the host scans the file in, which can take two
/// scans of a library folder, and merges the history before it answers.
const LAST_FOR: Duration = Duration::from_secs(2 * 120 + 120);
/// How long the host waits for the scan that takes a new file in before it merges.
const SCAN_FOR: Duration = Duration::from_secs(120);
/// A token nothing was put to for this long is dropped, with what it had written.
const IDLE_FOR: Duration = Duration::from_secs(10 * 60);
/// A document bigger than this is not one episode's.
const OFFER_MAX: usize = 4 * 1024 * 1024;

// ---- The sending side ----------------------------------------------------------------

/// The episode as this device holds it.
#[derive(Clone, Debug)]
struct Local {
    path: String,
    size: u64,
    series_path: String,
    film: bool,
    number: Option<f64>,
    season: Option<u32>,
    kind: String,
}

fn read_local(host: &Host, file: u64) -> Result<Local, CoreError> {
    let found = host.services.store.read(|c| {
        Ok(c.query_row(
            "SELECT f.path, s.path, s.kind, f.number, f.season, f.kind
             FROM files f JOIN series s ON s.id = f.series_id WHERE f.id = ?1",
            [file as i64],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<f64>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .optional()?)
    })?;
    let (path, series_path, series_kind, number, season, kind) =
        found.ok_or(CoreError::NotFound {
            what: Entity::File,
            id: file,
        })?;
    let size = std::fs::metadata(&path)
        .map_err(|_| CoreError::Unavailable { path: path.clone() })?
        .len();
    Ok(Local {
        path,
        size,
        series_path,
        film: series_kind == "movie",
        number,
        season: season.and_then(|s| u32::try_from(s).ok()),
        kind,
    })
}

/// The file's place under its series folder, `/` between folders. A film is its own
/// series, so its place is its file name.
fn place_under(local: &Local) -> Option<String> {
    let file = normalise(&local.path);
    let series = normalise(&local.series_path);
    if local.film || file == series {
        return Some(crate::transfer::file_name(&file));
    }
    let rest = file.strip_prefix(&series)?;
    let parts: Vec<&str> = rest.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Whether a history row is this episode's: by its file when the row names one, else by
/// its number and season (a row with no season is the first season's).
fn same_episode(local: &Local, number: f64, season: Option<u32>, file: Option<&str>) -> bool {
    if let Some(file) = file {
        return normalise(file) == normalise(&local.path);
    }
    if local.film {
        return true;
    }
    local.kind == "episode"
        && local.number == Some(number)
        && season.unwrap_or(1) == local.season.unwrap_or(1)
}

/// The document an offer carries: the series alone, and the history of this episode
/// alone.
fn episode_document(mut doc: Document, local: &Local) -> Document {
    let series = normalise(&local.series_path);
    doc.series.retain(|s| normalise(&s.path) == series);
    doc.sources.clear();
    doc.accounts = None;
    doc.keys = None;
    doc.preferences = None;
    let ours = |s: &str| normalise(s) == series;
    doc.history = doc.history.map(|h| {
        let keep = |c: &Completed| {
            ours(&c.series) && same_episode(local, c.episode, c.season, c.file.as_deref())
        };
        History {
            views: h
                .views
                .into_iter()
                .filter(|v: &View| {
                    ours(&v.series)
                        && same_episode(local, v.last_episode, v.season, v.file.as_deref())
                })
                .collect(),
            completed: h.completed.into_iter().filter(keep).collect(),
            removed: h.removed.into_iter().filter(keep).collect(),
            resume_points: h
                .resume_points
                .into_iter()
                .filter(|r| match r {
                    ResumeEntry::Series {
                        series,
                        episode,
                        season,
                        ..
                    } => ours(series) && same_episode(local, *episode, *season, None),
                    ResumeEntry::File { file, .. } => normalise(file) == normalise(&local.path),
                })
                .collect(),
            extra: HashMap::new(),
        }
    });
    doc
}

/// Starts sending one episode to the host read under `device`. Ends in `SentToHost`.
pub fn start(host: &Arc<Host>, file: u64, device: String, copy: bool) -> Result<u64, CoreError> {
    let (library, base) = host
        .libraries
        .named(&device)
        .ok_or_else(|| crate::targets::away(&device))?;
    if !library.features.iter().any(|f| f == wire::FEATURE_RECEIVE) {
        return Err(CoreError::service(
            "host",
            "no-receive",
            i18n::tr("core-send-not-taken", &[("device", device.as_str().into())]),
        ));
    }
    if overlay_id(file) {
        return Err(CoreError::invalid(
            "file",
            i18n::tr("core-send-not-here", &[]),
        ));
    }
    let local = read_local(host, file)?;
    let under = place_under(&local)
        .ok_or_else(|| CoreError::invalid("file", i18n::tr("core-send-not-here", &[])))?;
    let owner = host.clone();
    Ok(host
        .services
        .jobs
        .clone()
        .start(JobKind::SendToHost, move |ctx| async move {
            let services = owner.services.clone();
            let built = local.clone();
            let doc = tokio::task::spawn_blocking(move || {
                history::document(&services).map(|d| episode_document(d, &built))
            })
            .await
            .map_err(|e| CoreError::internal(e.to_string()))??;
            let offer = wire::Offer {
                document: serde_json::to_string(&doc)
                    .map_err(|e| CoreError::internal(e.to_string()))?,
                file: under,
                size: local.size,
                copy,
            };
            let http = owner.libraries.http()?;
            let mut received: wire::Received = answer(
                http.post(format!("{base}{}", wire::RECEIVE))
                    .timeout(OFFER_FOR)
                    .json(&offer),
                &device,
            )
            .await?;
            let mut copied = false;
            if let Some(token) = received.token.take() {
                received = put_file(&ctx, &http, &base, &token, &local, &device).await?;
                copied = true;
            }
            let merged = received.merged;
            // Read the host again now, so the episode's location tag names it at once.
            crate::libraries::read(&owner, true);
            Ok(Finished {
                plain: Some(if copied {
                    words!("core-send-copied", device = device.clone())
                } else {
                    words!("core-send-sent", device = device.clone())
                }),
                level: Level::Info,
                message: format!(
                    "Sent an episode to {device}: {merged} history rows{}",
                    if copied { ", and its file" } else { "" }
                ),
                body: EventBody::SentToHost {
                    file,
                    device,
                    copied,
                    merged,
                },
            })
        }))
}

/// Whether an id is one of a host's, which has no file here to send.
fn overlay_id(id: u64) -> bool {
    anibeam_library::overlay::split(id).is_some()
}

/// Puts the file to the host chunk by chunk, saying how far it got, and returns the
/// host's answer to the last chunk.
async fn put_file(
    ctx: &Arc<JobCtx>,
    http: &reqwest::Client,
    base: &str,
    token: &str,
    local: &Local,
    device: &str,
) -> Result<wire::Received, CoreError> {
    use tokio::io::AsyncReadExt;
    let io = |e: std::io::Error| CoreError::internal(format!("reading the episode: {e}"));
    let mut file = tokio::fs::File::open(&local.path).await.map_err(io)?;
    let total = local.size;
    let label = i18n::tr("core-send-copying", &[("device", device.into())]);
    let mut at = 0u64;
    let mut buf = vec![0u8; CHUNK];
    loop {
        ctx.checkpoint()?;
        let mut filled = 0;
        while filled < CHUNK {
            let n = file.read(&mut buf[filled..]).await.map_err(io)?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        let last = at + filled as u64 >= total;
        let url = format!("{base}{}?at={at}", wire::receive_path(token));
        let reply: wire::Received = answer(
            http.put(url)
                .timeout(if last { LAST_FOR } else { CHUNK_FOR })
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .body(buf[..filled].to_vec()),
            device,
        )
        .await?;
        at += filled as u64;
        ctx.progress(at, Some(total), &label);
        if last || filled == 0 {
            if at != total {
                return Err(CoreError::service(
                    "host",
                    "conflict",
                    i18n::tr("core-send-changed", &[]),
                ));
            }
            return Ok(reply);
        }
    }
}

/// Sends one request to the host and reads its JSON answer, or its refusal in its words.
async fn answer<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
    device: &str,
) -> Result<T, CoreError> {
    let reply = request.send().await.map_err(|e| {
        tracing::info!("send to host: {device} did not answer: {e}");
        crate::targets::away(device)
    })?;
    let status = reply.status();
    let body: serde_json::Value = reply
        .json()
        .await
        .map_err(|_| CoreError::internal(format!("{device} answered {status}")))?;
    if !status.is_success() {
        // The host's own error where it sends one, as the call route does.
        if let Ok(error) = serde_json::from_value::<CoreError>(body["core"].clone()) {
            return Err(error);
        }
        let why = body["error"].as_str().unwrap_or_default().to_string();
        return Err(CoreError::service("host", "refused", why));
    }
    serde_json::from_value(body).map_err(|e| CoreError::internal(format!("{device}: {e}")))
}

// ---- The receiving side --------------------------------------------------------------

/// A file on its way here, by its token.
pub(crate) struct Incoming {
    /// Where it goes, and where it is written until it is whole.
    dest: PathBuf,
    part: PathBuf,
    /// The show's folder when this transfer made it, so a transfer that never finishes
    /// leaves no empty folder in the library.
    made: Option<PathBuf>,
    size: u64,
    written: u64,
    /// The history to merge once the file is in the library.
    document: Document,
    touched: Instant,
}

/// The files on their way here.
#[derive(Default)]
pub struct Inbox {
    incoming: Mutex<HashMap<String, Incoming>>,
}

impl Inbox {
    /// Drops the tokens nothing was put to for a while, and what they had written.
    fn sweep(&self) {
        let mut incoming = recover(&self.incoming);
        incoming.retain(|_, i| {
            let keep = i.touched.elapsed() < IDLE_FOR;
            if !keep {
                i.discard();
            }
            keep
        });
    }
}

impl Incoming {
    /// What a transfer that will not finish wrote: its part file, and the show's folder
    /// when it made it and nothing else is in it.
    fn discard(&self) {
        let _ = std::fs::remove_file(&self.part);
        if let Some(made) = &self.made {
            let _ = std::fs::remove_dir(made);
        }
    }
}

fn conflict(message: String) -> CoreError {
    CoreError::service("host", "conflict", message)
}

fn owner_only(profile: u64) -> Option<Response> {
    (profile != anibeam_foundation::trust::OWNER).then(|| {
        refused_with(
            StatusCode::FORBIDDEN,
            &CoreError::service("host", "not-yours", i18n::tr("core-send-owner-only", &[])),
        )
    })
}

fn json_reply(received: &wire::Received) -> Response {
    match serde_json::to_vec(received) {
        Ok(body) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            body,
        )
            .into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// A refused offer or chunk, in the call route's shape: the plain message, and the
/// core's error for the sender to show as its own.
fn refused(e: &CoreError) -> Response {
    let status = match e {
        CoreError::Invalid { .. } => StatusCode::BAD_REQUEST,
        CoreError::Service { code, .. } if code == "conflict" => StatusCode::CONFLICT,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    refused_with(status, e)
}

fn refused_with(status: StatusCode, e: &CoreError) -> Response {
    match serde_json::to_vec(&crate::stream::CallError::from(e)) {
        Ok(body) => (status, [(header::CONTENT_TYPE, "application/json")], body).into_response(),
        Err(_) => error(status, &e.to_string()),
    }
}

/// Where a file there goes here: under the series here that is the same show, else in a
/// folder of the show's name in the first library folder here that is there. None when a
/// part of the path would climb out of it.
fn destination(
    services: &anibeam_foundation::services::Services,
    doc: &Document,
    under: &str,
) -> Result<(PathBuf, Option<u64>), CoreError> {
    let entry = match doc.series.as_slice() {
        [one] => one,
        _ => return Err(CoreError::invalid("document", "one series, please")),
    };
    let film = entry.kind == "movie";
    let segments = segments(under)
        .filter(|s| !film || s.len() == 1)
        .ok_or_else(|| CoreError::invalid("file", "a path that leaves its series"))?;
    let here = services.store.read(history::locals)?;
    let mapped = history::map(std::slice::from_ref(entry), &here)
        .into_values()
        .next()
        .map(|i| &here[i]);
    if let Some(local) = mapped {
        if film {
            return Ok((PathBuf::from(&local.path), Some(local.id)));
        }
        let mut out = PathBuf::from(&local.path);
        out.extend(&segments);
        return Ok((out, Some(local.id)));
    }
    let folder = crate::transfer::file_name(&normalise(&entry.path));
    let mut parts = Path::new(&folder).components();
    if !film
        && !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        )
    {
        return Err(CoreError::invalid(
            "document",
            "a series with no folder name",
        ));
    }
    let root: Option<String> = services.store.read(|c| {
        Ok(c.query_row(
            "SELECT path FROM sources WHERE available = 1 ORDER BY id LIMIT 1",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?)
    })?;
    let root = root.ok_or_else(|| conflict(i18n::tr("core-send-no-folder", &[])))?;
    let mut out = PathBuf::from(root);
    if !film {
        out.push(&folder);
    }
    out.extend(&segments);
    Ok((out, None))
}

/// The folders and file of a place under a series, each one plain name: None when one
/// would climb out (`..`), name a root or a drive, or when there is none.
fn segments(under: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for s in under.split('/').filter(|s| !s.is_empty()) {
        let mut parts = Path::new(s).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) || s.contains('\\')
        {
            return None;
        }
        out.push(s.to_string());
    }
    (!out.is_empty()).then_some(out)
}

/// The series here a path lies in, once a scan has it.
fn series_holding(
    services: &anibeam_foundation::services::Services,
    dest: &Path,
) -> Option<(u64, u64)> {
    let path = dest.to_string_lossy().into_owned();
    services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT s.id, s.source_id FROM files f JOIN series s ON s.id = f.series_id WHERE f.path = ?1",
                [&path],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
            )
            .optional()?)
        })
        .ok()
        .flatten()
}

/// The library folder a path lies under.
fn source_holding(services: &anibeam_foundation::services::Services, dest: &Path) -> Option<u64> {
    let sources: Vec<(u64, String)> = services
        .store
        .read(|c| {
            let mut stmt = c.prepare("SELECT id, path FROM sources")?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?))
                })?
                .collect::<Result<_, _>>()?;
            Ok(rows)
        })
        .ok()?;
    sources
        .into_iter()
        .filter(|(_, root)| dest.starts_with(root))
        .max_by_key(|(_, root)| root.len())
        .map(|(id, _)| id)
}

/// Whether the library here lists the file at `dest` yet.
fn listed(services: &anibeam_foundation::services::Services, dest: &Path) -> bool {
    let path = dest.to_string_lossy().into_owned();
    services
        .store
        .read(move |c| {
            Ok(
                c.query_row("SELECT 1 FROM files WHERE path = ?1", [&path], |_| Ok(()))
                    .optional()?
                    .is_some(),
            )
        })
        .unwrap_or(false)
}

/// How many scans a landed file gets before its history is merged anyway: a scan that
/// was already running when it landed may have walked past it.
const SCANS: usize = 2;

/// Scans a file that just landed into the library until the library lists it, then merges
/// the history that came with it. The scan is of its series when one here holds it, else
/// of the library folder it landed in. A scan already running answers the start with its
/// own id and walks the new file only if it had not passed it, hence the second scan.
async fn take_in(
    host: &Arc<Host>,
    dest: PathBuf,
    series: Option<u64>,
    doc: Document,
) -> Result<u64, CoreError> {
    for _ in 0..SCANS {
        if listed(&host.services, &dest) {
            break;
        }
        let scope = match series.or_else(|| series_holding(&host.services, &dest).map(|(s, _)| s)) {
            Some(id) => anibeam_library::scan::ScanScope::Series(id),
            None => match source_holding(&host.services, &dest) {
                Some(id) => anibeam_library::scan::ScanScope::Source(id),
                None => break,
            },
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        struct Relay(tokio::sync::mpsc::UnboundedSender<Event>);
        impl EventListener for Relay {
            fn on_event(&self, event: Event) {
                let _ = self.0.send(event);
            }
        }
        // Listening before the scan starts, so one that ends at once is not missed.
        let _listening = anibeam_foundation::events::Listening::new(
            host.services.bus.clone(),
            Arc::new(Relay(tx)),
        );
        let job = anibeam_library::scan::start(&host.library, scope);
        // Finished is the one end a job has, failed or not.
        let _ = tokio::time::timeout(SCAN_FOR, async {
            while let Some(event) = rx.recv().await {
                if event
                    .job
                    .as_ref()
                    .is_some_and(|r| r.id == job && r.phase == JobPhase::Finished)
                {
                    break;
                }
            }
        })
        .await;
    }
    merge(host, doc).await
}

/// Merges an offer's history here. A merge that fails is the sender's to hear about: it
/// would otherwise say the host has the progress when it does not.
async fn merge(host: &Host, doc: Document) -> Result<u64, CoreError> {
    let m = history::merge(&host.services, doc).await?;
    Ok(m.views + m.completed + m.resume_points + m.removed)
}

/// `POST /api/v1/receive`: an episode offered by one of the owner's devices.
pub async fn offer(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(no) = owner_only(profile) {
        return no;
    }
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.trim().starts_with("application/json"));
    if !is_json {
        return error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "send the offer as application/json",
        );
    }
    if body.len() > OFFER_MAX {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "the offer is too big");
    }
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    let offer: wire::Offer = match serde_json::from_slice(&body) {
        Ok(o) => o,
        Err(e) => return error(StatusCode::BAD_REQUEST, &format!("not an offer: {e}")),
    };
    st.inbox.sweep();
    let doc = match format::parse(offer.document.as_bytes()) {
        Ok((doc, _)) => doc,
        Err(e) => return refused(&e),
    };
    let services = team.services.clone();
    let under = offer.file.clone();
    let placed = {
        let doc = doc.clone();
        tokio::task::spawn_blocking(move || destination(&services, &doc, &under)).await
    };
    let (dest, series) = match placed {
        Ok(Ok(placed)) => placed,
        Ok(Err(e)) => return refused(&e),
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    };
    if !offer.copy {
        // Only the history: it needs the show here to land on.
        if series.is_none() {
            return refused(&conflict(i18n::tr("core-send-not-on-host", &[])));
        }
        let merged = match merge(&team, doc).await {
            Ok(merged) => merged,
            Err(e) => return refused(&e),
        };
        st.forget().await;
        return json_reply(&wire::Received {
            merged,
            ..Default::default()
        });
    }
    match tokio::fs::metadata(&dest).await {
        Ok(m) if m.len() == offer.size => {
            let merged = take_in(&team, dest, series, doc).await;
            st.forget().await;
            let merged = match merged {
                Ok(merged) => merged,
                Err(e) => return refused(&e),
            };
            return json_reply(&wire::Received {
                merged,
                had: true,
                ..Default::default()
            });
        }
        Ok(_) => {
            return refused(&conflict(i18n::tr("core-send-other-file", &[])));
        }
        Err(_) => {}
    }
    let token = token();
    let made = dest
        .parent()
        .filter(|folder| !folder.exists())
        .map(Path::to_path_buf);
    let mut part = dest.clone().into_os_string();
    part.push(format!(".{}.part", &token[..8]));
    recover(&st.inbox.incoming).insert(
        token.clone(),
        Incoming {
            dest,
            part: PathBuf::from(part),
            made,
            size: offer.size,
            written: 0,
            document: doc,
            touched: Instant::now(),
        },
    );
    tracing::info!("receiving an episode of {} bytes", offer.size);
    json_reply(&wire::Received {
        token: Some(token),
        ..Default::default()
    })
}

fn token() -> String {
    rand::random::<[u8; 16]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The `at=` offset of a chunk, read by hand since axum's `query` feature is off.
fn at_offset(uri: &axum::http::Uri) -> Option<u64> {
    uri.query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("at="))
        .and_then(|v| v.parse().ok())
}

/// `PUT /api/v1/receive/{token}?at=<offset>`: the next chunk of an offered file. The
/// chunks come in order; the last one moves the file into place, scans it in and merges
/// its history before the answer.
pub async fn put(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    UrlPath(token): UrlPath<String>,
    uri: axum::http::Uri,
    body: Bytes,
) -> Response {
    if let Some(no) = owner_only(profile) {
        return no;
    }
    let Some(at) = at_offset(&uri) else {
        return error(StatusCode::BAD_REQUEST, "missing at=<offset>");
    };
    let Some(team) = st.live() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "core is shutting down");
    };
    st.inbox.sweep();
    // Taken out while the chunk is written, so a second request with the token finds
    // nothing rather than writing beside it.
    let Some(mut incoming) = recover(&st.inbox.incoming).remove(&token) else {
        return error(StatusCode::NOT_FOUND, "no such transfer");
    };
    let fail = |incoming: &Incoming, status: StatusCode, why: &str| {
        incoming.discard();
        error(status, why)
    };
    if at != incoming.written {
        return fail(
            &incoming,
            StatusCode::CONFLICT,
            "the chunks came out of order",
        );
    }
    if incoming.written + body.len() as u64 > incoming.size {
        return fail(
            &incoming,
            StatusCode::PAYLOAD_TOO_LARGE,
            "more than was offered",
        );
    }
    if let Err(e) = write_chunk(&incoming, &body).await {
        return fail(&incoming, StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    incoming.written += body.len() as u64;
    incoming.touched = Instant::now();
    if incoming.written < incoming.size {
        recover(&st.inbox.incoming).insert(token, incoming);
        return json_reply(&wire::Received::default());
    }
    // Whole: into place, unless something got there first.
    if tokio::fs::metadata(&incoming.dest).await.is_ok() {
        return fail(
            &incoming,
            StatusCode::CONFLICT,
            &i18n::tr("core-send-other-file", &[]),
        );
    }
    if let Err(e) = tokio::fs::rename(&incoming.part, &incoming.dest).await {
        return fail(&incoming, StatusCode::INTERNAL_SERVER_ERROR, &e.to_string());
    }
    let _ = std::fs::File::open(&incoming.dest).and_then(|f| f.set_modified(SystemTime::now()));
    tracing::info!("received an episode of {} bytes", incoming.size);
    let services = team.services.clone();
    let dest = incoming.dest.clone();
    let series = tokio::task::spawn_blocking(move || series_holding(&services, &dest).map(|s| s.0))
        .await
        .ok()
        .flatten();
    let merged = take_in(&team, incoming.dest, series, incoming.document).await;
    st.forget().await;
    let merged = match merged {
        Ok(merged) => merged,
        Err(e) => return refused(&e),
    };
    json_reply(&wire::Received {
        merged,
        ..Default::default()
    })
}

async fn write_chunk(incoming: &Incoming, chunk: &[u8]) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    if let Some(parent) = incoming.part.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(incoming.written > 0)
        .truncate(incoming.written == 0)
        .open(&incoming.part)
        .await?;
    file.write_all(chunk).await?;
    file.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn local(path: &str, series: &str, number: Option<f64>, season: Option<u32>) -> Local {
        Local {
            path: path.into(),
            size: 1,
            series_path: series.into(),
            film: false,
            number,
            season,
            kind: if number.is_some() { "episode" } else { "extra" }.into(),
        }
    }

    #[test]
    fn a_file_keeps_its_place_under_its_series() {
        let e = local(
            "/lib/Show/Season 2/Show - 03.mkv",
            "/lib/Show",
            Some(3.0),
            Some(2),
        );
        assert_eq!(place_under(&e).as_deref(), Some("Season 2/Show - 03.mkv"));
        let film = Local {
            film: true,
            ..local("/lib/Films/A Film.mkv", "/lib/Films/A Film.mkv", None, None)
        };
        assert_eq!(place_under(&film).as_deref(), Some("A Film.mkv"));
        assert_eq!(
            place_under(&local("/elsewhere/x.mkv", "/lib/Show", None, None)),
            None
        );
    }

    #[test]
    fn only_this_episodes_history_goes() {
        let e = local("/lib/Show/Show - 03.mkv", "/lib/Show", Some(3.0), None);
        let doc: Document = serde_json::from_value(json!({
            "format": "anibeam-export",
            "version": 2,
            "series": [
                {"kind": "series", "path": "/lib/Show"},
                {"kind": "series", "path": "/lib/Other"}
            ],
            "history": {
                "views": [
                    {"series": "/lib/Show", "lastEpisode": 3, "at": 10},
                    {"series": "/lib/Show", "lastEpisode": 4, "at": 11},
                    {"series": "/lib/Other", "lastEpisode": 3, "at": 12}
                ],
                "completed": [
                    {"series": "/lib/Show", "episode": 3, "at": 10},
                    {"series": "/lib/Show", "episode": 3, "season": 2, "at": 10},
                    {"series": "/lib/Show", "episode": 2, "at": 9}
                ],
                "resumePoints": [
                    {"series": "/lib/Show", "episode": 3, "position": 60, "duration": 1400, "at": 10},
                    {"file": "/lib/Show/Show - 03.mkv", "position": 60, "duration": 1400, "at": 10},
                    {"file": "/lib/Show/Show - 04.mkv", "position": 60, "duration": 1400, "at": 10}
                ]
            }
        }))
        .unwrap();
        let doc = episode_document(doc, &e);
        assert_eq!(doc.series.len(), 1);
        let h = doc.history.unwrap();
        assert_eq!(h.views.len(), 1);
        assert_eq!(h.completed.len(), 1);
        assert_eq!(h.resume_points.len(), 2);
    }

    #[test]
    fn a_path_that_climbs_out_of_its_series_goes_nowhere() {
        assert_eq!(
            segments("Season 2/Show - 03.mkv"),
            Some(vec!["Season 2".to_string(), "Show - 03.mkv".to_string()])
        );
        for bad in ["../x.mkv", "a/../../x.mkv", "a\\..\\x.mkv", "", "/", "./"] {
            assert_eq!(segments(bad), None, "{bad}");
        }
    }
}
