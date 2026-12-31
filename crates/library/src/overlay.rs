//! Host libraries laid over this device's own (#1778). Another Anibeam's tailnet host
//! serves its library as a snapshot; the host team reads it and hands it here, and every
//! read of the cards and of a series page lays it over the local library: a series both
//! hold is one card, an episode both hold is one row, and each says where it lives
//! ([`Place`]). What only a host holds is a card or a row of its own, with ids in a range
//! the local tables never reach ([`remote`]), so a call that names one is known to be for
//! the host.
//!
//! Nothing here touches the tables: the scanner, the watcher and the `files` table stay
//! this device's own, and with no host library read the cards are what they always were,
//! no places on them.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::SystemTime;

use anibeam_contract::*;
use anibeam_foundation::time;
use anibeam_host_api as wire;

use crate::cards::{self, CubeFacts, Tracked};
use crate::labels;

/// The first id of the remote range. Local ids are SQLite row ids, far below it, and the
/// whole range stays under 2^53, so a shell that holds ids as doubles (QML) keeps them.
pub const REMOTE: u64 = 1 << 52;
/// Bits for the host's own id inside the range.
const ID_BITS: u32 = 40;
const ID_MASK: u64 = (1 << ID_BITS) - 1;
/// How many hosts the range has room for.
pub const HOSTS_MAX: u16 = 1 << 12;

/// The local id for the thing a host calls `id`, read from the host this core numbered
/// `host`. None for an id too big for the range.
pub fn remote(host: u16, id: u64) -> Option<u64> {
    (host < HOSTS_MAX && id <= ID_MASK).then(|| REMOTE | (u64::from(host) << ID_BITS) | id)
}

/// The host and its own id behind a local id from [`remote`]; None for a local id.
pub fn split(id: u64) -> Option<(u16, u64)> {
    if !(REMOTE..REMOTE << 1).contains(&id) {
        return None;
    }
    Some((((id - REMOTE) >> ID_BITS) as u16, id & ID_MASK))
}

/// One host's library as last read.
#[derive(Clone, Debug, Default)]
pub struct HostLibrary {
    /// This core's number for the host, the one in [`remote`] ids. Kept for as long as the
    /// core runs, so an id a shell holds goes on naming the same host.
    pub index: u16,
    /// The host's stable id: its node id on the tailnet, which no hello can change. The
    /// address, for a host read by its address in development.
    pub id: String,
    /// Whether it is one of the owner's own devices, by whose the tailnet says it is. Only
    /// such a host is sent anything (#1779).
    pub own: bool,
    /// The host's name, from its hello: for showing, never for finding it.
    pub name: String,
    pub snapshot: wire::Snapshot,
    /// The local copy of each series' poster, by the host's series id.
    pub posters: HashMap<u64, String>,
    /// What its hello said it serves (`wire::FEATURE_*`): whether it takes downloads
    /// and episodes from this device (#1779).
    pub features: Vec<String>,
}

impl HostLibrary {
    fn place(&self, episodes: u32) -> Place {
        Place {
            holder: Holder::Host,
            id: self.id.clone(),
            device: self.name.clone(),
            episodes,
            edits: self.own && self.features.iter().any(|f| f == wire::FEATURE_EDITS),
            tracks: self.own && self.features.iter().any(|f| f == wire::FEATURE_TRACKERS),
        }
    }

    /// The host's series behind a remote series id.
    pub fn series(&self, id: u64) -> Option<&wire::Series> {
        self.snapshot.series.iter().find(|s| s.id == id)
    }
}

/// The local id of a host's episode file, or 0 when the host names none (a host older
/// than streaming): such a row shows where it lives and cannot play.
fn file_id(host: &HostLibrary, file: Option<u64>) -> u64 {
    file.and_then(|f| remote(host.index, f)).unwrap_or(0)
}

fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a host's series is this card's: the same AniList, MyAnimeList or TVmaze id,
/// whichever both name first; and when neither names one both know, the same kind and
/// title. Two ids that differ are two shows, whatever the titles say.
pub fn same_series(card: &SeriesCard, s: &wire::Series) -> bool {
    let m = card.match_info.as_ref();
    let pairs = [
        (m.and_then(|m| m.anilist_id), s.anilist_id),
        (m.and_then(|m| m.mal_id), s.mal_id),
        (m.and_then(|m| m.tvmaze_id), s.tvmaze_id),
    ];
    if let Some((a, b)) = pairs.iter().find_map(|p| match p {
        (Some(a), Some(b)) => Some((a, b)),
        _ => None,
    }) {
        return a == b;
    }
    if card.film != (s.kind == wire::Kind::Movie) {
        return false;
    }
    let theirs: HashSet<String> = [
        Some(&s.title),
        s.titles.romaji.as_ref(),
        s.titles.english.as_ref(),
    ]
    .into_iter()
    .flatten()
    .map(|t| fold(t))
    .filter(|t| !t.is_empty())
    .collect();
    [
        Some(&card.title),
        card.titles.romaji.as_ref(),
        card.titles.english.as_ref(),
        Some(&card.titles.folder),
    ]
    .into_iter()
    .flatten()
    .any(|t| theirs.contains(&fold(t)))
}

/// An episode's place in its series: its season, the first when it names none, and its
/// number.
fn slot(season: Option<u32>, number: f64) -> (u32, u64) {
    (season.unwrap_or(1), number.to_bits())
}

/// Whether the host's tick stands on its own: finished there, or from an older host one that
/// its tracker's progress does not explain. A tick the progress explains is worked out again
/// here, since the host saw only its own seasons (#2155).
fn finished_there(s: &wire::Series, e: &wire::Episode) -> bool {
    let film = s.kind == wire::Kind::Movie;
    let explained = |p: u32| {
        if film {
            p >= 1
        } else {
            e.number <= f64::from(p)
        }
    };
    e.finished || (e.watched && !s.progress.is_some_and(explained))
}

fn distinct(episodes: &[wire::Episode]) -> u32 {
    episodes
        .iter()
        .map(|e| slot(e.season, e.number))
        .collect::<HashSet<_>>()
        .len() as u32
}

fn here(episodes: u64) -> Place {
    Place {
        holder: Holder::Here,
        id: String::new(),
        device: String::new(),
        episodes: episodes.min(u64::from(u32::MAX)) as u32,
        edits: true,
        tracks: true,
    }
}

