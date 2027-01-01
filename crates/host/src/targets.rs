//! Where a download goes (#1779): this device, or a host this device reads. A download or
//! a subscription whose first target is a host is handed to that host's own downloads
//! over its call route, the way the phone does it (#733), and the host's client fetches
//! it into its library. Nothing about it passes through anything but the two devices.
//!
//! The target is a list so #1780 can try the next device while one is away or full;
//! today the first is taken, and one that does not answer fails the download.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_downloads::kept::is_private;
use anibeam_foundation::jobs::Finished;
use anibeam_foundation::names::title_key;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::{magnet, percent};
use anibeam_host_api as wire;
use anibeam_library::classifier;
use anibeam_library::overlay::{self, HostLibrary};
use anibeam_library::snapshot::Snapshot;
use anibeam_library::walk;
use anibeam_releases::{facts, grid, stats};

use crate::Host;
use crate::libraries;

/// How long a forwarded download may take: the host waits up to 15 seconds for its own
/// job before it answers that it is still going.
const FORWARD_FOR: Duration = Duration::from_secs(25);
/// How long a host may take to say what its torrent client is doing: as long as it may take
/// to be handed a download, since none is until it has said it. It reads the files of each
/// unfinished torrent for this.
const TORRENTS_FOR: Duration = FORWARD_FOR;
/// How long the .torrent files only this device can reach may take to fetch.
const FETCH_FOR: Duration = Duration::from_secs(20);
/// How long an episode that has landed may take to be in the host's library, in seconds on
/// the host's clock. Until then it counts as had there though no list says so.
const SCANNED_WITHIN: i64 = 60;
/// The shortest season the TV listings may cut a run of no more than a year after.
const SHORTEST_SEASON: u32 = 10;
/// How long an indexer here may take to say where such a link leads.
const REDIRECT_FOR: Duration = Duration::from_secs(10);

/// The owner's own hosts read last, as targets. Starts a read when the last is a minute
/// old. Two that go by one name are numbered, in the order of their ids.
pub fn list(host: &Arc<Host>) -> Vec<HostTarget> {
    libraries::read(host, false);
    listed(&host.libraries.libraries())
}

fn listed(read: &[HostLibrary]) -> Vec<HostTarget> {
    let own = || read.iter().filter(|l| l.own);
    own()
        .map(|l| {
            let before = own().filter(|o| o.name == l.name && o.id < l.id).count();
            HostTarget {
                id: l.id.clone(),
                device: if before == 0 {
                    l.name.clone()
                } else {
                    format!("{} {}", l.name, before + 1)
                },
                downloads: l.features.iter().any(|f| f == wire::FEATURE_DOWNLOADS),
                receives: l.features.iter().any(|f| f == wire::FEATURE_RECEIVE),
            }
        })
        .collect()
}

/// The host a target list sends to: its first entry, when that is a host. None for this
/// device.
pub fn first_host(to: &[Target]) -> Option<&Target> {
    to.first().filter(|t| t.holder == Holder::Host)
}

/// The host a target names, with its base URL. It is found by its id alone, among the
/// owner's own devices, and only while the tailnet still has that device at that address.
/// One the last read did not find is looked for once more: it may just have woken.
pub(crate) async fn locate(
    host: &Arc<Host>,
    to: &Target,
) -> Result<(HostLibrary, String), CoreError> {
    let mut found = None;
    for again in [false, true] {
        if again {
            libraries::read_again(host).await;
        }
        found = host.libraries.own(&to.id);
        if let Some((_, base)) = &found
            && !libraries::still_own(host, &to.id, base).await
        {
            found = None;
        }
        if found.is_some() {
            break;
        }
    }
    found.ok_or_else(|| away(&to.device))
}

/// The host a target names, when it takes downloads from this device.
async fn downloads_host(host: &Arc<Host>, to: &Target) -> Result<HostLibrary, CoreError> {
    taking(host, to, false).await
}

/// [`downloads_host`], and with `film` one that also takes a film. A host that lacks what
/// is asked is read once more first, since the last read may be from before it updated.
async fn taking(host: &Arc<Host>, to: &Target, film: bool) -> Result<HostLibrary, CoreError> {
    let has = |library: &HostLibrary, feature: &str| library.features.iter().any(|f| f == feature);
    let lacks = |library: &HostLibrary| {
        if !has(library, wire::FEATURE_DOWNLOADS) {
            Some(("no-downloads", "core-target-no-downloads"))
        } else if film && !has(library, wire::FEATURE_FILMS) {
            Some(("no-films", "core-target-no-films"))
        } else {
            None
        }
    };
    let (mut library, _) = locate(host, to).await?;
    if lacks(&library).is_some() {
        libraries::read_again(host).await;
        library = locate(host, to).await?.0;
    }
    match lacks(&library) {
        Some((code, words)) => Err(CoreError::service(
            "host",
            code,
            i18n::tr(words, &[("device", library.name.into())]),
        )),
        None => Ok(library),
    }
}

/// An error from asking a host, in words that name it. One it did not answer is away;
/// one it answered with is its own trouble (its torrent client, its disk), never this
/// device's, so it is not passed on as if it happened here.
pub(crate) fn from_host(e: CoreError, device: &str) -> CoreError {
    let why = match e {
        CoreError::Service {
            service,
            code,
            message,
        } if service == "host" => match code.as_str() {
            "unreachable" => return away(device),
            "refused" => message,
            _ => return CoreError::service("host", &code, message),
        },
        CoreError::Service { message, .. } => message,
        e => e.to_string(),
    };
    CoreError::service(
        "host",
        "failed-there",
        i18n::tr(
            "core-target-failed",
            &[("device", device.into()), ("error", why.into())],
        ),
    )
}

pub(crate) fn away(device: &str) -> CoreError {
    CoreError::service(
        "host",
        "away",
        i18n::tr("core-target-away", &[("device", device.into())]),
    )
}

/// The host's own id for a series this device names: a host's series by its id here, or
/// one of this device's that the host holds too, found the way the library lays the two
/// over each other. None when the host does not hold it, and the host downloads into a
/// new folder under the show's name. With it the name of that folder, this device's own
/// name for the show: the name a shell hands on is the last folder of the show's path here,
/// which for a show kept in season folders is just `Season 2`; on the host that would be a
/// folder of its own beside the other shows, shared by every show's second season.
fn their_show(
    host: &Host,
    library: &HostLibrary,
    series: Option<u64>,
) -> (Option<u64>, Option<String>) {
    let Some(id) = series else {
        return (None, None);
    };
    if let Some((index, theirs)) = overlay::split(id) {
        return ((index == library.index).then_some(theirs), None);
    }
    let images = host.services.paths.images_dir();
    let card = host
        .services
        .store
        .read(|c| anibeam_library::cards::cards_for(c, &images, &[id]))
        .ok()
        .and_then(|cards| cards.into_iter().next());
    let Some(card) = card else {
        return (None, None);
    };
    let theirs = library
        .snapshot
        .series
        .iter()
        .find(|s| overlay::same_series(&card, s))
        .map(|s| s.id);
    let own = Some(card.titles.folder).filter(|f| !f.trim().is_empty() && theirs.is_none());
    (theirs, own)
}

/// The series and the folder name a download aimed at `to` is handed on with: the host's
/// own series when it holds the show, else this device's name for the show in place of
/// `name`. For a test, which reads what a host would be asked.
pub fn handed_on(
    host: &Host,
    to: &Target,
    series: Option<u64>,
    name: Option<String>,
) -> (Option<u64>, Option<String>) {
    match host.libraries.own(&to.id) {
        Some((library, _)) => named_there(host, &library, series, name),
        None => (None, name),
    }
}

fn named_there(
    host: &Host,
    library: &HostLibrary,
    series: Option<u64>,
    name: Option<String>,
) -> (Option<u64>, Option<String>) {
    let (theirs, own) = their_show(host, library, series);
    (theirs, own.or(name))
}

/// What a host holds of a show and is downloading of it, from the last reads: found by the
/// show here when the library here has it, else by its AniList id, else by a name no id
/// contradicts. A host the last read did not find is looked for again, for the next time
/// this is asked.
pub fn holds(host: &Arc<Host>, to: &Target, series: Option<u64>, asked: &Asked) -> Reply {
    let (anilist, names) = (asked.anilist, &asked.seasons.show.names);
    let Some((library, _)) = host.libraries.own(&to.id) else {
        libraries::look_again(host);
        return Reply::TargetShow {
            read: false,
            series: None,
            episodes: Vec::new(),
            downloading: Vec::new(),
            asked: false,
        };
    };
    let shows = || {
        library
            .snapshot
            .series
            .iter()
            .filter(|s| s.kind == wire::Kind::Show)
    };
    let (id, folder) = their_show(host, &library, series);
    let theirs = shows()
        .find(|s| Some(s.id) == id)
        .or_else(|| shows().find(|s| anilist.is_some() && s.anilist_id == anilist))
        .or_else(|| shows().find(|s| named(s, anilist, names)));
    let there = recover(&host.libraries.torrents)
        .get(&library.index)
        .map(|there| there.now.clone());
    let answered = there.is_some();
    let now = there.flatten();
    let folders: Vec<String> = names.iter().chain(&folder).map(|n| title_key(n)).collect();
    let theirs = theirs.or_else(|| by_folder(now.as_deref()?, &library.snapshot, asked, &folders));
    let filling = now.as_deref().map_or_else(Vec::new, |now| {
        filling(now, &library.snapshot, theirs, asked, &folders)
    });
    Reply::TargetShow {
        read: true,
        series: theirs.and_then(|s| overlay::remote(library.index, s.id)),
        episodes: theirs.map_or_else(Vec::new, |s| {
            episodes_of(s, &Seasons::asked(&asked.seasons, theirs, &filling))
        }),
        downloading: downloading_of(&filling, &library.snapshot, theirs, asked),
        asked: answered,
    }
}

/// The show a host is asked about, as this device knows it.
pub struct Asked {
    anilist: Option<u64>,
    seasons: Seasons,
}

