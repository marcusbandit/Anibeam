//! The library's read side: the six calls a shell makes to draw the home
//! grid, the airing rail, a series page, the metadata table, and to turn a
//! path back into an id. Every one of them runs on the reader connection,
//! so a list never waits behind a long write.

use std::collections::HashMap;
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};

use crate::Library;
use crate::cards;
use crate::detail::{Fill, Zips};
use crate::frames;
use crate::overlay;
use crate::snapshot::Snapshot;
use crate::sort;
use anibeam_contract::*;
use anibeam_foundation::prefs;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_foundation::time;
use anibeam_net::images;

/// A film to the tabs: the folder was classified as one, or the match says
/// the title is one. Carried from `MetadataTab.tsx`'s `isMovie`.
fn is_movie(c: &SeriesCard) -> bool {
    cards::is_film(c)
}

/// Hidden series live in their own tab and are never mixed into the others;
/// a missing series appears under no tab at all. Watched series (`cards::
/// watched_out`) sit in their own tab too, and only rejoin the main tabs
/// when the preference says so — the Watched and Hidden tabs themselves
/// always list what they hold.
fn in_tab(c: &SeriesCard, tab: Tab, show_watched: bool) -> bool {
    if c.missing {
        return false;
    }
    let done = cards::watched_out(c);
    match tab {
        Tab::Hidden => c.hidden,
        Tab::Watched => !c.hidden && done,
        Tab::All => !c.hidden && (show_watched || !done),
        Tab::Series => !c.hidden && !is_movie(c) && (show_watched || !done),
        Tab::Movies => !c.hidden && is_movie(c) && (show_watched || !done),
    }
}

/// One whole-library read: the cards, the series whose poster is missing,
/// and the cover url behind each poster actually handed out.
#[derive(Clone)]
pub(crate) struct Loaded {
    cards: Vec<SeriesCard>,
    gaps: Vec<u64>,
    posters: HashMap<u64, String>,
}

/// The last whole-library load, kept for the reads that follow it in the
/// same state generation when a shell has turned the cache on
/// (`Core::set_snapshot_cache`). A list, the rail and the pool reading in
/// one beat with different arguments then pay for one snapshot.
pub struct KeptLoad {
    generation: u64,
    at: std::time::Instant,
    loaded: Loaded,
    /// What the host libraries add to these cards, for the host libraries it was worked
    /// out for: a new read of a host is a new `Arc`, and works it out again.
    hosts: Option<(HostsRead, Arc<overlay::HostLayer>)>,
}

type HostsRead = Arc<Vec<overlay::HostLibrary>>;

/// As long as a kept load may stand with nothing changed: the cards follow
/// the time of day (an episode airs, the rail and the tabs move).
const KEEP_FOR: std::time::Duration = std::time::Duration::from_secs(30);

/// Every card, with what a torrent is still writing laid over them (the
/// overlay is live state, so it goes on after the cache, never into it).
fn load_all(library: &Library) -> Result<Loaded, CoreError> {
    let hosts = host_libraries(library);
    let (mut loaded, layer) = load_kept(library, &hosts)?;
    if let Some(incoming) = library.incoming.get() {
        incoming.overlay(&mut loaded.cards);
    }
    // The host libraries go on last: what is still downloading is this device's own.
    // Downloading changes no card's identity, so a layer worked out before it still fits.
    layer.lay(&mut loaded.cards);
    Ok(loaded)
}

/// The host libraries as last read (#1778); empty with no host team or none read.
fn host_libraries(library: &Library) -> HostsRead {
    library
        .hosts
        .get()
        .map(|h| h.libraries())
        .unwrap_or_default()
}

