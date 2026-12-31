//! Watch history, resume points and matches merged between one person's
//! Anibeam computers (#561).
//!
//! History is exchanged only between the owner's devices: those the tailnet
//! says belong to the person this computer belongs to (`trust::receives`),
//! whatever a device says of itself. While the tailnet does not say whose this
//! computer is, nothing is exchanged, and it is asked again.
//!
//! Between computers on this version or later, a tagged one does not merge
//! history, in either direction. The tailnet names no person for it, so no
//! other computer can tell whose it is: none takes history from it or gives it
//! any. The owner picked on it (#663) is known to it alone, and says only whose
//! devices it answers.
//!
//! Each computer serves its own as an `anibeam-export` document at
//! [`wire::HISTORY`]. While Share over Tailscale is on, a computer pulls from
//! every other Anibeam of its owner on the tailnet once it serves there, and
//! pulls back from one that asks for its own, so two that see each other end
//! with the same history whichever came up first. Nothing is polled.
//!
//! The two libraries live in different folders, so a series here is found
//! for a series there by its provider id, or else by its kind and folder
//! name when exactly one series here has them. The history then merges by
//! the export's own rules: the newer of each view, completed episode and
//! resume point wins. A match comes over only onto a series here the person
//! has not confirmed one for; two confirmed matches that differ are two
//! different shows, and nothing merges between them.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

use anibeam_host_api as wire;
use rusqlite::Connection;
use tokio::task::JoinHandle;

use crate::Host;
use crate::place::Onto;
use crate::transfer::format::{
    self, Completed, Document, History, MatchEntry, ResumeEntry, SeriesEntry, View,
};
use crate::transfer::{export, file_name, import};
use crate::{peers, trust};
use anibeam_contract::*;
use anibeam_foundation::events::Signal;
use anibeam_foundation::paths::normalise;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_library::cards;

/// One computer is pulled from at most this often.
pub const AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
/// How long one pull may take, hello and document together.
const PULL_FOR: Duration = Duration::from_secs(60);
/// A history document bigger than this is not one.
const DOCUMENT_MAX: usize = 64 * 1024 * 1024;

/// How far ahead of this computer's clock another's may run, in seconds. What it dates
/// later than that is not merged; a later pull takes it once its time has come.
const CLOCKS_APART: i64 = 5 * 60;

/// The document this computer serves: its series, with the matches the person
/// confirmed, and its history. A match the auto-match only guessed is left
/// out, so the other computer never takes a guess for the person's choice.
/// No sources or fixes: those belong to this machine, and a library export
/// already leaves out accounts, keys and preferences.
pub fn document(services: &Services) -> Result<Document, CoreError> {
    documented(services, false)
}

/// The same document. For an episode `sent` to a host it keeps the matches the auto-match
/// only guessed, which place it and go no further, and the quick fixes (#1779).
pub(crate) fn documented(services: &Services, sent: bool) -> Result<Document, CoreError> {
    let mut doc = export::build(services, false, SystemTime::now())?;
    doc.history = Some(export::history_section(services)?);
    doc.sources.clear();
    let confirmed: std::collections::HashSet<String> = services.store.read(|c| {
        let mut stmt = c.prepare("SELECT path FROM series WHERE confirmed = 1")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    })?;
    for series in &mut doc.series {
        if !sent {
            series.fixes.clear();
        }
        if !sent && !confirmed.contains(&series.path) {
            series.match_ = None;
        }
    }
    Ok(doc)
}

/// What one pull merged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    pub views: u64,
    pub completed: u64,
    pub resume_points: u64,
    pub matches: u64,
    /// Finishes here taken back because the other computer took them back (#651).
    pub removed: u64,
}

impl Merged {
    pub fn any(&self) -> bool {
        self.views + self.completed + self.resume_points + self.matches + self.removed > 0
    }
}

/// A series here, as the mapping needs it.
#[derive(Clone, Debug)]
pub(crate) struct Local {
    pub(crate) id: u64,
    kind: String,
    pub(crate) path: String,
    ids: Ids,
    confirmed: bool,
}