impl Asked {
    pub fn new(
        anilist: Option<u64>,
        names: Vec<String>,
        total: Option<u32>,
        format: Option<&str>,
        seasoned: bool,
    ) -> Self {
        let show = grid::Show {
            title: names.first().cloned().unwrap_or_default(),
            total: total.unwrap_or(0),
            anilist: anilist.is_some(),
            names,
            ..grid::Show::default()
        };
        Self {
            anilist,
            seasons: Seasons::new(
                show,
                is_special(format),
                seasoned,
                BySeason::new(),
                BySeason::new(),
            ),
        }
    }
}

/// Whether an entry of this format is what the listings call season 0. None when it may be:
/// they keep some of the `ONA`s there.
fn is_special(format: Option<&str>) -> Option<bool> {
    match format? {
        "OVA" | "SPECIAL" => Some(true),
        "ONA" => None,
        _ => Some(false),
    }
}

/// Which of the seasons that files and torrents state are a show's own. One that states
/// none always is.
#[derive(Clone)]
struct Seasons {
    show: grid::Show,
    /// Whether it is an entry of its own for what a folder calls season 0, when known.
    special: Option<bool>,
    /// Numbered within seasons, so the show's own count is the first's.
    seasoned: bool,
    /// The whole episodes the host has.
    on_disk: BySeason,
    /// Those its torrents bring.
    coming: BySeason,
    /// The season after the first that the show's names state.
    ours: Option<u32>,
    /// Whether a season is of another show than this one, for each the host's episodes
    /// tell that of, season 0 aside.
    told: BTreeMap<u32, bool>,
}

/// Whole episodes by the season their files state.
type BySeason = BTreeMap<Option<u32>, BTreeSet<u32>>;

/// A torrent with the season its names state, and whether they do in words (`season_in_path`).
#[derive(Clone)]
struct Read<'a> {
    torrent: &'a Torrent,
    season: Option<(u32, bool)>,
    /// Of each of its files, else of the torrent.
    files: Vec<Option<(u32, bool)>>,
}

impl<'a> Read<'a> {
    /// `saved` is the season of the folder it is saved in, which its names go before.
    fn new(torrent: &'a Torrent, saved: Option<u32>) -> Self {
        let saved = saved.map(|season| (season, false));
        let season = facts::season_in_path(&torrent.name).or(saved);
        let files = torrent.files.iter();
        Self {
            torrent,
            season,
            files: files
                .map(|f| facts::season_in_path(&f.name).or(season))
                .collect(),
        }
    }
}

/// The whole episodes torrents bring, by the season they state.
fn brought(torrents: &[Read]) -> BySeason {
    let mut out = BySeason::new();
    let mut add = |season: Option<(u32, bool)>, episode: Option<f64>| {
        if let Some(n) = episode.filter(|n| *n >= 1.0 && n.fract() == 0.0) {
            let season = season.map(|(season, _)| season);
            out.entry(season).or_default().insert(n as u32);
        }
    };
    for t in torrents {
        if t.torrent.files.is_empty() {
            add(t.season, t.torrent.episode);
        }
        for (f, season) in t.torrent.files.iter().zip(&t.files) {
            if f.priority != 0 {
                add(*season, f.episode);
            }
        }
    }
    out
}

/// Whether a season has again what the files before it have: at least half of the fewer of
/// them, and more than one, which may be an episode kept in two releases.
fn starts_over(before: &BTreeSet<u32>, numbers: &BTreeSet<u32>) -> bool {
    let again = numbers.intersection(before).count();
    again > 1 && again * 2 >= numbers.len().min(before.len())
}

impl Seasons {
    fn new(
        show: grid::Show,
        special: Option<bool>,
        seasoned: bool,
        on_disk: BySeason,
        coming: BySeason,
    ) -> Self {
        // Numbered within seasons, a numeral is part of the name: `World War II`.
        let own = if seasoned {
            grid::stated_season(&show).or(Some(1))
        } else {
            grid::own_season(&show)
        };
        let mut out = Self {
            ours: own.filter(|own| *own > 1),
            told: BTreeMap::new(),
            show,
            special,
            seasoned,
            on_disk,
            coming,
        };
        out.told = out.told(own);
        out
    }

    /// Those of the show asked for, with what the host has of it, `theirs`, and the torrents
    /// that fill it. The host's own match names it, and this device's where the host has
    /// none, or one numbered within seasons where this device's is not.
    fn asked(asked: &Self, theirs: Option<&wire::Series>, filling: &[Read]) -> Self {
        let coming = brought(filling);
        let Some(s) = theirs else {
            return Self::new(
                asked.show.clone(),
                asked.special,
                asked.seasoned,
                BySeason::new(),
                coming,
            );
        };
        let mut on_disk = BySeason::new();
        for e in &s.episodes {
            let numbers = on_disk.entry(e.season).or_default();
            if e.number >= 1.0 && e.number.fract() == 0.0 {
                numbers.insert(e.number as u32);
            }
        }
        let seasoned = s.seasoned || s.tvmaze_id.is_some();
        let is_other = seasoned && s.anilist_id.is_none() && asked.show.anilist;
        let seasoned = seasoned && !is_other;
        let names = [
            Some(&s.title),
            s.titles.romaji.as_ref(),
            s.titles.english.as_ref(),
        ];
        let known = s.anilist_id.is_some() || seasoned;
        let show = if known || asked.show.names.is_empty() {
            grid::Show {
                title: s.title.clone(),
                anilist: s.anilist_id.is_some(),
                names: names.into_iter().flatten().cloned().collect(),
                ..grid::Show::default()
            }
        } else {
            asked.show.clone()
        };
        let total = s.total_episodes.filter(|t| *t > 0 && !is_other);
        let of_host = is_special(s.format.as_deref());
        let special = match (asked.special, of_host) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (ours, theirs) => ours.or(theirs),
        };
        Self::new(
            grid::Show {
                total: total.unwrap_or(asked.show.total),
                ..show
            },
            special,
            asked.seasoned || seasoned,
            on_disk,
            coming,
        )
    }

    fn has(&self, season: u32) -> bool {
        self.on_disk.contains_key(&Some(season))
    }

    /// Whether the host has only later seasons, which then count as the show whichever they
    /// are.
    fn is_later_alone(&self) -> bool {
        let seasons = || self.on_disk.keys().map(|season| season.unwrap_or(1));
        seasons().any(|s| s > 1) && !seasons().any(|s| s == 1)
    }

    /// The episodes of a season that the host has or is getting.
    fn run(&self, season: Option<u32>) -> BTreeSet<u32> {
        [&self.on_disk, &self.coming]
            .iter()
            .filter_map(|by| by.get(&season))
            .flatten()
            .copied()
            .collect()
    }

    /// Which seasons are of another show (`told`), by the season the names state (`own`).
    ///
    /// A sequel kept in a folder of its own often has some files that say no season beside
    /// some that do, by its own count or the TV listings'. So a season is another show's
    /// only beside the show's own: the one its names state, else the first. It is not one
    /// where it goes on counting ([`Self::goes_on`]), as the listings cut a long run
    /// (`S21E1089`). Beside the show's own any other after it is another's then. A name that
    /// leaves open which season the show is makes it the first only when a file states that
    /// one: without, a season has to count again what the files before it have, and one
    /// episode kept in two releases does not make it.
    ///
    /// A season the host is only getting is the show's where it goes on counting, and told
    /// apart once a file states the show's own, or its names state the first. A sequel's name does not do: its releases may number it as
    /// the listings do, so `S03` may be its own.
    fn told(&self, own: Option<u32>) -> BTreeMap<u32, bool> {
        let stated = || self.on_disk.keys().flatten().copied();
        let ours = self.ours.filter(|ours| self.has(*ours));
        if ours.is_none() && self.is_later_alone() {
            return stated().map(|season| (season, false)).collect();
        }
        let base = ours.unwrap_or(1);
        let mut out: BTreeMap<u32, bool> = stated()
            .filter(|season| *season <= base)
            .map(|season| (season, season < base))
            .collect();
        let is_known = ours.is_some() || own == Some(1) || own.is_none() && self.has(1);
        let is_first = is_known || own.is_none() && !grid::may_be_later(&self.show);
        let mut before = self.run(None);
        before.extend(self.run(Some(base)));
        let mut is_past = false;
        let coming = self.coming.keys().flatten().copied();
        let later: BTreeSet<u32> = stated().chain(coming).filter(|s| *s > base).collect();
        for season in later {
            let numbers = self.run(Some(season));
            if !self.has(season) && !is_known && !self.goes_on(&before, &numbers) {
                continue;
            }
            let is_beside = is_first || starts_over(&before, &numbers);
            // Once one is another show's, so is all that comes after it.
            is_past = if self.seasoned {
                Some(season) != self.ours
            } else {
                is_past || is_beside && !self.goes_on(&before, &numbers)
            };
            out.insert(season, is_past);
            if !is_past {
                before.extend(numbers);
            }
        }
        out
    }

    /// Whether a season's episodes go on counting from those of the seasons before it, so
    /// both are of one run. One that starts over begins as low as they do.
    ///
    /// Of a run no longer than a year, or one of which nothing is known, a gap between them
    /// reads as well as the end of a next season whose start is gone, and Get offers what is
    /// missing: there it has to follow at once, from past where a season may end.
    fn goes_on(&self, before: &BTreeSet<u32>, numbers: &BTreeSet<u32>) -> bool {
        let (Some(first), Some(last), Some(low), Some(high)) = (
            before.first(),
            before.last(),
            numbers.first(),
            numbers.last(),
        ) else {
            return false;
        };
        let total = self.show.total;
        let is_long = total > grid::ONE_SEASON;
        // No season has as many, and the show has, or its files already pass the length told.
        let is_past_any = *low > grid::ONE_SEASON && (is_long || *last > total);
        // A run that long is not named as a later season.
        let may_be_long = is_long || total == 0 && self.show.anilist && self.ours.is_none();
        if is_past_any || may_be_long && !starts_over(before, numbers) {
            return low > first;
        }
        let follows = before.difference(numbers).last().is_some_and(|n| n < low);
        follows && *low <= last + 1 && *low > SHORTEST_SEASON && (total == 0 || *high <= total)
    }

    /// Whether an episode that states this season is of another show than this one, by what
    /// the host has.
    fn is_another(&self, season: u32) -> bool {
        if season == 0 {
            let others = |by: &BySeason| by.keys().any(|season| *season != Some(0));
            return match self.special {
                Some(true) => false,
                Some(false) => !self.has(0) || others(&self.on_disk),
                None => others(&self.on_disk) || others(&self.coming),
            };
        }
        if let Some(is_another) = self.told.get(&season) {
            return *is_another;
        }
        if let Some(ours) = self.ours.filter(|ours| self.has(*ours) || *ours == season) {
            return season != ours;
        }
        self.seasoned && season != 1 && !self.is_later_alone()
    }

    /// A torrent with only the files that count for the show it fills, None when nothing in
    /// it does. A season it states is another one by what the host has, or when the grid
    /// would say so of a release. Of a code, only where the host's episodes do not tell.
    fn counted(&self, read: &Read) -> Option<Torrent> {
        let t = read.torrent;
        let mut known = HashMap::new();
        let mut other = |said: (u32, bool)| {
            *known.entry(said).or_insert_with(|| {
                let (season, in_words) = said;
                self.is_another(season)
                    || season > 0
                        && (in_words || !self.told.contains_key(&season))
                        && !self.is_later_alone()
                        && grid::another_season(&self.show, &t.name, season, in_words)
            })
        };
        if t.files.is_empty() {
            return (!read.season.is_some_and(&mut other)).then(|| t.clone());
        }
        let mut out = t.clone();
        let mut seasons = read.files.iter();
        out.files
            .retain(|_| !seasons.next().copied().flatten().is_some_and(&mut other));
        (!out.files.is_empty()).then_some(out)
    }
}

