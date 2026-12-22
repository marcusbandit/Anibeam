//! Send to host (#1779): one episode of this device goes to a host it reads. Its history
//! and resume point merge into the host's, and with a copy its file goes too, so it then
//! lives in both places.
//!
//! The device sends; the host never reaches back. The sender posts an [`wire::Offer`]:
//! an `anibeam-export` document holding the episode's series and that episode's history
//! alone, the file's place under its series folder and its size. The host answers with a
//! one-shot token, and the sender puts the file to it in chunks over the same direct
//! tailnet connection the call route uses, so a device that does not share its own
//! library sends all the same and nothing passes through anibeam.app or a relay. Only
//! devices the tailnet says are the owner's may send ([`trust::receives`]): a device paired
//! from elsewhere signs its requests' paths but not their bodies.
//!
//! Nothing is deleted on either side: the history merges by the export's own rules, the
//! newer of each row winning, and the finishes this device took back (#651) stay out of
//! the offer, so no finish is taken back there.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::paths::normalise;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_host_api as wire;
use anibeam_library::fixes;
use axum::body::Bytes;
use axum::extract::{Path as UrlPath, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::OptionalExtension;

use crate::Host;
use crate::history;
use crate::place::{self, Onto, Sent, Shelf};
use crate::server::{Profile, Receives, Served, error};
use crate::targets;
use crate::transfer::format::{self, Completed, Document, History, ResumeEntry, View};
use crate::trust;

/// One chunk of a file on its way. Small enough that a chunk is one quick request and
/// the job can stop between two, big enough that the requests are few.
pub const CHUNK: usize = 8 * 1024 * 1024;
/// How long an offer of the history alone may take: the host merges it before it answers.
const OFFER_FOR: Duration = Duration::from_secs(60);
/// How long one chunk may take over a slow path.
const CHUNK_FOR: Duration = Duration::from_secs(120);
/// How long the last chunk may take, and an offer with a file, which the host may hold
/// already: it scans the file in, which can take [`SCANS`] scans, and merges the history
/// before it answers.
const LAST_FOR: Duration = Duration::from_secs(2 * 120 + 120);
/// How long giving up a copy may take: the host clears it by itself later anyway.
const GIVE_UP_FOR: Duration = Duration::from_secs(5);
/// How long the host waits for the scan that takes a new file in before it merges.
const SCAN_FOR: Duration = Duration::from_secs(120);
/// A token nothing was put to for this long is dropped, with what it had written.
const IDLE_FOR: Duration = Duration::from_secs(10 * 60);
/// A document bigger than this is not one episode's.
const OFFER_MAX: usize = 4 * 1024 * 1024;
/// Only an episode of a show is sent: the app offers nothing else, and both sides refuse it.
fn one_episode() -> CoreError {
    CoreError::invalid("file", i18n::tr("core-send-episodes-only", &[]))
}

// ---- The sending side ----------------------------------------------------------------

/// The episode as this device holds it.
#[derive(Clone, Debug)]
struct Local {
    path: String,
    /// 0 when the file itself stays here.
    size: u64,
    series_path: String,
    /// The library's own name for the series.
    name: String,
    /// The series' folder under its library folder, one name each.
    folder: Vec<String>,
    /// Whether the person confirmed the series' match, rather than the auto-match.
    confirmed: bool,
    /// Whether the series holds several parts of its show, so its match is the first's.
    spans: bool,
    /// The key its history is kept under.
    key: String,
    number: Option<f64>,
    season: Option<u32>,
    kind: String,
}

/// Reads the episode, and its file's size when the file goes too: the history alone needs
/// nothing of the drive the file is on.
fn read_local(services: &Services, file: u64, copy: bool) -> Result<Local, CoreError> {
    let gone = || CoreError::NotFound {
        what: Entity::File,
        id: file,
    };
    let (series, mut local) = services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT f.path, f.number, f.season, f.kind, f.episode_key, f.series_id
                 FROM files f WHERE f.id = ?1",
                [file as i64],
                |r| {
                    Ok((
                        r.get::<_, i64>(5)? as u64,
                        Local {
                            path: r.get(0)?,
                            size: 0,
                            series_path: String::new(),
                            name: String::new(),
                            folder: Vec::new(),
                            confirmed: false,
                            spans: false,
                            key: r.get(4)?,
                            number: r.get(1)?,
                            season: r
                                .get::<_, Option<i64>>(2)?
                                .and_then(|s| u32::try_from(s).ok()),
                            kind: r.get(3)?,
                        },
                    ))
                },
            )
            .optional()?)
        })?
        .ok_or_else(gone)?;
    let shelf = place::shelves(services, Some(series))?
        .pop()
        .ok_or_else(gone)?;
    // A film, or a video the library lists as one because it is in no show's folder.
    if shelf.local.is_film() {
        return Err(one_episode());
    }
    local.folder = place::under_library(&shelf.local.path, &shelf.source);
    local.confirmed = shelf.local.confirmed();
    local.spans = place::Spot::of(&shelf).spans();
    local.name = shelf.name;
    local.series_path = shelf.local.path;
    if copy {
        local.size = std::fs::metadata(&local.path)
            .map_err(|_| CoreError::Unavailable {
                path: local.path.clone(),
            })?
            .len();
    }
    Ok(local)
}

