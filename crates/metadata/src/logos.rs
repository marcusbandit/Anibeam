//! A show's clear logos (#1470, #1576), from the sources that say which
//! language each one is in, kept per TheTVDB series in `show_logos`, so two
//! seasons of one series share them. fanart.tv is asked first, when this
//! build has its key and fanart.tv is not down; TheTVDB's own pages
//! (`anibeam_net::tvdb`) for a show fanart.tv has no logo for (#1571). The
//! series page picks among all of them and ani.zip's by language first,
//! then fanart.tv's, TheTVDB's and ani.zip's in that order.
//!
//! `logo_asks` says when each source was last asked about a series. An
//! answer with a logo is trusted for `KEEP`; one without for `BARE_KEEP`,
//! since new seasons get theirs a few weeks in. It asks when a match fetches
//! the show's artwork, when the airing refresh asks ani.zip again, and once
//! at launch for the shows owed an ask, never on a timer. A failure writes
//! nothing, so the show keeps the logo it had.
//!
//! A TVmaze show is asked about the same way (#1651): TVmaze names its
//! TheTVDB id itself, so its ask needs no ani.zip, and it is asked after a
//! match, after each airing refresh, and at launch when it is owed one.

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::Metadata;
use crate::anizip;
use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::services::Services;
use anibeam_foundation::store::sql::as_i64;
use anibeam_foundation::sync::recover;

/// How long an answer with a logo is trusted.
pub const KEEP: i64 = 180 * 86_400;

/// How long an answer without one is trusted: new seasons get theirs a few
/// weeks in.
pub const BARE_KEEP: i64 = 14 * 86_400;

/// Where the person's own fanart.tv key is kept in the secret store.
pub const FANART_KEY: &str = "fanart.client_key";

/// Where a show's logos come from, as `show_logos.source` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Fanart,
    Tvdb,
}

impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Source::Fanart => "fanart",
            Source::Tvdb => "tvdb",
        }
    }
}

/// A show whose logos are asked about: an AniList entry, whose TheTVDB
/// series ani.zip maps, or a TVmaze show, which names its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Show {
    Anilist(u64),
    Tvmaze(u64),
}

/// The TheTVDB series behind `show`, when one is known.
fn tvdb_of(conn: &Connection, show: Show) -> Result<Option<u64>, CoreError> {
    let found: Option<i64> = match show {
        Show::Anilist(id) => conn.query_row(
            "SELECT tvdb_id FROM anizip_shows WHERE anilist_id = ?1 AND found = 1",
            params![as_i64(id)],
            |r| r.get(0),
        ),
        Show::Tvmaze(id) => conn.query_row(
            "SELECT thetvdb FROM tvmaze_shows WHERE id = ?1",
            params![as_i64(id)],
            |r| r.get(0),
        ),
    }
    .optional()?
    .flatten();
    Ok(found.filter(|v| *v > 0).map(|v| v as u64))
}

/// One ask: a source, about a TheTVDB series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub tvdb_id: u64,
    pub source: Source,
}

/// Whether `ask`'s source has a logo for its series that the image cache
/// did not turn away as a card.
fn has_logo(conn: &Connection, ask: Ask) -> Result<bool, CoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM show_logos l WHERE l.tvdb_id = ?1 AND l.source = ?2
            AND NOT EXISTS (SELECT 1 FROM logo_checks v WHERE v.url = l.url AND v.verdict = 0))",
        params![as_i64(ask.tvdb_id), ask.source.as_str()],
        |r| r.get(0),
    )?)
}

/// How long `ask`'s last answer is trusted.
fn keep(conn: &Connection, ask: Ask) -> Result<i64, CoreError> {
    Ok(if has_logo(conn, ask)? {
        KEEP
    } else {
        BARE_KEEP
    })
}