/// The torrents of a host that fill one show: `theirs`, as the host holds it, or one not
/// found in its library, by the names its folder may have (`folders`, as `title_key` writes
/// them).
fn filling<'a>(
    now: &'a TorrentsNow,
    library: &wire::Snapshot,
    theirs: Option<&wire::Series>,
    asked: &Asked,
    folders: &[String],
) -> Vec<Read<'a>> {
    let place = |t: &Torrent| match (t.series_id, theirs) {
        (Some(id), Some(theirs)) => (id == theirs.id).then_some(None),
        // New in its library since that was last read here, or filed there under titles
        // this device does not know it by. One whose id says it is another show is.
        (Some(id), None) => {
            let is_ours = !filed(library, id).is_some_and(|s| contradicts(s, asked.anilist))
                && now
                    .shows
                    .iter()
                    .any(|s| s.series_id == id && is_in(s, folders));
            is_ours.then_some(None)
        }
        (None, _) => {
            season_folder(&t.save_path, folders).or_else(|| season_folder(&t.content_path, folders))
        }
    };
    let torrents = now.torrents.iter();
    torrents
        .filter_map(|t| Some(Read::new(t, place(t)?)))
        .collect()
}

fn is_named(name: &str, folders: &[String]) -> bool {
    let key = title_key(name);
    !key.is_empty() && folders.contains(&key)
}

/// The last two folders of a path, the last first. The host may be of another system, so its
/// paths are split at either separator.
fn last_two(path: &str) -> (&str, &str) {
    let path = path.trim_end_matches(['/', '\\']);
    let mut parts = path.rsplit(['/', '\\']);
    let mut next = || parts.next().unwrap_or_default();
    (next(), next())
}

/// Whether a show a host holds has one of these names, or a folder of one.
fn is_in(show: &ShowLink, folders: &[String]) -> bool {
    is_named(&show.title, folders) || is_named(last_two(&show.path).0, folders)
}

/// Whether a path ends in a folder of one of these names, or in a part of it, then with the
/// season that is (`Moon Garden/Season 2`).
fn season_folder(path: &str, folders: &[String]) -> Option<Option<u32>> {
    let (last, above) = last_two(path);
    if is_named(last, folders) {
        return Some(None);
    }
    let part = walk::part_named(last)?;
    let is_ours = is_named(above, folders) && walk::is_part_folder(last, above);
    is_ours.then_some(Some(match part {
        walk::Part::Season(n) => n,
        walk::Part::Ova | walk::Part::Special => 0,
    }))
}

/// The series a host files under titles this device does not know, in a folder it does: of
/// those its torrents fill, whose folders it tells.
fn by_folder<'a>(
    now: &TorrentsNow,
    library: &'a wire::Snapshot,
    asked: &Asked,
    folders: &[String],
) -> Option<&'a wire::Series> {
    let shows = now.shows.iter().filter(|s| is_in(s, folders));
    shows
        .filter_map(|s| filed(library, s.series_id))
        .find(|s| s.kind == wire::Kind::Show && !contradicts(s, asked.anilist))
}

/// The series a host files under an id of its own.
fn filed(library: &wire::Snapshot, id: u64) -> Option<&wire::Series> {
    library.series.iter().find(|s| s.id == id)
}

/// The episodes the torrents that fill a show bring to it. Read by the rule the grid reads
/// this device's own torrents by.
fn downloading_of(
    filling: &[Read],
    library: &wire::Snapshot,
    theirs: Option<&wire::Series>,
    asked: &Asked,
) -> Vec<EpisodeDownload> {
    let mut shows: BTreeMap<Option<u64>, (Option<&wire::Series>, Vec<Read>)> = BTreeMap::new();
    for t in filling {
        let theirs = theirs.or_else(|| t.torrent.series_id.and_then(|id| filed(library, id)));
        let show = shows.entry(theirs.map(|s| s.id));
        show.or_insert_with(|| (theirs, Vec::new()))
            .1
            .push(t.clone());
    }
    let (moving, done): (Vec<Torrent>, Vec<Torrent>) = shows
        .into_values()
        .flat_map(|(theirs, torrents)| {
            let seasons = Seasons::asked(&asked.seasons, theirs, &torrents);
            let counted = torrents.iter().filter_map(|t| seasons.counted(t));
            counted.collect::<Vec<_>>()
        })
        .partition(|t| t.progress < 1.0);
    let mut out: BTreeMap<u32, f64> = done
        .iter()
        .filter(|t| just_landed(t, library.generated_at))
        .flat_map(carries)
        .map(|n| (n, 1.0))
        .collect();
    out.extend(grid::in_flight(&moving));
    out.into_iter()
        .filter(|(number, _)| *number >= 1)
        .map(|(number, progress)| EpisodeDownload { number, progress })
        .collect()
}

/// Whether a torrent finished so late that the last read of the host's library, at
/// `library_read`, may be from before it was scanned in.
fn just_landed(t: &Torrent, library_read: i64) -> bool {
    t.progress >= 1.0 && t.completion_on > 0 && t.completion_on + SCANNED_WITHIN >= library_read
}

/// The whole episodes a torrent carries.
fn carries(t: &Torrent) -> Vec<u32> {
    let mut whole = t.clone();
    whole.progress = 0.0;
    grid::in_flight(&[whole]).into_keys().collect()
}

/// What came of asking a host for its torrents.
enum Answer {
    Now(TorrentsNow),
    /// It cannot say: it is from before it could be asked, its torrent client is down, or
    /// what it said could not be read.
    Nothing,
    /// It did not answer, so what it is downloading is still not known.
    Silent,
}

/// Keeps what a host's torrent client answered to one ask, for [`holds`]. One that could not
/// be read leaves what it said just before. The answer to an older ask than the one kept is
/// dropped, and the kept one is given back in its place. A finished torrent is told
/// without its files, so it keeps the ones it had while it was downloading. One that has
/// landed and is not in the host's library as last read has that read again.
fn keep_torrents(
    host: &Arc<Host>,
    library: &HostLibrary,
    ask: u64,
    answer: Answer,
) -> Option<TorrentsNow> {
    let (answer, landed) = {
        let mut all = recover(&host.libraries.torrents);
        // Gone while it was asked: it is asked anew once it is found. Looked up under the
        // lock, as a read of the hosts drops the entries of those it did not find after it
        // has said which it did.
        if host.libraries.own(&library.id).is_none() {
            return match answer {
                Answer::Now(now) => Some(now),
                Answer::Nothing | Answer::Silent => None,
            };
        }
        if let Some(there) = all.get(&library.index).filter(|there| ask < there.ask) {
            return there.now.as_deref().cloned();
        }
        let answer = match answer {
            Answer::Now(now) => now,
            Answer::Nothing => {
                all.entry(library.index)
                    .or_default()
                    .cannot_say(Instant::now());
                return None;
            }
            Answer::Silent => {
                let now = Instant::now();
                if all.get(&library.index).is_some_and(|t| t.is_silent(now)) {
                    all.remove(&library.index);
                }
                return None;
            }
        };
        let there = all.entry(library.index).or_default();
        there.ask = ask;
        there.at = Some(Instant::now());
        there.heard = there.at;
        let mut now = answer.clone();
        for t in now.torrents.iter_mut().filter(|t| t.files.is_empty()) {
            let was = there.now.iter().flat_map(|b| &b.torrents);
            if let Some(was) = was.into_iter().find(|b| b.hash == t.hash) {
                t.files.clone_from(&was.files);
                if t.progress >= 1.0 {
                    t.files.iter_mut().for_each(|f| f.progress = 1.0);
                }
            }
        }
        let landed = now.torrents.iter().any(|t| {
            just_landed(t, library.snapshot.generated_at) && !is_scanned(t, &now.shows, library)
        });
        there.now = Some(Arc::new(now));
        (answer, landed)
    };
    if landed {
        libraries::look_again(host);
    }
    Some(answer)
}