/// Lays the host libraries over the local cards: each card says where its episodes
/// live, and a series only a host holds becomes a card of its own. With no host library
/// the cards stay as they are.
pub fn overlay_cards(cards: &mut Vec<SeriesCard>, hosts: &[HostLibrary], now: SystemTime) {
    if hosts.is_empty() {
        return;
    }
    let alone = overlay_places(cards, hosts);
    // A show two hosts hold and this device does not is one card, the first host's,
    // with a place for each.
    let first = cards.len();
    for (host, s) in alone {
        let host = &hosts[host];
        if let Some(card) = cards[first..].iter_mut().find(|c| same_series(c, s)) {
            if !card.places.iter().any(|p| p.id == host.id) {
                let count =
                    distinct(&s.episodes).max(s.episodes_on_disk.min(u64::from(u32::MAX)) as u32);
                card.places.push(host.place(count));
            }
            continue;
        }
        if let Some(card) = host_card(host, s, now) {
            cards.push(card);
        }
    }
}

/// Lays the host libraries over cards already made, places only: for a card a scan just
/// changed, which goes out on the bus without the read that adds the host's own cards.
/// Hands back the host series no card here is, by the host's place in `hosts`.
pub fn overlay_places<'a>(
    cards: &mut [SeriesCard],
    hosts: &'a [HostLibrary],
) -> Vec<(usize, &'a wire::Series)> {
    let mut alone = Vec::new();
    if hosts.is_empty() {
        return alone;
    }
    // Every card here is here, its folder empty or not: a host's place beside it is
    // "also there", never "only there".
    for card in cards.iter_mut() {
        card.places = vec![here(card.distinct_episodes)];
    }
    for (i, host) in hosts.iter().enumerate() {
        for s in &host.snapshot.series {
            if !holds(s) {
                continue;
            }
            let count =
                distinct(&s.episodes).max(s.episodes_on_disk.min(u64::from(u32::MAX)) as u32);
            // A missing local series reads under no tab, so the host's copy stands on its own.
            match cards.iter_mut().find(|c| !c.missing && same_series(c, s)) {
                Some(card) => {
                    if !card
                        .places
                        .iter()
                        .any(|p| p.holder == Holder::Host && p.id == host.id)
                    {
                        card.places.push(host.place(count));
                    }
                    // Watched on the host since it was here: Continue goes by the newer.
                    if let Some(at) = s.last_watched_at.map(time::from_secs)
                        && card.last_viewed_at.is_none_or(|here| at > here)
                    {
                        card.last_viewed_at = Some(at);
                    }
                }
                None => alone.push((i, s)),
            }
        }
    }
    alone
}

/// A card for a series only a host holds, or None when its id is out of the range.
pub fn host_card(host: &HostLibrary, s: &wire::Series, now: SystemTime) -> Option<SeriesCard> {
    let id = remote(host.index, s.id)?;
    let film = s.kind == wire::Kind::Movie || s.format.as_deref() == Some("MOVIE");
    let status: Option<AiringStatus> = s
        .status
        .as_deref()
        .and_then(|w| serde_json::from_value(serde_json::Value::String(w.to_string())).ok());
    let on_disk: BTreeSet<u32> = s
        .episodes
        .iter()
        .filter(|e| e.number >= 1.0 && e.number.fract() == 0.0)
        .map(|e| e.number as u32)
        .collect();
    let last_disk = on_disk.iter().next_back().copied().unwrap_or(0);
    let now_secs = time::to_secs(now);
    let next = s.next_airing.as_ref().filter(|a| a.at >= now_secs);
    let next_scheduled = next.map(|a| a.episode);
    let latest_aired = s
        .upcoming
        .iter()
        .filter(|a| a.at < now_secs)
        .map(|a| a.episode)
        .max()
        .unwrap_or(0)
        .max(next_scheduled.map_or(0, |n| n.saturating_sub(1)));
    let (total, estimate) = cards::total_with_estimate(s.total_episodes, latest_aired, s.progress);
    let count = distinct(&s.episodes).max(s.episodes_on_disk.min(u64::from(u32::MAX)) as u32);
    let last = s.episodes.iter().max_by(|a, b| {
        slot(a.season, a.number)
            .0
            .cmp(&slot(b.season, b.number).0)
            .then(a.number.total_cmp(&b.number))
    });
    let anilist = s.anilist_id;
    let provider = if anilist.is_some() {
        Some(Provider::Anilist)
    } else if s.mal_id.is_some() {
        Some(Provider::Mal)
    } else if s.tvmaze_id.is_some() {
        Some(Provider::Tvmaze)
    } else {
        None
    };
    let mut card = SeriesCard {
        id,
        kind: if s.kind == wire::Kind::Movie {
            SeriesKind::Movie
        } else {
            SeriesKind::Show
        },
        path: String::new(),
        title: s.title.clone(),
        titles: Titles {
            romaji: s.titles.romaji.clone(),
            english: s.titles.english.clone(),
            native: s.titles.native.clone(),
            folder: s.title.clone(),
        },
        poster: host.posters.get(&s.id).cloned(),
        format: s.format.clone(),
        film,
        status,
        genres: s.genres.clone(),
        hidden: false,
        missing: false,
        match_info: provider.map(|provider| MatchInfo {
            provider,
            anilist_id: s.anilist_id,
            mal_id: s.mal_id,
            tmdb_id: None,
            tmdb_kind: None,
            tvmaze_id: s.tvmaze_id,
            confirmed: true,
        }),
        episodes_on_disk: s.episodes_on_disk,
        extras_on_disk: 0,
        total_episodes: total,
        total_is_estimate: estimate,
        episodes_set: None,
        episodes_set_applied: false,
        count_season: None,
        bytes_on_disk: 0,
        watched_bytes: 0,
        // Each episode once, however many releases of it the host has
        watched_on_disk: s
            .episodes
            .iter()
            .filter(|e| e.watched)
            .map(|e| slot(e.season, e.number))
            .collect::<HashSet<_>>()
            .len() as u64,
        finished_watched: false,
        code: if film {
            Some("Movie".to_string())
        } else {
            last.map(|e| labels::episode_code(e.season, e.number))
        },
        watched: s.progress,
        watched_state: cards::watched_state(s.progress, s.total_episodes, latest_aired, last_disk),
        strip: cards::strip(
            s.progress,
            s.total_episodes,
            latest_aired,
            next_scheduled,
            last_disk,
            status,
        ),
        cubes: if film {
            String::new()
        } else {
            cards::cubes(&CubeFacts {
                total: s.total_episodes,
                latest_aired,
                next_scheduled,
                status,
                tracked: s.progress,
                on_disk: &on_disk,
                watched_here: &BTreeSet::new(),
            })
        },
        episodes_here: Vec::new(),
        distinct_episodes: u64::from(count),
        community_score: s.score,
        my_score: s.my_score,
        list_status: None,
        next_airing: next.map(|a| Airing {
            episode: a.episode,
            at: time::from_secs(a.at),
            season: a.season,
            predicted: false,
            through: None,
        }),
        week_airings: Vec::new(),
        last_viewed_at: s.last_watched_at.map(time::from_secs),
        rewatching: false,
        previous_season_finished_at: None,
        latest_activity_at: time::from_secs(s.latest_activity_at),
        added_at: time::from_secs(s.added_at),
        downloaded_at: None,
        downloading: Vec::new(),
        franchise: None,
        year: s.year,
        season: s.season.clone(),
        imdb_id: None,
        imdb_score: None,
        imdb_votes: None,
        mal_score: None,
        places: vec![host.place(count)],
    };
    card.film = cards::is_film(&card) || film;
    Some(card)
}