/// The provider ids a series is known by.
#[derive(Clone, Debug, Default, PartialEq)]
struct Ids {
    anilist: Option<u64>,
    mal: Option<u64>,
    tvmaze: Option<u64>,
    tmdb: Option<u64>,
}

impl Ids {
    fn of(entry: &MatchEntry) -> Ids {
        match entry {
            MatchEntry::Tracker {
                anilist_id, mal_id, ..
            } => Ids {
                anilist: *anilist_id,
                mal: *mal_id,
                ..Ids::default()
            },
            MatchEntry::Tmdb { tmdb_id, .. } => Ids {
                tmdb: Some(*tmdb_id),
                ..Ids::default()
            },
            MatchEntry::Tvmaze { tvmaze_id, .. } => Ids {
                tvmaze: Some(*tvmaze_id),
                ..Ids::default()
            },
        }
    }

    fn none(&self) -> bool {
        *self == Ids::default()
    }

    /// Whether both name the same show by some provider's id.
    fn shared(&self, other: &Ids) -> bool {
        let same = |a: Option<u64>, b: Option<u64>| a.is_some() && a == b;
        same(self.anilist, other.anilist)
            || same(self.mal, other.mal)
            || same(self.tvmaze, other.tvmaze)
            || same(self.tmdb, other.tmdb)
    }
}

impl Local {
    pub(crate) fn is_film(&self) -> bool {
        self.kind == "movie"
    }

    /// Whether the person here chose its match.
    pub(crate) fn confirmed(&self) -> bool {
        self.confirmed
    }

    /// Whether this is the entry's show by some provider's id.
    pub(crate) fn shares_id(&self, entry: &SeriesEntry) -> bool {
        let ids = entry.match_.as_ref().map(Ids::of).unwrap_or_default();
        !ids.none() && self.ids.shared(&ids)
    }

    /// Whether the person here chose a match that differs from the entry's: not the
    /// same show, whatever its folder is called.
    pub(crate) fn at_odds(&self, entry: &SeriesEntry) -> bool {
        let ids = entry.match_.as_ref().map(Ids::of).unwrap_or_default();
        self.confirmed && !ids.none() && !self.ids.none() && !self.ids.shared(&ids)
    }
}