/// The library's own cards and what the host libraries add to them, both kept for the
/// rest of the state generation when the cache is on.
fn load_kept(
    library: &Library,
    hosts: &HostsRead,
) -> Result<(Loaded, Arc<overlay::HostLayer>), CoreError> {
    let layer_over =
        |loaded: &Loaded| Arc::new(overlay::HostLayer::over(&loaded.cards, hosts, time::now()));
    if !library
        .snapshot_cache
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        let loaded = load_fresh(&library.services)?;
        let layer = layer_over(&loaded);
        return Ok((loaded, layer));
    }
    // Read before the load, so a change that lands during it leaves the
    // load stamped with the generation it may not have seen.
    let generation = library.services.bus.generation();
    {
        let mut kept = recover(&library.kept_load);
        if let Some(kept) = kept.as_mut()
            && kept.generation == generation
            && kept.at.elapsed() < KEEP_FOR
        {
            let layer = match &kept.hosts {
                Some((read, layer)) if Arc::ptr_eq(read, hosts) => layer.clone(),
                _ => {
                    let layer = layer_over(&kept.loaded);
                    kept.hosts = Some((hosts.clone(), layer.clone()));
                    layer
                }
            };
            return Ok((kept.loaded.clone(), layer));
        }
    }
    let loaded = load_fresh(&library.services)?;
    let layer = layer_over(&loaded);
    *recover(&library.kept_load) = Some(KeptLoad {
        generation,
        at: std::time::Instant::now(),
        loaded: loaded.clone(),
        hosts: Some((hosts.clone(), layer.clone())),
    });
    Ok((loaded, layer))
}

fn load_fresh(services: &Services) -> Result<Loaded, CoreError> {
    let images_dir = services.paths.images_dir();
    let now = time::now();
    services.store.read(|c| {
        let snap = Snapshot::load(c, &images_dir, now, None)?;
        let posters = snap
            .series
            .iter()
            .filter(|r| r.poster_path.is_some())
            .filter_map(|r| Some((r.id, r.media.as_ref()?.cover_url.clone()?)))
            .collect();
        Ok(Loaded {
            gaps: snap.gaps.clone(),
            posters,
            cards: snap.cards(),
        })
    })
}

fn load_cards(library: &Library) -> Result<Vec<SeriesCard>, CoreError> {
    Ok(load_all(library)?.cards)
}

/// Every card as the library shows it, host libraries laid over (#1778): for the host
/// team, to say which cards a new read of a host changed.
pub fn all_cards(library: &Library) -> Result<Vec<SeriesCard>, CoreError> {
    load_cards(library)
}

/// What every card read owes the image cache: the posters it handed out are
/// marked used, so the sweep can tell a live image from a forgotten one,
/// and a read that found a gap asks for a fill. The bump is queued on the
/// writer thread with no reply waited for, and the fill is coalesced and
/// rate-gated, so neither costs the read anything.
fn after_read(library: &Library, gaps: &[u64], used: Vec<String>) {
    library.net.images.bump_used(used);
    if gaps.is_empty() || !library.net.images.fill_is_due() {
        return;
    }
    images::start_fill(&library.net);
}

/// The home grid. `reveal_hidden` is the shell's own tab visibility: the
/// Hidden tab always lists what it holds.
pub fn list_series(
    library: &Library,
    tab: Tab,
    query: &str,
    sort_key: Sort,
    direction: Direction,
) -> Result<Reply, CoreError> {
    let show_watched = library
        .services
        .store
        .read(|c| prefs::load_preferences(c).map(|p| p.library_show_watched))?;
    let Loaded {
        mut cards,
        gaps,
        posters,
    } = load_all(library)?;
    cards.retain(|c| in_tab(c, tab, show_watched) && sort::matches_query(c, query));
    sort::sort_cards(&mut cards, sort_key, direction);
    after_read(
        library,
        &gaps,
        cards
            .iter()
            .filter_map(|c| posters.get(&c.id).cloned())
            .collect(),
    );
    Ok(Reply::Series { series: cards })
}

/// The airing rail: what is still releasing and has something on disk,
/// freshest first. A series the core counts as watched-out is out of here
/// even while a stale status still says releasing — the tracker is the
/// firmer answer, and the airing refresh's status write clears the rest.
/// A dropped series is out too: its next episode is nothing to wait for.
pub fn list_airing(library: &Library, offset: u64, limit: u64) -> Result<Reply, CoreError> {
    let series = airing_rail(load_cards(library)?)
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect();
    Ok(Reply::Series { series })
}

fn airing_rail(mut cards: Vec<SeriesCard>) -> Vec<SeriesCard> {
    cards.retain(|c| {
        c.status == Some(AiringStatus::Releasing)
            && c.episodes_on_disk > 0
            && !c.hidden
            && !c.missing
            && !cards::watched_out(c)
            && c.list_status != Some(ListStatus::Dropped)
    });
    cards.sort_by_key(|c| std::cmp::Reverse(c.latest_activity_at));
    cards
}

