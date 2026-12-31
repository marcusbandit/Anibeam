//! The IMDb refresh: IMDb's rating on every card whose match leads to an
//! IMDb title, kept current by the launch.
//!
//! Two downloads, each on its own week. The links are Wikidata's map from
//! AniList and MAL ids to IMDb titles; a TVmaze or a TMDB match needs none,
//! since they name the title themselves. The ratings come from IMDb's own
//! dump, read whole and kept for the titles the `imdb_wanted` view names
//! (#2137): every linked one, so a series matched later already has its
//! rating, and those TVmaze and TMDB named. One of theirs that is new since
//! the dump was read is in neither `imdb_ratings` nor `imdb_unrated`, and
//! `fill_gap` reads the dump again for it.
//!
//! Each table is replaced whole in one transaction that also stamps it, so a
//! stamp only ever lands beside the rows it vouches for. A download that
//! fails, or that comes back too small to be the real thing, rolls back and
//! leaves the old rows exactly as they were, unstamped, and the next launch
//! asks again.
//!
//! Failures are a line in the log rather than a red job. Neither host is
//! one of the contract's providers, so there is no `CoreError::Provider`
//! to fail with, and a week-old rating on a card is still the best answer
//! there is while the network is away. A launch that reaches neither host
//! writes one Warn line, never one per download.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::settings;
use anibeam_foundation::store::sql::as_i64;
use anibeam_foundation::time;
use anibeam_library::cards;
use anibeam_library::snapshot::{ImdbPick, imdb_picks};
use anibeam_net::Fault;
use anibeam_net::imdb::{self, Dump, Ratings};
use anibeam_net::wikidata::{self, ImdbLink};

/// How old the stored dump may get before a launch asks IMDb again. IMDb
/// rebuilds it daily, but a rating does not move enough in a week for a
/// card to show it, and an unchanged dump costs a 304 anyway.
pub const RATINGS_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How old the links may get. Wikidata's anime ids change slower still.
pub const LINKS_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How long after a dump read for a new title, or one that failed, the next
/// match may ask for it again. The dump is 8 MB, so a library put right show
/// by show takes it once and the last few titles with the next.
pub const GAP_PAUSE: Duration = Duration::from_secs(30 * 60);

/// Fewer titles than this is not IMDb's dump, whatever it parsed as: the
/// real one holds about 1.7 million, and this counts what it held, not what
/// was kept of it. Replacing the table with it would empty most cards'
/// ratings for a week.
const MIN_RATINGS: u64 = 100_000;

/// Fewer links than this is a query that went wrong: the real answer is
/// close to ten thousand rows.
const MIN_LINKS: usize = 1_000;

/// What one download came to.
#[derive(Debug)]
enum Step {
    /// Not due: fetched inside its week, so nothing was asked.
    Fresh,
    /// IMDb answered 304: the stored dump is still its latest.
    Unchanged,
    /// Replaced whole: how many rows went in, and the series whose IMDb
    /// title, rating or votes moved with them.
    Replaced { rows: u64, changed: Vec<u64> },
    /// Nothing written, for this reason. The old rows stand.
    Failed(Fault),
}

/// Starts the RefreshImdb job, one at a time. The launch calls it, and so
/// does `fill_gap`.
pub fn start_refresh(services: &Arc<Services>) -> u64 {
    let owner = services.clone();
    services
        .jobs
        .clone()
        .start(JobKind::RefreshImdb, async move |ctx| {
            run(&owner, ctx).await
        })
}

/// Reads the dump again when a match just named a title it was never read
/// for, so the card has its rating now rather than after the next launch.
/// Not within `GAP_PAUSE` of the last such read: those titles come with the
/// next match, refresh or launch after it. A library that never read the
/// dump is left to the launch. The job it started, if it did.
pub fn fill_gap(services: &Arc<Services>) -> Option<u64> {
    let gap = services.store.read(|c| {
        let fetched: Option<i64> = settings::get(c, settings::IMDB_RATINGS_FETCHED_AT)?;
        let tried = settings::get(c, settings::IMDB_RATINGS_TRIED_AT)?;
        Ok(fetched.is_some() && due(tried, time::now_secs(), GAP_PAUSE) && has_gap(c)?)
    });
    match gap {
        Ok(true) => Some(start_refresh(services)),
        Ok(false) => None,
        Err(e) => {
            tracing::warn!("whether an IMDb rating is missing could not be read: {e}");
            None
        }
    }
}