pub(crate) fn locals(conn: &Connection) -> Result<Vec<Local>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, path, anilist_id, mal_id, tvmaze_id, tmdb_id, confirmed FROM series ORDER BY id",
    )?;
    let id = |v: Option<i64>| v.map(|v| v as u64);
    let rows = stmt
        .query_map([], |r| {
            Ok(Local {
                id: r.get::<_, i64>(0)? as u64,
                kind: r.get(1)?,
                path: r.get(2)?,
                ids: Ids {
                    anilist: id(r.get(3)?),
                    mal: id(r.get(4)?),
                    tvmaze: id(r.get(5)?),
                    tmdb: id(r.get(6)?),
                },
                confirmed: r.get::<_, i64>(7)? == 1,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// The store's `kind` for the document's: `movie` is a film, and anything
/// else a show, the way an import reads it.
fn kind_column(kind: &str) -> &'static str {
    if kind == "movie" { "movie" } else { "show" }
}

/// The last segment of a path written on any system, `/` or `\`.
pub(crate) fn last_segment(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Which series here each series there is, by its path there: the one
/// series here of its kind that shares a provider id with it, else the one of
/// its kind and folder name, when no other series there has that name too.
/// Several here with its id are told apart by the folder name. A series whose
/// match here is confirmed and differs from its match there is another show,
/// and maps to nothing.
pub(crate) fn map(remote: &[SeriesEntry], here: &[Local]) -> HashMap<String, usize> {
    let name_of = |e: &SeriesEntry| last_segment(&normalise(&e.path)).to_string();
    let mut names_there: HashMap<(&'static str, String), usize> = HashMap::new();
    for entry in remote {
        *names_there
            .entry((kind_column(&entry.kind), name_of(entry)))
            .or_default() += 1;
    }
    let mut out = HashMap::new();
    for entry in remote {
        let kind = kind_column(&entry.kind);
        let name = name_of(entry);
        let ids = entry.match_.as_ref().map(Ids::of).unwrap_or_default();
        let same_kind = |i: usize| here[i].kind == kind;
        let by_name = |among: &mut dyn Iterator<Item = usize>| -> Option<usize> {
            if names_there.get(&(kind, name.clone())) != Some(&1) {
                return None;
            }
            let hits: Vec<usize> = among
                .filter(|&i| same_kind(i) && file_name(&here[i].path) == name)
                .collect();
            (hits.len() == 1).then(|| hits[0])
        };
        let by_id: Vec<usize> = (0..here.len())
            .filter(|&i| same_kind(i) && !ids.none() && here[i].ids.shared(&ids))
            .collect();
        let found = match by_id.len() {
            1 => Some(by_id[0]),
            0 => by_name(&mut (0..here.len())).filter(|&i| {
                // Both sides chose a match and they differ: not the same show.
                !here[i].at_odds(entry)
            }),
            _ => by_name(&mut by_id.iter().copied()),
        };
        if let Some(i) = found {
            out.insert(normalise(&entry.path), i);
        }
    }
    out
}

/// A file there under the series path there, as the same path under the
/// series path here: a season folder there stays a season folder here,
/// joined with the separator of the system here. A path that climbs out of
/// the series is no file of it, and neither is one with a part that names
/// a root, a drive or a parent here, which a push would follow out of it.
fn moved(file: &str, there: &str, here: &str) -> Option<String> {
    let file = normalise(file);
    let rest = file.strip_prefix(there)?;
    if !rest.starts_with(['/', '\\']) {
        return None;
    }
    let mut out = PathBuf::from(here);
    for segment in rest
        .split(['/', '\\'])
        .filter(|s| !s.is_empty() && *s != ".")
    {
        let mut parts = Path::new(segment).components();
        if !matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(_)), None)
        ) {
            return None;
        }
        out.push(segment);
    }
    Some(out.to_string_lossy().into_owned())
}

/// The history there, rewritten onto the paths of the series here; what
/// belongs to no series here is left out.
fn translate(history: History, paths: &HashMap<String, String>) -> History {
    let series = |there: &str| paths.get(&normalise(there)).cloned();
    let file_of = |there_series: &str, file: Option<String>| -> Option<Option<String>> {
        match file {
            None => Some(None),
            Some(f) => {
                let here = series(there_series)?;
                Some(Some(moved(&f, &normalise(there_series), &here)?))
            }
        }
    };
    let views = history
        .views
        .into_iter()
        .filter_map(|mut v| {
            let file = file_of(&v.series, v.file.take())?;
            v.series = series(&v.series)?;
            v.file = file;
            Some(v)
        })
        .collect();
    let onto_here = |entries: Vec<Completed>| -> Vec<Completed> {
        entries
            .into_iter()
            .filter_map(|mut c| {
                let file = file_of(&c.series, c.file.take())?;
                c.series = series(&c.series)?;
                c.file = file;
                Some(c)
            })
            .collect()
    };
    let completed = onto_here(history.completed);
    let removed = onto_here(history.removed);
    let resume_points = history
        .resume_points
        .into_iter()
        .filter_map(|entry| match entry {
            ResumeEntry::Series {
                series: there,
                episode,
                season,
                position,
                duration,
                at,
            } => Some(ResumeEntry::Series {
                series: series(&there)?,
                episode,
                season,
                position,
                duration,
                at,
            }),
            ResumeEntry::File {
                file,
                position,
                duration,
                at,
            } => {
                // The longest series path there that holds the file.
                let normal = normalise(&file);
                let (there, here) = paths
                    .iter()
                    .filter(|(there, _)| {
                        normal == **there
                            || normal
                                .strip_prefix(there.as_str())
                                .is_some_and(|r| r.starts_with(['/', '\\']))
                    })
                    .max_by_key(|(there, _)| there.len())?;
                let file = if normal == *there {
                    here.clone()
                } else {
                    moved(&normal, there, here)?
                };
                Some(ResumeEntry::File {
                    file,
                    position,
                    duration,
                    at,
                })
            }
        })
        .collect();
    History {
        views,
        completed,
        resume_points,
        removed,
        extra: HashMap::new(),
    }
}

/// Leaves out what is dated after `latest`, and says how many entries that was.
fn until(history: &mut History, latest: i64) -> usize {
    let entries =
        |h: &History| h.views.len() + h.completed.len() + h.removed.len() + h.resume_points.len();
    let all = entries(history);
    let come = |at: &serde_json::Value| format::parse_instant(at).is_some_and(|at| at <= latest);
    history.views.retain(|v| come(&v.at));
    history.completed.retain(|c| come(&c.at));
    history.removed.retain(|c| come(&c.at));
    history.resume_points.retain(|r| match r {
        ResumeEntry::Series { at, .. } | ResumeEntry::File { at, .. } => come(at),
    });
    all - entries(history)
}

/// Merges another computer's document into this library.
pub async fn merge(services: &Services, mut doc: Document) -> Result<Merged, CoreError> {
    if let Some(history) = &mut doc.history {
        let ahead = until(history, time::now_secs() + CLOCKS_APART);
        if ahead > 0 {
            tracing::info!("history: left out {ahead} entries dated ahead of this clock");
        }
    }
    // A read, on the writer the async side has, so no runtime thread blocks.
    let here = services.store.write_async(|c| locals(c)).await?;
    let mapping = map(&doc.series, &here);
    merge_mapped(services, doc, here, mapping).await
}

/// Merges the history of one episode sent here onto the episode it was placed on (#1779),
/// whatever either is called or keyed by on the device that sent it. `match_` is the match
/// its series takes with it, when the person there chose one and the series here is that
/// episode alone.
pub(crate) async fn merge_episode(
    services: &Services,
    history: Option<History>,
    match_: Option<MatchEntry>,
    series: u64,
    onto: &Onto,
) -> Result<Merged, CoreError> {
    let here = services.store.write_async(|c| locals(c)).await?;
    let Some(local) = here.iter().find(|l| l.id == series) else {
        return Ok(Merged::default());
    };
    let adopt = match_
        .filter(|_| !local.confirmed)
        .map(|m| (local.id, m))
        .into_iter()
        .collect();
    let history = history.map(|h| onto_episode(h, local, onto));
    merge_here(services, adopt, history, &here).await
}

/// One episode's history rows, all of them, rewritten onto one episode here.
fn onto_episode(history: History, local: &Local, onto: &Onto) -> History {
    let (number, season, file) = match onto {
        Onto::File(path) => (0.0, None, Some(path.to_string_lossy().into_owned())),
        Onto::Episode { number, season } => (*number, *season, None),
    };
    let completed = |c: Completed| Completed {
        series: local.path.clone(),
        episode: number,
        season,
        file: file.clone(),
        ..c
    };
    History {
        views: history
            .views
            .into_iter()
            .map(|v| View {
                series: local.path.clone(),
                last_episode: number,
                season,
                file: file.clone(),
                ..v
            })
            .collect(),
        completed: history.completed.into_iter().map(completed).collect(),
        removed: Vec::new(),
        resume_points: history
            .resume_points
            .into_iter()
            .map(|r| {
                let (ResumeEntry::Series {
                    position,
                    duration,
                    at,
                    ..
                }
                | ResumeEntry::File {
                    position,
                    duration,
                    at,
                    ..
                }) = r;
                match &file {
                    Some(file) => ResumeEntry::File {
                        file: file.clone(),
                        position,
                        duration,
                        at,
                    },
                    None => ResumeEntry::Series {
                        series: local.path.clone(),
                        episode: number,
                        season,
                        position,
                        duration,
                        at,
                    },
                }
            })
            .collect(),
        extra: HashMap::new(),
    }
}

async fn merge_mapped(
    services: &Services,
    doc: Document,
    here: Vec<Local>,
    mapping: HashMap<String, usize>,
) -> Result<Merged, CoreError> {
    let paths: HashMap<String, String> = mapping
        .iter()
        .map(|(there, &i)| (there.clone(), here[i].path.clone()))
        .collect();

    // Only onto series here with none confirmed.
    let adopt: Vec<(u64, MatchEntry)> = doc
        .series
        .iter()
        .filter_map(|entry| {
            let local = &here[*mapping.get(&normalise(&entry.path))?];
            let wanted = entry.match_.clone()?;
            (!local.confirmed).then_some((local.id, wanted))
        })
        .collect();
    let history = doc.history.map(|h| translate(h, &paths));
    merge_here(services, adopt, history, &here).await
}

/// Writes matches and history already on the paths here. The matches go first, so a
/// series that takes one sorts and tracks right before its history lands.
async fn merge_here(
    services: &Services,
    adopt: Vec<(u64, MatchEntry)>,
    history: Option<History>,
    here: &[Local],
) -> Result<Merged, CoreError> {
    let now = time::now_secs();
    let mut touched: Vec<u64> = adopt.iter().map(|(id, _)| *id).collect();
    let matches = services
        .store
        .tx_async(move |tx| {
            let mut n = 0u64;
            for (id, wanted) in &adopt {
                if import::apply_match(tx, *id, wanted, now)? {
                    n += 1;
                }
            }
            Ok(n)
        })
        .await?;
    if matches > 0 {
        services.bus.signal(Signal::MatchTaken);
    }

    let ids_by_path: HashMap<&str, u64> = here.iter().map(|l| (l.path.as_str(), l.id)).collect();
    let found = match history {
        Some(history) => {
            touched.extend(
                history
                    .views
                    .iter()
                    .map(|v| &v.series)
                    .chain(history.completed.iter().map(|c| &c.series))
                    .chain(history.removed.iter().map(|c| &c.series))
                    .filter_map(|p| ids_by_path.get(p.as_str()).copied()),
            );
            import::merge_history(services, history).await?
        }
        None => import::HistoryMerged::default(),
    };
    let merged = Merged {
        views: found.views,
        completed: found.completed,
        resume_points: found.resume_points,
        matches,
        removed: found.removed,
    };
    if merged.any() {
        touched.sort_unstable();
        touched.dedup();
        let images = services.paths.images_dir();
        let cards = services
            .store
            .write_async(move |c| cards::cards_for(c, &images, &touched))
            .await?;
        if !cards.is_empty() {
            services.bus.debug(
                Stage::Library,
                "series changed by another computer's history",
                EventBody::SeriesChanged { series: cards },
            );
        }
    }
    Ok(merged)
}

/// Pulls the history of the Anibeam at `base` (`http://<address>:<port>`)
/// and merges it. Whose computer that is, is the caller's to check
/// ([`takes_from`]). Nothing is merged from something that is not Anibeam. One
/// that does not offer its history is an error, as it may do so later: its
/// tailnet may not have told it yet whose this computer is.
pub async fn pull(services: &Services, base: &str) -> Result<Merged, CoreError> {
    let http = anibeam_net::lan_client(PULL_FOR)?;
    let unreachable = |e: reqwest::Error| CoreError::internal(format!("{base}: {e}"));
    let hello: wire::Hello = http
        .get(format!("{base}{}", wire::HELLO))
        .send()
        .await
        .map_err(unreachable)?
        .json()
        .await
        .map_err(unreachable)?;
    if hello.app != wire::APP {
        return Ok(Merged::default());
    }
    if !hello.features.iter().any(|f| f == wire::FEATURE_HISTORY) {
        return Err(CoreError::internal(format!(
            "{base} does not offer its history"
        )));
    }
    let mut answer = http
        .get(format!("{base}{}", wire::HISTORY))
        .send()
        .await
        .map_err(unreachable)?;
    if !answer.status().is_success() {
        return Err(CoreError::internal(format!(
            "{base} answered {} for its history",
            answer.status()
        )));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(unreachable)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > DOCUMENT_MAX {
            return Err(CoreError::internal(format!(
                "{base}: the history is too big"
            )));
        }
    }
    let (doc, _) = format::parse(&bytes)?;
    let merged = merge(services, doc).await?;
    if merged.any() {
        let name = if hello.host.is_empty() {
            base
        } else {
            &hello.host
        };
        services.bus.info(
            Stage::Library,
            format!(
                "Merged history from {name}: {} watched, {} taken back, {} resume points, {} matches",
                merged.views + merged.completed,
                merged.removed,
                merged.resume_points,
                merged.matches
            ),
            EventBody::Notice,
        );
    }
    Ok(merged)
}

/// The address in a base URL.
fn address(base: &str) -> Option<IpAddr> {
    let at = base.strip_prefix("http://")?;
    let at = at.parse::<std::net::SocketAddr>().ok()?;
    Some(trust::canonical(at.ip()))
}

/// The device a pull is from, by its Tailscale id when the last read knows
/// its address, so its IPv4 and IPv6 addresses count as one computer.
fn device(host: &Host, base: &str) -> String {
    address(base)
        .and_then(|ip| {
            host.tailnet_now()
                .and_then(|t| t.peer(ip).map(|p| p.id.clone()))
        })
        .unwrap_or_else(|| base.to_string())
}

/// Whether history is taken from the computer at `base`: only from one of the
/// owner's, by the tailnet as last read.
pub fn takes_from(host: &Host, base: &str) -> bool {
    address(base).is_some_and(|ip| {
        trust::receives(ip, host.tailnet_now().as_deref()) == trust::Receives::Yes
    })
}

/// The owner's other devices that are up, as [`peers::candidates`] gives them. None while
/// the tailnet does not say whose this computer is, as before Tailscale has answered.
/// Blocks while it reads the tailnet.
pub fn owners_devices(host: &Host) -> Option<Vec<(String, String)>> {
    let read = host
        .tailnet(false)
        .filter(|t| t.running && t.says_whose())?;
    let mut tailnet = trust::Tailnet::clone(&read);
    tailnet.peers.retain(|p| trust::owners(&read, p));
    Some(peers::candidates(
        &tailnet,
        &host.switched_off(),
        wire::DEFAULT_PORT,
    ))
}

/// Whether the computer at `base` is due a pull, marking it pulled when it is.
fn due(host: &Host, base: &str) -> bool {
    let key = device(host, base);
    let mut pulled = recover(&host.pulled);
    if pulled
        .get(&key)
        .is_some_and(|at| at.elapsed() < AGAIN_AFTER)
    {
        return false;
    }
    pulled.insert(key, Instant::now());
    true
}

/// Pulls from `base` once it is due, when it is the owner's. A pull that fails leaves it
/// due again, so the next ask from that computer, or the next start, tries once more.
async fn pull_if_due(host: &Host, base: &str) {
    if !takes_from(host, base) || !due(host, base) {
        return;
    }
    if let Err(e) = pull(&host.services, &host.reach(base)).await {
        tracing::debug!("history: pulling from {base} failed: {e}");
        recover(&host.pulled).remove(&device(host, base));
    }
}

/// Pulls from every other Anibeam of the owner's on the tailnet that is due, on a
/// worker. While the tailnet does not say whose this computer is it pulls from none, and
/// the host's supervisor asks again (`Host::history_owed`).
pub fn pull_all(host: &Arc<Host>) -> JoinHandle<()> {
    let host = host.clone();
    let handle = host.services.handle.clone();
    handle.spawn(async move {
        let reader = host.clone();
        let asked = tokio::task::spawn_blocking(move || owners_devices(&reader))
            .await
            .ok()
            .flatten();
        // Only ever set here: an owner picked while this one asked is owed a pull too.
        if asked.is_none() {
            host.history_owed.store(true, Ordering::SeqCst);
        }
        let found = peers::find_at(asked.unwrap_or_default(), |base| host.reach(base));
        for found in found.await {
            pull_if_due(&host, &found.url).await;
        }
    })
}

/// Pulls back from the computer at `from` that just asked for this one's
/// history, when it is due. None for an address off the tailnet.
pub fn pull_back(host: &Arc<Host>, from: IpAddr) -> Option<JoinHandle<()>> {
    let from = trust::canonical(from);
    if !super::addr::is_tailscale(&from) {
        return None;
    }
    let base = format!(
        "http://{}",
        std::net::SocketAddr::new(from, wire::DEFAULT_PORT)
    );
    let host = host.clone();
    let handle = host.services.handle.clone();
    Some(handle.spawn(async move { pull_if_due(&host, &base).await }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    fn entry(kind: &str, path: &str, anilist: Option<u64>) -> SeriesEntry {
        serde_json::from_value(json!({
            "kind": kind,
            "path": path,
            "match": anilist.map(|id| json!({"provider": "anilist", "anilistId": id})),
        }))
        .unwrap()
    }

    fn local(id: u64, path: &str, anilist: Option<u64>, confirmed: bool) -> Local {
        Local {
            id,
            kind: "show".into(),
            path: path.into(),
            ids: Ids {
                anilist,
                ..Ids::default()
            },
            confirmed,
        }
    }

    #[test]
    fn a_series_there_is_found_here_by_its_id_then_by_its_folder_never_by_a_guess() {
        let here = vec![
            local(1, "/home/user/anime/Frieren", Some(154587), true),
            local(2, "/home/user/anime/Show", None, false),
            local(3, "/home/user/anime/Twice", None, false),
            local(4, "/home/user/other/Twice", None, false),
        ];
        let there = vec![
            entry("series", "D:\\Anime\\Sousou no Frieren", Some(154587)),
            entry("series", "/mnt/media/Show", Some(1)),
            entry("series", "/mnt/media/Twice", None),
            entry("movie", "/mnt/media/Show", None),
            entry("series", "/mnt/media/Elsewhere", None),
        ];
        let found = map(&there, &here);
        assert_eq!(found.get("D:\\Anime\\Sousou no Frieren"), Some(&0));
        assert_eq!(found.get("/mnt/media/Show"), Some(&1));
        assert!(!found.contains_key("/mnt/media/Twice"), "two folders here");
        assert!(!found.contains_key("/mnt/media/Elsewhere"));
        assert_eq!(found.len(), 2, "{found:?}");

        // Two confirmed matches that differ are two shows; unconfirmed here,
        // the folder still finds it and its match can come over.
        let confirmed = vec![local(1, "/a/Show", Some(10), true)];
        assert!(map(&[entry("series", "/b/Show", Some(20))], &confirmed).is_empty());
        let unsure = vec![local(1, "/a/Show", Some(10), false)];
        assert_eq!(
            map(&[entry("series", "/b/Show", Some(20))], &unsure).len(),
            1
        );

        // A folder name two series there share decides nothing.
        let twice = vec![local(1, "/home/user/Twice", None, false)];
        let there = vec![
            entry("series", "/mnt/a/Twice", None),
            entry("series", "/mnt/b/Twice", None),
        ];
        assert!(map(&there, &twice).is_empty());

        // An id only finds a series of the same kind.
        let show = vec![local(1, "/srv/anime/Show", Some(7), true)];
        assert!(map(&[entry("movie", "/m/Film.mkv", Some(7))], &show).is_empty());

        // Two series here with the id are told apart by the folder.
        let two = vec![
            local(1, "/srv/anime/Show", Some(7), true),
            local(2, "/home/user/Show [BD]", Some(7), true),
        ];
        let found = map(&[entry("series", "/mnt/Show [BD]", Some(7))], &two);
        assert_eq!(found.get("/mnt/Show [BD]"), Some(&1));
    }

    #[test]
    fn history_lands_on_the_paths_here() {
        let paths = HashMap::from([
            ("C:\\Anime\\Show".to_string(), "/home/user/Show".to_string()),
            ("/m/Film.mkv".to_string(), "/home/user/Film.mkv".to_string()),
        ]);
        let at = json!("2026-11-01T10:00:00Z");
        let history = History {
            views: vec![
                View {
                    series: "C:\\Anime\\Show".into(),
                    last_episode: 3.0,
                    season: None,
                    file: None,
                    at: at.clone(),
                    extra: HashMap::new(),
                },
                View {
                    series: "/m/Gone".into(),
                    last_episode: 1.0,
                    season: None,
                    file: None,
                    at: at.clone(),
                    extra: HashMap::new(),
                },
            ],
            completed: vec![Completed {
                series: "C:\\Anime\\Show".into(),
                episode: 0.0,
                season: None,
                file: Some("C:\\Anime\\Show\\Show - OP1.mkv".into()),
                at: at.clone(),
                extra: HashMap::new(),
            }],
            removed: vec![],
            resume_points: vec![
                ResumeEntry::File {
                    file: "C:\\Anime\\Show\\Show - SP.mkv".into(),
                    position: 10.0,
                    duration: 20.0,
                    at: at.clone(),
                },
                ResumeEntry::File {
                    file: "/m/Film.mkv".into(),
                    position: 5.0,
                    duration: 90.0,
                    at: at.clone(),
                },
            ],
            extra: HashMap::new(),
        };
        let here = translate(history, &paths);
        assert_eq!(here.views.len(), 1);
        assert_eq!(here.views[0].series, "/home/user/Show");
        // The scanner here joins with the separator of the system here, so
        // a file moved onto a series path here does the same.
        let in_show = |name: &str| {
            Path::new("/home/user/Show")
                .join(name)
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(
            here.completed[0].file.as_deref(),
            Some(in_show("Show - OP1.mkv").as_str())
        );
        let files: Vec<_> = here
            .resume_points
            .iter()
            .map(|r| match r {
                ResumeEntry::File { file, .. } => file.clone(),
                ResumeEntry::Series { series, .. } => series.clone(),
            })
            .collect();
        assert_eq!(
            files,
            [in_show("Show - SP.mkv"), "/home/user/Film.mkv".into()]
        );
    }

    #[test]
    fn a_file_keeps_its_season_folder_here_and_never_climbs_out() {
        let here = Path::new("/srv/anime/Show")
            .join("Season 1")
            .join("Show - 01.mkv")
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            moved(
                "/m/Show/Season 1/Show - 01.mkv",
                "/m/Show",
                "/srv/anime/Show"
            )
            .as_deref(),
            Some(here.as_str())
        );
        assert_eq!(
            moved(
                "C:\\Anime\\Show\\Season 1\\Show - 01.mkv",
                "C:\\Anime\\Show",
                "/srv/anime/Show"
            )
            .as_deref(),
            Some(here.as_str())
        );

        let paths = HashMap::from([("/m/Show".to_string(), "/srv/anime/Show".to_string())]);
        let history = History {
            views: vec![],
            completed: vec![],
            removed: vec![],
            resume_points: vec![ResumeEntry::File {
                file: "/m/Show/Season 1/Show - 01.mkv".into(),
                position: 10.0,
                duration: 20.0,
                at: json!("2026-11-01T10:00:00Z"),
            }],
            extra: HashMap::new(),
        };
        let landed = translate(history, &paths);
        assert!(
            matches!(&landed.resume_points[..], [ResumeEntry::File { file, .. }] if *file == here),
            "{:?}",
            landed.resume_points
        );

        // A file that climbs out of the series lands nowhere.
        assert_eq!(
            moved("/m/Show/../Other/x.mkv", "/m/Show", "/srv/anime/Show"),
            None
        );
        #[cfg(windows)]
        assert_eq!(
            moved("/m/Show/D:/Anime/Other/x.mkv", "/m/Show", "C:\\Anime\\Show"),
            None
        );
    }
}