/// Whether a host's library, as last read, has every whole episode a torrent carries, of
/// whatever season. A batch whose files were never told here may carry any, so it is not
/// known to be there. `shows` are those the host told of with its torrents.
fn is_scanned(t: &Torrent, shows: &[ShowLink], library: &HostLibrary) -> bool {
    fn parts(path: &str) -> impl Iterator<Item = &str> {
        path.split(['/', '\\']).filter(|part| !part.is_empty())
    }
    if t.files.is_empty() && t.batch {
        return false;
    }
    let theirs = library
        .snapshot
        .series
        .iter()
        .find(|s| Some(s.id) == t.series_id);
    let show = shows.iter().find(|s| Some(s.series_id) == t.series_id);
    let show = show.and_then(|s| parts(&s.path).last());
    let saved: Vec<&str> = parts(&t.save_path).collect();
    // By the season the host's library reads from the same name, else from the nearest folder
    // that states one, from the show's own down. None is the first.
    let has = |name: &str, number: f64| {
        let mut inside: Vec<&str> = parts(name).collect();
        let of_file = inside.pop().and_then(|n| classifier::classify(n).season);
        let whole = [saved.as_slice(), &inside].concat();
        // By its name, as the client may know the folder under another mount.
        let own = whole.iter().position(|part| Some(*part) == show);
        let folders = own.map_or(inside.as_slice(), |own| &whole[own..]);
        let folders = || folders.iter().rev().copied();
        let season = of_file.or_else(|| folders().find_map(walk::extract_season_number));
        // The library takes a `2nd Season` from a folder beside others alone.
        let in_words = || {
            folders().find_map(|f| match walk::part_named(f) {
                Some(walk::Part::Season(n)) => Some(n),
                _ => None,
            })
        };
        let of = [season.or(Some(1)), season.map_or_else(in_words, Some)];
        let same = |e: &wire::Episode| of.contains(&Some(e.season.unwrap_or(1)));
        theirs.is_some_and(|s| s.episodes.iter().any(|e| e.number == number && same(e)))
    };
    let files = t.files.iter().filter(|f| f.priority != 0);
    let mut carried: Vec<_> = files.map(|f| (f.name.as_str(), f.episode)).collect();
    if t.files.is_empty() {
        carried.push((&t.name, t.episode));
    }
    carried
        .into_iter()
        .filter_map(|(name, number)| Some((name, number.filter(|n| n.fract() == 0.0)?)))
        .all(|(name, number)| has(name, number))
}

/// Asks a host what its torrent client is doing, and says it in one `TargetTorrentsRead`
/// (#1978). A host the last read did not find, or that could not be asked then, is looked
/// for again, for the next time.
pub fn torrents(host: &Arc<Host>, to: Target) -> Reply {
    let owner = host.clone();
    let ask = host.libraries.asks.fetch_add(1, Ordering::SeqCst) + 1;
    host.services.handle.spawn(async move {
        let found = owner.libraries.own(&to.id).is_some();
        let (now, answered) = torrents_there(&owner, &to, ask).await;
        owner.services.bus.debug(
            Stage::Downloads,
            format!(
                "a host's torrents {}",
                if now.is_some() { "read" } else { "not read" }
            ),
            EventBody::TargetTorrentsRead {
                target: to.id,
                now,
                found,
                answered,
            },
        );
    });
    Reply::Ok
}

/// What a host is downloading, and whether it answered this ask at all.
async fn torrents_there(host: &Arc<Host>, to: &Target, ask: u64) -> (Option<TorrentsNow>, bool) {
    let Some((library, _)) = host.libraries.own(&to.id) else {
        libraries::look_again(host);
        return (None, false);
    };
    // One from before it could be asked says nothing of its downloads, and never will.
    let answer = if library.features.iter().any(|f| f == wire::FEATURE_TORRENTS) {
        match libraries::post(host, library.index, &Call::ListTorrents, TORRENTS_FOR).await {
            Ok(Reply::Torrents { now }) => Answer::Now(now),
            Ok(_) => Answer::Nothing,
            Err(e) => {
                tracing::debug!("{}'s torrents not read: {e}", library.name);
                if libraries::answered(&e) {
                    Answer::Nothing
                } else {
                    libraries::look_again(host);
                    Answer::Silent
                }
            }
        }
    } else {
        libraries::look_again(host);
        Answer::Nothing
    };
    let answered = !matches!(answer, Answer::Silent);
    let Some(now) = keep_torrents(host, &library, ask, answer) else {
        return (None, answered);
    };
    let owner = host.clone();
    let now = tokio::task::spawn_blocking(move || named_here(&owner, &library, now)).await;
    (now.ok(), answered)
}

/// A host's torrents with its series under the ids of the cards they are here, and the
/// posters this device keeps: the host's own paths name nothing here. A show the last read
/// of the host did not have yet is no card, so its torrents stand by their own names.
fn named_here(host: &Host, library: &HostLibrary, mut now: TorrentsNow) -> TorrentsNow {
    let ids: Vec<u64> = now.shows.iter().map(|s| s.series_id).collect();
    let here = cards_here(host, library, &ids);
    for torrent in &mut now.torrents {
        torrent.series_id = torrent.series_id.and_then(|id| here.get(&id).copied());
    }
    now.shows.retain_mut(|show| {
        show.poster = library.posters.get(&show.series_id).cloned();
        here.get(&show.series_id)
            .map(|id| show.series_id = *id)
            .is_some()
    });
    now
}

/// The card here each of a host's series is, by the host's id for it: the one this device
/// shows it as, its own when it holds the show too (`overlay::overlay_cards`). Kept until
/// anything changes, since a page asks every other second while something downloads.
fn cards_here(host: &Host, library: &HostLibrary, ids: &[u64]) -> HashMap<u64, u64> {
    let generation = host.services.bus.generation();
    let hosts = host.libraries.libraries();
    let key = |id: u64| (library.index, id);
    let mut kept = recover(&host.libraries.cards);
    if kept.generation != generation || !Arc::ptr_eq(&kept.hosts, &hosts) {
        *kept = libraries::CardsHere {
            generation,
            hosts: hosts.clone(),
            ids: HashMap::new(),
        };
    }
    if ids.iter().any(|id| !kept.ids.contains_key(&key(*id))) {
        let images = host.services.paths.images_dir();
        let now = std::time::SystemTime::now();
        let mut cards = host
            .services
            .store
            .read(|c| Ok(Snapshot::load(c, &images, now, None)?.cards()))
            .unwrap_or_else(|e| {
                tracing::debug!("cards not read: {e}");
                Vec::new()
            });
        overlay::overlay_cards(&mut cards, &hosts, now);
        for id in ids {
            let card = library.series(*id).and_then(|s| {
                cards
                    .iter()
                    .find(|c| !c.missing && overlay::same_series(c, s))
                    .map(|c| c.id)
                    .or_else(|| overlay::remote(library.index, *id))
            });
            kept.ids.insert(key(*id), card);
        }
    }
    ids.iter()
        .filter_map(|id| Some((*id, (*kept.ids.get(&key(*id))?)?)))
        .collect()
}

/// Whether a host's series is another AniList entry than the one asked for.
fn contradicts(s: &wire::Series, anilist: Option<u64>) -> bool {
    matches!((anilist, s.anilist_id), (Some(a), Some(b)) if a != b)
}

fn named(s: &wire::Series, anilist: Option<u64>, names: &[String]) -> bool {
    !contradicts(s, anilist)
        && [
            Some(&s.title),
            s.titles.romaji.as_ref(),
            s.titles.english.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(|t| title_key(t))
        .any(|t| !t.is_empty() && names.iter().any(|n| title_key(n) == t))
}

/// The whole episodes a host has of a show, by number: of a folder that holds several
/// seasons, those of the show's own.
fn episodes_of(s: &wire::Series, seasons: &Seasons) -> Vec<u32> {
    let mut out: Vec<u32> = s
        .episodes
        .iter()
        .filter(|e| !e.season.is_some_and(|n| seasons.is_another(n)))
        .filter(|e| e.number >= 1.0 && e.number.fract() == 0.0)
        .map(|e| e.number as u32)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Hands a download to the host its options name first, as a job here that ends when the
/// host took it: `TorrentsAdded`, with the count it was handed and nothing of where.
pub fn download(
    host: &Arc<Host>,
    items: Vec<Release>,
    name: Option<String>,
    options: DownloadOptions,
) -> Result<u64, CoreError> {
    if items.is_empty() {
        return Err(CoreError::invalid(
            "items",
            i18n::tr("core-downloads-nothing-selected", &[]),
        ));
    }
    let to = first_host(&options.to)
        .cloned()
        .unwrap_or_else(Target::here);
    let count = items.len() as u64;
    Ok(hand_over(
        host,
        to,
        false,
        count,
        move |owner, library| async move {
            let links = items
                .iter()
                .map(|i| (i.title.clone(), i.link.clone()))
                .collect();
            let magnets = carried(&owner.services, links).await?;
            let mut items = items;
            for item in &mut items {
                if let Some(magnet) = magnets.get(&item.link) {
                    item.link = magnet.clone();
                }
            }
            let (series, name) = named_later(&owner, &library, options.series, name).await;
            Ok(Call::DownloadReleasesWith {
                items,
                name,
                // What this device's files are, the host's are not: nothing there is replaced
                // or cancelled, and the host decides for itself whether it rolls.
                options: DownloadOptions {
                    sequential: options.sequential,
                    provider: options.provider,
                    series,
                    rolling: options.rolling,
                    needs_video: options.needs_video,
                    ..DownloadOptions::default()
                },
            })
        },
    ))
}

/// [`named_there`] off the runtime's own threads, since it reads the store.
async fn named_later(
    host: &Arc<Host>,
    library: &HostLibrary,
    series: Option<u64>,
    name: Option<String>,
) -> (Option<u64>, Option<String>) {
    let (host, library) = (host.clone(), library.clone());
    let kept = name.clone();
    tokio::task::spawn_blocking(move || named_there(&host, &library, series, name))
        .await
        .unwrap_or((None, kept))
}

/// Whether a link's server is this machine, which every device calls by the same name, or
/// one on the network here, which another may not be on.
fn is_near(link: &str) -> bool {
    anibeam_downloads::settings::is_loopback(link)
        || reqwest::Url::parse(link).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host_str()
                    .is_some_and(anibeam_releases::repos::is_own_host)
        })
}