/// Whether `ask` was never made, or longer than `keep` ago.
fn stale(conn: &Connection, ask: Ask, now: i64) -> Result<bool, CoreError> {
    let at: Option<i64> = conn
        .query_row(
            "SELECT fetched_at FROM logo_asks WHERE tvdb_id = ?1 AND source = ?2",
            params![as_i64(ask.tvdb_id), ask.source.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match at {
        Some(at) => now.saturating_sub(at) >= keep(conn, ask)?,
        None => true,
    })
}

/// The ask `show` is owed, if any: it maps to a TheTVDB series (through
/// ani.zip for an AniList entry, by TVmaze's own id for a TVmaze show), and
/// fanart.tv, when `fanart` says it can be asked, has a stale answer for
/// it; else, for a show with no logo from fanart.tv, TheTVDB has. TheTVDB
/// waits for fanart.tv's answer while fanart.tv can be asked.
pub fn owed(
    conn: &Connection,
    show: Show,
    now: i64,
    fanart: bool,
) -> Result<Option<Ask>, CoreError> {
    let Some(tvdb_id) = tvdb_of(conn, show)? else {
        return Ok(None);
    };
    let ask = |source| Ask { tvdb_id, source };
    if fanart && stale(conn, ask(Source::Fanart), now)? {
        return Ok(Some(ask(Source::Fanart)));
    }
    let bare = !has_logo(conn, ask(Source::Fanart))?;
    Ok((bare && stale(conn, ask(Source::Tvdb), now)?).then_some(ask(Source::Tvdb)))
}

fn stamp(tx: &Transaction, ask: Ask, at: i64) -> Result<(), CoreError> {
    tx.execute(
        "INSERT INTO logo_asks (tvdb_id, source, fetched_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(tvdb_id, source) DO UPDATE SET fetched_at = excluded.fetched_at",
        params![as_i64(ask.tvdb_id), ask.source.as_str(), at],
    )?;
    Ok(())
}

/// Writes `ask`'s answer: its logos as (url, language), best first, in place
/// of the ones it gave before, and the ask stamped.
pub fn write(
    tx: &Transaction,
    ask: Ask,
    logos: &[(String, Option<String>)],
    now: i64,
) -> Result<(), CoreError> {
    let (tvdb, source) = (as_i64(ask.tvdb_id), ask.source.as_str());
    tx.execute(
        "DELETE FROM show_logos WHERE tvdb_id = ?1 AND source = ?2",
        params![tvdb, source],
    )?;
    let mut insert = tx.prepare(
        "INSERT OR IGNORE INTO show_logos (tvdb_id, source, url, lang, rank) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (rank, (url, lang)) in logos.iter().enumerate() {
        insert.execute(params![tvdb, source, url, lang, rank as i64])?;
    }
    stamp(tx, ask, now)
}

impl Metadata {
    /// When `source` last failed as a whole.
    fn outage(&self, source: Source) -> &Mutex<Option<Instant>> {
        match source {
            Source::Fanart => &self.fanart_outage,
            Source::Tvdb => &self.tvdb_outage,
        }
    }

    /// Whether `source` failed inside the outage window, when it is not asked.
    fn down(&self, source: Source) -> bool {
        recover(self.outage(source)).is_some_and(|at| at.elapsed() < crate::OUTAGE_WINDOW)
    }

    /// Whether fanart.tv may be asked now: this build has its key and it is
    /// not down. While it may not, TheTVDB is asked in its place.
    fn fanart_on(&self) -> bool {
        self.net.fanart.enabled() && !self.down(Source::Fanart)
    }
}

/// The person's own fanart.tv key, off the runtime: the keyring may block.
async fn client_key(services: &Arc<Services>) -> Option<String> {
    let owner = services.clone();
    let read = services
        .handle
        .spawn_blocking(move || owner.secrets().get(FANART_KEY, None))
        .await;
    read.ok()?.ok()?.map(|(key, _)| key)
}

/// `ask`'s source's logos of its series, as (url, language), best first.
async fn fetch(metadata: &Metadata, ask: Ask) -> Result<Vec<(String, Option<String>)>, CoreError> {
    Ok(match ask.source {
        Source::Fanart => {
            let key = client_key(&metadata.services).await;
            let logos = metadata
                .net
                .fanart
                .logos(ask.tvdb_id, key.as_deref())
                .await?;
            logos.into_iter().map(|l| (l.url, l.lang)).collect()
        }
        Source::Tvdb => {
            let logos = metadata.net.tvdb.logos(ask.tvdb_id).await?;
            logos.into_iter().map(|l| (l.url, l.lang)).collect()
        }
    })
}

/// Asks about `show`'s logos while it is owed an ask: fanart.tv, then
/// TheTVDB when fanart.tv had none for it or turned this client away. True
/// when it wrote logos the page may draw.
pub async fn run(metadata: &Metadata, show: Show) -> Result<bool, CoreError> {
    let store = &metadata.services.store;
    let mut wrote = false;
    for _ in 0..2 {
        let now = anibeam_foundation::time::now_secs();
        let fanart = metadata.fanart_on();
        let Some(ask) = store.read(move |c| owed(c, show, now, fanart))? else {
            break;
        };
        if metadata.down(ask.source) {
            break;
        }
        match fetch(metadata, ask).await {
            // An answer with none leaves the logos an earlier one gave, in
            // case the source only failed to list them, and waits for `keep`.
            Ok(logos) if logos.is_empty() => {
                store.tx_async(move |tx| stamp(tx, ask, now)).await?;
            }
            Ok(logos) => {
                store
                    .tx_async(move |tx| write(tx, ask, &logos, now))
                    .await?;
                wrote = true;
            }
            Err(e) => {
                tracing::debug!("{:?}'s logos for {show:?} did not read: {e}", ask.source);
                if turned_away(&e) {
                    // Down, or turning this client away (a bot check, a bad
                    // key): nothing is asked of it for a while, and a
                    // fanart.tv that is hands the show to TheTVDB.
                    *recover(metadata.outage(ask.source)) = Some(Instant::now());
                    if ask.source == Source::Fanart {
                        continue;
                    }
                    break;
                }
                // A refusal for this series alone (a 410, a 400) is asked
                // again only after `KEEP`, whatever `keep` says, and the
                // series' logos stay as they are.
                let ahead = KEEP - store.read(move |c| keep(c, ask))?;
                store
                    .tx_async(move |tx| stamp(tx, ask, now + ahead))
                    .await?;
            }
        }
    }
    Ok(wrote)
}

/// Whether a failure says the source is down or turns this client away as
/// a whole, rather than that one series was bad.
fn turned_away(e: &CoreError) -> bool {
    crate::team::is_outage(e)
        || matches!(
            e,
            CoreError::Provider {
                status: Some(401 | 403 | 451),
                ..
            }
        )
}

/// Whether the person gave their own fanart.tv key, and whether this build
/// asks fanart.tv at all, without which a key of theirs does nothing.
/// Replies `FanartKey`.
pub fn key_call(metadata: &Metadata) -> Result<Reply, CoreError> {
    Ok(Reply::FanartKey {
        saved: metadata.services.secrets().has(FANART_KEY),
        enabled: metadata.net.fanart.enabled(),
    })
}

/// Saves the person's own fanart.tv key, or removes it when `key` is empty.
/// Replies `FanartKey`.
pub fn set_key_call(metadata: &Metadata, key: &str) -> Result<Reply, CoreError> {
    let secrets = metadata.services.secrets();
    match key.trim() {
        "" => secrets.delete(FANART_KEY)?,
        key => {
            secrets.set(FANART_KEY, key)?;
        }
    }
    key_call(metadata)
}

/// Fetches the images `show` wants now. A logo that turns out to be none
/// on arrival gives way to the next, so this asks again while new urls come
/// up, a few times at most.
async fn ensure_logos(metadata: &Metadata, show: Show) {
    let mut asked: HashSet<String> = HashSet::new();
    for _ in 0..4 {
        let urls: Vec<String> = metadata
            .services
            .store
            .write_async(move |c| match show {
                Show::Anilist(id) => anizip::image_urls(c, id),
                Show::Tvmaze(id) => crate::fetch::tvmaze_image_urls(c, id),
            })
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|u| !asked.contains(u))
            .collect();
        if urls.is_empty() {
            return;
        }
        asked.extend(urls.iter().cloned());
        metadata.net.images.ensure(&urls).await;
    }
}

