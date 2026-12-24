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

use crate::cards::{self, CubeFacts};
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

/// The cards [`same_series`] could answer yes for, found by id and by folded title in
/// place of a walk over every card for every host series: a library on three computers
/// is thousands of each. The first card that truly is the series wins, as a walk in card
/// order would find it.
/// Up to this many cards are walked rather than indexed.
const FEW: usize = 8;

#[derive(Default)]
struct Finder {
    anilist: HashMap<u64, Vec<usize>>,
    mal: HashMap<u64, Vec<usize>>,
    tvmaze: HashMap<u64, Vec<usize>>,
    titles: HashMap<String, Vec<usize>>,
}

impl Finder {
    fn over(cards: &[SeriesCard], from: usize) -> Finder {
        let mut finder = Finder::default();
        for (i, card) in cards.iter().enumerate().skip(from) {
            finder.add(i, card);
        }
        finder
    }

    fn add(&mut self, i: usize, card: &SeriesCard) {
        if let Some(m) = card.match_info.as_ref() {
            for (by, id) in [
                (&mut self.anilist, m.anilist_id),
                (&mut self.mal, m.mal_id),
                (&mut self.tvmaze, m.tvmaze_id),
            ] {
                if let Some(id) = id {
                    by.entry(id).or_default().push(i);
                }
            }
        }
        let titles = [
            Some(&card.title),
            card.titles.romaji.as_ref(),
            card.titles.english.as_ref(),
            Some(&card.titles.folder),
        ];
        for t in titles.into_iter().flatten().map(|t| fold(t)) {
            if t.is_empty() {
                continue;
            }
            let at = self.titles.entry(t).or_default();
            if at.last() != Some(&i) {
                at.push(i);
            }
        }
    }

    /// The first card, in card order, that `keep` lets through and [`same_series`] says
    /// is `s`.
    fn first(
        &self,
        cards: &[SeriesCard],
        s: &wire::Series,
        keep: impl Fn(&SeriesCard) -> bool,
    ) -> Option<usize> {
        let mut near: Vec<usize> = Vec::new();
        for (by, id) in [
            (&self.anilist, s.anilist_id),
            (&self.mal, s.mal_id),
            (&self.tvmaze, s.tvmaze_id),
        ] {
            if let Some(found) = id.and_then(|id| by.get(&id)) {
                near.extend(found);
            }
        }
        for t in [
            Some(&s.title),
            s.titles.romaji.as_ref(),
            s.titles.english.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(found) = self.titles.get(&fold(t)) {
                near.extend(found);
            }
        }
        near.sort_unstable();
        near.dedup();
        near.into_iter()
            .find(|i| keep(&cards[*i]) && same_series(&cards[*i], s))
    }
}

/// An episode's place in its series: its season, the first when it names none, and its
/// number.
fn slot(season: Option<u32>, number: f64) -> (u32, u64) {
    (season.unwrap_or(1), number.to_bits())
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
    }
}

/// Lays the host libraries over the local cards: each card says where its episodes
/// live, and a series only a host holds becomes a card of its own. With no host library
/// the cards stay as they are.
pub fn overlay_cards(cards: &mut Vec<SeriesCard>, hosts: &[HostLibrary], now: SystemTime) {
    HostLayer::over(cards, hosts, now).lay(cards);
}

/// What the host libraries add to a set of cards, worked out once: the host places each
/// card gains, and a card for each series only hosts hold. Worked out over a set of cards,
/// it is laid over those same cards ([`HostLayer::lay`]) for the cost of a clone, so a
/// read that keeps its load (`library::reads`) keeps this beside it and does not make a
/// thousand host cards again each time.
#[derive(Clone, Debug, Default)]
pub struct HostLayer {
    /// Any host library at all: with none the cards are left as they are.
    hosts: bool,
    /// The host places, by the card's place in the cards worked out over.
    places: Vec<(usize, Place)>,
    /// A card for each series only hosts hold.
    cards: Vec<SeriesCard>,
}

impl HostLayer {
    pub fn over(cards: &[SeriesCard], hosts: &[HostLibrary], now: SystemTime) -> HostLayer {
        let mut layer = HostLayer {
            hosts: !hosts.is_empty(),
            ..HostLayer::default()
        };
        if hosts.is_empty() {
            return layer;
        }
        let finder = Finder::over(cards, 0);
        let mut placed: HashSet<(usize, &str)> = HashSet::new();
        let mut alone = Vec::new();
        for (i, host) in hosts.iter().enumerate() {
            for s in &host.snapshot.series {
                if !holds(s) {
                    continue;
                }
                // A missing local series reads under no tab, so the host's copy stands on its own.
                match finder.first(cards, s, |c| !c.missing) {
                    Some(at) => {
                        if placed.insert((at, host.id.as_str())) {
                            layer.places.push((at, host.place(count_of(s))));
                        }
                    }
                    None => alone.push((i, s)),
                }
            }
        }
        // A show two hosts hold and this device does not is one card, the first host's,
        // with a place for each. Only the host cards made here are looked through.
        let mut finder = Finder::default();
        for (host, s) in alone {
            let host = &hosts[host];
            if let Some(i) = finder.first(&layer.cards, s, |_| true) {
                let card = &mut layer.cards[i];
                if !card.places.iter().any(|p| p.id == host.id) {
                    card.places.push(host.place(count_of(s)));
                }
                continue;
            }
            if let Some(card) = host_card(host, s, now) {
                finder.add(layer.cards.len(), &card);
                layer.cards.push(card);
            }
        }
        layer
    }

