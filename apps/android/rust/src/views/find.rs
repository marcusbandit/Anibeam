//! Getting more: shows by name as the person types, releases through the sources they
//! added themselves, a step of narrowing, and Get.
//!
//! A search stays here, under a number, and the page names the releases it picks by
//! their place in it. So a search of a few hundred releases crosses JNI once, as rows,
//! and never comes back.

use std::collections::VecDeque;
use std::sync::Mutex;

use anibeam_core::{
    Call, Core, CoreError, DownloadOptions, Holder, RefineOp, Release, ReleaseFacts, ReleaseSearch,
    Reply, Tab, Target,
};
use serde::{Deserialize, Serialize};

fn no(b: &bool) -> bool {
    !b
}

/// How many searches are kept, for the way back through narrowing.
const KEPT: usize = 16;

/// A search as the core answered it, with where it came from.
struct Held {
    id: u64,
    query: String,
    /// What the source itself was asked, which a subscription's feed searches.
    fetched: String,
    endpoint: String,
    items: Vec<Release>,
}

static SEARCHES: Mutex<(u64, VecDeque<Held>)> = Mutex::new((0, VecDeque::new()));

fn keep(query: String, fetched: String, endpoint: String, items: Vec<Release>) -> u64 {
    let mut held = SEARCHES.lock().unwrap_or_else(|e| e.into_inner());
    held.0 += 1;
    let id = held.0;
    held.1.push_back(Held {
        id,
        query,
        fetched,
        endpoint,
        items,
    });
    while held.1.len() > KEPT {
        held.1.pop_front();
    }
    id
}

fn kept<T>(id: u64, read: impl FnOnce(&Held) -> T) -> Result<T, CoreError> {
    let held = SEARCHES.lock().unwrap_or_else(|e| e.into_inner());
    held.1
        .iter()
        .find(|h| h.id == id)
        .map(read)
        .ok_or_else(|| said("find-search-gone"))
}

/// A refusal the page shows as it is.
fn said(id: &str) -> CoreError {
    CoreError::service("find", "refused", anibeam_core::i18n::tr(id, &[]))
}

#[derive(Debug, Deserialize)]
pub struct Ask {
    query: String,
    /// One source by name, else the first that has anything.
    #[serde(default)]
    endpoint: Option<String>,
}

/// One release as a row draws it.
#[derive(Debug, Serialize)]
pub struct Row {
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub resolution: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<f64>,
    /// A batch, and the episodes it holds when its name says.
    #[serde(skip_serializing_if = "no")]
    pub batch: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seeds: Option<i64>,
    /// Already in the library, this very release or another of the same episode.
    #[serde(skip_serializing_if = "no")]
    pub have: bool,
}

impl Row {
    fn of(r: &Release, f: Option<&ReleaseFacts>) -> Row {
        let f = f.cloned().unwrap_or_default();
        Row {
            title: r.title.clone(),
            resolution: if f.resolution.is_empty() {
                r.resolution.clone()
            } else {
                f.resolution
            },
            group: f.group,
            episode: if f.batch { None } else { f.episode },
            batch: f.batch,
            from: f.first_episode,
            to: f.last_episode,
            size: f.size_bytes,
            seeds: r.seeders,
            have: f.on_disk || f.other_on_disk,
        }
    }
}

/// A source a search went to, and how it answered.
#[derive(Debug, Serialize)]
pub struct Tried {
    pub name: String,
    /// `ok`, `empty` or `unreachable`.
    pub status: String,
}