/// One of a host's episodes as a row of a series page.
fn host_episode(host: &HostLibrary, e: &wire::Episode) -> Episode {
    Episode {
        file: file_id(host, e.file),
        number: e.number,
        season: e.season,
        code: e.code.clone(),
        title: e.title.clone(),
        air_date: e.aired_at.map(time::from_secs),
        path: String::new(),
        sidecars: Vec::new(),
        resume: e
            .resume
            .map(|[position, duration]| ResumePoint { position, duration }),
        stopped_short: false,
        watched: e.watched,
        next_up: false,
        downloading: None,
        cube: if e.watched { "w" } else { "d" }.to_string(),
        fixed: false,
        versions: e
            .versions
            .iter()
            .filter_map(|v| {
                Some(EpisodeVersion {
                    file: remote(host.index, v.file)?,
                    label: v.label.clone(),
                })
            })
            .collect(),
        still: None,
        frame: None,
        synopsis: None,
        size: 0,
        torrent: None,
        places: vec![host.place(1)],
    }
}

/// Whether a host's series holds anything: a followed show with no folder there is
/// listed in its snapshot and holds nothing.
pub fn holds(s: &wire::Series) -> bool {
    !s.episodes.is_empty() || s.episodes_on_disk > 0
}

/// The host's series this card is, from each host that holds it.
fn host_series<'a>(
    card: &SeriesCard,
    hosts: &'a [HostLibrary],
) -> Vec<(&'a HostLibrary, &'a wire::Series)> {
    hosts
        .iter()
        .filter_map(|h| {
            h.snapshot
                .series
                .iter()
                .find(|s| holds(s) && same_series(card, s))
                .map(|s| (h, s))
        })
        .collect()
}

/// The season and number of every episode of this card's series that a host holds, on
/// whichever: what [`cards::on_every_device`] lays beside this device's own. The season is None
/// where the file there names none.
pub fn held_elsewhere(card: &SeriesCard, hosts: &[HostLibrary]) -> Vec<(Option<u32>, f64)> {
    let theirs = host_series(card, hosts);
    theirs
        .iter()
        .flat_map(|(_, s)| &s.episodes)
        .map(|e| (e.season, e.number))
        .collect()
}

