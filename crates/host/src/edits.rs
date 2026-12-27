//! A show another of the owner's devices holds, changed from here (#1979). Its page is the
//! host's own page, read from it and kept, in this core's ids (`overlay::from_host_detail`),
//! so every action on it names the host's series and files. A call that names one is
//! carried out on the host, over its call route (`wire::EDIT_CALLS`, and the tracker calls
//! for progress, score and list status), and the page here is read again from the host
//! as soon as it is done, so the change shows at once.
//!
//! A call that starts a job there gets a job here too, which ends when the host's does and
//! fails with the host's error, so a page waiting on it hears how it went. A call that
//! answers at once answers with what the host said.
//!
//! Only the owner's own devices are sent anything. A call that came in over the host API
//! never reaches here (`names_a_host`), so a guest cannot reach through this device, and
//! a host is never asked to hand a call on again.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_foundation::blocking::blocking;
use anibeam_foundation::jobs::Finished;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_host_api as wire;
use anibeam_library::overlay::{self, HostLibrary};

use crate::Host;
use crate::libraries;
use crate::pictures::{self, Finder};
use crate::targets::from_host;

/// How long a call waits for the job it starts there: the host waits ten minutes for it.
const JOB_FOR: Duration = Duration::from_secs(10 * 60 + 10);
/// How long a quick fix's issue may take there, a coding agent's triage included.
const REPORT_FOR: Duration = Duration::from_secs(10 * 60);
/// How long a page's read from the host may take.
const PAGE_FOR: Duration = Duration::from_secs(10);
/// A page is read from the host again only once its last read is this old, unless
/// something was changed on it.
const PAGE_AGAIN_AFTER: Duration = Duration::from_secs(2);
/// The same for a page read only for what it lends a show held here too ([`lend`]). Longer,
/// as two devices that both hold a show lend to each other, and neither may answer a read
/// with a read of its own for ever.
const LENT_AGAIN_AFTER: Duration = Duration::from_secs(60);
/// When a page whose episodes lack a picture is read again by itself. The host takes a frame
/// for each only once its page is read, and says nothing of it to this device.
const FRAMES_AFTER: [Duration; 3] = [
    Duration::from_secs(4),
    Duration::from_secs(12),
    Duration::from_secs(40),
];
/// How many reads in a row may bring no frame before a page is followed no more.
const IDLE_READS: u32 = 3;
/// The same page is followed like that again only after this long: a host without ffmpeg has
/// no frames to give.
const FOLLOW_AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);

/// The host pages last read, by this core's series id.
#[derive(Default)]
pub struct Pages {
    read: std::sync::Mutex<HashMap<u64, Page>>,
    /// The pages whose read is on its way, and whether one was changed meanwhile and is
    /// read once more after it. One lock, so a change is never missed between the two.
    reading: std::sync::Mutex<HashMap<u64, bool>>,
    /// The shows here that a host's page lent to ([`lend`]), by the page's series id: a
    /// change to the page is a change to each of them.
    lent: std::sync::Mutex<HashMap<u64, HashSet<u64>>>,
    /// When a page was last asked for by [`lend`], whether or not an answer came.
    asked: std::sync::Mutex<HashMap<u64, Instant>>,
    /// When a page was last followed for its frames ([`follow_frames`]), for the whole page
    /// and for what Home draws of it each.
    followed: std::sync::Mutex<HashMap<(u64, bool), Instant>>,
}

/// One host page as the host sent it, in its own ids, and its franchise graph.
#[derive(Clone)]
struct Page {
    detail: SeriesDetail,
    graph: Option<FranchiseLayout>,
    at: Instant,
}

/// How a call is carried out on the host.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// The page itself, from what was read.
    Page,
    /// Its franchise graph, from what was read.
    Graph,
    /// Waited on, and answered with the host's reply.
    Wait(Duration),
    /// A job here that ends with the host's.
    Job(JobKind),
    /// Sent on without waiting; the page alone is read again.
    Send,
}