/// Whether a wanted title is one the dump was never read for.
fn has_gap(conn: &Connection) -> Result<bool, CoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM imdb_wanted
                         WHERE id NOT IN (SELECT id FROM imdb_ratings)
                           AND id NOT IN (SELECT id FROM imdb_unrated))",
        [],
        |r| r.get(0),
    )?)
}

async fn run(services: &Services, ctx: &JobCtx) -> Result<Finished, CoreError> {
    let now = time::now_secs();
    let (links_at, ratings_at, tried_at, since) = services
        .store
        .write_async(move |c| {
            let links_at = settings::get::<i64>(c, settings::IMDB_LINKS_FETCHED_AT)?;
            let ratings_at = settings::get::<i64>(c, settings::IMDB_RATINGS_FETCHED_AT)?;
            let tried_at = settings::get::<i64>(c, settings::IMDB_RATINGS_TRIED_AT)?;
            // Before anything is asked for: an answer that cannot be saved
            // ends the job, and must not be asked for again by every match.
            if due(links_at, now, LINKS_TTL)
                || due(ratings_at, now, RATINGS_TTL)
                || (due(tried_at, now, GAP_PAUSE) && has_gap(c)?)
            {
                settings::set(c, settings::IMDB_RATINGS_TRIED_AT, &now)?;
            }
            let since = settings::get::<String>(c, settings::IMDB_RATINGS_LAST_MODIFIED)?;
            Ok((links_at, ratings_at, tried_at, since))
        })
        .await?;

    let links = if due(links_at, now, LINKS_TTL) {
        ctx.checkpoint()?;
        ctx.progress(
            0,
            None,
            &anibeam_contract::i18n::tr("core-metadata-progress-imdb-links", &[]),
        );
        refresh_links(services, now).await?
    } else {
        Step::Fresh
    };
    let gap = services.store.read(has_gap)?;
    let weekly = due(ratings_at, now, RATINGS_TTL);
    let ratings = if weekly || (gap && due(tried_at, now, GAP_PAUSE)) {
        ctx.checkpoint()?;
        ctx.progress(
            0,
            None,
            &anibeam_contract::i18n::tr("core-metadata-progress-imdb-ratings", &[]),
        );
        // The stored date vouches for the titles read back then, so a new
        // one needs the dump itself, changed or not.
        refresh_ratings(services, since.filter(|_| !gap), now).await?
    } else {
        Step::Fresh
    };
    // A week's own refresh that went well holds no later title back.
    let filled = !weekly && !matches!(ratings, Step::Fresh);
    if !filled
        && ![&links, &ratings]
            .iter()
            .any(|s| matches!(s, Step::Failed(_)))
    {
        services
            .store
            .write_async(move |c| match tried_at {
                Some(at) => settings::set(c, settings::IMDB_RATINGS_TRIED_AT, &at),
                None => settings::remove(c, settings::IMDB_RATINGS_TRIED_AT),
            })
            .await?;
    }

    let mut changed: Vec<u64> = [&links, &ratings]
        .into_iter()
        .filter_map(|step| match step {
            Step::Replaced { changed, .. } => Some(changed.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    changed.sort_unstable();
    changed.dedup();
    if !changed.is_empty() {
        let dir = services.paths.images_dir();
        let ids = changed.clone();
        let cards = services
            .store
            .write_async(move |c| cards::cards_for(c, &dir, &ids))
            .await?;
        ctx.changed_all(cards);
    }
    Ok(finished(&links, &ratings, changed.len()))
}

/// Never fetched, or fetched longer ago than the window.
fn due(at: Option<i64>, now: i64, ttl: Duration) -> bool {
    let ttl = i64::try_from(ttl.as_secs()).unwrap_or(i64::MAX);
    at.is_none_or(|at| now.saturating_sub(at) >= ttl)
}

/// The one line the job ends on. Debug when nothing was due or IMDb had
/// nothing new, since every launch runs this; Info when something came
/// down; Warn when a download failed, whatever else happened beside it.
fn finished(links: &Step, ratings: &Step, changed: usize) -> Finished {
    let mut parts: Vec<String> = Vec::new();
    for (what, step) in [("IMDb ratings", ratings), ("IMDb links", links)] {
        match step {
            Step::Fresh => {}
            Step::Unchanged => parts.push(format!("{what} unchanged")),
            Step::Replaced { rows, .. } => parts.push(format!("{what} updated, {rows} rows")),
            Step::Failed(fault) => parts.push(format!("{what} not refreshed: {fault}")),
        }
    }
    let failed = [links, ratings]
        .iter()
        .any(|s| matches!(s, Step::Failed(_)));
    let replaced = [links, ratings]
        .iter()
        .any(|s| matches!(s, Step::Replaced { .. }));
    let level = if failed {
        Level::Warn
    } else if replaced {
        Level::Info
    } else {
        Level::Debug
    };
    let message = if parts.is_empty() {
        "IMDb ratings are current".to_string()
    } else if replaced {
        format!("{} ({changed} series changed)", parts.join("; "))
    } else {
        parts.join("; ")
    };
    Finished {
        plain: None,
        level,
        message,
        body: EventBody::Notice,
    }
}

/// Wikidata's links, replaced whole.
async fn refresh_links(services: &Services, now: i64) -> Result<Step, CoreError> {
    let links = match wikidata::imdb_links(services.http.as_ref()).await {
        Ok(links) => links,
        Err(fault) => return Ok(Step::Failed(fault)),
    };
    if links.len() < MIN_LINKS {
        return Ok(Step::Failed(Fault::Refused(format!(
            "Wikidata answered with {} links, short of the {MIN_LINKS} it holds",
            links.len()
        ))));
    }
    services
        .store
        .tx_async(move |tx| replace_links(tx, &links, now))
        .await
}

fn replace_links(tx: &Transaction, links: &[ImdbLink], now: i64) -> Result<Step, CoreError> {
    let before = imdb_picks(tx, None)?;
    tx.execute("DELETE FROM imdb_links", [])?;
    {
        // The same id can sit on two Wikidata items naming one title, so
        // a repeat is dropped rather than failing the key.
        let mut insert = tx.prepare(
            "INSERT OR IGNORE INTO imdb_links (provider, provider_id, imdb) VALUES (?1, ?2, ?3)",
        )?;
        for link in links {
            insert.execute(params![
                link.provider.as_str(),
                as_i64(link.provider_id),
                as_i64(link.imdb)
            ])?;
        }
    }
    settings::set(tx, settings::IMDB_LINKS_FETCHED_AT, &now)?;
    let after = imdb_picks(tx, None)?;
    Ok(Step::Replaced {
        rows: links.len() as u64,
        changed: moved(&before, &after),
    })
}

/// IMDb's dump, asked for only if it changed since the one stored.
async fn refresh_ratings(
    services: &Services,
    since: Option<String>,
    now: i64,
) -> Result<Step, CoreError> {
    match imdb::fetch(services.http.as_ref(), since.as_deref()).await {
        Err(fault) => Ok(Step::Failed(fault)),
        // Still the dump the table holds, so only the clock moves.
        Ok(Dump::Unchanged) => {
            services
                .store
                .write_async(move |c| settings::set(c, settings::IMDB_RATINGS_FETCHED_AT, &now))
                .await?;
            Ok(Step::Unchanged)
        }
        Ok(Dump::Fresh { gz, last_modified }) => {
            services
                .store
                .write_async(move |c| replace_ratings(c, &gz, last_modified.as_deref(), now))
                .await
        }
    }
}

/// The dump into the table, decompressed and parsed row by row, so its 1.7
/// million never sit in memory at once. Only the wanted titles are kept, and
/// those the dump has no rating for are written down as such. It holds the
/// writer for the second that takes.
///
/// The transaction is opened here rather than through `Store::tx` because
/// a dump that turns out wrong is an answer, not a storage failure: the
/// transaction is dropped, which rolls the delete back, and the job hears
/// a `Step::Failed` while the old table stands.
fn replace_ratings(
    conn: &mut Connection,
    gz: &[u8],
    last_modified: Option<&str>,
    now: i64,
) -> Result<Step, CoreError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let before = imdb_picks(&tx, None)?;
    let mut wanted: HashSet<i64> = tx
        .prepare("SELECT id FROM imdb_wanted")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    tx.execute_batch("DELETE FROM imdb_ratings; DELETE FROM imdb_unrated;")?;
    let (held, rows) = {
        let ratings = match Ratings::new(gz) {
            Ok(ratings) => ratings,
            Err(fault) => return Ok(Step::Failed(fault)),
        };
        let mut insert = tx.prepare(
            "INSERT OR REPLACE INTO imdb_ratings (id, rating, votes) VALUES (?1, ?2, ?3)",
        )?;
        let (mut held, mut rows) = (0u64, 0u64);
        for rating in ratings {
            let rating = match rating {
                Ok(rating) => rating,
                Err(fault) => return Ok(Step::Failed(fault)),
            };
            held += 1;
            let id = as_i64(rating.id);
            if wanted.remove(&id) {
                insert.execute(params![id, rating.tenths, as_i64(rating.votes)])?;
                rows += 1;
            }
        }
        let mut insert = tx.prepare("INSERT INTO imdb_unrated (id) VALUES (?1)")?;
        for unrated in wanted {
            insert.execute([unrated])?;
        }
        (held, rows)
    };
    if held < MIN_RATINGS {
        return Ok(Step::Failed(Fault::Refused(format!(
            "the IMDb dump held {held} titles, short of the {MIN_RATINGS} a real one holds"
        ))));
    }
    settings::set(&tx, settings::IMDB_RATINGS_FETCHED_AT, &now)?;
    // A dump served without a date cannot be asked about by date, so the
    // old one goes rather than vouching for rows it never saw.
    match last_modified {
        Some(at) => settings::set(&tx, settings::IMDB_RATINGS_LAST_MODIFIED, &at)?,
        None => settings::remove(&tx, settings::IMDB_RATINGS_LAST_MODIFIED)?,
    }
    let after = imdb_picks(&tx, None)?;
    tx.commit()?;
    Ok(Step::Replaced {
        rows,
        changed: moved(&before, &after),
    })
}

/// Every series whose pick differs between the two reads: a title gained,
/// lost or swapped, or the same title with a new rating or vote count.
fn moved(before: &HashMap<u64, ImdbPick>, after: &HashMap<u64, ImdbPick>) -> Vec<u64> {
    let mut ids: Vec<u64> = before
        .keys()
        .chain(after.keys())
        .copied()
        .filter(|id| before.get(id) != after.get(id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(id: u64, rating: Option<u32>, votes: Option<u64>) -> ImdbPick {
        ImdbPick { id, rating, votes }
    }

    #[test]
    fn only_a_pick_that_differs_counts_as_moved() {
        let before = HashMap::from([
            (1, pick(10, Some(80), Some(100))),
            (2, pick(20, Some(70), Some(50))),
            (3, pick(30, None, None)),
            (4, pick(40, Some(60), Some(9))),
        ]);
        let after = HashMap::from([
            (1, pick(10, Some(80), Some(100))),
            (2, pick(20, Some(70), Some(51))),
            (3, pick(30, Some(55), Some(3))),
            (5, pick(50, Some(90), Some(1))),
        ]);
        assert_eq!(moved(&before, &after), vec![2, 3, 4, 5]);
        assert!(moved(&after, &after).is_empty());
    }
}
