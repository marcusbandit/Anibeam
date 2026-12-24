//! The Show page: one series of the library, wherever its episodes are.
//!
//! The head crosses whole, the episode list in windows. A show of a thousand episodes is
//! one read of the core, kept here by series, and the page asks for the rows it is about to
//! draw: the head and the first window come in one answer, the rest as the list scrolls.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use anibeam_core::i18n::{Arg, tr};
use anibeam_core::{
    AiringStatus, Call, Core, CoreError, Episode, ExtraKind, FileFix, FileReading, Holder,
    ListStatus, MatchInfo, Place, Provider, Reply, SeriesDetail, SeriesKind, SuggestedFix, Tracker,
};
use serde::{Deserialize, Serialize};

use super::card::secs;

pub mod dates;

/// The rows a window holds: the first comes with the head, the rest as the list asks.
pub const WINDOW: usize = 40;

fn no(b: &bool) -> bool {
    !b
}

fn zero(n: &u64) -> bool {
    *n == 0
}

fn nought(n: &f32) -> bool {
    *n == 0.0
}

fn none_i(n: &i64) -> bool {
    *n == 0
}

#[derive(Debug, Deserialize)]
pub struct Ask {
    series: u64,
}

#[derive(Debug, Deserialize)]
pub struct RowsAsk {
    series: u64,
    from: usize,
    #[serde(default = "window")]
    count: usize,
}

fn window() -> usize {
    WINDOW
}

/// The page, without the episodes past the first window.
#[derive(Debug, Serialize)]
pub struct Show {
    id: u64,
    title: String,
    /// Its other names, the one shown left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    also: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backdrop: Option<String>,
    /// The show's logo, where the person has not asked for its name in text.
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    /// The show has a logo at all, shown or not: the choice between it and the title.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    logos: bool,
    /// Where the list's progress stands for the marks to move from, when every mark
    /// counts in the one season that progress counts; a mark further than one away
    /// says so, with a way back.
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<u32>,
    #[serde(skip_serializing_if = "no")]
    film: bool,
    /// The ledger line: format, season, studio, episodes, runtime, whether it airs.
    facts: Vec<String>,
    /// The community's scores and the rewatches.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scores: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    genres: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    synopsis: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<super::card::Next>,
    track: Track,
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<Play>,
    #[serde(skip_serializing_if = "String::is_empty")]
    cubes: String,
    /// The season heads to jump to, when there is more than one part.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    jumps: Vec<Jump>,
    /// Every row of the list, and the first window of them.
    count: usize,
    rows: Vec<Row>,
    /// What the rows are, so a window read for an older list is dropped.
    rev: u64,
    /// The row of the episode next up.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    people: Vec<Person>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recs: Vec<Pick>,
    /// Whether the franchise can be read (`family`).
    #[serde(skip_serializing_if = "no")]
    family: bool,
    /// A misreading of the files the core can see, in one sentence, its fixes, and what
    /// each file reads as now and after, for the person to look over before it applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    fix: Option<Fix>,
    #[serde(skip_serializing_if = "no")]
    matched: bool,
    /// The providers this build matches on, in the match sheet's order (`GetMatchProviders`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    providers: Vec<Provider>,
    /// The provider of the match there is, which the match sheet opens on.
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: Option<Provider>,
    /// "Matched on AniList and MyAnimeList".
    #[serde(skip_serializing_if = "String::is_empty")]
    matched_on: String,
    #[serde(skip_serializing_if = "no")]
    hidden: bool,
    /// The folder is gone, and Forget is what is left to do.
    #[serde(skip_serializing_if = "no")]
    missing: bool,
    /// The show lives on a computer, and its lists are that computer's.
    #[serde(skip_serializing_if = "no")]
    far: bool,
    /// Files of the show on this phone, for Delete.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    files: Vec<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anilist: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    site: Option<String>,
    /// What the person told the season, its count and a break in its dates, in a line.
    #[serde(skip_serializing_if = "Option::is_none")]
    count_line: Option<String>,
    /// The search a download of more episodes starts from.
    query: String,
}

/// The list entry, as the controls under the head show it.
#[derive(Debug, Serialize)]
pub struct Track {
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<ListStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<f64>,
    /// "3 of 12 watched, 5 on this phone".
    progress: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    watched: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<u32>,
    #[serde(skip_serializing_if = "no")]
    rewatching: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    notes: String,
    /// Where a status or score goes, said in a line.
    home: String,
    /// The connected trackers that carry it, by name, for a saved note.
    #[serde(skip_serializing_if = "String::is_empty")]
    sites: String,
}

/// The big button: what it plays and what it says.
#[derive(Debug, Serialize)]
pub struct Play {
    /// The file it plays, or nothing when it opens the next season instead.
    #[serde(skip_serializing_if = "zero")]
    file: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<u64>,
    label: String,
    /// How far into it, 0 to 1.
    #[serde(skip_serializing_if = "nought")]
    at: f32,
    /// Still downloading: the button waits.
    #[serde(skip_serializing_if = "no")]
    waits: bool,
}

#[derive(Debug, Serialize)]
pub struct Jump {
    label: String,
    row: usize,
}

/// One line of the episode list.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Row {
    /// `e` an episode with a file, `a` aired with none, `u` still to come, `x` an extra,
    /// `h` a head over a part of the list.
    k: char,
    #[serde(skip_serializing_if = "zero")]
    file: u64,
    /// The number or the extra's label: "12", "12.5", "OP1".
    #[serde(skip_serializing_if = "String::is_empty")]
    n: String,
    /// What a mark counts up to: the whole number and its season.
    #[serde(skip_serializing_if = "Option::is_none")]
    mark: Option<(u32, u32)>,
    title: String,
    /// When it aired or airs, Unix seconds.
    #[serde(skip_serializing_if = "none_i")]
    at: i64,
    /// A date guessed from the ones before it.
    #[serde(skip_serializing_if = "no")]
    guess: bool,
    /// Its cube's state code.
    #[serde(skip_serializing_if = "Option::is_none")]
    cube: Option<char>,
    #[serde(skip_serializing_if = "no")]
    seen: bool,
    /// How far a resume point is into it, 0 to 1.
    #[serde(skip_serializing_if = "nought")]
    resume: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    still: Option<String>,
    #[serde(skip_serializing_if = "no")]
    next: bool,
    /// The line under its title: next up, resume at, missing, downloading.
    #[serde(skip_serializing_if = "String::is_empty")]
    note: String,
    /// The note is a warning.
    #[serde(skip_serializing_if = "no")]
    warn: bool,
    /// Where it is, when that is news: "Also on Den", "On Den".
    #[serde(skip_serializing_if = "String::is_empty")]
    on: String,
    /// Only on a computer, not on this phone.
    #[serde(skip_serializing_if = "no")]
    far: bool,
    /// Releases kept of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    versions: Vec<Version>,
    /// What the episode is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<String>,
}