/// The library series the query names.
#[derive(Debug, Serialize)]
pub struct Show {
    pub series: u64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Found {
    /// What a later step names this search by.
    pub id: u64,
    pub query: String,
    pub endpoint: String,
    pub rows: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tried: Vec<Tried>,
    /// A step of best fit would change something.
    #[serde(skip_serializing_if = "no")]
    pub best: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<Show>,
}

fn found(search: ReleaseSearch) -> Found {
    let rows = search
        .items
        .iter()
        .enumerate()
        .map(|(i, r)| Row::of(r, search.facts.get(i)))
        .collect();
    let show = search.show.map(|s| Show {
        series: s.series_id,
        title: s.title,
        poster: s.poster,
    });
    let tried = search
        .tried
        .into_iter()
        .map(|t| Tried {
            name: t.endpoint,
            status: t.status,
        })
        .collect();
    let fetched = if search.fetched_query.is_empty() {
        search.query.clone()
    } else {
        search.fetched_query
    };
    Found {
        id: keep(
            search.query.clone(),
            fetched,
            search.endpoint.clone(),
            search.items,
        ),
        query: search.query,
        endpoint: search.endpoint,
        rows,
        tried,
        best: search.best_fit.available,
        show,
    }
}

pub fn search(core: &Core, ask: Ask) -> Result<Found, CoreError> {
    let query = ask.query.trim().to_string();
    if query.is_empty() {
        return Err(said("find-nothing-asked"));
    }
    let fallback = ask.endpoint.is_none();
    match core.call(Call::PhoneSearch {
        query,
        endpoint: ask.endpoint,
        fallback,
    })? {
        Reply::PhoneSearch { search } => Ok(found(search)),
        _ => Err(CoreError::internal("PhoneSearch answered something else")),
    }
}

/// One step of narrowing a kept search.
#[derive(Debug, Deserialize)]
#[serde(tag = "by", rename_all = "lowercase")]
pub enum Narrow {
    /// Only releases with this word, or with `out`, only those without it.
    Word {
        id: u64,
        word: String,
        #[serde(default)]
        out: bool,
    },
    /// The best release's group and quality, and only those.
    Best { id: u64 },
}

/// A narrowing that took, or why it did not.
#[derive(Debug, Serialize)]
pub struct Narrowed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
    /// `zero_results`, `no_match`, `empty_term` or `noop` when nothing changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not: Option<String>,
}

pub fn narrow(core: &Core, step: Narrow) -> Result<Narrowed, CoreError> {
    let (id, op) = match step {
        Narrow::Word { id, word, out } => {
            let term = word.trim().trim_start_matches('-').trim().to_string();
            let out = out || word.trim().starts_with('-');
            (
                id,
                if out {
                    RefineOp::Exclude { term }
                } else {
                    RefineOp::Term { term }
                },
            )
        }
        Narrow::Best { id } => (id, RefineOp::BestFit),
    };
    let (query, endpoint, items, fetched) = kept(id, |h| {
        (
            h.query.clone(),
            h.endpoint.clone(),
            h.items.clone(),
            h.fetched.clone(),
        )
    })?;
    let refined = match core.call(Call::PhoneRefine {
        query,
        endpoint,
        items,
        op,
    })? {
        Reply::PhoneRefined { refinement } => refinement,
        _ => return Err(CoreError::internal("PhoneRefine answered something else")),
    };
    if !refined.applied {
        return Ok(Narrowed {
            found: None,
            not: Some(refined.reason.unwrap_or_else(|| "noop".into())),
        });
    }
    let search = ReleaseSearch {
        query: refined.query,
        endpoint: refined.endpoint,
        items: refined.items,
        groups: refined.groups,
        best_fit: refined.best_fit,
        tried: Vec::new(),
        fell_back: false,
        client_side: refined.mode == "client",
        auto_resolution: None,
        facts: refined.facts,
        show: refined.show,
        fetched_query: fetched,
    };
    Ok(Narrowed {
        found: Some(found(search)),
        not: None,
    })
}