/// The file's place under its series folder, `/` between folders.
fn place_under(local: &Local) -> Option<String> {
    let file = normalise(&local.path);
    let series = normalise(&local.series_path);
    let names = place::names_below(&file, &series);
    (!names.is_empty()).then(|| names.join("/"))
}

/// Whether a history row is this episode's: by its key when the row names a file, else by
/// its number and season (a row with no season is the first season's).
fn same_episode(local: &Local, number: f64, season: Option<u32>, file: Option<&str>) -> bool {
    if let Some(file) = file {
        return is_its_file(local, file);
    }
    local.kind == "episode"
        && local.number == Some(number)
        && season.unwrap_or(1) == local.season.unwrap_or(1)
}

/// Whether a path in the document is this file's. The export writes the series' path and
/// the history key after it, which for an extra in a folder of its show leaves the folder
/// out, so the path is compared that way and not with where the file is.
fn is_its_file(local: &Local, file: &str) -> bool {
    let file = normalise(file);
    let series = normalise(&local.series_path);
    file == normalise(&local.path)
        || file == format!("{}/{}", series.trim_end_matches('/'), local.key)
}

/// The document an offer carries: the series alone, and the history of this episode
/// alone.
fn episode_document(mut doc: Document, local: &Local) -> Document {
    let series = normalise(&local.series_path);
    doc.series.retain(|s| normalise(&s.path) == series);
    // How its person says this file reads, which its name does not tell the host.
    let under = place_under(local);
    for entry in &mut doc.series {
        entry
            .fixes
            .retain(|f| under.as_deref() == Some(f.path.as_str()));
    }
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
            // A finish taken back here stays on the host: sending deletes nothing.
            removed: Vec::new(),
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
                    ResumeEntry::File { file, .. } => is_its_file(local, file),
                })
                .collect(),
            extra: HashMap::new(),
        }
    });
    doc
}