/// One release of an episode kept more than once.
#[derive(Clone, Debug, Serialize, PartialEq, Hash)]
pub struct Version {
    file: u64,
    label: String,
}

#[derive(Debug, Serialize)]
pub struct Person {
    name: String,
    role: String,
    /// The character's AniList id, for its page.
    #[serde(skip_serializing_if = "Option::is_none")]
    anilist: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    actor: Option<String>,
}

/// A show beside this one, a related or a recommended one, as a tile draws it.
#[derive(Debug, Serialize)]
pub struct Pick {
    pub anilist: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// The library series that has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owned: Option<u64>,
    /// "Sequel, TV, 2024".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<ListStatus>,
}

/// The franchise, the page's own left out, in the crawl's order.
#[derive(Debug, Serialize)]
pub struct Family {
    picks: Vec<Pick>,
    /// The crawl is still walking it.
    #[serde(skip_serializing_if = "no")]
    filling: bool,
}

#[derive(Debug, Serialize)]
pub struct Rows {
    rev: u64,
    rows: Vec<Row>,
}

/// The rows of the series read last, so a window costs no read of the core.
struct Held {
    series: u64,
    rev: u64,
    rows: Arc<Vec<Row>>,
}

static HELD: Mutex<Vec<Held>> = Mutex::new(Vec::new());

/// How many series' rows are kept: the page open, and the one under it.
const KEPT: usize = 2;

fn hold(series: u64, rev: u64, rows: Arc<Vec<Row>>) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.retain(|h| h.series != series);
    held.insert(0, Held { series, rev, rows });
    held.truncate(KEPT);
}

fn held(series: u64) -> Option<(u64, Arc<Vec<Row>>)> {
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.iter()
        .find(|h| h.series == series)
        .map(|h| (h.rev, h.rows.clone()))
}

fn detail(core: &Core, series: u64) -> Result<SeriesDetail, CoreError> {
    match core.call(Call::GetSeriesPage { series })? {
        Reply::SeriesDetail { detail } => Ok(*detail),
        _ => Err(CoreError::internal("GetSeriesPage answered something else")),
    }
}

fn trackers(core: &Core) -> (bool, bool) {
    match core.call(Call::GetTrackers) {
        Ok(Reply::Trackers { state }) => (state.anilist.connected, state.mal.connected),
        _ => (false, false),
    }
}

pub fn read(core: &Core, ask: Ask) -> Result<Show, CoreError> {
    let detail = detail(core, ask.series)?;
    // A computer's series: drawn now from what is kept, and its page asked for, which says
    // when it brings more (#1919)
    if anibeam_core::library::overlay::split(ask.series).is_some() {
        core.want_host_page(ask.series);
    }
    let (anilist, mal) = trackers(core);
    let logos = match core.call(Call::GetPreferences) {
        Ok(Reply::Preferences { preferences }) => preferences.series_logos,
        _ => true,
    };
    let mut show = shape(detail, anilist, mal, logos, now());
    stills(core, ask.series, &show.rows);
    show.providers = match core.call(Call::GetMatchProviders) {
        Ok(Reply::MatchProviders { providers }) => providers,
        _ => vec![Provider::Anilist, Provider::Tvmaze],
    };
    Ok(show)
}

/// A window of the list. The series' rows are read again when this side has none of it.
pub fn rows(core: &Core, ask: RowsAsk) -> Result<Rows, CoreError> {
    let (rev, rows) = match held(ask.series) {
        Some(held) => held,
        None => {
            let detail = detail(core, ask.series)?;
            let rows = Arc::new(list(&detail).rows);
            let rev = rev_of(&rows);
            hold(ask.series, rev, rows.clone());
            (rev, rows)
        }
    };
    let from = ask.from.min(rows.len());
    let to = from.saturating_add(ask.count.min(400)).min(rows.len());
    stills(core, ask.series, &rows[from..to]);
    Ok(Rows {
        rev,
        rows: rows[from..to].to_vec(),
    })
}

/// Asks the computer that holds a series for the stills of the rows a window shows, where
/// they are not here yet: only what is on screen crosses.
fn stills(core: &Core, series: u64, rows: &[Row]) {
    if anibeam_core::library::overlay::split(series).is_none() {
        return;
    }
    let files: Vec<u64> = rows
        .iter()
        .filter(|r| r.still.is_none() && r.file != 0)
        .map(|r| r.file)
        .collect();
    if !files.is_empty() {
        core.want_host_stills(series, &files);
    }
}

/// The franchise beside the show, for the Related shelf.
pub fn family(core: &Core, ask: Ask) -> Result<Family, CoreError> {
    let layout = match core.call(Call::GetFranchiseGraph { series: ask.series })? {
        Reply::Graph {
            layout: Some(layout),
        } => layout,
        Reply::Graph { layout: None } => {
            return Ok(Family {
                picks: Vec::new(),
                filling: true,
            });
        }
        _ => {
            return Err(CoreError::internal(
                "GetFranchiseGraph answered something else",
            ));
        }
    };
    let mut nodes: Vec<_> = layout.nodes.iter().filter(|n| !n.current).collect();
    nodes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let picks = nodes
        .into_iter()
        .map(|n| {
            let line: Vec<String> = [
                Some(relation_label(n.relation.as_deref())).filter(|s| !s.is_empty()),
                n.format.as_deref().map(|f| format_label(Some(f))),
                n.year.map(|y| y.to_string()),
            ]
            .into_iter()
            .flatten()
            .collect();
            Pick {
                anilist: n.anilist_id,
                title: n.title.clone(),
                poster: n.poster.clone(),
                owned: n.owned,
                line: line.join(", "),
                status: n.list_status,
            }
        })
        .collect();
    Ok(Family {
        picks,
        filling: !layout.complete,
    })
}

fn now() -> i64 {
    secs(std::time::SystemTime::now())
}

fn rev_of(rows: &[Row]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for r in rows {
        // Tuples hash up to twelve, so in two
        (r.k, r.file, &r.n, &r.title, r.at, r.cube, r.seen).hash(&mut h);
        (
            r.resume.to_bits(),
            &r.still,
            r.next,
            &r.note,
            &r.on,
            r.far,
            r.mark,
        )
            .hash(&mut h);
        (r.guess, r.warn, &r.about).hash(&mut h);
        for v in &r.versions {
            (v.file, &v.label).hash(&mut h);
        }
    }
    h.finish().max(1)
}