/// One show a job asks about: the show, the series matched to it, whose
/// cards are drawn again, and the name its progress line shows.
struct Work {
    show: Show,
    series: Vec<u64>,
    name: String,
}

/// The shows a series is matched to that are owed an ask: the AniList
/// entries, then the TVmaze shows.
fn owed_ids(conn: &Connection, now: i64, fanart: bool) -> Result<Vec<Work>, CoreError> {
    let mut stmt = conn.prepare(
        "SELECT 0, s.anilist_id, s.id, s.folder_name FROM series s
         WHERE s.provider = 'anilist' AND s.anilist_id IS NOT NULL
         UNION ALL
         SELECT 1, s.tvmaze_id, s.id, s.folder_name FROM series s
         WHERE s.provider = 'tvmaze' AND s.tvmaze_id IS NOT NULL
         ORDER BY 1, 2, 3",
    )?;
    let rows = stmt.query_map([], |r| {
        let id = r.get::<_, i64>(1)? as u64;
        let show = if r.get::<_, i64>(0)? == 0 {
            Show::Anilist(id)
        } else {
            Show::Tvmaze(id)
        };
        Ok((show, r.get::<_, i64>(2)? as u64, r.get::<_, String>(3)?))
    })?;
    let mut out: Vec<Work> = Vec::new();
    for row in rows {
        let (show, series, name) = row?;
        match out.last_mut() {
            Some(w) if w.show == show => w.series.push(series),
            _ => out.push(Work {
                show,
                series: vec![series],
                name,
            }),
        }
    }
    let mut owed_out = Vec::with_capacity(out.len());
    for w in out {
        if owed(conn, w.show, now, fanart)?.is_some() {
            owed_out.push(w);
        }
    }
    Ok(owed_out)
}