/// Starts sending one episode to the host `to` names. Ends in `SentToHost`.
pub fn start(host: &Arc<Host>, file: u64, to: Target, copy: bool) -> Result<u64, CoreError> {
    if overlay_id(file) {
        return Err(CoreError::invalid(
            "file",
            i18n::tr("core-send-not-here", &[]),
        ));
    }
    let local = read_local(&host.services, file, copy)?;
    // Its size is the whole episode's from the start, so a copy would pass for whole.
    if copy && anibeam_downloads::is_writing(&host.downloads, &local.path) {
        return Err(CoreError::service(
            "host",
            "conflict",
            i18n::tr("core-send-downloading", &[]),
        ));
    }
    let under = place_under(&local)
        .ok_or_else(|| CoreError::invalid("file", i18n::tr("core-send-not-here", &[])))?;
    let owner = host.clone();
    Ok(host
        .services
        .jobs
        .clone()
        .start(JobKind::SendToHost, move |ctx| async move {
            let (library, base) = targets::locate(&owner, &to).await?;
            let device = library.name;
            if !library.features.iter().any(|f| f == wire::FEATURE_RECEIVE) {
                return Err(CoreError::service(
                    "host",
                    "no-receive",
                    i18n::tr("core-send-not-taken", &[("device", device.into())]),
                ));
            }
            let services = owner.services.clone();
            let built = local.clone();
            let doc = tokio::task::spawn_blocking(move || {
                history::documented(&services, true).map(|d| episode_document(d, &built))
            })
            .await
            .map_err(|e| CoreError::internal(e.to_string()))??;
            let offer = wire::Offer {
                document: serde_json::to_string(&doc)
                    .map_err(|e| CoreError::internal(e.to_string()))?,
                name: local.name.clone(),
                folder: local.folder.join("/"),
                guessed: !local.confirmed,
                spans: local.spans,
                file: under,
                number: local.number.filter(|_| local.kind == "episode"),
                season: local.season,
                extra: local.kind != "episode",
                size: local.size,
                copy,
            };
            let http = owner.libraries.http()?;
            let mut received: wire::Received = answer(
                http.post(format!("{base}{}", wire::RECEIVE))
                    .timeout(if copy { LAST_FOR } else { OFFER_FOR })
                    .json(&offer),
                &device,
            )
            .await?;
            let mut copied = false;
            if let Some(token) = received.token.take() {
                received = match put_file(&ctx, &http, &base, &token, &local, &device).await {
                    Ok(received) => received,
                    Err(e) => {
                        // Stopped here or cut off: the host need not keep the piece it has.
                        let _ = http
                            .delete(format!("{base}{}", wire::receive_path(&token)))
                            .timeout(GIVE_UP_FOR)
                            .send()
                            .await;
                        return Err(e);
                    }
                };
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
        targets::away(device)
    })?;
    let status = reply.status();
    let body: serde_json::Value = reply
        .json()
        .await
        .map_err(|_| CoreError::internal(format!("{device} answered {status}")))?;
    if !status.is_success() {
        // The host's own error where it sends one, as the call route does.
        if let Ok(error) = serde_json::from_value::<CoreError>(body["core"].clone()) {
            return Err(targets::from_host(error, device));
        }
        let why = body["error"].as_str().unwrap_or_default().to_string();
        return Err(targets::from_host(
            CoreError::service("host", "refused", why),
            device,
        ));
    }
    serde_json::from_value(body).map_err(|e| CoreError::internal(format!("{device}: {e}")))
}

// ---- The receiving side --------------------------------------------------------------

/// A file on its way here. Dropped before it landed, it takes what it wrote with it.
pub(crate) struct Incoming {
    /// Where it goes once it is whole. Its library folder has to be there for every chunk.
    place: place::Place,
    wrote: Wrote,
    /// This transfer's note in `CorePaths::receiving_dir`, for a start after a crash.
    note: PathBuf,
    size: u64,
    written: u64,
    /// What to merge once the file is in the library.
    news: News,
    landed: bool,
    /// The timer that drops it when nothing more comes.
    expiry: Option<tokio::task::AbortHandle>,
}

/// What comes with an episode besides its file: its history, and the match and the quick
/// fix the person there chose for it.
#[derive(Clone, Debug)]
struct News {
    history: Option<History>,
    match_: Option<format::MatchEntry>,
    fix: Option<format::FixEntry>,
}

/// What a transfer leaves in the library until it lands: its part file, and the folders it
/// made for it, the deepest first.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Wrote {
    part: PathBuf,
    made: Vec<PathBuf>,
}

impl Wrote {
    /// Clears it: the part file, and the folders when nothing else is in them.
    fn clear(&self) {
        if self.part.extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(&self.part);
        }
        for folder in &self.made {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        if let Some(expiry) = self.expiry.take() {
            expiry.abort();
        }
        if !self.landed {
            self.wrote.clear();
        }
        let _ = std::fs::remove_file(&self.note);
    }
}

/// The files on their way here, by their tokens.
pub struct Inbox {
    incoming: Arc<Mutex<HashMap<String, Incoming>>>,
    idle: Duration,
    /// Held while a whole file is moved into place, so each is read against the last.
    landing: tokio::sync::Mutex<()>,
}

impl Default for Inbox {
    fn default() -> Self {
        Inbox {
            incoming: Arc::default(),
            idle: IDLE_FOR,
            landing: tokio::sync::Mutex::default(),
        }
    }
}

impl Inbox {
    /// Holds a transfer for its next chunk, and drops it when none comes in time.
    fn hold(&self, token: String, mut incoming: Incoming) {
        let map = Arc::downgrade(&self.incoming);
        let (idle, key) = (self.idle, token.clone());
        let timer = tokio::spawn(async move {
            tokio::time::sleep(idle).await;
            if let Some(map) = map.upgrade() {
                let gone = recover(&map).remove(&key);
                drop(gone);
            }
        });
        incoming.expiry = Some(timer.abort_handle());
        recover(&self.incoming).insert(token, incoming);
    }

    /// Takes a transfer out while a chunk of it is written, so a second request with the
    /// token finds nothing rather than writing beside it.
    fn take(&self, token: &str) -> Option<Incoming> {
        let mut incoming = recover(&self.incoming).remove(token)?;
        if let Some(expiry) = incoming.expiry.take() {
            expiry.abort();
        }
        Some(incoming)
    }
}

/// Clears what transfers wrote before the last run ended without finishing them. Only
/// what a note here names is touched, never another app's `.part` file.
pub(crate) fn clear_stale(notes: &Path) {
    let Ok(found) = std::fs::read_dir(notes) else {
        return;
    };
    for note in found.flatten().map(|e| e.path()) {
        if let Some(wrote) = std::fs::read(&note)
            .ok()
            .and_then(|b| serde_json::from_slice::<Wrote>(&b).ok())
        {
            wrote.clear();
        }
        let _ = std::fs::remove_file(note);
    }
}

/// Runs a request's work to its end on a task of its own: a sender that hangs up takes the
/// request with it, but not a chunk half written or a history half merged.
async fn to_the_end(work: impl Future<Output = Response> + Send + 'static) -> Response {
    match tokio::spawn(work).await {
        Ok(answer) => answer,
        Err(e) => {
            tracing::warn!("receiving an episode: {e}");
            refused(&stopped())
        }
    }
}

fn conflict(message: String) -> CoreError {
    CoreError::service("host", "conflict", message)
}

/// The copy ended before the file was whole: the transfer is not known here (any more), or
/// its chunks do not add up.
fn stopped() -> CoreError {
    conflict(i18n::tr("core-send-stopped", &[]))
}

/// A library folder that is not there now.
fn offline() -> CoreError {
    conflict(i18n::tr("core-send-offline", &[]))
}

fn cannot_save(e: &std::io::Error) -> CoreError {
    tracing::warn!("receiving an episode: {e}");
    conflict(match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
            i18n::tr("core-send-disk-full", &[])
        }
        _ => i18n::tr("core-send-cannot-save", &[("error", e.to_string().into())]),
    })
}