/// Lays the host libraries over one local series' page: each episode says where it
/// lives, and an episode only a host holds joins the rows in its place, out of the
/// aired episodes with no file. `finished` is this device's files that were played to the end
/// here.
pub fn overlay_detail(detail: &mut SeriesDetail, hosts: &[HostLibrary], finished: &HashSet<u64>) {
    if hosts.is_empty() {
        return;
    }
    overlay_places(std::slice::from_mut(&mut detail.card), hosts);
    for e in &mut detail.episodes {
        e.places = vec![here(1)];
    }
    let card = &detail.card;
    let theirs = host_series(card, hosts);
    // The seasons the tracker counts are read over every device's episodes, so the ticks are
    // the same whichever host is read first (#2155), and the ones a mark is judged by (#2165)
    let ours = detail.episodes.iter().chain(&detail.unmatched_files);
    let ours = ours.map(|e| (e.season.unwrap_or(1), e.number)).collect();
    let host_rows = theirs.iter().flat_map(|(_, s)| &s.episodes);
    let all = cards::on_every_device(ours, held_elsewhere(card, hosts));
    let mut tracked = Tracked {
        progress: card.watched,
        film: card.kind == SeriesKind::Movie,
        total: card.total_episodes.filter(|_| !card.total_is_estimate),
        seasons: cards::counted_seasons(all.iter().copied(), card.format.as_deref()),
    };
    let first = tracked.seasons.first().copied();
    // The rows with no file go by the same seasons, where the match has a list entry
    if cards::has_entry(card) {
        for a in &mut detail.absent {
            let listed = a.listed_in.or(a.season);
            let counts_in = cards::counts_in(&tracked.seasons, listed);
            (a.season, a.listed_in) = (counts_in.or(listed), counts_in.and(listed));
        }
    }
    // Rows there with no season are drawn as season 1's, and a mark on them goes to the entry
    if host_rows.clone().any(|e| e.season.is_none()) {
        tracked.seasons.insert(1);
    }
    // The seasons a rewatch under way goes over, read the same way: of the entry's own, and one
    // kept on this device of all but the specials. A finish in any other stands (#2165).
    let again = card.list_status == Some(ListStatus::Repeating);
    let numbered = detail.episodes.iter().map(|e| (e.season, e.number));
    let mut numbered = numbered.chain(host_rows.clone().map(|e| (e.season, e.number)));
    let beside = numbered.any(|(s, n)| n > 0.0 && s != Some(0));
    let apart = |season: u32| match card.watched {
        _ if !again => false,
        Some(_) => !tracked.seasons.contains(&season),
        None => season == 0 && beside,
    };
    let outside: BTreeSet<u32> = (detail.episodes.iter().map(|e| e.season))
        .chain(host_rows.map(|e| e.season))
        .map(|s| s.unwrap_or(1))
        .filter(|s| apart(*s))
        .collect();
    if card.watched.is_some() {
        // Only the entry's first season starts a rewatch of it
        let rows = &detail.episodes;
        detail.asks_rewatch.retain(|f| {
            let row = rows.iter().find(|e| e.file == *f);
            row.is_none_or(|e| Some(e.season.unwrap_or(1)) == first)
        });
    }
    let mut unticked = false;
    for e in &mut detail.episodes {
        if !e.watched && outside.contains(&e.season.unwrap_or(1)) && finished.contains(&e.file) {
            e.watched = true;
            e.cube = "l".to_string();
            unticked = true;
        }
        // A host holds the season before this one, so the tracker's progress is not for it
        if e.cube == "w" && !tracked.covers(e.season.unwrap_or(1), e.number) {
            e.watched = finished.contains(&e.file);
            e.cube = if e.watched { "l" } else { "d" }.to_string();
            unticked |= !e.watched;
        }
    }
    let progress = tracked.progress;
    for (host, s) in theirs {
        // A host may know a newer count than this device, or the only one. It is for the
        // episodes that host holds: another's may be older than either.
        tracked.progress = progress.max(s.progress);
        let mut seen: HashSet<(u32, u64)> = HashSet::new();
        for e in &s.episodes {
            let key = slot(e.season, e.number);
            if !seen.insert(key) {
                continue;
            }
            let mut mine = detail
                .episodes
                .iter_mut()
                .filter(|l| slot(l.season, l.number) == key)
                .peekable();
            if mine.peek().is_some() {
                for l in mine {
                    // Another host's row, which this one says is watched
                    let own = l.places.iter().any(|p| p.holder == Holder::Here);
                    if !own && (finished_there(s, e) || tracked.covers(key.0, e.number)) {
                        l.watched = true;
                        l.cube = "w".to_string();
                    }
                    if !l
                        .places
                        .iter()
                        .any(|p| p.holder == Holder::Host && p.id == host.id)
                    {
                        l.places.push(host.place(1));
                    }
                }
                continue;
            }
            let mut row = host_episode(host, e);
            row.watched = finished_there(s, e) || tracked.covers(key.0, e.number);
            row.cube = if row.watched { "w" } else { "d" }.to_string();
            detail
                .absent
                .retain(|a| slot(a.season, f64::from(a.number)) != key);
            detail.episodes.push(row);
        }
    }
    detail.episodes.sort_by(|a, b| {
        slot(a.season, a.number)
            .0
            .cmp(&slot(b.season, b.number).0)
            .then(a.number.total_cmp(&b.number))
    });
    next_across(detail, unticked, &outside);
    detail.on_entry = cards::seasons_on_entry(detail, &all);
}

/// What plays next once a host's rows are in: the first unwatched row that plays after
/// the last one watched, when that is a host's row ahead of what this device's own read
/// picked. Episode 1 watched here and 2 on the host plays 2, not 1 again. With `unticked`
/// this device's own pick was made from ticks that are gone, so its own row may be next too.
/// What was watched in the seasons `outside` a rewatch is no place in it.
fn next_across(detail: &mut SeriesDetail, unticked: bool, outside: &BTreeSet<u32>) {
    let rows = &detail.episodes;
    let got_to = |e: &Episode| e.watched && !outside.contains(&e.season.unwrap_or(1));
    let after = rows.iter().rposition(got_to).map_or(0, |i| i + 1);
    // A pick made again skips a file still being written, as the first one did
    let plays = |e: &Episode| e.file != 0 && !(unticked && e.downloading.is_some());
    let Some(at) = (after..rows.len()).find(|&i| !rows[i].watched && plays(&rows[i])) else {
        // Nothing left to play, and the pick was of a season the rewatch does not go over
        for e in detail.episodes.iter_mut().filter(|e| e.next_up) {
            if e.watched && outside.contains(&e.season.unwrap_or(1)) {
                e.next_up = false;
                detail.next_up = None;
            }
        }
        return;
    };
    if split(rows[at].file).is_none() && !unticked {
        return;
    }
    let local = detail
        .next_up
        .and_then(|f| rows.iter().position(|e| e.file == f));
    if local.is_some_and(|l| l < at && !rows[l].watched) {
        return;
    }
    detail.next_up = Some(rows[at].file);
    for (i, e) in detail.episodes.iter_mut().enumerate() {
        e.next_up = i == at;
    }
}

/// The page of a series only a host holds, for its remote id. None when no host library
/// read holds it.
pub fn host_detail(id: u64, hosts: &[HostLibrary], now: SystemTime) -> Option<SeriesDetail> {
    let (index, sid) = split(id)?;
    let host = hosts.iter().find(|h| h.index == index)?;
    let s = host.series(sid)?;
    let card = host_card(host, s, now)?;
    let mut episodes: Vec<Episode> = s.episodes.iter().map(|e| host_episode(host, e)).collect();
    // Two releases of one episode are one row, as on a local page: the first stands for
    // both and lists the other among its versions.
    let mut seen = HashSet::new();
    episodes.retain(|e| seen.insert(slot(e.season, e.number)));
    episodes.sort_by(|a, b| {
        slot(a.season, a.number)
            .0
            .cmp(&slot(b.season, b.number).0)
            .then(a.number.total_cmp(&b.number))
    });
    let next_up = episodes
        .iter()
        .find(|e| !e.watched && e.file != 0)
        .map(|e| e.file);
    let now_secs = time::to_secs(now);
    let upcoming = s
        .upcoming
        .iter()
        .filter(|a| a.at >= now_secs)
        .map(|a| UpcomingEpisode {
            number: a.episode,
            season: a.season,
            code: labels::episode_code(a.season, f64::from(a.episode)),
            title: None,
            at: time::from_secs(a.at),
            predicted: false,
            still: None,
            synopsis: None,
        })
        .collect();
    let held: Vec<(u32, f64)> = (s.episodes.iter())
        .map(|e| (e.season.unwrap_or(1), e.number))
        .collect();
    let mut detail = SeriesDetail {
        progress: ProgressLine {
            watched: card.watched,
            total: card.total_episodes,
            estimate: card.total_is_estimate,
            on_disk: card.episodes_on_disk,
        },
        banner: None,
        synopsis: String::new(),
        year: s.year,
        season: None,
        studio: None,
        episode_minutes: None,
        genres: Vec::new(),
        tags: Vec::new(),
        rewatch_count: None,
        rewatch_under_way: false,
        asks_rewatch: Vec::new(),
        notes: None,
        site_url: s
            .anilist_id
            .map(|id| format!("https://anilist.co/anime/{id}")),
        next_up,
        next_season: None,
        episodes,
        absent: Vec::new(),
        upcoming,
        schedule_notes: Vec::new(),
        extras: Vec::new(),
        unmatched_files: Vec::new(),
        on_entry: Vec::new(),
        characters: Vec::new(),
        recommendations: Vec::new(),
        has_graph: false,
        relations_known: true,
        suggested_fix: None,
        logo: None,
        artwork: Vec::new(),
        backdrop: None,
        logo_choice: None,
        card,
    };
    detail.on_entry = cards::seasons_on_entry(&detail, &held);
    Some(detail)
}