/// The series id a call names here, and how it is carried out.
fn named(call: &Call) -> Option<(u64, Way)> {
    use Way::*;
    // A write the host answers at once still goes over the network: a job here, so the
    // window never waits on it, and one that fails there says so.
    let quick = Job(JobKind::OnHost);
    Some(match call {
        Call::GetSeries { series } | Call::GetSeriesPage { series } => (*series, Page),
        Call::GetFranchiseGraph { series } => (*series, Graph),
        Call::SetHidden { series, .. }
        | Call::SetSeriesLogo { series, .. }
        | Call::SetEpisodeCount { series, .. }
        | Call::SetScheduleNotes { series, .. }
        | Call::ClearMatch { series } => (*series, quick),
        // The host trashes the files before it answers, as it does for its own window.
        Call::DeleteEpisodes { series, .. } => (*series, Wait(JOB_FOR)),
        Call::ReportFix { series, .. } => (*series, Wait(REPORT_FOR)),
        Call::RefreshAiring { series } => (*series, Send),
        Call::ApplyMatch { series, .. } => (*series, Job(JobKind::ApplyMatch)),
        Call::RefreshSeries { series } => (*series, Job(JobKind::Refresh)),
        Call::SetProgress { series, .. } => (*series, Job(JobKind::SetProgress)),
        Call::SetScore { series, .. } => (*series, Job(JobKind::Score)),
        Call::SetListStatus { series, .. }
        | Call::StartRewatch { series, .. }
        | Call::StopRewatch { series } => (*series, Job(JobKind::SetStatus)),
        Call::SetSeriesNotes { series, .. } => (*series, Job(JobKind::Notes)),
        // The fix is written before the answer, so an issue drafted after it reads it.
        Call::FixFiles { series, .. } => (*series, Wait(JOB_FOR)),
        Call::RescanSeries { series } => (*series, Job(JobKind::OnHost)),
        _ => return None,
    })
}

/// The files a call names besides its series.
fn files(call: &Call) -> Vec<u64> {
    match call {
        Call::DeleteEpisodes { files, .. } | Call::ReportFix { files, .. } => files.clone(),
        Call::FixFiles { fixes, .. } => fixes.iter().map(|f| f.file).collect(),
        _ => Vec::new(),
    }
}

/// Whether a call is one of these and names a host's series or file.
pub fn names_a_host(call: &Call) -> bool {
    named(call).is_some_and(|(series, _)| {
        overlay::split(series).is_some()
            || files(call).into_iter().any(|f| overlay::split(f).is_some())
    })
}

/// The call in the host's own ids. Every file must be that host's.
fn theirs(call: &Call, index: u16) -> Result<Call, CoreError> {
    let own = |id: u64| match overlay::split(id) {
        Some((i, theirs)) if i == index => Ok(theirs),
        _ => Err(CoreError::invalid(
            "files",
            "every file must be on the device that holds the show",
        )),
    };
    let mut call = call.clone();
    match &mut call {
        Call::GetSeries { series }
        | Call::GetSeriesPage { series }
        | Call::GetFranchiseGraph { series }
        | Call::SetHidden { series, .. }
        | Call::SetSeriesLogo { series, .. }
        | Call::SetEpisodeCount { series, .. }
        | Call::SetScheduleNotes { series, .. }
        | Call::ClearMatch { series }
        | Call::RefreshAiring { series }
        | Call::ApplyMatch { series, .. }
        | Call::RefreshSeries { series }
        | Call::SetProgress { series, .. }
        | Call::SetScore { series, .. }
        | Call::SetListStatus { series, .. }
        | Call::StartRewatch { series, .. }
        | Call::StopRewatch { series }
        | Call::SetSeriesNotes { series, .. }
        | Call::RescanSeries { series } => *series = own(*series)?,
        Call::DeleteEpisodes { series, files, .. } | Call::ReportFix { series, files, .. } => {
            *series = own(*series)?;
            for f in files.iter_mut() {
                *f = own(*f)?;
            }
        }
        Call::FixFiles { series, fixes } => {
            *series = own(*series)?;
            for f in fixes.iter_mut() {
                f.file = own(f.file)?;
            }
        }
        _ => {}
    }
    Ok(call)
}

/// A call that names a host's series, carried out there. None for any other call, which
/// the core answers itself.
pub fn route(host: &Arc<Host>, call: &Call) -> Option<Result<Reply, CoreError>> {
    let (series, way) = named(call)?;
    let (index, _) = overlay::split(series)?;
    Some(run(host, index, series, call, way))
}