/// The library page in one read: `list_series`'s answer, the whole airing
/// rail and every tab's count, all off one snapshot rather than the four or
/// five whole-library reads the page used to make per reload.
pub fn list_library(
    library: &Library,
    tab: Tab,
    query: &str,
    sort_key: Sort,
    direction: Direction,
) -> Result<Reply, CoreError> {
    let show_watched = library
        .services
        .store
        .read(|c| prefs::load_preferences(c).map(|p| p.library_show_watched))?;
    let Loaded {
        cards: all,
        gaps,
        posters,
    } = load_all(library)?;
    let count = |t: Tab| all.iter().filter(|c| in_tab(c, t, show_watched)).count() as u64;
    let counts = TabCounts {
        all: count(Tab::All),
        series: count(Tab::Series),
        movies: count(Tab::Movies),
        watched: count(Tab::Watched),
        hidden: count(Tab::Hidden),
    };
    let mut series: Vec<SeriesCard> = all
        .iter()
        .filter(|c| in_tab(c, tab, show_watched) && sort::matches_query(c, query))
        .cloned()
        .collect();
    sort::sort_cards(&mut series, sort_key, direction);
    let rewatching = cards::rewatch_shelf(&all);
    let airing = airing_rail(all);
    let mut used: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for c in series.iter().chain(airing.iter()).chain(rewatching.iter()) {
        if seen.insert(c.id)
            && let Some(url) = posters.get(&c.id)
        {
            used.push(url.clone());
        }
    }
    after_read(library, &gaps, used);
    Ok(Reply::Library {
        series,
        airing,
        counts,
        rewatching,
    })
}

/// One series in full. `reach` says which of its episodes are framed from
/// their own files where they have no still ([`frames::lay_on`]).
pub fn get_series(
    library: &Library,
    series: u64,
    reach: frames::Reach,
) -> Result<Reply, CoreError> {
    let detail = series_details(library, &[series], reach, Fill::Full)
        .pop()
        .unwrap_or(Err(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        }))?;
    Ok(Reply::SeriesDetail {
        detail: Box::new(detail),
    })
}

/// Several series, filled as far as `fill` says, from one load of what they
/// hold: a page that shows a few at once (the phone's Home) pays for one
/// read, not one a series. An answer per id, in their order; name each id
/// once.
pub fn series_details(
    library: &Library,
    ids: &[u64],
    reach: frames::Reach,
    fill: Fill,
) -> Vec<Result<SeriesDetail, CoreError>> {
    let now = time::now();
    let not_found = |id: u64| CoreError::NotFound {
        what: Entity::Series,
        id,
    };
    let hosts = host_libraries(library);
    let local: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| overlay::split(*id).is_none())
        .collect();
    type Found = (
        SeriesDetail,
        std::collections::HashSet<u64>,
        Option<String>,
        HashMap<u64, (u64, i64)>,
    );
    let read = if local.is_empty() {
        Ok((HashMap::new(), Vec::new()))
    } else {
        let images_dir = library.services.paths.images_dir();
        library.services.store.read(|c| {
            let snap = Snapshot::load(c, &images_dir, now, Some(&local))?;
            // Several at once read ani.zip's rows once for all of them
            let zips = match local.len() {
                1 => None,
                _ => Some(Zips::read(c, &snap.zip_ids(&local))?),
            };
            let mut found: HashMap<u64, Found> = HashMap::new();
            for &series in &local {
                let poster = snap
                    .row(series)
                    .filter(|r| r.poster_path.is_some())
                    .and_then(|r| r.media.as_ref()?.cover_url.clone());
                let stamps: HashMap<u64, (u64, i64)> = snap
                    .files_of(series)
                    .iter()
                    .map(|f| (f.id, (f.size, f.mtime)))
                    .collect();
                if let Some((detail, stills_coming)) =
                    snap.detail_filled(c, series, fill, zips.as_ref())?
                {
                    found.insert(series, (detail, stills_coming, poster, stamps));
                }
            }
            Ok((found, snap.gaps.clone()))
        })
    };
    let (mut found, gaps) = match read {
        Ok(read) => read,
        Err(e) => return ids.iter().map(|_| Err(e.clone())).collect(),
    };
    let any_here = !found.is_empty();
    let frames_dir = frames::dir(&library.services.paths);
    let mut used: Vec<String> = Vec::new();
    let mut wanted = Vec::new();
    let out = ids
        .iter()
        .map(|&series| {
            if overlay::split(series).is_some() {
                return overlay::host_detail(series, &hosts, now).ok_or_else(|| not_found(series));
            }
            let (mut detail, stills_coming, poster, stamps) =
                found.remove(&series).ok_or_else(|| not_found(series))?;
            if let Some(incoming) = library.incoming.get() {
                incoming.overlay_detail(&mut detail);
            }
            // After the overlay, so an episode a torrent is still writing is
            // never framed
            wanted.extend(frames::lay_on(
                &mut detail,
                &stamps,
                &stills_coming,
                &frames_dir,
                reach,
            ));
            // After the frames, so only this device's own files are framed
            overlay::overlay_detail(&mut detail, &hosts);
            // The first background (#1475): marked used when it is on
            // disk, so the cap keeps the ones people open, and fetched on
            // its own when it is not, since only Continue's come up front.
            used.extend(poster);
            if let Some(fanart) = detail.artwork.iter().find(|a| a.kind == "Fanart") {
                if fanart.path.is_some() {
                    used.push(fanart.url.clone());
                } else {
                    images::fetch_asked(&library.net, fanart.url.clone());
                }
            }
            Ok(detail)
        })
        .collect();
    match reach {
        frames::Reach::Continue => wanted.into_iter().for_each(|w| library.frames.want(w)),
        // The page open now goes before what an earlier read asked
        frames::Reach::Page => library.frames.want_first(wanted),
    }
    if any_here {
        after_read(library, &gaps, used);
    }
    out
}