/// A host's own series page, read from it (#1979), in this core's ids: every series and
/// file id the host names becomes its [`remote`] id here, so a call made from the page
/// goes back to the host. What the host holds only because it reads yet another device
/// is left out. A picture on its disk is a file only that machine has: the poster is the
/// copy this core keeps, and the rest are what `copy` has of them (#2008), by the host's
/// path. None when the host no longer lists the series.
pub fn from_host_detail(
    mut detail: SeriesDetail,
    id: u64,
    hosts: &[HostLibrary],
    now: SystemTime,
    copy: &dyn Fn(&str) -> Option<String>,
) -> Option<SeriesDetail> {
    let picture = |p| picture(p, copy);
    let (index, sid) = split(id)?;
    let host = hosts.iter().find(|h| h.index == index)?;
    let thin = host_card(host, host.series(sid)?, now)?;
    let ours = |id: u64| remote(index, id);
    let file = |id: u64| ours(id).filter(|_| split(id).is_none());
    // An older host does not say which seasons are on the entry
    if detail.on_entry.is_empty() {
        let files = detail.episodes.iter().chain(&detail.unmatched_files);
        let held: Vec<_> = files.map(|e| (e.season.unwrap_or(1), e.number)).collect();
        detail.on_entry = cards::seasons_on_entry(&detail, &held);
    }
    // Listed in full, so a field added later is a decision here and not a leak.
    let SeriesDetail {
        mut card,
        banner,
        synopsis,
        year,
        season,
        studio,
        episode_minutes,
        genres,
        tags,
        rewatch_count,
        rewatch_under_way,
        asks_rewatch,
        notes,
        site_url,
        progress,
        next_up,
        next_season,
        episodes,
        absent,
        upcoming,
        schedule_notes,
        extras,
        unmatched_files,
        on_entry,
        characters,
        recommendations,
        has_graph,
        relations_known,
        suggested_fix,
        logo,
        artwork: _,
        backdrop,
        logo_choice,
    } = detail;
    card.id = thin.id;
    card.poster = thin.poster;
    card.places = thin.places;
    // The host's folders are not on this machine: no folder, and files by name alone.
    card.path = thin.path;
    let row = |mut e: Episode| -> Option<Episode> {
        e.file = file(e.file)?;
        e.versions = e
            .versions
            .into_iter()
            .filter_map(|mut v| {
                v.file = file(v.file)?;
                Some(v)
            })
            .collect();
        e.path = name(&e.path);
        e.sidecars = Vec::new();
        e.still = picture(e.still);
        e.frame = picture(e.frame);
        e.places = vec![host.place(1)];
        Some(e)
    };
    let extras = extras
        .into_iter()
        .filter_map(|mut x| {
            x.file = file(x.file)?;
            x.versions = x
                .versions
                .into_iter()
                .filter_map(|mut v| {
                    v.file = file(v.file)?;
                    Some(v)
                })
                .collect();
            x.path = name(&x.path);
            x.sidecars = Vec::new();
            Some(x)
        })
        .collect();
    let suggested_fix = suggested_fix.and_then(|mut f| {
        f.fixes = f
            .fixes
            .into_iter()
            .map(|mut x| {
                x.file = file(x.file)?;
                Some(x)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(f)
    });
    Some(SeriesDetail {
        card,
        banner: picture(banner),
        synopsis,
        year,
        season,
        studio,
        episode_minutes,
        genres,
        tags,
        rewatch_count,
        rewatch_under_way,
        asks_rewatch: asks_rewatch.into_iter().filter_map(file).collect(),
        notes,
        site_url,
        progress,
        next_up: next_up.and_then(file),
        next_season: next_season.and_then(file),
        episodes: episodes.into_iter().filter_map(row).collect(),
        absent: absent
            .into_iter()
            .map(|mut a| {
                a.still = picture(a.still);
                a
            })
            .collect(),
        upcoming: upcoming
            .into_iter()
            .map(|mut u| {
                u.still = picture(u.still);
                u
            })
            .collect(),
        schedule_notes,
        extras,
        unmatched_files: unmatched_files.into_iter().filter_map(row).collect(),
        on_entry,
        characters: characters
            .into_iter()
            .map(|mut p| {
                p.image = picture(p.image);
                p
            })
            .collect(),
        recommendations: recommendations
            .into_iter()
            .map(|mut r| {
                r.poster = picture(r.poster);
                r.owned = r.owned.and_then(file);
                r
            })
            .collect(),
        has_graph,
        relations_known,
        suggested_fix,
        logo: picture(logo),
        artwork: Vec::new(),
        backdrop: picture(backdrop),
        logo_choice,
    })
}

/// A file's name without the folders it is in, on either kind of system.
fn name(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// A picture a host names: as it is when it is on the web, else this device's copy of the
/// file on the host's disk.
pub fn picture(named: Option<String>, copy: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    named.and_then(|p| {
        if p.starts_with("https://") || p.starts_with("http://") {
            Some(p)
        } else {
            copy(&p)
        }
    })
}

/// A host's franchise graph for one of its series (#1979), in this core's ids, its pictures
/// as in [`from_host_detail`].
pub fn from_host_graph(
    mut layout: FranchiseLayout,
    index: u16,
    copy: &dyn Fn(&str) -> Option<String>,
) -> FranchiseLayout {
    for node in &mut layout.nodes {
        node.poster = picture(node.poster.take(), copy);
        node.banner = picture(node.banner.take(), copy);
        node.owned = node
            .owned
            .filter(|id| split(*id).is_none())
            .and_then(|id| remote(index, id));
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire_episode(number: f64, file: u64) -> wire::Episode {
        wire::Episode {
            key: format!("{number}"),
            file: Some(file),
            number,
            season: None,
            code: labels::episode_code(None, number),
            title: None,
            watched: false,
            finished: false,
            aired_at: None,
            versions: Vec::new(),
            resume: None,
        }
    }

    fn wire_series(id: u64, title: &str, anilist: Option<u64>, episodes: &[f64]) -> wire::Series {
        wire::Series {
            id,
            kind: wire::Kind::Show,
            title: title.to_string(),
            anilist_id: anilist,
            total_episodes: Some(12),
            episodes_on_disk: episodes.len() as u64,
            episodes: episodes
                .iter()
                .enumerate()
                .map(|(i, n)| wire_episode(*n, 100 + i as u64))
                .collect(),
            ..Default::default()
        }
    }

    fn host(index: u16, name: &str, series: Vec<wire::Series>) -> HostLibrary {
        HostLibrary {
            features: Vec::new(),
            index,
            id: name.to_string(),
            own: true,
            name: name.to_string(),
            snapshot: wire::Snapshot {
                series,
                ..Default::default()
            },
            posters: HashMap::new(),
        }
    }

    fn local(id: u64, title: &str, anilist: Option<u64>, on_disk: u64) -> SeriesCard {
        let h = host(0, "x", vec![wire_series(id, title, anilist, &[])]);
        let mut c = host_card(&h, &h.snapshot.series[0], SystemTime::UNIX_EPOCH).unwrap();
        c.id = id;
        c.places.clear();
        c.distinct_episodes = on_disk;
        c.episodes_on_disk = on_disk;
        c
    }

    #[test]
    fn a_remote_id_comes_back_apart_and_never_meets_a_local_one() {
        let id = remote(3, 77).unwrap();
        assert_eq!(split(id), Some((3, 77)));
        assert!(id < 1 << 53, "a double holds it");
        assert_eq!(split(77), None);
        assert_eq!(remote(HOSTS_MAX, 1), None);
        assert_eq!(remote(0, ID_MASK + 1), None);
        assert_eq!(
            split(remote(HOSTS_MAX - 1, ID_MASK).unwrap()),
            Some((HOSTS_MAX - 1, ID_MASK))
        );
    }

    #[test]
    fn with_no_host_the_cards_are_untouched() {
        let mut cards = vec![local(1, "Show", Some(5), 3)];
        let before = cards.clone();
        overlay_cards(&mut cards, &[], SystemTime::UNIX_EPOCH);
        assert_eq!(cards, before);
    }

    #[test]
    fn a_series_both_hold_is_one_card_with_two_places_and_the_rest_stand_apart() {
        let mut cards = vec![
            local(1, "Shared", Some(5), 3),
            local(2, "Mine", None, 2),
            local(3, "Followed, folder empty", Some(9), 0),
        ];
        let hosts = [host(
            1,
            "desk",
            vec![
                wire_series(10, "Shared on host", Some(5), &[1.0, 2.0, 3.0, 4.0]),
                wire_series(11, "Theirs", None, &[1.0]),
                wire_series(12, "Empty", None, &[]),
                wire_series(13, "Followed on host", Some(9), &[1.0, 2.0]),
            ],
        )];
        overlay_cards(&mut cards, &hosts, SystemTime::UNIX_EPOCH);
        assert_eq!(cards.len(), 4, "the empty series adds nothing");
        let holders = |c: &SeriesCard| {
            c.places
                .iter()
                .map(|p| (p.holder, p.episodes))
                .collect::<Vec<_>>()
        };
        assert_eq!(holders(&cards[0]), [(Holder::Here, 3), (Holder::Host, 4)]);
        assert_eq!(holders(&cards[1]), [(Holder::Here, 2)]);
        // A card here with nothing on disk yet is still here: the host's copy is "also".
        assert_eq!(holders(&cards[2]), [(Holder::Here, 0), (Holder::Host, 2)]);
        assert_eq!(cards[3].id, remote(1, 11).unwrap());
        assert_eq!(holders(&cards[3]), [(Holder::Host, 1)]);
        assert_eq!(cards[3].places[0].device, "desk");
    }

    #[test]
    fn two_ids_that_differ_are_two_shows_whatever_the_titles_say() {
        let card = local(1, "Same", Some(5), 1);
        assert!(!same_series(&card, &wire_series(2, "Same", Some(6), &[])));
        assert!(same_series(
            &card,
            &wire_series(2, "Other title", Some(5), &[])
        ));
        let bare = local(1, "Some Show!", None, 1);
        assert!(same_series(&bare, &wire_series(2, "some show", None, &[])));
        assert!(!same_series(
            &bare,
            &wire_series(2, "Some Show 2", None, &[])
        ));
    }

    #[test]
    fn a_page_gets_the_hosts_episodes_in_place_of_the_missing_ones() {
        let hosts = [host(
            1,
            "desk",
            vec![wire_series(10, "Show", Some(5), &[1.0, 2.0, 3.0])],
        )];
        let card = local(1, "Show", Some(5), 1);
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = card;
        let mine = Episode {
            file: 7,
            path: "/media/Show/01.mkv".into(),
            places: Vec::new(),
            ..detail.episodes[0].clone()
        };
        detail.episodes = vec![mine];
        detail.absent = vec![AbsentEpisode {
            number: 2,
            season: None,
            listed_in: None,
            code: "EP 2".into(),
            title: None,
            air_date: None,
            cube: "g".into(),
            still: None,
            synopsis: None,
        }];
        detail.next_up = None;
        overlay_detail(&mut detail, &hosts, &HashSet::new());
        let rows: Vec<(u64, Vec<Holder>)> = detail
            .episodes
            .iter()
            .map(|e| (e.file, e.places.iter().map(|p| p.holder).collect()))
            .collect();
        assert_eq!(
            rows,
            [
                (7, vec![Holder::Here, Holder::Host]),
                (remote(1, 101).unwrap(), vec![Holder::Host]),
                (remote(1, 102).unwrap(), vec![Holder::Host]),
            ]
        );
        assert!(detail.absent.is_empty(), "episode 2 is on the host now");
        // Nothing watched yet: this device's own episode 1 stays next.
        assert_eq!(detail.next_up, None);
    }

    #[test]
    fn a_row_with_no_file_is_the_entrys_season_whoever_holds_it() {
        // Season 2 here and season 1 on the host, on one entry: 11 is of season 1
        let mut theirs = wire_series(10, "Show", Some(5), &[1.0, 11.0]);
        theirs.episodes.iter_mut().for_each(|e| e.season = Some(1));
        let hosts = [host(1, "desk", vec![theirs])];
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = local(1, "Show", Some(5), 1);
        detail.episodes = vec![Episode {
            file: 7,
            season: Some(2),
            places: Vec::new(),
            ..detail.episodes[0].clone()
        }];
        let absent = |number| AbsentEpisode {
            number,
            season: Some(2),
            listed_in: None,
            code: format!("S02E{number}"),
            title: None,
            air_date: None,
            cube: "g".into(),
            still: None,
            synopsis: None,
        };
        detail.absent = vec![absent(11), absent(12)];
        overlay_detail(&mut detail, &hosts, &HashSet::new());
        let left: Vec<_> = detail.absent.iter().collect();
        assert_eq!(left.len(), 1, "the host holds S01E11");
        let (season, listed_in) = (left[0].season, left[0].listed_in);
        assert_eq!((left[0].number, season, listed_in), (12, Some(1), Some(2)));
    }

    /// This device's list is at the end of season 1. A host's rows of season 2 are not
    /// covered by it, nor is an episode 0 (#2155).
    #[test]
    fn progress_covers_the_first_season_of_a_hosts_rows() {
        let mut theirs = wire_series(10, "Show", Some(5), &[0.0, 1.0, 2.0, 1.0, 2.0]);
        for (e, season) in theirs.episodes.iter_mut().zip([1, 1, 1, 2, 2]) {
            e.season = Some(season);
        }
        theirs.episodes[4].watched = true;
        let hosts = [host(1, "desk", vec![theirs])];
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = local(1, "Show", Some(5), 0);
        detail.card.watched = Some(12);
        detail.episodes = Vec::new();
        overlay_detail(&mut detail, &hosts, &HashSet::new());
        let rows: Vec<_> = detail
            .episodes
            .iter()
            .map(|e| (e.season, e.number, e.watched))
            .collect();
        assert_eq!(
            rows,
            [
                (Some(1), 0.0, false),
                (Some(1), 1.0, true),
                (Some(1), 2.0, true),
                (Some(2), 1.0, false),
                // Watched on the host
                (Some(2), 2.0, true),
            ]
        );
    }

    /// This device and one host hold season 2 alone and ticked it by the tracker's progress.
    /// The other host holds both seasons, so the progress is season 1's whichever host is read
    /// first, and only what was finished here or on a host keeps its tick (#2155).
    #[test]
    fn the_order_the_hosts_are_read_in_does_not_move_the_ticks() {
        let held = |id, rows: &[(u32, f64)]| {
            let numbers: Vec<f64> = rows.iter().map(|(_, n)| *n).collect();
            let mut s = wire_series(id, "Show", Some(5), &numbers);
            for (e, (season, _)) in s.episodes.iter_mut().zip(rows) {
                e.season = Some(*season);
            }
            s
        };
        let mut later = held(10, &[(2, 1.0), (2, 2.0), (2, 3.0), (2, 4.0), (2, 5.0)]);
        later.progress = Some(12);
        later.episodes.iter_mut().for_each(|e| e.watched = true);
        later.episodes[2].finished = true;
        let later = host(1, "desk", vec![later]);
        let mut both = held(20, &[(1, 1.0), (1, 2.0), (2, 1.0), (2, 4.0), (2, 5.0)]);
        both.progress = Some(12);
        for at in [0, 1, 3] {
            both.episodes[at].watched = true;
        }
        both.episodes[3].finished = true;
        let both = host(2, "laptop", vec![both]);
        let page = |hosts: &[HostLibrary]| {
            let index = hosts.iter().find(|h| h.id == "desk").unwrap().index;
            let mut detail =
                host_detail(remote(index, 10).unwrap(), hosts, SystemTime::UNIX_EPOCH).unwrap();
            detail.card = local(1, "Show", Some(5), 2);
            detail.card.watched = Some(12);
            detail.episodes.truncate(2);
            for (e, file) in detail.episodes.iter_mut().zip([7, 8]) {
                (e.file, e.watched, e.cube) = (file, true, "w".into());
            }
            detail.next_up = None;
            overlay_detail(&mut detail, hosts, &HashSet::from([7]));
            let rows: Vec<_> = detail
                .episodes
                .iter()
                .map(|e| (e.season, e.number, e.watched, e.cube.clone()))
                .collect();
            let next = detail.episodes.iter().find(|e| e.next_up);
            (rows, next.map(|e| (e.season, e.number)))
        };
        let row = |season, n, watched, cube: &str| (Some(season), n, watched, cube.to_string());
        let want = (
            vec![
                row(1, 1.0, true, "w"),
                row(1, 2.0, true, "w"),
                row(2, 1.0, true, "l"),
                row(2, 2.0, false, "d"),
                row(2, 3.0, true, "w"),
                row(2, 4.0, true, "w"),
                row(2, 5.0, false, "d"),
            ],
            Some((Some(2), 5.0)),
        );
        assert_eq!(page(&[later.clone(), both.clone()]), want);
        assert_eq!(page(&[both, later]), want);
    }

    /// With no list on this device, a host's own progress ticks its rows, and a host older
    /// than `finished` keeps a tick its progress does not explain (#2155).
    #[test]
    fn a_hosts_progress_counts_where_this_device_has_none() {
        let mut theirs = wire_series(10, "Show", Some(5), &[1.0, 2.0, 3.0, 4.0]);
        theirs.progress = Some(2);
        for at in [0, 1, 3] {
            theirs.episodes[at].watched = true;
        }
        let hosts = [host(1, "desk", vec![theirs])];
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = local(1, "Show", Some(5), 0);
        detail.episodes = Vec::new();
        for (progress, want) in [
            (None, [true, true, false, true]),
            (Some(1), [true, true, false, true]),
            (Some(3), [true, true, true, true]),
        ] {
            let mut detail = detail.clone();
            detail.card.watched = progress;
            overlay_detail(&mut detail, &hosts, &HashSet::new());
            let ticks: Vec<bool> = detail.episodes.iter().map(|e| e.watched).collect();
            assert_eq!(ticks, want, "{progress:?}");
        }
    }

    /// A host's count is for the episodes it holds, and a host that names no files, one older
    /// than streaming, takes another's finish like any other (#2155). Neither goes by which
    /// host is read first.
    #[test]
    fn a_hosts_count_stays_with_the_episodes_it_holds() {
        let mut behind = wire_series(10, "Show", Some(5), &[2.0, 3.0, 4.0, 5.0]);
        behind.progress = Some(3);
        for e in &mut behind.episodes {
            e.file = None;
        }
        let mut stale = wire_series(20, "Show", Some(5), &[2.0, 4.0, 13.0]);
        stale.progress = Some(12);
        stale.episodes[2].finished = true;
        let mut finished = wire_series(30, "Show", Some(5), &[13.0]);
        finished.episodes[0].file = None;
        let hosts = [
            host(1, "desk", vec![behind]),
            host(2, "laptop", vec![stale]),
            host(3, "shelf", vec![finished]),
        ];
        let page = |order: [usize; 3]| {
            let hosts = order.map(|at| hosts[at].clone());
            let mut detail =
                host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
            detail.card = local(1, "Show", Some(5), 0);
            detail.card.watched = Some(3);
            detail.episodes = Vec::new();
            overlay_detail(&mut detail, &hosts, &HashSet::new());
            let rows = detail.episodes.iter().map(|e| (e.number, e.watched));
            rows.collect::<Vec<_>>()
        };
        let want = [
            (2.0, true),
            (3.0, true),
            (4.0, true),
            (5.0, false),
            (13.0, true),
        ];
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
            assert_eq!(page(order), want, "{order:?}");
        }
    }

    #[test]
    fn a_followed_record_with_nothing_on_the_host_hides_none_of_its_folder() {
        let hosts = [host(
            1,
            "desk",
            vec![
                wire_series(9, "Show", Some(5), &[]),
                wire_series(10, "Show", Some(5), &[1.0, 2.0]),
            ],
        )];
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = local(1, "Show", Some(5), 0);
        detail.episodes = Vec::new();
        detail.next_up = None;
        overlay_detail(&mut detail, &hosts, &HashSet::new());
        let files: Vec<u64> = detail.episodes.iter().map(|e| e.file).collect();
        assert_eq!(files, [remote(1, 100).unwrap(), remote(1, 101).unwrap()]);
    }

    #[test]
    fn with_episode_1_watched_here_the_hosts_episode_2_plays_next() {
        let hosts = [host(
            1,
            "desk",
            vec![wire_series(10, "Show", Some(5), &[1.0, 2.0, 3.0])],
        )];
        let mut detail =
            host_detail(remote(1, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        detail.card = local(1, "Show", Some(5), 1);
        detail.episodes = vec![Episode {
            file: 7,
            watched: true,
            places: Vec::new(),
            ..detail.episodes[0].clone()
        }];
        detail.next_up = None;
        overlay_detail(&mut detail, &hosts, &HashSet::new());
        let two = remote(1, 101).unwrap();
        assert_eq!(detail.next_up, Some(two));
        assert!(detail.episodes.iter().all(|e| e.next_up == (e.file == two)));
    }

    #[test]
    fn a_show_two_hosts_hold_and_this_device_does_not_is_one_card() {
        let mut cards = vec![local(1, "Mine", None, 2)];
        let hosts = [
            host(1, "desk", vec![wire_series(10, "Both", Some(8), &[1.0])]),
            host(
                2,
                "laptop",
                vec![wire_series(20, "Both", Some(8), &[1.0, 2.0])],
            ),
        ];
        overlay_cards(&mut cards, &hosts, SystemTime::UNIX_EPOCH);
        assert_eq!(cards.len(), 2);
        let both = &cards[1];
        assert_eq!(both.id, remote(1, 10).unwrap());
        let places: Vec<(&str, u32)> = both
            .places
            .iter()
            .map(|p| (p.device.as_str(), p.episodes))
            .collect();
        assert_eq!(places, [("desk", 1), ("laptop", 2)]);
    }

    #[test]
    fn two_hosts_of_one_name_are_two_places() {
        let show = || vec![wire_series(10, "Both", Some(8), &[1.0])];
        let hosts = [
            host(1, "desk", show()),
            HostLibrary {
                id: "other".into(),
                ..host(2, "desk", show())
            },
        ];
        let ids = |c: &SeriesCard| c.places.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        let mut cards = vec![local(1, "Both", Some(8), 1)];
        overlay_cards(&mut cards, &hosts, SystemTime::UNIX_EPOCH);
        assert_eq!(ids(&cards[0]), ["", "desk", "other"]);
        let mut cards = Vec::new();
        overlay_cards(&mut cards, &hosts, SystemTime::UNIX_EPOCH);
        assert_eq!(ids(&cards[0]), ["desk", "other"]);
    }

    #[test]
    fn a_series_only_the_host_holds_has_a_page_that_plays_from_there() {
        let hosts = [host(
            2,
            "desk",
            vec![wire_series(10, "Theirs", None, &[2.0, 1.0])],
        )];
        let detail = host_detail(remote(2, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(detail.episodes.len(), 2);
        assert_eq!(detail.episodes[0].number, 1.0, "in order");
        assert_eq!(detail.next_up, Some(remote(2, 101).unwrap()));
        assert_eq!(
            host_detail(remote(3, 10).unwrap(), &hosts, SystemTime::UNIX_EPOCH),
            None
        );
        assert_eq!(host_detail(10, &hosts, SystemTime::UNIX_EPOCH), None);
    }
}