fn not_found(series: u64) -> CoreError {
    CoreError::NotFound {
        what: Entity::Series,
        id: series,
    }
}

fn run(
    host: &Arc<Host>,
    index: u16,
    series: u64,
    call: &Call,
    way: Way,
) -> Result<Reply, CoreError> {
    let hosts = host.libraries.libraries();
    let library = hosts
        .iter()
        .find(|l| l.index == index)
        .cloned()
        .ok_or_else(|| not_found(series))?;
    match way {
        Way::Page => {
            let whole = matches!(call, Call::GetSeriesPage { .. });
            return page(host, &hosts, &library, series, whole);
        }
        Way::Graph => return Ok(graph(host, &library, series)),
        _ => {}
    }
    let device = library.name.clone();
    if !library.own {
        return Err(CoreError::service(
            "host",
            "not-yours",
            i18n::tr("core-edit-not-yours", &[("device", device.into())]),
        ));
    }
    let tracker = wire::TRACKER_CALLS.contains(&call.name());
    let feature = if tracker {
        wire::FEATURE_TRACKERS
    } else {
        wire::FEATURE_EDITS
    };
    if !library.features.iter().any(|f| f == feature) {
        return Err(CoreError::service(
            "host",
            "no-edits",
            i18n::tr("core-edit-not-taken", &[("device", device.into())]),
        ));
    }
    let theirs = theirs(call, index)?;
    let path = wire::call_path(None, true);
    match way {
        Way::Page | Way::Graph => unreachable!(),
        Way::Wait(wait) => {
            let services = host.services.clone();
            let reply = blocking(|| {
                services
                    .handle
                    .block_on(libraries::post_path(host, index, &theirs, path, wait))
            });
            // Even a refusal may have changed something there.
            changed(host, index, series);
            let reply = reply.map_err(|e| from_host(e, &device))?;
            Ok(match reply {
                // Past the host's wait: the job goes on there, and the next read shows it.
                Reply::Started { .. } => Reply::Ok,
                other => other,
            })
        }
        Way::Send => {
            let owner = host.clone();
            host.services.handle.spawn(async move {
                let sent = libraries::post_path(&owner, index, &theirs, path, JOB_FOR).await;
                match sent {
                    Ok(_) => read_page(&owner, index, series, true),
                    Err(e) => tracing::debug!("edits: {} on {device}: {e}", theirs.name()),
                }
            });
            Ok(Reply::Ok)
        }
        Way::Job(kind) => {
            let owner = host.clone();
            let job = host
                .services
                .jobs
                .clone()
                .start(kind, move |_ctx| async move {
                    let done = libraries::post_path(&owner, index, &theirs, path, JOB_FOR).await;
                    // Even a refusal may have changed something there.
                    changed(&owner, index, series);
                    let reply = done.map_err(|e| from_host(e, &device))?;
                    // Past the host's wait the job goes on there, and how it ends is not
                    // heard here: never reported as done.
                    let message = match reply {
                        Reply::Started { .. } => {
                            format!("{} still under way on {device}", theirs.name())
                        }
                        _ => format!("{} carried out on {device}", theirs.name()),
                    };
                    Ok(Finished {
                        level: Level::Info,
                        plain: None,
                        message,
                        body: EventBody::Notice,
                    })
                });
            Ok(Reply::Started { job })
        }
    }
}

/// The page of a host's series: as last read from the host, else as its library shows it,
/// and read from the host again on the way. The pictures it names that are not here yet are
/// fetched: all of them for the `whole` page, else what Home draws.
fn page(
    host: &Arc<Host>,
    hosts: &[HostLibrary],
    library: &HostLibrary,
    series: u64,
    whole: bool,
) -> Result<Reply, CoreError> {
    let now = time::now();
    recover(&host.libraries.pages.lent).remove(&series);
    let kept = recover(&host.libraries.pages.read)
        .get(&series)
        .map(|p| p.detail.clone());
    if library.own && library.features.iter().any(|f| f == wire::FEATURE_EDITS) {
        read_page(host, library.index, series, false);
    }
    let detail = kept
        .and_then(|d| {
            let only = (!whole).then(|| pictures::on_home(&d));
            let to_come = |e: &&Episode| shown(e, whole) && bare(pictured(&d.episodes, e));
            let to_come = d.episodes.iter().filter(to_come).map(|e| e.file).collect();
            follow_frames(host, library, series, whole, to_come);
            let finder = Finder::new(host);
            let ours = overlay::from_host_detail(d, series, hosts, now, &|p| finder.find(p));
            pictures::fetch(host, library, series, finder.missing(only.as_ref()));
            ours
        })
        .or_else(|| overlay::host_detail(series, hosts, now))
        .ok_or_else(|| not_found(series))?;
    Ok(Reply::SeriesDetail {
        detail: Box::new(detail),
    })
}