pub fn set_hidden(services: &Services, series: u64, hidden: bool) -> Result<Reply, CoreError> {
    let changed = services.store.write(move |c| {
        Ok(c.execute(
            "UPDATE series SET hidden = ?1 WHERE id = ?2",
            params![i64::from(hidden), series as i64],
        )?)
    })?;
    if changed == 0 {
        return Err(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        });
    }
    let images_dir = services.paths.images_dir();
    let cards = services
        .store
        .read(|c| cards::cards_for(c, &images_dir, &[series]))?;
    let title = cards.first().map_or_else(String::new, |c| c.title.clone());
    let what = if hidden { "hidden" } else { "shown" };
    services.bus.debug(
        Stage::Library,
        format!("{title} {what}"),
        EventBody::SeriesChanged { series: cards },
    );
    Ok(Reply::Ok)
}

/// Remembers this show's choice between its logo and its title in text,
/// or forgets it so the show follows the setting again (#1463).
pub fn set_series_logo(
    services: &Services,
    series: u64,
    logo: Option<bool>,
) -> Result<Reply, CoreError> {
    let changed = services.store.write(move |c| {
        Ok(c.execute(
            "UPDATE series SET logo_choice = ?1 WHERE id = ?2",
            params![logo.map(i64::from), series as i64],
        )?)
    })?;
    if changed == 0 {
        return Err(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        });
    }
    let images_dir = services.paths.images_dir();
    let cards = services
        .store
        .read(|c| cards::cards_for(c, &images_dir, &[series]))?;
    services.bus.debug(
        Stage::Library,
        format!("series {series} logo choice: {logo:?}"),
        EventBody::SeriesChanged { series: cards },
    );
    Ok(Reply::Ok)
}

/// Hides or shows several series at once (#208): one write, one card push
/// and one line in the activity log for the lot. The caller has checked
/// every id is there.
pub fn set_hidden_many(
    services: &Services,
    series: &[u64],
    hidden: bool,
) -> Result<Reply, CoreError> {
    let ids = series.to_vec();
    services.store.tx(move |tx| {
        for id in &ids {
            tx.execute(
                "UPDATE series SET hidden = ?1 WHERE id = ?2",
                params![i64::from(hidden), *id as i64],
            )?;
        }
        Ok(())
    })?;
    let images_dir = services.paths.images_dir();
    let cards = services
        .store
        .read(|c| cards::cards_for(c, &images_dir, series))?;
    let n = cards.len();
    let plain = match (cards.as_slice(), hidden) {
        ([one], true) => anibeam_contract::words!("core-library-hid-one", title = &one.title),
        ([one], false) => anibeam_contract::words!("core-library-back-one", title = &one.title),
        (_, true) => anibeam_contract::words!("core-library-hid-many", count = n),
        (_, false) => anibeam_contract::words!("core-library-back-many", count = n),
    };
    let what = if hidden { "hidden" } else { "shown" };
    services.bus.say(
        Level::Info,
        Stage::Library,
        plain,
        format!("{n} series {what}"),
        EventBody::SeriesChanged { series: cards },
    );
    Ok(Reply::Ok)
}