/// The links among these, each with its title, that only this device may reach, as links
/// the host can follow. A `.torrent` from an indexer running here is fetched here and goes
/// as its magnet, and a link that leads to a magnet goes as that one. One on this machine
/// that gives neither is refused, since the host would look for it on itself, and so is a
/// private torrent there: a magnet carries no private flag. One on the home network the
/// host may well reach goes as it is in both cases.
async fn carried(
    services: &Services,
    links: Vec<(String, String)>,
) -> Result<HashMap<String, String>, CoreError> {
    let near: Vec<(String, String)> = links.into_iter().filter(|(_, l)| is_near(l)).collect();
    if near.is_empty() {
        return Ok(HashMap::new());
    }
    let wanted: Vec<String> = near.iter().map(|(_, link)| link.clone()).collect();
    let got = stats::fetch_torrents(services.http.as_ref(), &wanted, FETCH_FOR).await;
    let mut out = HashMap::new();
    for (title, link) in near {
        let torrent = got
            .get(&link)
            .and_then(|bytes| Some((magnet_of(bytes, &title)?, is_private(bytes))));
        let private = matches!(torrent, Some((_, true)));
        let magnet = match torrent {
            Some((magnet, false)) => Some(magnet),
            Some(_) => None,
            None => leads_to_magnet(&link).await,
        };
        match magnet {
            Some(magnet) => {
                out.insert(link, magnet);
            }
            None if anibeam_downloads::settings::is_loopback(&link) => {
                let why = if private {
                    "core-target-private"
                } else {
                    "core-target-local-link"
                };
                return Err(CoreError::service(
                    "host",
                    "local-link",
                    i18n::tr(why, &[("name", title.into())]),
                ));
            }
            None => {}
        }
    }
    Ok(out)
}

/// The magnet a link redirects to, which is how an indexer answers for a tracker that has
/// no `.torrent` files. The fetch of the file itself cannot follow one.
async fn leads_to_magnet(link: &str) -> Option<String> {
    let http = anibeam_net::lan_client(REDIRECT_FOR).ok()?;
    let reply = http.get(link).send().await.ok()?;
    if !reply.status().is_redirection() {
        return None;
    }
    let to = reply.headers().get(reqwest::header::LOCATION)?;
    let to = magnet::normalize(to.to_str().ok()?);
    magnet::hash(&to).is_some().then_some(to)
}

/// A torrent file as a magnet, with every tracker it names.
fn magnet_of(torrent: &[u8], title: &str) -> Option<String> {
    let (hash, trackers) = stats::torrent_facts(torrent).ok()?;
    let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    let mut link = format!("magnet:?xt=urn:btih:{hash}&dn={}", percent::encode(title));
    for tracker in trackers {
        link.push_str("&tr=");
        link.push_str(&percent::encode(&tracker));
    }
    magnet::hash(&link).is_some().then_some(link)
}

/// The job that sends one download call of `count` items to a host, made once the host is
/// found.
fn hand_over<F, Made>(host: &Arc<Host>, to: Target, film: bool, count: u64, call: F) -> u64
where
    F: FnOnce(Arc<Host>, Arc<HostLibrary>) -> Made + Send + 'static,
    Made: Future<Output = Result<Call, CoreError>> + Send,
{
    let owner = host.clone();
    host.services
        .jobs
        .clone()
        .start(JobKind::Download, async move |_| {
            let library = Arc::new(taking(&owner, &to, film).await?);
            let call = call(owner.clone(), library.clone()).await?;
            let device = library.name.clone();
            let reply = libraries::post(&owner, library.index, &call, FORWARD_FOR)
                .await
                .map_err(|e| from_host(e, &device))?;
            // Its own job was still running when it answered.
            let pending = matches!(reply, Reply::Started { .. });
            Ok(Finished {
                plain: Some(if pending {
                    words!(
                        "core-target-downloads-adding",
                        count = count,
                        device = device.clone()
                    )
                } else {
                    words!(
                        "core-target-downloads-sent",
                        count = count,
                        device = device.clone()
                    )
                }),
                level: Level::Info,
                message: format!("Handed {count} releases to {device}'s downloads"),
                body: EventBody::TorrentsAdded {
                    result: AddedTorrents {
                        count,
                        save_path: String::new(),
                        tags: Vec::new(),
                        hashes: Vec::new(),
                        pending,
                    },
                },
            })
        })
}

/// Hands one film to the host `to` names first, as `download` does: it goes into the
/// host's film folder.
pub fn movie(
    host: &Arc<Host>,
    link: String,
    needs_video: bool,
    provider: String,
    to: &[Target],
) -> Result<u64, CoreError> {
    let to = first_host(to).cloned().unwrap_or_else(Target::here);
    // A host from before #1779 takes releases and follows alone, and refuses a film.
    Ok(hand_over(host, to, true, 1, move |owner, _| async move {
        let link = magnet::normalize(&link);
        let title = crate::transfer::file_name(link.split(['?', '#']).next().unwrap_or(&link));
        let link = carried(&owner.services, vec![(title, link.clone())])
            .await?
            .remove(&link)
            .unwrap_or(link);
        Ok(Call::DownloadMovie {
            link,
            needs_video,
            provider,
            to: Vec::new(),
        })
    }))
}

/// Subscribes on the host `to` names first, as `download` does: the host's client follows
/// the feed and its library takes the episodes. Ends in `Subscribed` under the name asked.
#[allow(clippy::too_many_arguments)]
pub fn subscribe(
    host: &Arc<Host>,
    query: String,
    endpoint: String,
    items: Vec<Release>,
    name: Option<String>,
    wire_query: Option<String>,
    series: Option<u64>,
    to: Vec<Target>,
) -> Result<u64, CoreError> {
    let to = first_host(&to).cloned().unwrap_or_else(Target::here);
    let shown = name.clone().unwrap_or_else(|| query.clone());
    let owner = host.clone();
    Ok(host
        .services
        .jobs
        .clone()
        .start(JobKind::Subscribe, async move |_| {
            let library = downloads_host(&owner, &to).await?;
            let (series, name) = named_later(&owner, &library, series, name).await;
            let call = Call::Subscribe {
                query,
                endpoint,
                items,
                name,
                wire_query,
                series,
                to: Vec::new(),
            };
            let device = library.name;
            let reply = libraries::post(&owner, library.index, &call, FORWARD_FOR)
                .await
                .map_err(|e| from_host(e, &device))?;
            // Its own job was still running when it answered: it may yet fail there.
            let pending = matches!(reply, Reply::Started { .. });
            Ok(Finished {
                plain: Some(if pending {
                    words!(
                        "core-target-subscribing",
                        name = shown.clone(),
                        device = device.clone()
                    )
                } else {
                    words!(
                        "core-target-subscribed",
                        name = shown.clone(),
                        device = device.clone()
                    )
                }),
                level: Level::Info,
                message: if pending {
                    format!("Asked {device} to subscribe to {shown}")
                } else {
                    format!("Subscribed to {shown} on {device}")
                },
                body: EventBody::Subscribed {
                    result: Subscribed {
                        name: shown,
                        feed_url: String::new(),
                        save_path: String::new(),
                        must_contain: String::new(),
                        must_not_contain: String::new(),
                        tags: Vec::new(),
                        pending,
                    },
                },
            })
        }))
}