/// The franchise graph read with the page, if any.
fn graph(host: &Arc<Host>, library: &HostLibrary, series: u64) -> Reply {
    let finder = Finder::new(host);
    let read = recover(&host.libraries.pages.read)
        .get(&series)
        .and_then(|p| p.graph.clone());
    let layout = read.map(|g| overlay::from_host_graph(g, library.index, &|p| finder.find(p)));
    pictures::fetch(host, library, series, finder.missing(None));
    Reply::Graph { layout }
}

/// Whether an episode's picture is drawn: every one on the `whole` page, and on Home the one
/// Continue may stand on.
fn shown(e: &Episode, whole: bool) -> bool {
    whole || e.next_up || e.stopped_short
}

/// Whether the host has no picture of an episode yet.
fn bare(e: &Episode) -> bool {
    e.still.is_none() && e.frame.is_none() && e.downloading.is_none()
}

/// The file of `e`'s episode with the picture: a host takes a frame of one of the files it
/// has of an episode, which need not be this one.
fn pictured<'a>(all: &'a [Episode], e: &'a Episode) -> &'a Episode {
    let has = |e: &Episode| e.still.is_some() || e.frame.is_some();
    if has(e) || e.versions.is_empty() {
        return e;
    }
    all.iter()
        .find(|o| has(o) && e.versions.iter().any(|v| v.file == o.file))
        .unwrap_or(e)
}

/// How many of `files`, the host's own, have no picture yet on the page as last read.
fn still_bare(host: &Host, series: u64, files: &HashSet<u64>) -> usize {
    recover(&host.libraries.pages.read)
        .get(&series)
        .map_or(0, |p| {
            let all = &p.detail.episodes;
            all.iter()
                .filter(|e| files.contains(&e.file) && bare(pictured(all, e)))
                .count()
        })
}

/// Reads a page again on a worker, until the host has taken frames of `files`, the ones
/// drawn with no picture: a few times, then until [`IDLE_READS`] in a row brought none. The
/// host takes one at a time, and a long season's take minutes.
fn follow_frames(
    host: &Arc<Host>,
    library: &HostLibrary,
    series: u64,
    whole: bool,
    files: HashSet<u64>,
) {
    if files.is_empty()
        || !library.own
        || !library.features.iter().any(|f| f == wire::FEATURE_PICTURES)
    {
        return;
    }
    {
        let mut followed = recover(&host.libraries.pages.followed);
        if followed
            .get(&(series, whole))
            .is_some_and(|at| at.elapsed() < FOLLOW_AGAIN_AFTER)
        {
            return;
        }
        followed.insert((series, whole), Instant::now());
    }
    let (owner, index) = (host.clone(), library.index);
    host.services.handle.spawn(async move {
        let mut before = still_bare(&owner, series, &files);
        for wait in FRAMES_AFTER {
            tokio::time::sleep(wait).await;
            read_page(&owner, index, series, false);
        }
        let mut idle = 0;
        loop {
            tokio::time::sleep(FRAMES_AFTER[2]).await;
            let now = still_bare(&owner, series, &files);
            idle = if now < before { 0 } else { idle + 1 };
            if now == 0 || idle == IDLE_READS {
                break;
            }
            before = now;
            read_page(&owner, index, series, false);
        }
    });
}