/// Sets or clears the episode count the person gave a series (#239). For a
/// TVmaze match it is the length of the card's season, and keeps that season
/// (#283).
pub fn set_episode_count(
    services: &Services,
    series: u64,
    count: Option<u32>,
) -> Result<Reply, CoreError> {
    let count = count.filter(|n| *n > 0);
    let images_dir = services.paths.images_dir();
    let season = services
        .store
        .read(|c| cards::cards_for(c, &images_dir, &[series]))?
        .first()
        .ok_or(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        })?
        .count_season
        .filter(|_| count.is_some());
    let changed = services.store.write(move |c| {
        Ok(c.execute(
            "UPDATE series SET episodes_set = ?1, episodes_set_season = ?2 WHERE id = ?3",
            params![count.map(i64::from), season.map(i64::from), series as i64],
        )?)
    })?;
    if changed == 0 {
        return Err(CoreError::NotFound {
            what: Entity::Series,
            id: series,
        });
    }
    let cards = services
        .store
        .read(|c| cards::cards_for(c, &images_dir, &[series]))?;
    let title = cards.first().map_or_else(String::new, |c| c.title.clone());
    let what = match count {
        Some(n) => format!("{title} set to {n} episodes"),
        None => format!("{title}'s episode count cleared"),
    };
    let said = match count {
        Some(n) => {
            anibeam_contract::words!("core-library-episode-count-set", title = &title, count = n)
        }
        None => anibeam_contract::words!("core-library-episode-count-cleared", title = &title),
    };
    services.bus.say(
        Level::Info,
        Stage::Library,
        said,
        what,
        EventBody::SeriesChanged { series: cards },
    );
    Ok(Reply::Ok)
}

/// The metadata table. The counts are over the visible set, so they answer
/// "how many of what you can see", and only this call reveals hidden rows.
pub fn list_metadata(
    services: &Services,
    filter: MetadataFilter,
    query: &str,
    reveal_hidden: bool,
) -> Result<Reply, CoreError> {
    let images_dir = services.paths.images_dir();
    let now = time::now();
    let visible: Vec<MetadataRow> = services.store.read(|c| {
        let snap = Snapshot::load(c, &images_dir, now, None)?;
        Ok(snap
            .series
            .iter()
            .filter(|r| reveal_hidden || !r.hidden)
            .filter_map(|r| snap.metadata_row(r.id))
            .collect())
    })?;

    let counts = FilterCounts {
        all: visible.len() as u64,
        series: visible.iter().filter(|r| !is_movie(&r.series)).count() as u64,
        movies: visible.iter().filter(|r| is_movie(&r.series)).count() as u64,
        missing_files: visible.iter().filter(|r| r.series.missing).count() as u64,
    };

    let mut rows: Vec<MetadataRow> = visible
        .into_iter()
        .filter(|r| match filter {
            MetadataFilter::All => true,
            MetadataFilter::Series => !is_movie(&r.series),
            MetadataFilter::Movies => is_movie(&r.series),
            MetadataFilter::MissingFiles => r.series.missing,
        })
        .filter(|r| sort::matches_query(&r.series, query))
        .collect();
    rows.sort_by_key(|r| r.series.title.to_lowercase());
    Ok(Reply::Metadata { rows, counts })
}

/// A path back to what the library calls it: a series first, since a film's
/// path is both, then a file.
pub fn lookup(services: &Services, path: &str) -> Result<Reply, CoreError> {
    services.store.read(|c| {
        if let Some(series) = series_at(c, path)? {
            return Ok(Reply::Lookup {
                series: Some(series),
                file: None,
            });
        }
        match file_at(c, path)? {
            Some((file, series)) => Ok(Reply::Lookup {
                series: Some(series),
                file: Some(file),
            }),
            None => Ok(Reply::Lookup {
                series: None,
                file: None,
            }),
        }
    })
}

fn series_at(conn: &Connection, path: &str) -> Result<Option<u64>, CoreError> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM series WHERE path = ?1 ORDER BY id LIMIT 1",
            params![path],
            |r| r.get(0),
        )
        .optional()?;
    Ok(id.map(|v| v as u64))
}

fn file_at(conn: &Connection, path: &str) -> Result<Option<(u64, u64)>, CoreError> {
    let row: Option<(i64, i64)> = conn
        .query_row(
            "SELECT id, series_id FROM files WHERE path = ?1",
            params![path],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.map(|(file, series)| (file as u64, series as u64)))
}