/// Get: the releases picked out of a kept search, to a computer or to this phone.
#[derive(Debug, Deserialize)]
pub struct Get {
    id: u64,
    picks: Vec<usize>,
    /// A computer's id, else this phone.
    #[serde(default)]
    to: String,
    /// The computer's name as the page shows it, for what is said while it is away.
    #[serde(default)]
    name: String,
    /// New episodes download by themselves as they air.
    #[serde(default)]
    follow: bool,
    /// Keep a few episodes ready rather than all at once; None as the settings say.
    #[serde(default)]
    rolling: Option<bool>,
    /// The most the library on this phone may take, in bytes.
    #[serde(default)]
    limit: Option<u64>,
}

/// Where a Get went.
#[derive(Debug, Serialize)]
pub struct Got {
    /// The computer's name, or empty for this phone.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    pub count: usize,
    #[serde(skip_serializing_if = "no")]
    pub followed: bool,
    /// Why following did not take, when the episodes went anyway.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unfollowed: Option<String>,
}

pub fn get(core: &Core, get: Get) -> Result<Got, CoreError> {
    let mut picks = get.picks.clone();
    picks.sort_unstable();
    picks.dedup();
    let (query, fetched, endpoint, items) = kept(get.id, |h| {
        let items: Vec<Release> = picks
            .iter()
            .filter_map(|&i| h.items.get(i).cloned())
            .collect();
        (
            h.query.clone(),
            h.fetched.clone(),
            h.endpoint.clone(),
            items,
        )
    })?;
    if items.is_empty() {
        return Err(said("find-nothing-picked"));
    }
    // Follow keeps the narrowing: the rule's words are the narrowed query, the feed is what
    // the source was asked.
    let wire_query = (fetched != query).then_some(fetched);
    let count = items.len();
    let target = target(core, &get.to, &get.name)?;
    if target.holder == Holder::Host {
        core.call(Call::DownloadReleasesWith {
            items: items.clone(),
            name: None,
            options: DownloadOptions {
                provider: endpoint.clone(),
                rolling: get.rolling,
                to: vec![target.clone()],
                ..DownloadOptions::default()
            },
        })?;
        let unfollowed = if get.follow {
            core.call(Call::Subscribe {
                query,
                endpoint,
                items,
                name: None,
                wire_query,
                series: None,
                to: vec![target.clone()],
            })
            .err()
        } else {
            None
        };
        return Ok(Got {
            to: target.device,
            count,
            followed: get.follow && unfollowed.is_none(),
            unfollowed: unfollowed.map(|e| e.to_string()),
        });
    }
    core.call(Call::PhoneDownload {
        items: items.clone(),
        name: None,
        limit_bytes: get.limit,
        rolling: get.rolling,
    })?;
    let unfollowed = if get.follow {
        core.call(Call::PhoneSubscribe {
            query,
            endpoint,
            items,
            name: None,
        })
        .err()
    } else {
        None
    };
    Ok(Got {
        to: String::new(),
        count,
        followed: get.follow && unfollowed.is_none(),
        unfollowed: unfollowed.map(|e| e.to_string()),
    })
}

/// The computer `to` names among those that take downloads, or this phone for none. One
/// that is not there any more is said, so a Get never lands somewhere else than asked.
fn target(core: &Core, to: &str, name: &str) -> Result<Target, CoreError> {
    if to.is_empty() {
        return Ok(Target::here());
    }
    match core.call(Call::ListTargets)? {
        Reply::Targets { hosts } => hosts
            .into_iter()
            .find(|h| h.id == to && h.downloads)
            .map(|h| Target::host(h.id, h.device))
            .ok_or_else(|| {
                CoreError::service(
                    "host",
                    "away",
                    anibeam_core::i18n::tr("core-target-away", &[("device", name.into())]),
                )
            }),
        _ => Err(CoreError::internal("ListTargets answered something else")),
    }
}

/// A show by name, as the person types.
#[derive(Debug, Deserialize)]
pub struct Names {
    query: String,
}

#[derive(Debug, Serialize)]
pub struct Named {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
    /// In the library, by its id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<u32>,
    #[serde(skip_serializing_if = "no")]
    pub airing: bool,
}