/// Lays over a show held here what a host's own page knows of the episodes only that host
/// has (#2008): the still or frame, the title and the synopsis, which this device fetches
/// for its own files alone.
pub fn lend(host: &Arc<Host>, detail: &mut SeriesDetail, whole: bool) {
    let hosts = host.libraries.libraries();
    for library in hosts
        .iter()
        .filter(|l| l.own && l.features.iter().any(|f| f == wire::FEATURE_PICTURES))
    {
        let theirs = |file: u64| match overlay::split(file) {
            Some((index, theirs)) if index == library.index => Some(theirs),
            _ => None,
        };
        // One show there holds all its rows: `overlay_detail` lays one of a host's over a page.
        let holder = detail
            .episodes
            .iter()
            .find_map(|e| theirs(e.file))
            .and_then(|file| {
                library
                    .snapshot
                    .series
                    .iter()
                    .find(|s| s.episodes.iter().any(|e| e.file == Some(file)))
            });
        let Some(series) = holder.and_then(|s| overlay::remote(library.index, s.id)) else {
            continue;
        };
        let pages = &host.libraries.pages;
        recover(&pages.lent)
            .entry(series)
            .or_default()
            .insert(detail.card.id);
        let kept = recover(&pages.read).get(&series).cloned();
        let finder = Finder::new(host);
        let mut complete = kept.is_some();
        let mut to_come = HashSet::new();
        for row in &mut detail.episodes {
            let Some(file) = theirs(row.file) else {
                continue;
            };
            let page = kept.as_ref().map_or(&[][..], |p| &p.detail.episodes);
            let Some(known) = page.iter().find(|e| e.file == file) else {
                complete = false;
                continue;
            };
            let picture = pictured(page, known);
            complete &= !bare(picture);
            row.title = row.title.take().or_else(|| known.title.clone());
            row.synopsis = row.synopsis.take().or_else(|| known.synopsis.clone());
            // What Home does not draw is left for the show's page to ask for.
            if shown(row, whole) {
                if bare(picture) {
                    to_come.insert(file);
                }
                let copy = |p: &Option<String>| overlay::picture(p.clone(), &|p| finder.find(p));
                row.still = row.still.take().or_else(|| copy(&picture.still));
                row.frame = row.frame.take().or_else(|| copy(&picture.frame));
            }
        }
        // A picture it names that is not here may be gone there too, and is made again for a
        // page that is read.
        let missing = finder.missing(None);
        complete &= missing.is_empty();
        let due = !complete && {
            let mut asked = recover(&pages.asked);
            let due = asked
                .get(&series)
                .is_none_or(|at| at.elapsed() >= LENT_AGAIN_AFTER);
            if due {
                asked.insert(series, Instant::now());
            }
            due
        };
        if due {
            read_page(host, library.index, series, false);
        }
        follow_frames(host, library, series, whole, to_come);
        pictures::fetch(host, library, series, missing);
    }
}

/// Something on a host's series was changed from here: its page and the library are read
/// from the host again, and the page says so whether or not it looks different.
pub(crate) fn changed(host: &Arc<Host>, index: u16, series: u64) {
    read_page(host, index, series, true);
    libraries::read(host, true);
}

/// An episode on a host's series was marked from here: read again only from a host whose
/// pages this device reads, the owner's own that takes edits.
pub(crate) fn marked(host: &Arc<Host>, index: u16, series: u64) {
    let reads =
        host.libraries.libraries().iter().any(|l| {
            l.index == index && l.own && l.features.iter().any(|f| f == wire::FEATURE_EDITS)
        });
    if reads {
        changed(host, index, series);
    }
}

/// Reads a host's page, and its graph when it has one, on a worker. A read that changes
/// what the page shows, or any read after a change (`force`), says so with
/// `SeriesChanged`. Nothing while one is on its way, or (without `force`) when the last is
/// a moment old.
fn read_page(host: &Arc<Host>, index: u16, series: u64, force: bool) {
    let pages = &host.libraries.pages;
    if !force
        && recover(&pages.read)
            .get(&series)
            .is_some_and(|p| p.at.elapsed() < PAGE_AGAIN_AFTER)
    {
        return;
    }
    {
        let mut reading = recover(&pages.reading);
        if let Some(again) = reading.get_mut(&series) {
            *again |= force;
            return;
        }
        reading.insert(series, false);
    }
    let owner = host.clone();
    host.services.handle.spawn(async move {
        let mut force = force;
        loop {
            let read = fetch(&owner, index, series).await;
            let pages = &owner.libraries.pages;
            match read {
                Ok(page) => {
                    let differs = recover(&pages.read).get(&series).is_none_or(|before| {
                        before.detail != page.detail || before.graph != page.graph
                    });
                    recover(&pages.read).insert(series, page);
                    if differs || force {
                        // Off the runtime's own threads: it may read every card.
                        let owner = owner.clone();
                        let _ = tokio::task::spawn_blocking(move || announce(&owner, series)).await;
                    }
                }
                Err(e) => tracing::debug!("edits: the page of {series}: {e}"),
            }
            // A change made while this read was on its way is read once more.
            let mut reading = recover(&pages.reading);
            if reading.get(&series).copied().unwrap_or(false) {
                reading.insert(series, false);
                force = true;
                continue;
            }
            reading.remove(&series);
            break;
        }
    });
}