/// Refuses anyone but the owner, on a device the tailnet says is theirs
/// ([`trust::receives`]).
fn not_taken(profile: u64, receives: trust::Receives) -> Option<Response> {
    let why = match receives {
        trust::Receives::Outside => "core-send-tailnet-only",
        trust::Receives::NoOwner => "core-send-no-owner",
        trust::Receives::Unread => "core-send-tailnet-unread",
        trust::Receives::NotOwners => "core-send-owner-only",
        trust::Receives::Yes if profile != anibeam_foundation::trust::OWNER => {
            "core-send-owner-only"
        }
        trust::Receives::Yes => return None,
    };
    Some(refused_with(
        StatusCode::FORBIDDEN,
        &CoreError::service("host", "not-yours", i18n::tr(why, &[])),
    ))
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

/// Where an offer lands here: the place its file goes to, or without a copy the episode
/// its history merges onto.
enum Landing {
    File { place: place::Place, had: bool },
    Progress { series: u64, onto: Onto },
}

/// Reads the offer against the library here.
fn landing(
    services: &Services,
    doc: Document,
    offer: &wire::Offer,
) -> Result<(Landing, News), CoreError> {
    let [entry] = doc.series.as_slice() else {
        return Err(CoreError::invalid("document", "one series, please"));
    };
    let bad_name = || conflict(i18n::tr("core-send-bad-name", &[]));
    if entry.kind == "movie" {
        return Err(one_episode());
    }
    let file = segments(&offer.file).ok_or_else(bad_name)?;
    let folder = segments(&offer.folder).ok_or_else(bad_name)?;
    // Only what the library reads lands in it: a video, under no folder the walk skips.
    if !read_by_the_walk(&folder, &file) {
        return Err(conflict(i18n::tr("core-send-not-video", &[])));
    }
    let sent = Sent::of(entry, offer, folder, file);
    let here: Vec<Shelf> = place::shelves(services, None)?;
    let landing = if offer.copy {
        let sources: Vec<(String, bool)> = services.store.read(|c| {
            let mut stmt = c.prepare("SELECT path, available FROM sources ORDER BY id")?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? == 1)))?
                .collect::<Result<_, _>>()?;
            Ok(rows)
        })?;
        let place = place::place(&sent, &here, &sources)?;
        let had = place::already_there(&place, &sent);
        if !had && !place.dest.exists() {
            place::keeps_the_rest(&place)?;
        }
        Landing::File { place, had }
    } else {
        // Only the history: it needs the episode's season here to land on.
        let (series, onto) = place::progress(&sent, &here)
            .ok_or_else(|| conflict(i18n::tr("core-send-not-on-host", &[])))?;
        Landing::Progress { series, onto }
    };
    let news = News {
        match_: entry.match_.clone().filter(|_| sent.match_is_kept()),
        fix: entry.fixes.first().cloned(),
        history: doc.history,
    };
    Ok((landing, news))
}

/// The folders and file of a place under a series, each one plain name: None when one
/// would climb out (`..`), name a root or a drive, or cannot be saved here, or when there
/// is none.
fn segments(under: &str) -> Option<Vec<String>> {
    plain_names(under, cfg!(windows))
}