/// Whether a call would send something on to a host this device reads: a download or a
/// subscription aimed at one. A call that came in over the host API never may.
pub fn aims_at_a_host(call: &Call) -> bool {
    match call {
        Call::DownloadReleasesWith { options, .. } => first_host(&options.to).is_some(),
        Call::Subscribe { to, .. } | Call::DownloadMovie { to, .. } => first_host(to).is_some(),
        Call::SendToHost { .. }
        | Call::ListTargets
        | Call::TargetHas { .. }
        | Call::ListTargetTorrents { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_host_first_sends_anything_on() {
        assert_eq!(first_host(&[]), None);
        let desk = Target::host("nDesk", "desk");
        assert_eq!(first_host(&[Target::here(), desk.clone()]), None);
        assert_eq!(first_host(&[desk.clone(), Target::here()]), Some(&desk));
        let download = |to| Call::DownloadReleasesWith {
            items: Vec::new(),
            name: None,
            options: DownloadOptions {
                to,
                ..DownloadOptions::default()
            },
        };
        assert!(!aims_at_a_host(&download(Vec::new())));
        assert!(aims_at_a_host(&download(vec![desk.clone()])));
        assert!(!aims_at_a_host(&Call::About));
        assert!(aims_at_a_host(&Call::DownloadMovie {
            link: String::new(),
            needs_video: false,
            provider: String::new(),
            to: vec![desk],
        }));
    }

    fn library(id: &str, name: &str, own: bool) -> HostLibrary {
        HostLibrary {
            id: id.into(),
            name: name.into(),
            own,
            ..HostLibrary::default()
        }
    }

    #[test]
    fn only_the_owners_hosts_are_listed_and_two_of_one_name_are_told_apart() {
        let read = [
            library("nB", "desk", true),
            library("nGuest", "desk", false),
            library("nA", "desk", true),
            library("nC", "attic", true),
        ];
        let seen: Vec<(String, String)> = listed(&read)
            .into_iter()
            .map(|t| (t.id, t.device))
            .collect();
        let pair = |id: &str, name: &str| (id.to_string(), name.to_string());
        assert_eq!(
            seen,
            [
                pair("nB", "desk 2"),
                pair("nA", "desk"),
                pair("nC", "attic")
            ]
        );
    }

    #[test]
    fn a_hosts_episodes_are_the_shows_own_numbers() {
        let e = |season: Option<u32>, number: f64| wire::Episode {
            season,
            number,
            ..wire::Episode::default()
        };
        let of = |title: &str, episodes| wire::Series {
            title: title.into(),
            episodes,
            ..wire::Series::default()
        };
        assert_eq!(
            told_to_have(&of(
                "Moon Garden",
                vec![e(None, 2.0), e(None, 1.0), e(Some(2), 3.0), e(None, 1.5)]
            )),
            [1, 2]
        );
        assert_eq!(
            told_to_have(&of(
                "Moon Garden 2nd Season",
                vec![e(None, 1.0), e(Some(2), 2.0), e(Some(3), 3.0)]
            )),
            [1, 2],
            "a sequel whose files say its season or none"
        );
        assert_eq!(
            told_to_have(&of("Moon Garden", vec![e(Some(2), 3.0)])),
            [3],
            "a second season alone"
        );
        let shared = || vec![e(Some(1), 1.0), e(Some(2), 2.0)];
        assert_eq!(told_to_have(&of("Moon Garden", shared())), [1]);
        assert_eq!(
            told_to_have(&of("Moon Garden 2nd Season", shared())),
            [2],
            "each season's entry in one folder of both"
        );
        // A name that gives no number: the listings' own stands beside files that say none.
        let last = "Moon Garden: The Final Season";
        assert_eq!(
            told_to_have(&of(last, vec![e(None, 1.0), e(Some(4), 2.0)])),
            [1, 2]
        );
        let all = vec![e(Some(1), 1.0), e(Some(4), 2.0)];
        assert_eq!(told_to_have(&of(last, all)), [1]);
        let special = |format: &str| wire::Series {
            format: Some(format.into()),
            ..of("Moon Garden OVA", vec![e(None, 1.0), e(Some(0), 2.0)])
        };
        assert_eq!(told_to_have(&special("OVA")), [1, 2]);
        assert_eq!(told_to_have(&special("TV")), [1]);
        // A first season with a number in its name, beside the second: loose files, then
        // files that say so, or a name that does.
        let loose = [e(None, 1.0), e(None, 2.0)];
        let second = [e(Some(2), 1.0), e(Some(2), 2.0), e(Some(2), 3.0)];
        let named = of(
            "Moon Garden 100",
            [loose.to_vec(), second.to_vec()].concat(),
        );
        assert_eq!(told_to_have(&named), [1, 2]);
        let first = of(
            "Moon Garden 1st Season",
            vec![e(None, 1.0), e(Some(2), 3.0)],
        );
        assert_eq!(told_to_have(&first), [1]);
        // A run the listings cut into seasons goes on counting; a name's own season leaves
        // out another that counts again.
        let long = of(
            "Moon Garden",
            vec![e(None, 1088.0), e(Some(21), 1089.0), e(Some(1), 13.0)],
        );
        assert_eq!(told_to_have(&long), [13, 1088, 1089]);
        let sequel = of(
            "Moon Garden 2nd Season",
            [
                loose.to_vec(),
                [1.0, 2.0, 4.0].map(|n| e(Some(3), n)).to_vec(),
            ]
            .concat(),
        );
        assert_eq!(told_to_have(&sequel), [1, 2]);
        // Matched, of a length not known yet: the start of the second is not a run's.
        let airing = wire::Series {
            anilist_id: Some(1),
            ..of(
                "Moon Garden",
                (1..=12)
                    .map(|n| e(Some(1), f64::from(n)))
                    .chain((2..=4).map(|n| e(Some(2), f64::from(n))))
                    .chain([e(Some(2), 13.0)])
                    .collect(),
            )
        };
        let nothing = Asked::new(None, Vec::new(), None, None, false).seasons;
        assert_eq!(
            episodes_of(&airing, &Seasons::asked(&nothing, Some(&airing), &[])),
            (1..=12).collect::<Vec<u32>>()
        );
        // A second season whose start is gone, beside a first with a gap: not the first's.
        let kept = (1..=10).chain([20]).map(|n| e(Some(1), f64::from(n)));
        let later = (13..=15).map(|n| e(Some(2), f64::from(n)));
        let gaps = of("Moon Garden", kept.chain(later).collect());
        assert_eq!(
            told_to_have(&gaps),
            (1..=10).chain([20]).collect::<Vec<u32>>()
        );
        // Matched here and not there: what it is comes from this device.
        let unmatched = of("Moon Garden OVA", vec![e(None, 1.0), e(Some(0), 2.0)]);
        let ova = Asked::new(
            Some(1),
            vec!["Moon Garden OVA".into()],
            None,
            Some("OVA"),
            false,
        );
        let seasons = Seasons::asked(&ova.seasons, Some(&unmatched), &[]);
        assert_eq!(episodes_of(&unmatched, &seasons), [1, 2]);
    }

    /// What a host is told to have of a series, asked for with nothing known of it here.
    fn told_to_have(s: &wire::Series) -> Vec<u32> {
        episodes_of(s, &Seasons::asked(&asked(&[], None).seasons, Some(s), &[]))
    }

    /// A torrent that carries nothing known until a test says what.
    fn torrent(name: &str, progress: f64) -> Torrent {
        serde_json::from_value(serde_json::json!({
            "hash": name, "name": name, "state": "", "progress": progress, "size": 1,
            "dlspeed": 0, "upspeed": 0, "eta": 0, "num_seeds": 0, "num_leechs": 0,
            "ratio": 0.0, "save_path": "C:\\Anime\\Moon Garden\\", "content_path": "",
            "added_on": 0, "completion_on": -1, "tags": "", "category": "",
        }))
        .unwrap()
    }

    fn single(name: &str, episode: u32, progress: f64) -> Torrent {
        Torrent {
            episode: Some(f64::from(episode)),
            ..torrent(name, progress)
        }
    }

    fn batch(name: &str, files: &[(&str, u32)]) -> Torrent {
        let file = |&(name, episode): &(&str, u32)| TorrentFile {
            name: name.into(),
            size: 1,
            progress: 0.5,
            priority: 1,
            episode: Some(f64::from(episode)),
        };
        Torrent {
            batch: true,
            files: files.iter().map(file).collect(),
            ..torrent(name, 0.5)
        }
    }

    fn now(torrents: Vec<Torrent>) -> TorrentsNow {
        TorrentsNow {
            torrents,
            ..TorrentsNow::default()
        }
    }

    /// A series the host holds, with the season and number of each episode.
    fn series(id: u64, title: &str, episodes: &[(Option<u32>, u32)]) -> wire::Series {
        wire::Series {
            id,
            title: title.into(),
            episodes: episodes
                .iter()
                .map(|&(season, number)| wire::Episode {
                    season,
                    number: f64::from(number),
                    ..wire::Episode::default()
                })
                .collect(),
            ..wire::Series::default()
        }
    }

    fn told(
        now: &TorrentsNow,
        library: &wire::Snapshot,
        theirs: Option<&wire::Series>,
        names: &[&str],
    ) -> Vec<(u32, f64)> {
        told_of(now, library, theirs, names, &asked(names, None))
    }

    /// The show `names` name, of a dozen episodes, with its AniList id when it has one.
    fn asked(names: &[&str], anilist: Option<u64>) -> Asked {
        let names = names.iter().map(|n| n.to_string()).collect();
        Asked::new(anilist, names, Some(12), None, false)
    }

    fn told_of(
        now: &TorrentsNow,
        library: &wire::Snapshot,
        theirs: Option<&wire::Series>,
        folders: &[&str],
        asked: &Asked,
    ) -> Vec<(u32, f64)> {
        let folders: Vec<String> = folders.iter().map(|n| title_key(n)).collect();
        downloading_of(
            &filling(now, library, theirs, asked, &folders),
            library,
            theirs,
            asked,
        )
        .into_iter()
        .map(|e| (e.number, e.progress))
        .collect()
    }

    #[test]
    fn an_episode_that_just_landed_counts_until_the_library_is_read_with_it() {
        let landed = |episode, completion_on| Torrent {
            completion_on,
            ..single("x", episode, 1.0)
        };
        let now = now(vec![
            landed(1, 100),
            landed(2, 1000),
            single("x", 3, 0.5),
            single("x", 0, 0.5),
        ]);
        let at = |generated_at| wire::Snapshot {
            generated_at,
            ..wire::Snapshot::default()
        };
        let name = ["moon garden"];
        assert_eq!(told(&now, &at(1010), None, &name), [(2, 1.0), (3, 0.5)]);
        // Read well after it landed, the library itself says whether it is there.
        assert_eq!(told(&now, &at(1100), None, &["Moon Garden"]), [(3, 0.5)]);
        assert_eq!(told(&now, &at(1010), None, &["Quiet Harbor", ""]), []);
    }

    #[test]
    fn another_show_of_the_same_name_brings_nothing() {
        let mut now = now(vec![Torrent {
            series_id: Some(5),
            ..single("Moon Garden - 03", 3, 0.5)
        }]);
        now.shows = vec![
            serde_json::from_value(serde_json::json!({
                "series_id": 5, "kind": "Show", "title": "Moon Garden", "path": "/a/Moon Garden",
                "poster": null, "status": null, "episodes_on_disk": 1, "total_episodes": null,
                "total_is_estimate": false, "next_airing": null, "complete": false, "missing": [],
            }))
            .unwrap(),
        ];
        let filed = |title: &str, anilist_id| wire::Snapshot {
            series: vec![wire::Series {
                anilist_id,
                ..series(5, title, &[(None, 1)])
            }],
            ..wire::Snapshot::default()
        };
        let ours = asked(&["Moon Garden"], Some(1));
        let another = filed("Moon Garden", Some(2));
        assert!(told_of(&now, &another, None, &["Moon Garden"], &ours).is_empty());
        // Not in its library yet, or filed under other titles in a folder of this name.
        let lacks = wire::Snapshot::default();
        assert_eq!(
            told_of(&now, &lacks, None, &["Moon Garden"], &ours),
            [(3, 0.5)]
        );
        let other = filed("Tsuki no Niwa", Some(2));
        assert_eq!(told(&now, &other, None, &["Moon Garden"]), [(3, 0.5)]);
        let unmatched = filed("Tsuki no Niwa", None);
        assert_eq!(
            told_of(&now, &unmatched, None, &["Moon Garden"], &ours),
            [(3, 0.5)]
        );
        // So are the episodes it has there, once no id says it is another show.
        let folders = [title_key("Moon Garden")];
        let unknown = asked(&["Moon Garden"], None);
        let found = |library, asked| by_folder(&now, library, asked, &folders).map(|s| s.id);
        assert_eq!(found(&unmatched, &ours), Some(5));
        assert_eq!(found(&other, &unknown), Some(5));
        assert_eq!(found(&other, &ours), None);
        assert_eq!(found(&lacks, &ours), None);
    }

    #[test]
    fn a_torrent_saved_in_a_season_folder_fills_the_show_above_it() {
        let library = wire::Snapshot::default();
        let saved = |path: &str| {
            let t = Torrent {
                save_path: path.into(),
                ..single("Moon Garden - 03.mkv", 3, 0.5)
            };
            let first = asked(&["Moon Garden"], Some(1));
            told_of(&now(vec![t]), &library, None, &["Moon Garden"], &first)
        };
        assert_eq!(saved("/anime/Moon Garden/Season 1"), [(3, 0.5)]);
        assert_eq!(saved("C:\\Anime\\Moon Garden\\Season 1\\"), [(3, 0.5)]);
        assert!(saved("/anime/Moon Garden/Season 2").is_empty());
        assert!(saved("/anime/Quiet Harbor/Season 1").is_empty());
        assert!(saved("/anime/Moon Garden/Quiet Harbor Season 1").is_empty());
        assert!(saved("Season 1").is_empty());
    }

    #[test]
    fn a_later_season_in_the_same_folder_is_not_the_first_ones_episodes() {
        let of = |theirs: &wire::Series, torrents: Vec<Torrent>| -> Vec<u32> {
            let torrents = torrents
                .into_iter()
                .map(|t| Torrent {
                    series_id: Some(theirs.id),
                    ..t
                })
                .collect();
            let library = wire::Snapshot::default();
            told(&now(torrents), &library, Some(theirs), &[])
                .into_iter()
                .map(|(n, _)| n)
                .collect()
        };
        let second = || single("[Group] Moon Garden S02E03", 3, 0.5);
        let both = series(5, "Moon Garden", &[(None, 1), (Some(2), 1)]);
        assert_eq!(
            of(&both, vec![second(), single("Moon Garden - 04", 4, 0.5)]),
            [4]
        );
        let pack = batch(
            "Moon Garden S01+S02",
            &[
                ("Moon Garden/Season 1/05.mkv", 5),
                ("Moon Garden/Season 2/06.mkv", 6),
                ("Moon Garden S00E07.mkv", 7),
            ],
        );
        assert_eq!(of(&both, vec![pack]), [5]);
        // Numbered by season, or plainly the first by its AniList entry, before the folder
        // has any of the second.
        let first = || series(5, "Moon Garden", &[(None, 1)]);
        let numbered = wire::Series {
            tvmaze_id: Some(1),
            ..first()
        };
        assert!(of(&numbered, vec![second()]).is_empty());
        let by_tmdb = wire::Series {
            seasoned: true,
            ..first()
        };
        assert!(of(&by_tmdb, vec![second()]).is_empty());
        // One long run, which its releases cut into the listings' seasons.
        let long = series(5, "Moon Garden", &[(None, 1088), (Some(21), 1089)]);
        let next = single("[Group] Moon Garden S21E1100", 1100, 0.5);
        assert_eq!(of(&long, vec![next]), [1100]);
        let cut_in_two = wire::Series {
            anilist_id: Some(1),
            total_episodes: Some(24),
            ..series(5, "Moon Garden", &[(Some(1), 12), (Some(2), 13)])
        };
        let next = single("[Group] Moon Garden S02E14", 14, 0.5);
        assert_eq!(of(&cut_in_two, vec![next]), [14]);
        // The listings' first season may be a short one.
        let mut short_first: Vec<_> = (1..=8).map(|n| (None, n)).collect();
        short_first.push((Some(2), 9));
        let short_first = wire::Series {
            anilist_id: Some(1),
            total_episodes: Some(300),
            ..series(5, "Moon Garden", &short_first)
        };
        let next = single("[Group] Moon Garden S02E12", 12, 0.5);
        assert_eq!(of(&short_first, vec![next]), [12]);
        // One episode kept in two releases does not make its season another show's.
        let twice = [(None, 1088), (None, 1089), (Some(21), 1089)];
        let next = single("[Group] Moon Garden S21E1100", 1100, 0.5);
        assert_eq!(of(&series(5, "Moon Garden", &twice), vec![next]), [1100]);
        let twice = wire::Series {
            title: "Moon Garden: The Final Season".into(),
            ..series(5, "", &[(None, 1), (Some(4), 1)])
        };
        let next = single("[Group] Moon Garden S04E03", 3, 0.5);
        assert_eq!(of(&twice, vec![next]), [3]);
        // A folder that is only a season follows the listings, as a code does.
        let pack = batch("Moon Garden", &[("Moon Garden/Season 2/14.mkv", 14)]);
        assert_eq!(of(&cut_in_two, vec![pack]), [14]);
        let entry = wire::Series {
            anilist_id: Some(1),
            total_episodes: Some(12),
            ..first()
        };
        assert!(of(&entry, vec![second()]).is_empty());
        // A sequel's own folder: its files say no season, and its releases may.
        let sequel = wire::Series {
            title: "Moon Garden 2nd Season".into(),
            ..entry
        };
        assert_eq!(of(&sequel, vec![second()]), [3]);
        // Also once a file there says the season its own name states.
        let mixed = wire::Series {
            episodes: series(5, "", &[(None, 1), (Some(2), 2)]).episodes,
            ..sequel
        };
        assert_eq!(of(&mixed, vec![second()]), [3]);
        // Beside files of its own season a stated first is the show before it.
        let first_of_two = || single("[Group] Moon Garden S01E05", 5, 0.5);
        assert!(of(&mixed, vec![first_of_two()]).is_empty());
        let alone = wire::Series {
            episodes: series(5, "", &[(Some(2), 2)]).episodes,
            ..mixed.clone()
        };
        assert!(of(&alone, vec![first_of_two()]).is_empty());
        // A name that gives no number leaves it open which one the listings call it.
        let last = |season| wire::Series {
            title: "Moon Garden: The Final Season".into(),
            ..series(5, "", &[(season, 1), (Some(4), 2)])
        };
        let fourth = || single("[Group] Moon Garden S04E03", 3, 0.5);
        assert_eq!(of(&last(None), vec![fourth()]), [3]);
        assert!(of(&last(Some(1)), vec![fourth()]).is_empty());
        let extra = || single("[Group] Moon Garden S00E02", 2, 0.5);
        let ova = wire::Series {
            format: Some("OVA".into()),
            ..first()
        };
        assert_eq!(of(&ova, vec![extra()]), [2]);
        assert!(of(&first(), vec![extra()]).is_empty());
        assert_eq!(
            of(&series(5, "Moon Garden", &[(Some(2), 1)]), vec![second()]),
            [3]
        );
    }

    #[test]
    fn a_season_the_host_is_only_getting_is_told_apart_by_its_episodes() {
        let library = wire::Snapshot::default();
        let nothing = Asked::new(None, Vec::new(), None, None, false);
        let of = |theirs: &wire::Series, coming: Vec<Torrent>| -> (Vec<u32>, Vec<u32>) {
            let now = now(coming
                .into_iter()
                .map(|t| Torrent {
                    series_id: Some(5),
                    ..t
                })
                .collect());
            let filling = filling(&now, &library, Some(theirs), &nothing, &[]);
            let seasons = Seasons::asked(&nothing.seasons, Some(theirs), &filling);
            let coming = downloading_of(&filling, &library, Some(theirs), &nothing);
            (
                episodes_of(theirs, &seasons),
                coming.into_iter().map(|e| e.number).collect(),
            )
        };
        let coming = |season: u32, numbers: std::ops::RangeInclusive<u32>| -> Vec<Torrent> {
            numbers
                .map(|n| single(&format!("Moon Garden S{season:02}E{n:02}"), n, 0.5))
                .collect()
        };
        let had = |season: u32, numbers: std::ops::RangeInclusive<u32>| {
            numbers.map(move |n| (Some(season), n)).collect::<Vec<_>>()
        };
        // The first season of a name with a number in it, before a file of the second lands.
        let first = wire::Series {
            anilist_id: Some(1),
            total_episodes: Some(12),
            ..series(5, "Moon Garden 100", &had(1, 1..=3))
        };
        assert_eq!(of(&first, coming(2, 5..=5)), (vec![1, 2, 3], vec![]));
        // One the listings cut in two, each episode a torrent of its own, whichever lands
        // first.
        let cut = |episodes: Vec<(Option<u32>, u32)>| wire::Series {
            anilist_id: Some(1),
            total_episodes: Some(24),
            ..series(5, "Moon Garden", &episodes)
        };
        let both = [coming(1, 4..=12), coming(2, 13..=15)].concat();
        let (_, on_the_way) = of(&cut(had(1, 1..=3)), both);
        assert_eq!(on_the_way, (4..=15).collect::<Vec<u32>>());
        let landed = [had(1, 1..=12), had(2, 14..=14)].concat();
        let (has, on_the_way) = of(&cut(landed), coming(2, 13..=13));
        assert_eq!(has, (1..=12).chain([14]).collect::<Vec<u32>>());
        assert_eq!(on_the_way, [13]);
        // So too beside files that state no season.
        let loose = (1..=12).map(|n| (None, n)).collect::<Vec<_>>();
        assert_eq!(of(&cut(loose), coming(2, 13..=13)).1, [13]);
        // A long show's second season that starts over, its first episode gone.
        let long = |episodes: Vec<(Option<u32>, u32)>| wire::Series {
            total_episodes: Some(148),
            ..cut(episodes)
        };
        let over = long([had(1, 1..=5), had(2, 2..=21)].concat());
        assert_eq!(of(&over, vec![]).0, (1..=5).collect::<Vec<u32>>());
        let twice = long([had(1, 1..=100), had(2, 90..=100)].concat());
        assert_eq!(of(&twice, coming(2, 101..=101)).1, [101]);
        // Matched on AniList here, the show keeps its own count though the host's match
        // numbers it within seasons.
        let by_season = wire::Series {
            tvmaze_id: Some(9),
            total_episodes: Some(12),
            ..series(5, "Moon Garden", &had(1, 1..=12))
        };
        let names = vec!["Moon Garden".to_string()];
        let ours = Asked::new(Some(1), names, Some(24), None, false);
        let told = |ours: &Asked| {
            let seasons = Seasons::asked(&ours.seasons, Some(&by_season), &[]);
            (seasons.show.total, seasons.seasoned)
        };
        assert_eq!(told(&ours), (24, false));
        assert_eq!(told(&nothing), (12, true));
        let coming_there = now(coming(2, 13..=13)
            .into_iter()
            .map(|t| Torrent {
                series_id: Some(5),
                ..t
            })
            .collect());
        assert_eq!(
            told_of(&coming_there, &library, Some(&by_season), &[], &ours),
            [(13, 0.5)]
        );
        // A numeral is part of the name of a show numbered within seasons.
        let numeral = |episodes: Vec<(Option<u32>, u32)>| wire::Series {
            tvmaze_id: Some(1),
            ..series(5, "Moon Garden II", &episodes)
        };
        let both = numeral([had(1, 1..=3), had(2, 1..=6)].concat());
        assert_eq!(of(&both, coming(2, 7..=7)), (vec![1, 2, 3], vec![]));
        let first = numeral(had(1, 1..=3));
        assert!(of(&first, coming(2, 5..=5)).1.is_empty());
        assert_eq!(of(&first, coming(1, 4..=4)).1, [4]);
        // A sequel cut in two, beside another season that counts from one.
        let sequel = |episodes: Vec<(Option<u32>, u32)>| wire::Series {
            title: "Moon Garden 2nd Season".into(),
            ..cut(episodes)
        };
        let halves = sequel([had(1, 1..=2), had(2, 1..=12), had(3, 13..=20)].concat());
        let (has, on_the_way) = of(&halves, coming(3, 21..=22));
        assert_eq!(has, (1..=20).collect::<Vec<u32>>());
        assert_eq!(on_the_way, [21, 22]);
        assert_eq!(of(&sequel(had(2, 1..=12)), coming(3, 13..=14)).1, [13, 14]);
        let next = sequel([had(2, 1..=12), had(3, 1..=4)].concat());
        let (has, on_the_way) = of(&next, coming(3, 5..=5));
        assert_eq!(has, (1..=12).collect::<Vec<u32>>());
        assert!(on_the_way.is_empty());
    }

    #[test]
    fn a_later_season_is_told_apart_before_the_host_has_an_episode() {
        let now = now(vec![
            single("[Group] Moon Garden S02E03", 3, 0.5),
            single("[Group] Moon Garden - 04", 4, 0.5),
        ]);
        let library = wire::Snapshot::default();
        let first = asked(&["Moon Garden"], Some(1));
        assert_eq!(
            told_of(&now, &library, None, &["Moon Garden"], &first),
            [(4, 0.5)]
        );
        // Its second season is asked for by a name that says so, in a folder of that name.
        let second = asked(&["Moon Garden 2nd Season"], Some(2));
        let both = [(3, 0.5), (4, 0.5)];
        assert_eq!(
            told_of(&now, &library, None, &["Moon Garden"], &second),
            both
        );
        // One numbered within seasons has no AniList id to go by, and a special says so.
        let of = |format, seasoned| {
            Asked::new(None, vec!["Moon Garden".into()], Some(12), format, seasoned)
        };
        let told_as = |asked: &Asked| told_of(&now, &library, None, &["Moon Garden"], asked);
        assert_eq!(told_as(&of(None, true)), [(4, 0.5)]);
        assert_eq!(told_as(&of(None, false)), both);
        assert!(!of(Some("OVA"), false).seasons.is_another(0));
        // Of a format not known, or one the listings keep there at times, season 0 is left
        // out only beside another.
        let extra = single("[Group] Moon Garden S00E02", 2, 0.5);
        let alone = self::now(vec![extra.clone()]);
        let beside = self::now(vec![extra, single("[Group] Moon Garden S01E04", 4, 0.5)]);
        let told = |now, asked: &Asked| told_of(now, &library, None, &["Moon Garden"], asked);
        for format in [None, Some("ONA")] {
            assert_eq!(told(&alone, &of(format, false)), [(2, 0.5)]);
            assert_eq!(told(&beside, &of(format, false)), [(4, 0.5)]);
        }
        assert!(told(&alone, &of(Some("TV"), false)).is_empty());
        assert!(of(Some("TV"), false).seasons.is_another(0));
        // The host has an episode of it and no match: this device's still tells them apart.
        let mut there = now.clone();
        for t in &mut there.torrents {
            t.series_id = Some(5);
        }
        let unmatched = series(5, "Moon Garden", &[(None, 1)]);
        assert_eq!(
            told_of(&there, &library, Some(&unmatched), &[], &first),
            [(4, 0.5)]
        );
        // A folder the host has made, with nothing in it yet.
        let mut linked = now.clone();
        for t in &mut linked.torrents {
            t.series_id = Some(5);
        }
        let empty = series(5, "Moon Garden", &[]);
        assert_eq!(
            told_of(&linked, &library, Some(&empty), &["Moon Garden"], &first),
            [(4, 0.5)]
        );
    }

    #[test]
    fn what_a_host_told_stands_a_moment_while_it_cannot_say() {
        let told = Instant::now();
        let mut there = libraries::TorrentsThere {
            ask: 1,
            now: Some(Arc::new(now(Vec::new()))),
            at: Some(told),
            heard: Some(told),
        };
        assert!(!there.is_silent(told + Duration::from_secs(5)));
        assert!(there.is_silent(told + Duration::from_secs(600)));
        there.cannot_say(told + Duration::from_secs(5));
        assert!(there.now.is_some());
        there.cannot_say(told + Duration::from_secs(600));
        assert!(there.now.is_none());
        // It answers, though it cannot say.
        assert!(!there.is_silent(told + Duration::from_secs(605)));
    }

    #[test]
    fn a_landed_batch_nothing_is_known_of_is_not_taken_for_scanned() {
        let mut library = library("nA", "desk", true);
        library.snapshot.series = vec![series(5, "Moon Garden", &[(None, 1)])];
        // Under a folder whose own name reads as a season, which is no part of the show.
        let shows: Vec<ShowLink> = vec![
            serde_json::from_value(serde_json::json!({
                "series_id": 5, "kind": "Show", "title": "Moon Garden",
                "path": "/mnt/s3/Moon Garden", "poster": null, "status": null,
                "episodes_on_disk": 1, "total_episodes": null, "total_is_estimate": false,
                "next_airing": null, "complete": false, "missing": [],
            }))
            .unwrap(),
        ];
        let scanned = |t: Torrent| {
            let t = Torrent {
                series_id: Some(5),
                ..t
            };
            is_scanned(&t, &shows, &library)
        };
        assert!(!scanned(Torrent {
            batch: true,
            ..torrent("Moon Garden [Batch]", 1.0)
        }));
        assert!(!scanned(single("Moon Garden - 02", 2, 1.0)));
        assert!(scanned(single("Moon Garden - 01", 1, 1.0)));
        // A season in words is none to the library, which reads the file's name the same way.
        assert!(scanned(single("Moon Garden 2nd Season - 01.mkv", 1, 1.0)));
        // Of another season, or of a series it did not have then.
        assert!(!scanned(single("Moon Garden S02E01", 1, 1.0)));
        // Only a folder states the season, in the torrent or where it was saved.
        let in_folder = |season| {
            let name = format!("Moon Garden/Season {season}/01.mkv");
            batch("Moon Garden", &[(name.as_str(), 1)])
        };
        assert!(scanned(in_folder(1)));
        assert!(!scanned(in_folder(2)));
        let in_words = batch("Moon Garden", &[("Moon Garden/2nd Season/02.mkv", 2)]);
        assert!(!scanned(in_words.clone()));
        let saved_in = |folder: &str| Torrent {
            save_path: folder.into(),
            ..single("Moon Garden - 01", 1, 1.0)
        };
        assert!(scanned(saved_in("/mnt/s3/Moon Garden")));
        assert!(scanned(saved_in("/mnt/s3/Moon Garden/Season 1")));
        assert!(!scanned(saved_in("/mnt/s3/Moon Garden/Season 2/")));
        assert!(!scanned(saved_in("D:\\Anime\\Moon Garden\\Season 2")));
        let own_folder = Torrent {
            save_path: "/mnt/s3".into(),
            ..batch("Moon Garden", &[("Moon Garden/01.mkv", 1)])
        };
        assert!(scanned(own_folder));
        let elsewhere = Torrent {
            series_id: Some(6),
            ..single("Moon Garden S00E01", 1, 1.0)
        };
        assert!(!is_scanned(&elsewhere, &[], &library));
        // Beside another folder the library takes a season in words as well.
        let filed = Torrent {
            series_id: Some(5),
            ..in_words
        };
        let mut second = library.clone();
        second.snapshot.series = vec![series(5, "Moon Garden", &[(Some(2), 2)])];
        assert!(is_scanned(&filed, &[], &second));
        // Nothing to look for in it: a film, or extras.
        assert!(scanned(torrent("Moon Garden", 1.0)));
        let mut extras = batch("Moon Garden Extras", &[("Moon Garden NCOP.mkv", 1)]);
        extras.files[0].episode = None;
        assert!(scanned(extras));
    }

    #[test]
    fn a_link_only_this_device_can_follow_is_told() {
        for near in [
            "http://localhost:9117/dl/x",
            "http://127.0.0.1:9696/1/download",
            "http://192.0.2.1:80/x",
        ] {
            assert_eq!(is_near(near), !near.contains("192.0.2"), "{near}");
        }
        assert!(!is_near("https://example.com/x.torrent"));
        assert!(!is_near("magnet:?xt=urn:btih:00"));
    }

    #[test]
    fn a_torrent_file_goes_as_its_magnet() {
        let torrent = b"d8:announce22:http://example.com/ann4:infod6:lengthi1e4:name1:aee";
        let link = magnet_of(torrent, "Moon Garden - 01").unwrap();
        assert!(magnet::hash(&link).is_some());
        assert_eq!(magnet::name(&link).as_deref(), Some("Moon Garden - 01"));
        assert!(
            link.contains("&tr=http%3A%2F%2Fexample.com%2Fann"),
            "{link}"
        );
        assert_eq!(magnet_of(b"<html>", "x"), None);
    }

    #[test]
    fn a_hosts_own_trouble_is_said_as_the_hosts() {
        let code = |service: &str, code: &str| match from_host(
            CoreError::service(service, code, "why"),
            "desk",
        ) {
            CoreError::Service {
                service,
                code,
                message,
            } => (service, code, message),
            e => panic!("{e:?}"),
        };
        // Only a host that did not answer is away: its torrent client being down is not.
        assert_eq!(code("host", "unreachable").1, "away");
        for there in ["unreachable", "not_running", "unauthorized"] {
            let (service, code, message) = code("qBittorrent", there);
            assert_eq!((&*service, &*code), ("host", "failed-there"));
            assert!(message.contains("desk"), "{message}");
        }
        // What the host said in whole sentences stays as it said it.
        assert_eq!(code("host", "conflict").2, "why");
    }
}