pub(crate) fn shape(detail: SeriesDetail, anilist: bool, mal: bool, logos: bool, now: i64) -> Show {
    let listed = list(&detail);
    let rows = Arc::new(listed.rows);
    let rev = rev_of(&rows);
    let card = &detail.card;
    hold(card.id, rev, rows.clone());
    let movie = card.kind == SeriesKind::Movie;
    let also = [
        &card.titles.english,
        &card.titles.romaji,
        &card.titles.native,
    ]
    .into_iter()
    .flatten()
    .filter(|t| t.as_str() != card.title && !t.is_empty())
    .fold(Vec::new(), |mut all: Vec<String>, t| {
        if !all.contains(t) {
            all.push(t.clone());
        }
        all
    });
    let facts = Facts {
        movie,
        film: card.film,
        format: card.format.as_deref(),
        season: card.season.as_deref(),
        year: detail.year,
        studio: detail.studio.as_deref(),
        minutes: detail.episode_minutes,
        total: card.total_episodes,
        estimate: card.total_is_estimate,
        status: card.status,
    }
    .words();
    let mut scores = Vec::new();
    if let Some(a) = card.community_score {
        scores.push(tr("series-average-score", &[("score", score(a).into())]));
    }
    if let Some(m) = card.mal_score {
        scores.push(tr("series-page-mal", &[("score", score(m).into())]));
    }
    if let Some(i) = card.imdb_score {
        scores.push(match card.imdb_votes {
            Some(v) => tr(
                "series-imdb-votes",
                &[("score", score(i).into()), ("votes", thousands(v).into())],
            ),
            None => tr("series-imdb", &[("score", score(i).into())]),
        });
    }
    if let Some(n) = detail.rewatch_count.filter(|n| *n > 0) {
        scores.push(tr("series-rewatched", &[("count", n.into())]));
    }
    let tags = detail
        .tags
        .iter()
        .filter(|t| !t.spoiler && !t.adult)
        .take(8)
        .map(|t| t.name.clone())
        .collect();
    let next = card
        .next_airing
        .as_ref()
        .filter(|a| secs(a.at) > now)
        .map(|a| super::card::Next {
            episode: a.episode,
            at: secs(a.at),
            guess: a.predicted,
        });
    let leads = leads(&detail.episodes);
    let here: Vec<&Episode> = leads.iter().copied().filter(|e| here(&e.places)).collect();
    // A computer's series counts what that computer holds, by its name. A card only
    // computers hold is the first one's, the one its rows and play come from, and that
    // computer's place comes first.
    let held = if here.is_empty() {
        card.places
            .iter()
            .find(|p| p.holder == Holder::Host)
            .map(|p| (p.device.clone(), u64::from(p.episodes)))
    } else {
        None
    };
    let track = track(&detail, anilist, mal, movie, here.len() as u64, held);
    let play = play(&detail, &leads, movie);
    let matched = card.match_info.is_some();
    // Every episode is a computer's: its lists, marks and files are that computer's
    let far = !card.places.is_empty() && !card.places.iter().any(|p| p.holder == Holder::Here);
    let anilist_id = card.match_info.as_ref().and_then(|m| m.anilist_id);
    let logo = detail
        .logo
        .clone()
        .filter(|_| detail.logo_choice.unwrap_or(logos));
    let files = detail
        .episodes
        .iter()
        .filter(|e| !e.path.is_empty())
        .map(|e| e.file)
        .chain(detail.extras.iter().map(|x| x.file))
        .chain(detail.unmatched_files.iter().map(|f| f.file))
        .collect();
    let first: Vec<Row> = rows.iter().take(WINDOW).cloned().collect();
    let seasons: std::collections::HashSet<u32> =
        rows.iter().filter_map(|r| r.mark).map(|m| m.1).collect();
    let before = track.watched.filter(|_| seasons.len() <= 1);
    Show {
        id: card.id,
        title: card.title.clone(),
        also,
        poster: card.poster.clone(),
        backdrop: detail.backdrop.clone().or_else(|| detail.banner.clone()),
        logos: detail.logo.is_some(),
        before,
        logo,
        film: card.film,
        facts,
        scores,
        // A computer from before the page sends the genres with the series alone
        genres: if detail.genres.is_empty() {
            card.genres.clone()
        } else {
            detail.genres.clone()
        },
        tags,
        synopsis: detail.synopsis.clone(),
        next,
        track,
        play,
        cubes: card.cubes.clone(),
        jumps: listed.jumps,
        count: rows.len(),
        rows: first,
        rev,
        at: listed.at,
        people: detail
            .characters
            .iter()
            .map(|p| Person {
                name: p.name.clone(),
                role: role_label(&p.role),
                anilist: p.anilist_id,
                image: p.image.clone(),
                actor: p.actor.clone(),
            })
            .collect(),
        recs: detail
            .recommendations
            .iter()
            .map(|r| Pick {
                anilist: r.anilist_id,
                title: r.title.clone(),
                poster: r.poster.clone(),
                owned: r.owned,
                line: String::new(),
                status: r.list_status,
            })
            .collect(),
        family: detail.has_graph,
        fix: detail.suggested_fix.as_ref().map(|f| fix_of(&detail, f)),
        matched,
        providers: Vec::new(),
        provider: card.match_info.as_ref().map(|m| m.provider),
        matched_on: card.match_info.as_ref().map(matched_on).unwrap_or_default(),
        hidden: card.hidden,
        missing: card.missing,
        far,
        files,
        anilist: anilist_id,
        site: detail.site_url.clone(),
        count_line: dates::told(&detail),
        // A matched show searches by its name, any other by its folder's, brackets left out
        query: if matched {
            card.titles
                .romaji
                .clone()
                .unwrap_or_else(|| card.title.clone())
        } else {
            Some(folder_title(&card.titles.folder))
                .filter(|q| !q.is_empty())
                .unwrap_or_else(|| card.title.clone())
        },
    }
}

/// A suggested fix as the review sheet shows it.
#[derive(Debug, Serialize)]
pub struct Fix {
    text: String,
    /// One line a file: its name, what it reads as now and what it will.
    lines: Vec<FixLine>,
    /// The fixes as the core gave them, for `FixFiles`.
    fixes: Vec<FileFix>,
}

#[derive(Debug, Serialize)]
pub struct FixLine {
    name: String,
    now: String,
    then: String,
}

fn fix_of(detail: &SeriesDetail, fix: &SuggestedFix) -> Fix {
    let name = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
    // A file the page cannot find is left off the list; its fix still applies
    let lines = fix
        .fixes
        .iter()
        .filter_map(|f| {
            let episode = detail
                .episodes
                .iter()
                .chain(&detail.unmatched_files)
                .find(|e| e.file == f.file);
            let extra = detail.extras.iter().find(|x| x.file == f.file);
            let (file, now) = match (episode, extra) {
                // An unmatched file reads as nothing yet
                (Some(e), _) if detail.unmatched_files.iter().any(|u| u.file == e.file) => {
                    (name(&e.path), String::new())
                }
                (Some(e), _) => (
                    name(&e.path),
                    reading(&FileReading::Episode {
                        number: e.number,
                        season: e.season,
                    }),
                ),
                (None, Some(x)) => (
                    name(&x.path),
                    reading(&FileReading::Extra {
                        kind: x.kind,
                        index: x.index,
                    }),
                ),
                (None, None) => return None,
            };
            Some(FixLine {
                name: file,
                now,
                then: f
                    .reading
                    .as_ref()
                    .map(reading)
                    .unwrap_or_else(|| tr("fix-read-by-name", &[])),
            })
        })
        .collect();
    Fix {
        text: fix.text.clone(),
        lines,
        fixes: fix.fixes.clone(),
    }
}