async fn fetch(host: &Arc<Host>, index: u16, series: u64) -> Result<Page, CoreError> {
    let (_, sid) = overlay::split(series).ok_or_else(|| not_found(series))?;
    let path = || wire::call_path(None, false);
    let at = Instant::now();
    let reply = libraries::post_path(
        host,
        index,
        &Call::GetSeriesPage { series: sid },
        path(),
        PAGE_FOR,
    )
    .await?;
    let Reply::SeriesDetail { detail } = reply else {
        return Err(CoreError::internal("the page reply was not one"));
    };
    let graph = if detail.has_graph {
        match libraries::post_path(
            host,
            index,
            &Call::GetFranchiseGraph { series: sid },
            path(),
            PAGE_FOR,
        )
        .await
        {
            Ok(Reply::Graph { layout }) => layout,
            _ => None,
        }
    } else {
        None
    };
    Ok(Page {
        detail: *detail,
        graph,
        at,
    })
}

/// Tells the pages and the cards that a host's series changed, with its card as now read:
/// the shows here it lends to, where there are any.
pub(crate) fn announce(host: &Arc<Host>, series: u64) {
    let lent = recover(&host.libraries.pages.lent).get(&series).cloned();
    if let Some(here) = lent {
        let cards = match anibeam_library::reads::all_cards(&host.library) {
            Ok(cards) => cards,
            Err(e) => {
                tracing::debug!("edits: the cards could not be read: {e}");
                return;
            }
        };
        let cards: Vec<_> = cards.into_iter().filter(|c| here.contains(&c.id)).collect();
        if !cards.is_empty() {
            say(host, cards);
            return;
        }
        // The shows here are gone, and the host's has a card of its own again.
        recover(&host.libraries.pages.lent).remove(&series);
    }
    let hosts = host.libraries.libraries();
    let Some(page) = recover(&host.libraries.pages.read).get(&series).cloned() else {
        return;
    };
    let copy = |_: &str| None;
    let Some(detail) = overlay::from_host_detail(page.detail, series, &hosts, time::now(), &copy)
    else {
        return;
    };
    say(host, vec![detail.card]);
}

fn say(host: &Arc<Host>, series: Vec<SeriesCard>) {
    host.services.bus.debug(
        Stage::Library,
        "a host's series was read again",
        EventBody::SeriesChanged { series },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_goes_over_in_the_hosts_own_ids() {
        let series = overlay::remote(3, 41).unwrap();
        let file = overlay::remote(3, 7).unwrap();
        let call = Call::DeleteEpisodes {
            series,
            files: vec![file],
            stop_following: false,
            stop_downloading: Vec::new(),
        };
        assert!(names_a_host(&call));
        let Call::DeleteEpisodes { series, files, .. } = theirs(&call, 3).unwrap() else {
            panic!()
        };
        assert_eq!((series, files), (41, vec![7]));
        // A file of another host, or of this device, is not sent along.
        let other = overlay::remote(4, 7).unwrap();
        for f in [other, 12] {
            let call = Call::FixFiles {
                series: overlay::remote(3, 41).unwrap(),
                fixes: vec![FileFix {
                    file: f,
                    reading: None,
                }],
            };
            assert!(theirs(&call, 3).is_err());
        }
        assert!(!names_a_host(&Call::SetHidden {
            series: 5,
            hidden: true
        }));
        assert!(names_a_host(&Call::SetHidden {
            series: overlay::remote(0, 5).unwrap(),
            hidden: true
        }));
    }
}