/// How many names come back.
const NAMED: usize = 8;

pub fn names(core: &Core, ask: Names) -> Result<Vec<Named>, CoreError> {
    let query = ask.query.trim().to_string();
    if query.chars().count() < 2 {
        return Ok(Vec::new());
    }
    let mut out: Vec<Named> = match core.call(Call::ListLibrary {
        tab: Tab::All,
        query: query.clone(),
        sort: anibeam_core::Sort::LastViewed,
        direction: anibeam_core::Direction::Desc,
        reveal_hidden: false,
    })? {
        Reply::Library { series, .. } => series
            .into_iter()
            .take(3)
            .map(|c| Named {
                title: c.title,
                poster: c.poster,
                series: Some(c.id),
                year: None,
                episodes: c.total_episodes,
                airing: c.next_airing.is_some(),
            })
            .collect(),
        _ => Vec::new(),
    };
    // AniList may be away; the library's own names still come
    if let Ok(Reply::PhoneShows { shows, posters }) = core.call(Call::PhoneFindShows {
        query,
        limit: NAMED as u32,
    }) {
        for (i, s) in shows.into_iter().enumerate() {
            if out.len() >= NAMED {
                break;
            }
            if out.iter().any(|n| n.title.eq_ignore_ascii_case(&s.title)) {
                continue;
            }
            out.push(Named {
                title: s.title,
                poster: posters.get(i).filter(|p| !p.is_empty()).cloned(),
                series: None,
                year: s.year,
                episodes: s.episodes,
                airing: s.airing,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(title: &str) -> Release {
        Release {
            title: title.into(),
            link: format!("magnet:?xt=urn:btih:{title}"),
            seeders: Some(4),
            leechers: None,
            downloads: None,
            size: "1 GiB".into(),
            category: String::new(),
            page: String::new(),
            source: String::new(),
            resolution: String::new(),
            infomkv: String::new(),
            linktype: String::new(),
        }
    }

    #[test]
    fn a_search_is_kept_and_found_again_by_number() {
        let a = keep("q".into(), "q".into(), "e".into(), vec![release("one")]);
        let b = keep("q".into(), "q".into(), "e".into(), vec![release("two")]);
        assert!(b > a);
        assert_eq!(kept(a, |h| h.items[0].title.clone()).unwrap(), "one");
        for _ in 0..KEPT {
            keep(String::new(), String::new(), String::new(), Vec::new());
        }
        assert!(kept(a, |_| ()).is_err());
    }

    #[test]
    fn a_row_takes_the_facts_and_drops_the_link() {
        let facts = ReleaseFacts {
            episode: Some(3.0),
            group: "Lumen".into(),
            resolution: "1080p".into(),
            size_bytes: Some(1_400_000_000),
            ..ReleaseFacts::default()
        };
        let json = serde_json::to_string(&Row::of(&release("x"), Some(&facts))).unwrap();
        assert!(!json.contains("magnet"));
        assert!(json.contains(r#""episode":3.0"#));
        assert!(json.contains(r#""group":"Lumen""#));
    }

    #[test]
    fn nothing_picked_gets_nothing() {
        let (core, _dir) = super::super::downloads::tests::core();
        let id = keep("q".into(), "q".into(), "e".into(), vec![release("one")]);
        let got = get(
            &core,
            Get {
                id,
                picks: vec![7],
                to: String::new(),
                name: String::new(),
                follow: false,
                rolling: None,
                limit: None,
            },
        );
        assert!(got.is_err());
    }

    #[test]
    fn a_short_name_asks_nothing() {
        let (core, _dir) = super::super::downloads::tests::core();
        assert!(
            names(&core, Names { query: "a".into() })
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_computer_that_is_not_there_is_said() {
        let (core, _dir) = super::super::downloads::tests::core();
        assert_eq!(target(&core, "", "").unwrap().holder, Holder::Here);
        assert!(target(&core, "node-1", "Study").is_err());
    }
}