/// Whether the library's walk reads a file by this name in these folders: a video, and no
/// name it skips on the way (a dot entry, an unfinished download's).
fn read_by_the_walk(folder: &[String], file: &[String]) -> bool {
    let Some(name) = file.last() else {
        return false;
    };
    anibeam_foundation::names::is_video(name)
        && !folder
            .iter()
            .chain(file)
            .any(|n| anibeam_library::walk::is_ignored_name(n))
}

/// Whether Windows keeps this name as it is written. It takes a colon for a stream of
/// another file and drops a dot or space at the end, so a file by such a name would land
/// under another one.
fn windows_keeps(name: &str) -> bool {
    !name.contains(|c: char| c.is_control() || "<>:\"|?*".contains(c))
        && !name.ends_with(['.', ' '])
}

fn plain_names(under: &str, windows: bool) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for s in under.split('/').filter(|s| !s.is_empty()) {
        let mut parts = Path::new(s).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) || s.contains('\\')
            || (windows && !windows_keeps(s))
        {
            return None;
        }
        out.push(s.to_string());
    }
    (!out.is_empty()).then_some(out)
}

/// The series here that lists the file at `dest`, once a scan has it, and whether it is
/// the only file of that series.
fn series_holding(services: &Services, dest: &Path) -> Option<(u64, bool)> {
    let path = dest.to_string_lossy().into_owned();
    services
        .store
        .read(|c| {
            Ok(c.query_row(
                "SELECT series_id,
                        NOT EXISTS (SELECT 1 FROM files o
                                    WHERE o.series_id = f.series_id AND o.path <> f.path)
                 FROM files f WHERE path = ?1",
                [&path],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)),
            )
            .optional()?)
        })
        .ok()
        .flatten()
}

/// How many scans a landed file gets before its history is merged anyway: a scan that
/// was already running when it landed may have walked past it.
const SCANS: usize = 2;