/// How a file reads, the desktop fix sheet's words: "Season 2 episode 5", "Opening 1".
fn reading(r: &FileReading) -> String {
    match r {
        FileReading::Episode { number: at, season } => {
            let n = number(*at);
            match season {
                Some(s) => tr(
                    "fix-reads-season-episode",
                    &[("season", (*s).into()), ("number", n.into())],
                ),
                None => tr("episode-number", &[("number", n.into())]),
            }
        }
        FileReading::Extra { kind, index } => {
            let kind = tr(
                match kind {
                    ExtraKind::Op => "fix-kind-opening",
                    ExtraKind::Ed => "fix-kind-ending",
                    ExtraKind::Pv => "fix-kind-preview",
                    ExtraKind::Sp => "fix-kind-special",
                    ExtraKind::Other => "fix-kind-other",
                },
                &[],
            );
            match index {
                Some(i) => tr(
                    "fix-reads-extra",
                    &[("kind", kind.into()), ("index", (*i).into())],
                ),
                None => kind,
            }
        }
    }
}

/// "Matched on AniList and MyAnimeList", the sites the match links.
fn matched_on(info: &MatchInfo) -> String {
    let mut sites = Vec::new();
    if info.anilist_id.is_some() {
        sites.push(tr("tracker-anilist", &[]));
    }
    if info.mal_id.is_some() {
        sites.push(tr("tracker-mal", &[]));
    }
    if info.tvmaze_id.is_some() {
        sites.push(tr("match-tvmaze", &[]));
    }
    if info.tmdb_id.is_some() {
        sites.push(tr("match-tmdb", &[]));
    }
    // "A, B and C": commas, and "and" before the last
    let Some(last) = sites.pop() else {
        return String::new();
    };
    let all = match sites.into_iter().reduce(|all, next| {
        tr(
            "common-join-comma",
            &[("a", all.into()), ("b", next.into())],
        )
    }) {
        Some(rest) => tr("common-join-and", &[("a", rest.into()), ("b", last.into())]),
        None => last,
    };
    tr("phone-match-matched-on", &[("sites", all.into())])
}