/// The series matched to `show`, and the first one's name.
fn work_of(conn: &Connection, show: Show) -> Result<Work, CoreError> {
    let (sql, id) = match show {
        Show::Anilist(id) => (
            "SELECT id, folder_name FROM series WHERE anilist_id = ?1 AND provider = 'anilist' ORDER BY id",
            id,
        ),
        Show::Tvmaze(id) => (
            "SELECT id, folder_name FROM series WHERE tvmaze_id = ?1 AND provider = 'tvmaze' ORDER BY id",
            id,
        ),
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![as_i64(id)], |r| {
        Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?))
    })?;
    let mut work = Work {
        show,
        series: Vec::new(),
        name: id.to_string(),
    };
    for (at, row) in rows.enumerate() {
        let (id, name) = row?;
        if at == 0 {
            work.name = name;
        }
        work.series.push(id);
    }
    Ok(work)
}

/// After a match, a fresh ani.zip answer or a TVmaze refresh: asks about
/// `show`'s logos in a job of its own when it is owed an ask, so nothing
/// waits on them.
pub fn follow_up(metadata: &Metadata, show: Show) -> Option<u64> {
    let now = anibeam_foundation::time::now_secs();
    let fanart = metadata.fanart_on();
    let owed_now = metadata
        .services
        .store
        .read(move |c| owed(c, show, now, fanart))
        .ok()
        .flatten()
        .is_some();
    if !owed_now {
        return None;
    }
    let this = metadata.this()?;
    let work = metadata
        .services
        .store
        .read(move |c| work_of(c, show))
        .ok()?;
    Some(start_for(&this, vec![work], false))
}

/// The launch's walk over every matched show owed an ask, unless one is
/// running or none is owed. It reads the list again before it ends, so the
/// shows ani.zip's own walk answers meanwhile get their turn too.
pub fn start(metadata: &Arc<Metadata>) -> Option<u64> {
    let now = anibeam_foundation::time::now_secs();
    let fanart = metadata.fanart_on();
    let work = metadata
        .services
        .store
        .read(move |c| owed_ids(c, now, fanart))
        .ok()?;
    if work.is_empty() || metadata.logo_walking.swap(true, Ordering::SeqCst) {
        return None;
    }
    Some(start_for(metadata, work, true))
}

/// Holds `logo_walking` up for as long as the walk's job body lives.
struct Walking(Arc<Metadata>);

impl Drop for Walking {
    fn drop(&mut self) {
        self.0.logo_walking.store(false, Ordering::SeqCst);
    }
}

fn start_for(metadata: &Arc<Metadata>, work: Vec<Work>, walk: bool) -> u64 {
    let owner = metadata.clone();
    let walking = walk.then(|| Walking(metadata.clone()));
    metadata
        .services
        .jobs
        .clone()
        .start(JobKind::RefreshAiring, move |ctx| async move {
            let _walking = walking;
            let named = ask_all(&owner, &ctx, work, walk).await?;
            Ok(Finished {
                plain: None,
                // One show after its match is no news for the log; the
                // launch walk over the library is.
                level: if named == 0 || !walk {
                    Level::Debug
                } else {
                    Level::Info
                },
                message: format!("Logos read for {named} series"),
                body: EventBody::Notice,
            })
        })
}

/// Asks about each show in turn, then, for the launch walk, about any show
/// that came to be owed meanwhile.
async fn ask_all(
    metadata: &Metadata,
    ctx: &Arc<JobCtx>,
    mut work: Vec<Work>,
    walk: bool,
) -> Result<u64, CoreError> {
    let mut named = 0u64;
    let mut tried: HashSet<Show> = HashSet::new();
    loop {
        let total = work.len() as u64;
        for (done, Work { show, series, name }) in work.into_iter().enumerate() {
            ctx.checkpoint()?;
            ctx.progress(done as u64, Some(total), &name);
            tried.insert(show);
            match run(metadata, show).await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(e) => {
                    tracing::debug!("the logo languages for {show:?} failed: {e}");
                    continue;
                }
            }
            named += 1;
            ensure_logos(metadata, show).await;
            for id in series {
                match crate::apply::card_for(&metadata.services, id).await {
                    Ok(Some(card)) => ctx.changed(card),
                    Ok(None) => {}
                    Err(e) => tracing::debug!("no card for series {id}: {e}"),
                }
            }
        }
        if !walk {
            return Ok(named);
        }
        let now = anibeam_foundation::time::now_secs();
        let fanart = metadata.fanart_on();
        work = metadata
            .services
            .store
            .read(move |c| owed_ids(c, now, fanart))
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !tried.contains(&w.show))
            .collect();
        if work.is_empty() {
            return Ok(named);
        }
    }
}