/// Scans a file that just landed into the library until the library lists it, then merges
/// the history that came with it onto the episode the library reads it as. The show's
/// folder is scanned, never the whole library folder: a new season folder can change what
/// the ones beside it are. A scan already running answers the start with its own id and
/// walks the new file only if it had not passed it, hence the second scan.
async fn take_in(
    host: &Arc<Host>,
    dest: PathBuf,
    top: PathBuf,
    news: News,
) -> Result<u64, CoreError> {
    for _ in 0..SCANS {
        if series_holding(&host.services, &dest).is_some() {
            break;
        }
        let scope =
            anibeam_library::scan::ScanScope::Paths(vec![top.to_string_lossy().into_owned()]);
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
    let Some((series, alone)) = series_holding(&host.services, &dest) else {
        // Nothing here to merge onto yet: the sender hears that the progress is not here.
        return Err(conflict(i18n::tr("core-send-not-read", &[])));
    };
    // The match is for this one part of the show, so it goes on a series that is new here.
    let News {
        history, match_, ..
    } = news;
    let match_ = match_.filter(|_| alone);
    merge(host, history, match_, series, &Onto::File(dest)).await
}

/// Merges an offer's history onto the episode here it was placed on. A merge that fails is
/// the sender's to hear about: it would otherwise say the host has the progress when it
/// does not.
async fn merge(
    host: &Host,
    history: Option<History>,
    match_: Option<format::MatchEntry>,
    series: u64,
    onto: &Onto,
) -> Result<u64, CoreError> {
    let m = history::merge_episode(&host.services, history, match_, series, onto).await?;
    Ok(m.views + m.completed + m.resume_points)
}

/// `POST /api/v1/receive`: an episode offered by one of the owner's devices.
pub async fn offer(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    axum::Extension(Receives(receives)): axum::Extension<Receives>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(no) = not_taken(profile, receives) {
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
    let offer: wire::Offer = match serde_json::from_slice(&body) {
        Ok(o) => o,
        Err(e) => return error(StatusCode::BAD_REQUEST, &format!("not an offer: {e}")),
    };
    to_the_end(async move { answered(offered(&st, offer).await) }).await
}

/// Any failure as a refusal in the core's own words, so the sender can say what it was.
fn answered(done: Result<wire::Received, CoreError>) -> Response {
    match done {
        Ok(received) => json_reply(&received),
        Err(e) => refused(&e),
    }
}

async fn offered(st: &Arc<Served>, offer: wire::Offer) -> Result<wire::Received, CoreError> {
    let team = st.live().ok_or_else(stopped)?;
    let (mut doc, _) = format::parse(offer.document.as_bytes())?;
    if let Some(history) = doc.history.as_mut() {
        history.removed.clear();
    }
    let services = team.services.clone();
    let size = offer.size;
    let (landing, news) = tokio::task::spawn_blocking(move || landing(&services, doc, &offer))
        .await
        .map_err(|e| CoreError::internal(e.to_string()))??;
    let place = match landing {
        Landing::Progress { series, onto } => {
            let merged = merge(&team, news.history, None, series, &onto).await?;
            st.forget().await;
            return Ok(wire::Received {
                merged,
                ..Default::default()
            });
        }
        Landing::File { place, had: true } => {
            let merged = take_in(&team, place.dest, place.top, news).await;
            st.forget().await;
            return Ok(wire::Received {
                merged: merged?,
                had: true,
                ..Default::default()
            });
        }
        Landing::File { place, had: false } => place,
    };
    let (dest, root) = (&place.dest, &place.root);
    if tokio::fs::symlink_metadata(dest).await.is_ok() {
        return Err(conflict(i18n::tr("core-send-other-file", &[])));
    }
    let token = token();
    let wrote = Wrote {
        // Named by the token alone: a file's own name can be as long as a name may be.
        part: dest.with_file_name(format!(".{}.part", &token[..8])),
        made: dest
            .ancestors()
            .skip(1)
            .take_while(|folder| *folder != root.as_path() && !folder.exists())
            .map(Path::to_path_buf)
            .collect(),
    };
    let notes = team.services.paths.receiving_dir();
    let note = notes.join(format!("{}.json", &token[..8]));
    let noted = std::fs::create_dir_all(&notes)
        .and_then(|()| std::fs::write(&note, serde_json::to_vec(&wrote).unwrap_or_default()));
    if let Err(e) = noted {
        return Err(cannot_save(&e));
    }
    tracing::info!("receiving an episode of {size} bytes");
    st.inbox.hold(
        token.clone(),
        Incoming {
            place,
            wrote,
            note,
            size,
            written: 0,
            news,
            landed: false,
            expiry: None,
        },
    );
    Ok(wire::Received {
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

/// `PUT /api/v1/receive/{token}?at=<offset>`: the next chunk of an offered file. The
/// chunks come in order; the last one moves the file into place, scans it in and merges
/// its history before the answer.
pub async fn put(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    axum::Extension(Receives(receives)): axum::Extension<Receives>,
    UrlPath(token): UrlPath<String>,
    uri: axum::http::Uri,
    body: Bytes,
) -> Response {
    if let Some(no) = not_taken(profile, receives) {
        return no;
    }
    let at = uri
        .query()
        .and_then(|q| wire::query_value(q, "at"))
        .and_then(|at| at.parse().ok());
    let Some(at) = at else {
        return error(StatusCode::BAD_REQUEST, "missing at=<offset>");
    };
    to_the_end(async move { answered(chunk(&st, token, at, &body).await) }).await
}

/// `DELETE /api/v1/receive/{token}`: the sender gave the copy up.
pub async fn give_up(
    State(st): State<Arc<Served>>,
    axum::Extension(Profile(profile)): axum::Extension<Profile>,
    axum::Extension(Receives(receives)): axum::Extension<Receives>,
    UrlPath(token): UrlPath<String>,
) -> Response {
    if let Some(no) = not_taken(profile, receives) {
        return no;
    }
    drop(st.inbox.take(&token));
    json_reply(&wire::Received::default())
}

/// Writes one chunk. Any error on the way drops the transfer, and what it wrote with it.
async fn chunk(
    st: &Arc<Served>,
    token: String,
    at: u64,
    body: &[u8],
) -> Result<wire::Received, CoreError> {
    let team = st.live().ok_or_else(stopped)?;
    let mut incoming = st.inbox.take(&token).ok_or_else(stopped)?;
    if at != incoming.written || incoming.written + body.len() as u64 > incoming.size {
        return Err(stopped());
    }
    if !incoming.place.root.is_dir() {
        return Err(offline());
    }
    // The piece so far has to be there whole: something else cleared it, or wrote to it.
    if incoming.written > 0 && part_len(&incoming.wrote.part).await != Some(incoming.written) {
        return Err(stopped());
    }
    write_chunk(&incoming, body)
        .await
        .map_err(|e| cannot_save(&e))?;
    incoming.written += body.len() as u64;
    if incoming.written < incoming.size {
        st.inbox.hold(token, incoming);
        return Ok(wire::Received::default());
    }
    // Whole: into place, unless something got there first.
    if part_len(&incoming.wrote.part).await != Some(incoming.size) {
        return Err(stopped());
    }
    let place = incoming.place.clone();
    {
        let _alone = st.inbox.landing.lock().await;
        if tokio::fs::symlink_metadata(&place.dest).await.is_ok() {
            return Err(conflict(i18n::tr("core-send-other-file", &[])));
        }
        // Another file may have landed since the offer was read.
        let read = place.clone();
        tokio::task::spawn_blocking(move || place::keeps_the_rest(&read))
            .await
            .map_err(|e| CoreError::internal(e.to_string()))??;
        // Before the file is there, so no scan reads it by its name first.
        let fixed = match &incoming.news.fix {
            Some(fix) => keep_fix(&team.services, &place.dest, fix).await?,
            None => false,
        };
        if let Err(e) = tokio::fs::rename(&incoming.wrote.part, &place.dest).await {
            if fixed {
                drop_fix(&team.services, &place.dest).await?;
            }
            return Err(cannot_save(&e));
        }
        incoming.landed = true;
    }
    let _ = std::fs::File::open(&place.dest).and_then(|f| f.set_modified(SystemTime::now()));
    tracing::info!("received an episode of {} bytes", incoming.size);
    let merged = take_in(&team, place.dest, place.top, incoming.news.clone()).await;
    st.forget().await;
    Ok(wire::Received {
        merged: merged?,
        ..Default::default()
    })
}

/// Stores how the person there says the file about to land at `dest` reads, unless it has a
/// fix here already. Says whether it did.
async fn keep_fix(
    services: &Services,
    dest: &Path,
    fix: &format::FixEntry,
) -> Result<bool, CoreError> {
    if fixes::check(&fix.reading).is_err() {
        return Ok(false);
    }
    let path = dest.to_string_lossy().into_owned();
    let was = fix.was.as_ref().filter(|w| fixes::check(w).is_ok());
    let (reading, was) = (
        serde_json::to_string(&fix.reading)?,
        serde_json::to_string(was.unwrap_or(&fix.reading))?,
    );
    services
        .store
        .write_async(move |c| {
            Ok(c.execute(
                "INSERT INTO file_fixes (path, reading, was, fixed_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(path) DO NOTHING",
                rusqlite::params![path, reading, was, time::now_secs()],
            )? > 0)
        })
        .await
}

async fn drop_fix(services: &Services, dest: &Path) -> Result<(), CoreError> {
    let path = dest.to_string_lossy().into_owned();
    services
        .store
        .write_async(move |c| {
            c.execute("DELETE FROM file_fixes WHERE path = ?1", [&path])?;
            Ok(())
        })
        .await
}

async fn part_len(part: &Path) -> Option<u64> {
    tokio::fs::metadata(part).await.ok().map(|m| m.len())
}

/// Writes a chunk at the end of the part file. Only the first makes the file and its
/// folders; a later one that finds them gone fails, and never starts a file of its own.
async fn write_chunk(incoming: &Incoming, chunk: &[u8]) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let begins = incoming.written == 0;
    if begins && let Some(parent) = incoming.wrote.part.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut file = tokio::fs::OpenOptions::new()
        .create_new(begins)
        .append(true)
        .open(&incoming.wrote.part)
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
            name: String::new(),
            folder: place::under_library(series, "/lib"),
            confirmed: false,
            spans: false,
            key: number.map_or_else(|| crate::transfer::file_name(path), |n| format!("{n}")),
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
    fn a_folders_place_is_under_its_library_folder() {
        assert_eq!(
            place::under_library("/lib/Show/Season 2", "/lib"),
            ["Show", "Season 2"]
        );
        assert_eq!(place::under_library("/lib/Show", "/lib/"), ["Show"]);
        // The library folder is the show itself, or holds its seasons.
        assert_eq!(place::under_library("/lib/Show", "/lib/Show"), ["Show"]);
        assert_eq!(
            place::under_library("/lib/Show/Season 2", "/lib/Show"),
            ["Show", "Season 2"]
        );
    }

    #[test]
    fn an_extra_in_a_folder_takes_its_history_and_no_finish_is_taken_back() {
        let e = local("/lib/Show/Extras/NCOP1.mkv", "/lib/Show", None, None);
        let doc: Document = serde_json::from_value(json!({
            "format": "anibeam-export",
            "version": 2,
            "series": [{"kind": "series", "path": "/lib/Show"}],
            "history": {
                "completed": [
                    {"series": "/lib/Show", "episode": 1, "file": "/lib/Show/NCOP1.mkv", "at": 10},
                    {"series": "/lib/Show", "episode": 2, "file": "/lib/Show/NCOP2.mkv", "at": 10}
                ],
                "removed": [
                    {"series": "/lib/Show", "episode": 1, "file": "/lib/Show/NCOP1.mkv", "at": 20}
                ],
                "resumePoints": [
                    {"file": "/lib/Show/NCOP1.mkv", "position": 60, "duration": 90, "at": 10}
                ]
            }
        }))
        .unwrap();
        let h = episode_document(doc, &e).history.unwrap();
        assert_eq!(h.completed.len(), 1);
        assert_eq!(h.resume_points.len(), 1);
        assert!(h.removed.is_empty(), "sending takes nothing back");
    }

    fn incoming(dir: &Path) -> Incoming {
        let folder = dir.join("Show/Season 2");
        std::fs::create_dir_all(&folder).unwrap();
        let wrote = Wrote {
            part: folder.join(".ab.part"),
            made: vec![folder.clone(), dir.join("Show")],
        };
        std::fs::write(&wrote.part, b"half").unwrap();
        let note = dir.join("note.json");
        std::fs::write(&note, serde_json::to_vec(&wrote).unwrap()).unwrap();
        Incoming {
            place: place::Place {
                dest: folder.join("ep.mkv"),
                root: dir.to_path_buf(),
                top: dir.join("Show"),
            },
            wrote,
            note,
            size: 8,
            written: 4,
            news: News {
                history: None,
                match_: None,
                fix: None,
            },
            landed: false,
            expiry: None,
        }
    }

    #[tokio::test]
    async fn a_copy_nothing_more_comes_for_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox {
            idle: Duration::from_millis(20),
            ..Inbox::default()
        };
        inbox.hold("t".into(), incoming(dir.path()));
        assert!(dir.path().join("Show").exists());
        for _ in 0..200 {
            if !dir.path().join("Show").exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            !dir.path().join("Show").exists(),
            "the part and its folders"
        );
        assert!(!dir.path().join("note.json").exists());
        assert!(inbox.take("t").is_none());
    }

    #[tokio::test]
    async fn a_piece_that_vanished_is_never_started_again() {
        let dir = tempfile::tempdir().unwrap();
        let incoming = incoming(dir.path());
        std::fs::remove_file(&incoming.wrote.part).unwrap();
        assert!(write_chunk(&incoming, b"rest").await.is_err());
        assert!(!incoming.wrote.part.exists());
        // Nor the folder it was in.
        std::fs::remove_dir_all(dir.path().join("Show")).unwrap();
        assert!(write_chunk(&incoming, b"rest").await.is_err());
        assert!(!dir.path().join("Show").exists());
    }

    #[test]
    fn a_start_clears_only_what_its_notes_name() {
        let dir = tempfile::tempdir().unwrap();
        let notes = dir.path().join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        let left = incoming(dir.path());
        std::fs::copy(&left.note, notes.join("a.json")).unwrap();
        // As a crash would: nothing dropped.
        std::mem::forget(left);
        let other = dir.path().join("Show/another app.part");
        std::fs::write(&other, b"x").unwrap();
        clear_stale(&notes);
        assert!(!dir.path().join("Show/Season 2").exists());
        assert!(other.exists(), "not one of ours");
        assert_eq!(std::fs::read_dir(&notes).unwrap().count(), 0);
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

    #[test]
    fn only_a_video_the_library_reads_is_taken() {
        let names = |s: &str| s.split('/').map(str::to_string).collect::<Vec<_>>();
        assert!(read_by_the_walk(
            &names("Show"),
            &names("Season 2/Show - 03.mkv")
        ));
        for (folder, file) in [
            ("Show", "Show - 03.exe"),
            ("Show", "Show - 03.mkv.part"),
            ("Show", ".Show - 03.mkv"),
            (".hidden", "Show - 03.mkv"),
            ("Show", ".cache/Show - 03.mkv"),
            ("Show", "notes.txt"),
        ] {
            assert!(
                !read_by_the_walk(&names(folder), &names(file)),
                "{folder}/{file}"
            );
        }
    }

    #[test]
    fn a_name_windows_would_change_is_refused_there() {
        for name in [
            "Show: Part 2.mkv",
            "Why?.mkv",
            "a*b.mkv",
            "a|b.mkv",
            "<a>.mkv",
            "a\"b.mkv",
            "a\u{7}b.mkv",
            "Show.",
            "Show ",
        ] {
            assert_eq!(plain_names(name, true), None, "{name:?}");
            assert_eq!(
                plain_names(&format!("{name}/Show - 01.mkv"), true),
                None,
                "{name:?}"
            );
            assert!(plain_names(name, false).is_some(), "{name:?}");
        }
        assert!(plain_names("Season 2/Show - 03 (1080p) [A&B].mkv", true).is_some());
    }
}