/// A folder's name as a search: brackets and what is in them gone, dots and underscores spaces.
fn folder_title(folder: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in folder.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.replace(['_', '.'], " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether any copy of it is on this phone. An episode that names no place is this
/// device's own, as a library with no host read has it.
fn here(places: &[Place]) -> bool {
    places.is_empty() || places.iter().any(|p| p.holder == Holder::Here)
}

/// Of two files of one episode, the one its row plays: the one next up, else one with a
/// resume point, else any whole one. A copy a torrent is still writing leads only when no
/// whole one is there. The phone's and the desktop's rule.
fn leads(episodes: &[Episode]) -> Vec<&Episode> {
    let key = |e: &Episode| match e.versions.first() {
        Some(v) if e.versions.len() > 1 => v.file,
        _ => e.file,
    };
    let mut index: HashMap<u64, usize> = HashMap::new();
    let mut groups: Vec<Vec<&Episode>> = Vec::new();
    for e in episodes {
        let i = *index.entry(key(e)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[i].push(e);
    }
    groups
        .into_iter()
        .map(|all| {
            let whole = |e: &&Episode| e.downloading.is_none();
            let pick = |f: fn(&&Episode) -> bool| all.iter().copied().find(|e| whole(e) && f(e));
            pick(|e| e.next_up)
                .or_else(|| pick(|e| e.resume.is_some()))
                .or_else(|| pick(|_| true))
                .unwrap_or(all[0])
        })
        .collect()
}

fn track(
    detail: &SeriesDetail,
    anilist: bool,
    mal: bool,
    movie: bool,
    here: u64,
    held: Option<(String, u64)>,
) -> Track {
    let card = &detail.card;
    let watched = detail.progress.watched;
    let progress = match (movie, detail.progress.total, watched, held) {
        (true, _, None, _) => tr("series-not-tracked", &[]),
        (false, _, None, Some((device, count))) => tr(
            "show-not-tracked-on-device",
            &[("count", count.into()), ("device", device.into())],
        ),
        (false, _, None, None) => tr("series-not-tracked-on-phone", &[("count", here.into())]),
        (true, _, Some(w), _) => tr(
            if w > 0 {
                "phone-watched"
            } else {
                "phone-not-watched"
            },
            &[],
        ),
        (false, Some(total), Some(w), Some((device, count))) if total > 0 => tr(
            "show-progress-on-device",
            &[
                ("watched", w.min(total).into()),
                ("total", total.into()),
                ("count", count.into()),
                ("device", device.into()),
            ],
        ),
        (false, Some(total), Some(w), None) if total > 0 => tr(
            "phone-progress",
            &[
                ("watched", w.min(total).into()),
                ("total", total.into()),
                ("count", here.into()),
            ],
        ),
        (_, _, _, Some((device, count))) => tr(
            "show-on-device",
            &[("count", count.into()), ("device", device.into())],
        ),
        _ => tr("phone-on-this-phone", &[("count", here.into())]),
    };
    Track {
        status: card.list_status,
        score: card.my_score,
        progress,
        watched,
        total: detail.progress.total,
        rewatching: detail.rewatch_under_way,
        notes: detail.notes.clone().unwrap_or_default(),
        home: list_home(detail, anilist, mal),
        sites: tracker_sites(detail, anilist, mal),
    }
}

/// Where a status or score of this show goes, in a line: the desktop's `listHome`.
fn list_home(detail: &SeriesDetail, anilist: bool, mal: bool) -> String {
    let ids = detail.card.match_info.as_ref();
    let al = ids.is_some_and(|m| m.anilist_id.is_some());
    let my = ids.is_some_and(|m| m.mal_id.is_some());
    tr(
        if (anilist && al) || (mal && my) {
            "show-home-each"
        } else if !al && !my {
            "show-home-no-tracker"
        } else if anilist || mal {
            "show-home-tracker-lacks"
        } else {
            "show-home-until-connected"
        },
        &[],
    )
}

fn tracker_sites(detail: &SeriesDetail, anilist: bool, mal: bool) -> String {
    let ids = detail.card.match_info.as_ref();
    let al = anilist && ids.is_some_and(|m| m.anilist_id.is_some());
    let my = mal && ids.is_some_and(|m| m.mal_id.is_some());
    match (al, my) {
        (true, true) => tr("show-sites-both", &[]),
        (true, false) => tr(tracker_word(Tracker::Anilist), &[]),
        (false, true) => tr(tracker_word(Tracker::Mal), &[]),
        (false, false) => String::new(),
    }
}

fn tracker_word(t: Tracker) -> &'static str {
    match t {
        Tracker::Anilist => "tracker-anilist",
        Tracker::Mal => "tracker-mal",
    }
}

/// What the big button plays, the desktop's rule: the episode next up; while the next one
/// is still downloading, nothing yet; once all is watched, the next season when the library
/// has it, else from the first again.
fn play(detail: &SeriesDetail, leads: &[&Episode], movie: bool) -> Option<Play> {
    let film = movie || detail.card.film;
    let whole = |e: &&&Episode| e.downloading.is_none() && e.file > 0;
    let next = leads
        .iter()
        .find(|e| Some(e.file) == detail.next_up || e.next_up)
        .filter(|e| e.downloading.is_none());
    let first = leads
        .iter()
        .filter(whole)
        .filter(|e| e.season != Some(0))
        .min_by(|a, b| {
            (a.season.unwrap_or(1), a.number)
                .partial_cmp(&(b.season.unwrap_or(1), b.number))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .or_else(|| leads.iter().find(whole));
    let seen = leads.iter().any(|e| e.watched);
    let caught_up = next.is_none()
        && first.is_some()
        && leads.iter().all(|e| e.watched || e.downloading.is_some());
    if next.is_none() && !detail.card.downloading.is_empty() && seen && !film {
        let number = detail.card.downloading.iter().map(|d| d.number).min();
        return Some(Play {
            file: 0,
            series: None,
            label: match number {
                Some(n) => tr("series-play-downloading", &[("number", n.into())]),
                None => tr("series-play-downloading-unnumbered", &[]),
            },
            at: 0.0,
            waits: true,
        });
    }
    if caught_up && let Some(series) = detail.next_season {
        return Some(Play {
            file: 0,
            series: Some(series),
            label: tr("series-play-next-season", &[]),
            at: 0.0,
            waits: false,
        });
    }
    let e = next.or(first)?;
    let resume = next.is_some() && (seen || detail.rewatch_under_way || e.resume.is_some());
    let n = e.number;
    let label = match (film, resume, caught_up) {
        (true, true, _) => tr("series-play-continue", &[]),
        (true, _, true) => tr("series-play-again", &[]),
        (true, _, _) => tr("phone-play-film", &[]),
        (false, true, _) => tr("series-play-continue-episode", &[("number", n.into())]),
        (false, _, true) => tr("series-play-again-from", &[("number", n.into())]),
        (false, _, _) => tr("series-play-episode", &[("number", n.into())]),
    };
    Some(Play {
        file: e.file,
        series: None,
        label,
        at: e
            .resume
            .as_ref()
            .filter(|r| e.stopped_short && r.duration > 0.0)
            .map_or(0.0, |r| (r.position / r.duration).clamp(0.0, 1.0) as f32),
        waits: false,
    })
}

/// The rows, the season heads to jump to and the row next up.
struct Listed {
    rows: Vec<Row>,
    jumps: Vec<Jump>,
    at: Option<usize>,
}

/// Sorted by season then number, each season under its head when there is more than one;
/// specials after them, then the extras.
fn list(detail: &SeriesDetail) -> Listed {
    let card = &detail.card;
    let movie = card.kind == SeriesKind::Movie;
    let tracked = card
        .match_info
        .as_ref()
        .is_some_and(|m| m.anilist_id.is_some() || m.mal_id.is_some());
    // A season 0 sorts last, as the specials it holds
    let order = |season: Option<u32>| match season {
        Some(0) => u32::MAX,
        s => s.unwrap_or(1),
    };
    // A show all on one computer says so once, in the head, and its rows say nothing
    let mixed = card.places.len() > 1;
    let mut keyed: Vec<((u32, f64), Option<u32>, Row)> = Vec::new();
    for e in leads(&detail.episodes) {
        let near = here(&e.places);
        let note = if let Some(p) = e.downloading {
            tr(
                "series-note-downloading",
                &[("percent", ((p * 100.0).round() as i64).into())],
            )
        } else if e.next_up {
            tr("series-note-next-up", &[])
        } else if let Some(r) = e.resume.as_ref().filter(|_| e.stopped_short) {
            tr(
                "series-note-resume-at",
                &[("time", clock(r.position).into())],
            )
        } else {
            String::new()
        };
        let title = e.title.clone().unwrap_or_else(|| {
            if movie {
                card.title.clone()
            } else {
                tr("common-episode-n", &[("n", e.number.into())])
            }
        });
        let on = if mixed {
            place_line(&e.places)
        } else {
            String::new()
        };
        keyed.push((
            (order(e.season), e.number),
            e.season,
            Row {
                k: 'e',
                file: if e.downloading.is_none() { e.file } else { 0 },
                n: number(e.number),
                mark: countable(e.number, e.season).then(|| whole(e.number, e.season)),
                title,
                at: e.air_date.map_or(0, secs),
                guess: false,
                cube: e.cube.chars().next(),
                seen: e.watched,
                resume: e
                    .resume
                    .as_ref()
                    .filter(|r| e.stopped_short && r.duration > 0.0)
                    .map_or(0.0, |r| (r.position / r.duration).clamp(0.0, 1.0) as f32),
                still: e.still.clone().or_else(|| e.frame.clone()),
                next: e.next_up && e.downloading.is_none(),
                note,
                warn: false,
                on,
                far: !near,
                versions: if e.versions.len() > 1 {
                    e.versions
                        .iter()
                        .map(|v| Version {
                            file: v.file,
                            label: v.label.clone(),
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                about: e.synopsis.clone(),
            },
        ));
    }
    for a in &detail.absent {
        let number_f = f64::from(a.number);
        keyed.push((
            (order(a.season), number_f),
            a.season,
            Row {
                k: 'a',
                file: 0,
                n: a.number.to_string(),
                mark: (tracked && countable(number_f, a.season)).then(|| whole(number_f, a.season)),
                title: a
                    .title
                    .clone()
                    .unwrap_or_else(|| tr("common-episode-n", &[("n", a.number.into())])),
                at: a.air_date.map_or(0, secs),
                guess: false,
                cube: a.cube.chars().next(),
                seen: matches!(a.cube.as_str(), "w" | "l"),
                resume: 0.0,
                still: a.still.clone(),
                next: false,
                // Watched elsewhere: tracked, with no file. Missing is a hole before an
                // episode that is here; past the last it is not downloaded (#735).
                note: tr(
                    match a.cube.as_str() {
                        "w" | "l" => "series-note-not-here",
                        "m" => "series-note-missing",
                        _ => "series-note-not-downloaded",
                    },
                    &[],
                ),
                warn: a.cube == "m",
                on: String::new(),
                far: false,
                versions: Vec::new(),
                about: a.synopsis.clone(),
            },
        ));
    }
    for u in &detail.upcoming {
        keyed.push((
            (order(u.season), f64::from(u.number)),
            u.season,
            Row {
                k: 'u',
                file: 0,
                n: u.number.to_string(),
                mark: None,
                title: u
                    .title
                    .clone()
                    .unwrap_or_else(|| tr("common-episode-n", &[("n", u.number.into())])),
                at: secs(u.at),
                guess: u.predicted,
                cube: None,
                seen: false,
                resume: 0.0,
                still: u.still.clone(),
                next: false,
                note: String::new(),
                warn: false,
                on: String::new(),
                far: false,
                versions: Vec::new(),
                about: u.synopsis.clone(),
            },
        ));
    }
    keyed.sort_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)));
    let parts: Vec<u32> = keyed.iter().fold(Vec::new(), |mut parts, (k, _, _)| {
        if parts.last() != Some(&k.0) {
            parts.push(k.0);
        }
        parts
    });
    let headed = parts.len() > 1 || !detail.extras.is_empty() || !detail.unmatched_files.is_empty();
    // Rows with no season sort with season 1; the part takes its name from one that has one
    let mut named: HashMap<u32, Option<u32>> = HashMap::new();
    for ((key, _), season, _) in &keyed {
        let slot = named.entry(*key).or_insert(None);
        if slot.is_none() {
            *slot = *season;
        }
    }
    let mut rows = Vec::with_capacity(keyed.len() + parts.len() + detail.extras.len() + 1);
    let mut jumps = Vec::new();
    let mut part = None;
    let mut at = None;
    for ((key, _), season, row) in keyed {
        if headed && part != Some(key) {
            part = Some(key);
            let label = match named.get(&key).copied().flatten().or(season) {
                Some(0) => tr("series-extras-specials", &[]),
                Some(s) => tr("show-season-n", &[("n", s.into())]),
                None => tr("series-episodes", &[]),
            };
            jumps.push(Jump {
                label: label.clone(),
                row: rows.len(),
            });
            rows.push(head(label));
        }
        if row.next && at.is_none() {
            at = Some(rows.len());
        }
        rows.push(row);
    }
    if !detail.extras.is_empty() {
        let label = tr("series-extras", &[]);
        jumps.push(Jump {
            label: label.clone(),
            row: rows.len(),
        });
        rows.push(head(label));
        // Two releases of one extra come as two extras with the same versions: one row
        let mut seen = std::collections::HashSet::new();
        let mut extras: Vec<_> = detail
            .extras
            .iter()
            .filter(|x| seen.insert(x.versions.first().map_or(x.file, |v| v.file)))
            .collect();
        extras.sort_by_key(|x| (extra_order(x.kind), x.index.unwrap_or(0)));
        for x in extras {
            rows.push(Row {
                k: 'x',
                file: x.file,
                n: x.code.clone(),
                mark: None,
                title: x.label.clone(),
                at: 0,
                guess: false,
                cube: None,
                seen: false,
                resume: x
                    .resume
                    .as_ref()
                    .filter(|r| r.duration > 0.0)
                    .map_or(0.0, |r| (r.position / r.duration).clamp(0.0, 1.0) as f32),
                still: None,
                next: false,
                note: String::new(),
                warn: false,
                on: String::new(),
                far: false,
                versions: if x.versions.len() > 1 {
                    x.versions
                        .iter()
                        .map(|v| Version {
                            file: v.file,
                            label: v.label.clone(),
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                about: None,
            });
        }
    }
    if !detail.unmatched_files.is_empty() {
        let label = tr("series-extra-files", &[]);
        jumps.push(Jump {
            label: label.clone(),
            row: rows.len(),
        });
        rows.push(head(label));
        for f in &detail.unmatched_files {
            let name = std::path::Path::new(&f.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| f.code.clone());
            rows.push(Row {
                k: 'x',
                file: f.file,
                title: name,
                ..head(String::new())
            });
        }
    }
    // One part only: no chips to jump between
    if jumps.len() < 2 {
        jumps.clear();
    }
    Listed { rows, jumps, at }
}

fn head(label: String) -> Row {
    Row {
        k: 'h',
        file: 0,
        n: String::new(),
        mark: None,
        title: label,
        at: 0,
        guess: false,
        cube: None,
        seen: false,
        resume: 0.0,
        still: None,
        next: false,
        note: String::new(),
        warn: false,
        on: String::new(),
        far: false,
        versions: Vec::new(),
        about: None,
    }
}

fn extra_order(kind: ExtraKind) -> u8 {
    match kind {
        ExtraKind::Sp => 0,
        ExtraKind::Op => 1,
        ExtraKind::Ed => 2,
        ExtraKind::Pv => 3,
        ExtraKind::Other => 4,
    }
}

/// Where an episode is, said only when it is somewhere besides this phone: "Also on Den"
/// beside a copy here, "On Den" with none.
fn place_line(places: &[Place]) -> String {
    let hosts: Vec<&Place> = places.iter().filter(|p| p.holder == Holder::Host).collect();
    let also = places.iter().any(|p| p.holder == Holder::Here);
    match (hosts.as_slice(), also) {
        ([], _) => String::new(),
        ([one], true) => tr(
            "lib-place-also-on-host",
            &[("device", one.device.as_str().into())],
        ),
        ([one], false) => tr(
            "lib-place-on-host",
            &[("device", one.device.as_str().into())],
        ),
        (many, true) => tr("lib-place-also-on-hosts", &[("count", many.len().into())]),
        (many, false) => tr("lib-place-on-hosts", &[("count", many.len().into())]),
    }
}

/// Whether a mark can count up to an episode: an episode 0 would mark nothing and clear the
/// season, and a special is in no count.
fn countable(number: f64, season: Option<u32>) -> bool {
    number >= 1.0 && season != Some(0)
}

fn whole(number: f64, season: Option<u32>) -> (u32, u32) {
    (number.max(0.0).floor() as u32, season.unwrap_or(1).max(1))
}

/// "12", or "12.5" for an episode between two.
fn number(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        let s = format!("{n:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// m:ss, or h:mm:ss past an hour: the desktop's `Fmt.clock`.
fn clock(secs: f64) -> String {
    let t = secs.max(0.0) as u64;
    let (h, m, s) = (t / 3600, t % 3600 / 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// A score as the desktop writes it: one decimal, a quarter point rounded away from even.
pub(crate) fn score(x: f64) -> String {
    let quarters = x * 4.0;
    if quarters.fract() == 0.0 && (quarters as i64).rem_euclid(2) != 0 {
        format!("{:.1}", (x * 10.0).round() / 10.0)
    } else {
        format!("{x:.1}")
    }
}

/// A count with a comma every three digits: 12,345.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// What the desktop's ledger line is made of: the format, when it started, the studio, a
/// film's runtime, the episodes and how long each runs, and whether it airs.
pub(crate) struct Facts<'a> {
    pub movie: bool,
    pub film: bool,
    pub format: Option<&'a str>,
    pub season: Option<&'a str>,
    pub year: Option<u32>,
    pub studio: Option<&'a str>,
    pub minutes: Option<u32>,
    pub total: Option<u32>,
    pub estimate: bool,
    pub status: Option<AiringStatus>,
}

impl Facts<'_> {
    pub fn words(&self) -> Vec<String> {
        let mut facts = vec![if self.movie {
            tr("show-format-film", &[])
        } else {
            format_label(self.format)
        }];
        if let Some(s) = self.season {
            facts.push(season_label(s));
        } else if let Some(y) = self.year {
            facts.push(y.to_string());
        }
        if let Some(studio) = self.studio {
            facts.push(studio.to_string());
        }
        if self.film
            && let Some(m) = self.minutes
        {
            facts.push(runtime(m));
        }
        if !self.movie
            && !self.film
            && let Some(total) = self.total
        {
            facts.push(if self.estimate {
                tr("series-facts-episodes-estimate", &[("count", total.into())])
            } else {
                tr("count-episodes", &[("count", total.into())])
            });
        }
        if !self.film
            && let Some(m) = self.minutes
        {
            facts.push(tr("series-runtime-each", &[("runtime", runtime(m).into())]));
        }
        if let Some(status) = self.status {
            facts.push(airing_word(status));
        }
        facts
    }
}

/// "24 min", "1 h 52 min", "2 h" on the hour.
fn runtime(minutes: u32) -> String {
    tr(
        "series-runtime",
        &[
            ("hours", (minutes / 60).into()),
            ("minutes", (minutes % 60).into()),
        ],
    )
}

fn airing_word(status: AiringStatus) -> String {
    tr(
        match status {
            AiringStatus::Releasing => "series-status-airing",
            AiringStatus::Finished => "series-status-finished",
            AiringStatus::NotYetReleased => "series-status-upcoming",
            AiringStatus::Cancelled => "series-status-cancelled",
            AiringStatus::Hiatus => "series-status-hiatus",
        },
        &[],
    )
}

/// A season the core wrote ("Fall 2012") in the app's language; anything else as it came.
pub(crate) fn season_label(label: &str) -> String {
    const NAMES: [(&str, &str); 4] = [
        ("Winter", "season-winter"),
        ("Spring", "season-spring"),
        ("Summer", "season-summer"),
        ("Fall", "season-fall"),
    ];
    label
        .split_once(' ')
        .and_then(|(word, year)| {
            let (_, id) = NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(word))?;
            let year: i32 = year.parse().ok()?;
            Some(tr(
                "season-named",
                &[
                    ("season", Arg::from(tr(id, &[]))),
                    ("year", year.to_string().into()),
                ],
            ))
        })
        .unwrap_or_else(|| label.to_string())
}

/// An AniList format as the desktop words it.
pub(crate) fn format_label(format: Option<&str>) -> String {
    match format {
        None => tr("show-format-series", &[]),
        Some("TV") => tr("show-format-tv", &[]),
        Some("TV_SHORT") => tr("show-format-tv-short", &[]),
        Some("OVA") => tr("show-format-ova", &[]),
        Some("ONA") => tr("show-format-ona", &[]),
        Some("SPECIAL") => tr("show-format-special", &[]),
        Some("MOVIE") => tr("show-format-film", &[]),
        Some(other) => sentence(&other.replace('_', " ")),
    }
}

/// "SIDE_STORY" as "Side story".
pub(crate) fn relation_label(relation: Option<&str>) -> String {
    let id = match relation.unwrap_or_default() {
        "" => return String::new(),
        "PREQUEL" => "show-relation-prequel",
        "SEQUEL" => "show-relation-sequel",
        "SIDE_STORY" => "show-relation-side-story",
        "PARENT" => "show-relation-parent",
        "SPIN_OFF" => "show-relation-spin-off",
        "ADAPTATION" => "show-relation-adaptation",
        "ALTERNATIVE" => "show-relation-alternative",
        "SUMMARY" => "show-relation-summary",
        "CHARACTER" => "show-relation-character",
        "SOURCE" => "show-relation-source",
        "COMPILATION" => "show-relation-compilation",
        "CONTAINS" => "show-relation-contains",
        "OTHER" => "show-relation-other",
        other => return sentence(&other.replace('_', " ")),
    };
    tr(id, &[])
}

fn role_label(role: &str) -> String {
    match role {
        "MAIN" => tr("show-role-main", &[]),
        "SUPPORTING" => tr("show-role-supporting", &[]),
        "BACKGROUND" => tr("show-role-background", &[]),
        other => sentence(other),
    }
}

/// The first letter up, the rest down: "MAIN" as "Main".
fn sentence(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// A made-up series of `count` episodes, `watched` of them watched, every one on this
    /// phone and the even ones on a computer too.
    pub(crate) fn invented(id: u64, count: u32, watched: u32) -> SeriesDetail {
        let episodes: Vec<Value> = (1..=count)
            .map(|n| {
                let mut places = vec![json!({"holder": "Here", "device": "", "episodes": 1})];
                if n % 2 == 0 {
                    places.push(json!({"holder": "Host", "id": "h1", "device": "Den", "episodes": 1}));
                }
                json!({
                    "file": 1000 + u64::from(n), "number": n, "season": null,
                    "code": format!("EP {n}"), "title": format!("The {n}th lantern"),
                    "air_date": {"secs_since_epoch": 1_700_000_000u64 + u64::from(n) * 604_800, "nanos_since_epoch": 0},
                    "path": format!("/lib/Lantern Harbour/Lantern Harbour - {n:04}.mkv"),
                    "sidecars": [], "resume": null, "stopped_short": false,
                    "watched": n <= watched, "next_up": n == watched + 1,
                    "cube": if n <= watched { "w" } else { "d" },
                    "synopsis": "A keeper climbs the stairs and finds the lamp already lit.",
                    "places": places,
                })
            })
            .collect();
        let card = json!({
            "id": id, "kind": "Show", "path": "/lib/Lantern Harbour", "title": "Lantern Harbour",
            "titles": {"romaji": "Toudai no Minato", "english": "Lantern Harbour", "native": null, "folder": "Lantern Harbour"},
            "poster": "/cache/p.jpg", "format": "TV", "status": "Releasing", "genres": ["Drama"],
            "hidden": false, "missing": false,
            "match_info": {"provider": "Anilist", "anilist_id": 9001, "mal_id": null, "tmdb_id": null, "tmdb_kind": null, "tvmaze_id": null, "confirmed": true},
            "episodes_on_disk": count, "extras_on_disk": 0, "total_episodes": count, "total_is_estimate": false,
            "code": null, "watched": watched, "watched_state": "Behind",
            "strip": {"watched": 0.0, "aired_unwatched": 0.0, "unknown": 0.0},
            "cubes": "w".repeat(watched.min(400) as usize),
            "community_score": 8.25, "my_score": null, "list_status": "Watching",
            "next_airing": null, "last_viewed_at": null,
            "latest_activity_at": {"secs_since_epoch": 1_700_000_000u64, "nanos_since_epoch": 0},
            "season": "Fall 2023",
            "places": [{"holder": "Here", "device": "", "episodes": count}, {"holder": "Host", "id": "h1", "device": "Den", "episodes": count / 2}],
        });
        serde_json::from_value(json!({
            "card": card, "banner": null, "synopsis": "Keepers of a harbour light.", "year": 2023,
            "studio": "Studio Example", "episode_minutes": 24, "genres": ["Drama"], "tags": [],
            "rewatch_count": null, "site_url": null,
            "progress": {"watched": watched, "total": count, "estimate": false, "on_disk": count},
            "next_up": 1000 + u64::from(watched) + 1,
            "episodes": episodes, "extras": [], "unmatched_files": [], "characters": [],
            "recommendations": [], "has_graph": false,
        }))
        .unwrap()
    }

    /// A window as `rows` cuts it, from the list itself: the cache is shared between tests.
    fn rows_of(detail: &SeriesDetail, from: usize) -> Vec<Row> {
        let rows = list(detail).rows;
        rows[from..(from + WINDOW).min(rows.len())].to_vec()
    }

    #[test]
    fn the_head_brings_the_first_window_and_the_rest_waits() {
        let d = invented(11, 1000, 400);
        let show = shape(d.clone(), true, false, true, 0);
        assert_eq!(show.count, 1000);
        assert_eq!(show.rows.len(), WINDOW);
        assert_eq!(show.at, Some(400));
        let play = show.play.unwrap();
        assert_eq!(play.file, 1401);
        assert_eq!(play.label, "Continue episode 401");
        assert_eq!(rows_of(&d, 960).len(), WINDOW);
        assert_eq!(rows_of(&d, 990).len(), 10);
        assert!(show.jumps.is_empty());
    }

    #[test]
    fn where_an_episode_is_shows_only_beside_a_choice() {
        let show = shape(invented(12, 4, 1), true, false, true, 0);
        assert_eq!(show.rows[0].on, "");
        assert_eq!(show.rows[1].on, "Also on Den");
        assert!(!show.far);
    }

    #[test]
    fn marks_count_whole_episodes_in_their_season() {
        let show = shape(invented(13, 3, 0), true, false, true, 0);
        assert_eq!(show.rows[2].mark, Some((3, 1)));
        assert_eq!(show.play.unwrap().label, "Play episode 1");
    }

    #[test]
    fn a_finished_show_plays_again_from_the_first() {
        let mut d = invented(14, 3, 3);
        d.next_up = None;
        let show = shape(d, true, false, true, 0);
        let play = show.play.unwrap();
        assert_eq!(play.file, 1001);
        assert_eq!(play.label, "Watch again from episode 1");
    }

    #[test]
    fn seasons_get_heads_and_specials_come_last() {
        let mut d = invented(15, 6, 0);
        for (i, e) in d.episodes.iter_mut().enumerate() {
            e.season = Some(match i {
                0..=2 => 1,
                3..=4 => 2,
                _ => 0,
            });
        }
        let show = shape(d, true, false, true, 0);
        let heads: Vec<&str> = show.jumps.iter().map(|j| j.label.as_str()).collect();
        assert_eq!(heads, ["Season 1", "Season 2", "Specials"]);
        assert_eq!(show.rows[show.jumps[2].row].k, 'h');
        assert_eq!(show.rows.len(), 9);
    }

    #[test]
    fn an_extra_in_two_releases_is_one_row_and_stray_files_are_deleted_too() {
        let mut d = invented(17, 2, 0);
        let versions = vec![
            anibeam_core::EpisodeVersion {
                file: 50,
                label: "one".into(),
            },
            anibeam_core::EpisodeVersion {
                file: 51,
                label: "two".into(),
            },
        ];
        for file in [50, 51] {
            d.extras.push(anibeam_core::Extra {
                file,
                kind: ExtraKind::Sp,
                code: "SP01".into(),
                label: "Special".into(),
                path: format!("x/{file}.mkv"),
                sidecars: Vec::new(),
                resume: None,
                index: Some(1),
                fixed: false,
                versions: versions.clone(),
                size: 0,
                torrent: None,
            });
        }
        let mut stray = d.episodes[0].clone();
        stray.file = 60;
        d.unmatched_files.push(stray);
        let show = shape(d, true, false, true, 0);
        // The stray file is an extra row too; the special is one row for both its files
        assert_eq!(
            show.rows
                .iter()
                .filter(|r| r.k == 'x' && r.n == "SP01")
                .count(),
            1
        );
        assert!(show.files.contains(&60));
    }

    /// The numbers the PR quotes: a thousand episodes, what the core says and what crosses.
    #[test]
    fn a_thousand_episodes_cross_in_windows() {
        let d = invented(16, 1000, 400);
        let whole = serde_json::to_vec(&Reply::SeriesDetail {
            detail: Box::new(d.clone()),
        })
        .unwrap()
        .len();
        let window = serde_json::to_vec(&rows_of(&d, 400)).unwrap().len();
        let first = serde_json::to_vec(&shape(d, true, false, true, 0))
            .unwrap()
            .len();
        eprintln!("GetSeriesPage {whole} bytes; show {first} bytes; a window {window} bytes");
        assert!(first * 8 < whole, "{first} of {whole}");
    }

    #[test]
    fn a_folder_searches_without_its_brackets() {
        assert_eq!(
            folder_title("[Group] Invented_Show.S02 (1080p) [ABCD1234]"),
            "Invented Show S02"
        );
        assert_eq!(folder_title("Plain Name"), "Plain Name");
    }

    #[test]
    fn a_fix_says_what_each_file_reads_as_now_and_after() {
        let mut detail = invented(7, 2, 0);
        let file = detail.episodes[1].file;
        let fix = SuggestedFix {
            text: "Two files share a number.".into(),
            fixes: vec![FileFix {
                file,
                reading: Some(FileReading::Extra {
                    kind: ExtraKind::Op,
                    index: Some(1),
                }),
            }],
        };
        detail.suggested_fix = Some(fix.clone());
        let shaped = fix_of(&detail, &fix);
        assert_eq!(shaped.lines.len(), 1);
        assert!(!shaped.lines[0].name.is_empty());
        assert!(shaped.lines[0].now.contains('2'), "{}", shaped.lines[0].now);
        assert!(
            shaped.lines[0].then.contains('1'),
            "{}",
            shaped.lines[0].then
        );
    }
}