    /// Lays this over the cards it was worked out over, or over the same cards with
    /// only what is downloading changed.
    pub fn lay(&self, cards: &mut Vec<SeriesCard>) {
        if !self.hosts {
            return;
        }
        // Every card here is here, its folder empty or not: a host's place beside it is
        // "also there", never "only there".
        for card in cards.iter_mut() {
            card.places = vec![here(card.distinct_episodes)];
        }
        for (at, place) in &self.places {
            if let Some(card) = cards.get_mut(*at) {
                card.places.push(place.clone());
            }
        }
        cards.extend(self.cards.iter().cloned());
    }
}

/// How many episodes a host's series counts: the different ones it lists, or what it
/// says is on its disk, whichever is more.
fn count_of(s: &wire::Series) -> u32 {
    distinct(&s.episodes).max(s.episodes_on_disk.min(u64::from(u32::MAX)) as u32)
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
    // A series page lays them over its one card: a walk beats building an index
    let finder = (cards.len() > FEW).then(|| Finder::over(cards, 0));
    for (i, host) in hosts.iter().enumerate() {
        for s in &host.snapshot.series {
            if !holds(s) {
                continue;
            }
            // A missing local series reads under no tab, so the host's copy stands on its own.
            let keep = |c: &SeriesCard| !c.missing;
            let found = match &finder {
                Some(finder) => finder.first(cards, s, keep),
                None => cards.iter().position(|c| keep(c) && same_series(c, s)),
            };
            match found {
                Some(at) => {
                    let card = &mut cards[at];
                    if !card
                        .places
                        .iter()
                        .any(|p| p.holder == Holder::Host && p.id == host.id)
                    {
                        card.places.push(host.place(count_of(s)));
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

/// Lays the host libraries over one local series' page: each episode says where it
/// lives, and an episode only a host holds joins the rows in its place, out of the
/// aired episodes with no file.
pub fn overlay_detail(detail: &mut SeriesDetail, hosts: &[HostLibrary]) {
    if hosts.is_empty() {
        return;
    }
    overlay_places(std::slice::from_mut(&mut detail.card), hosts);
    for e in &mut detail.episodes {
        e.places = vec![here(1)];
    }
    for (host, s) in host_series(&detail.card, hosts) {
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
            // The local record knows what is watched as well as the host does.
            let n = e.number;
            row.watched |= detail
                .card
                .watched
                .is_some_and(|w| n >= 1.0 && n <= f64::from(w));
            if row.watched {
                row.cube = "w".to_string();
            }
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
    next_across(detail);
}

/// What plays next once a host's rows are in: the first unwatched row that plays after
/// the last one watched, when that is a host's row ahead of what this device's own read
/// picked. Episode 1 watched here and 2 on the host plays 2, not 1 again.
fn next_across(detail: &mut SeriesDetail) {
    let rows = &detail.episodes;
    let after = rows.iter().rposition(|e| e.watched).map_or(0, |i| i + 1);
    let Some(at) = (after..rows.len()).find(|&i| !rows[i].watched && rows[i].file != 0) else {
        return;
    };
    if split(rows[at].file).is_none() {
        return;
    }
    let local = detail
        .next_up
        .and_then(|f| rows.iter().position(|e| e.file == f));
    if local.is_some_and(|l| l < at) {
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
    Some(SeriesDetail {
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
    })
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

    /// The index finds what a walk over every card finds: ids first, titles only where
    /// no id is shared, two ids that differ never, and the first such card in order.
    #[test]
    fn the_finder_finds_what_a_walk_would() {
        let mut film = local(7, "Some Film", None, 1);
        film.film = true;
        let mut missing = local(8, "Gone", Some(40), 0);
        missing.missing = true;
        let mut on_mal = wire_series(9, "Mal Show", None, &[]);
        on_mal.mal_id = Some(77);
        let h = host(0, "x", vec![on_mal]);
        let mut mal_only = host_card(&h, &h.snapshot.series[0], SystemTime::UNIX_EPOCH).unwrap();
        mal_only.id = 9;
        mal_only.places.clear();
        let cards = vec![
            local(1, "Same", Some(5), 1),
            local(2, "Same", Some(6), 1),
            local(3, "Some Show!", None, 1),
            local(4, "some show", None, 1),
            local(5, "Other", Some(5), 1),
            film,
            missing,
            local(10, "Gone", Some(40), 1),
            mal_only,
        ];
        let mut asked: Vec<wire::Series> = vec![
            wire_series(1, "Same", Some(5), &[]),
            wire_series(2, "Same", Some(6), &[]),
            wire_series(3, "Same", Some(7), &[]),
            wire_series(4, "Same", None, &[]),
            wire_series(5, "SOME show", None, &[]),
            wire_series(6, "Some Film", None, &[]),
            wire_series(7, "Gone", Some(40), &[]),
            wire_series(8, "Nothing like it", None, &[]),
            wire_series(9, "", None, &[]),
        ];
        let mut movie = wire_series(10, "Some Film", None, &[]);
        movie.kind = wire::Kind::Movie;
        asked.push(movie);
        let mut by_mal = wire_series(11, "Renamed", None, &[]);
        by_mal.mal_id = Some(77);
        asked.push(by_mal);
        let finder = Finder::over(&cards, 0);
        for s in &asked {
            for keep in [|_: &SeriesCard| true, |c: &SeriesCard| !c.missing] {
                let walked = cards.iter().position(|c| keep(c) && same_series(c, s));
                assert_eq!(finder.first(&cards, s, keep), walked, "{}", s.title);
            }
        }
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
            code: "EP 2".into(),
            title: None,
            air_date: None,
            cube: "g".into(),
            still: None,
            synopsis: None,
        }];
        detail.next_up = None;
        overlay_detail(&mut detail, &hosts);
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
        overlay_detail(&mut detail, &hosts);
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
        overlay_detail(&mut detail, &hosts);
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
