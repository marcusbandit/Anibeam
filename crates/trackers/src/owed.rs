//! The marks a tracker could not be told of (#2082).
//!
//! A mark that fails because the tracker is down, answers garbage or has
//! signed the person out is written down here instead of given up, and sent
//! once the tracker answers again: at the end of the next list refresh, which
//! is the launch's, a Sync's or a sign-in's, after the next write that lands,
//! and on a timer while any are owed. Only marks are kept. A score, a status
//! or a corrected count is set by hand, and the person sees it fail.
//!
//! A kept mark goes through the same write as any other, so it only ever
//! moves a list up, and one that did land before its answer was lost is
//! crossed off with nothing sent. A write asked for later on the same entry
//! waits for the mark owed before it, so the two arrive in the order they
//! were made; a count set by hand replaces it.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::Trackers;
use crate::writes::{self, Action, Targets};
use crate::{accounts, cache};
use anibeam_contract::*;
use anibeam_foundation::jobs::JobCtx;
use anibeam_foundation::store::settings;
use anibeam_foundation::time;
use anibeam_foundation::trust::OWNER;
use anibeam_metadata::apply::card_for;
use anibeam_metadata::fetch::message_of;

/// The longest wait between two tries.
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
/// More than anyone watches through one outage; past it the oldest go.
const MOST: usize = 500;

/// One owed mark. It carries all its write needs, so a show deleted once it
/// was watched still gets its mark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Owed {
    profile: u64,
    tracker: Tracker,
    /// The account it was meant for: another one signed in since gets nothing.
    user: Option<u64>,
    series: u64,
    anilist: Option<u64>,
    mal: Option<u64>,
    total: Option<u32>,
    name: String,
    episode: u32,
    again: bool,
    kept: Kept,
}

/// What a mark sent late knows of when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// Unix seconds: the day a start or a finish is dated.
    pub at: i64,
    /// The rewatches the list counted then, for a rewatch's finish.
    pub repeat: Option<u32>,
}

impl Owed {
    fn target(&self) -> Targets {
        Targets {
            profile: self.profile,
            series: self.series,
            anilist: self.anilist,
            mal: self.mal,
            total: self.total,
            folder_name: self.name.clone(),
        }
    }

    fn action(&self) -> Action {
        Action::Mark {
            episode: self.episode,
            again: self.again,
            kept: Some(self.kept),
        }
    }

    /// Whether this mark is for the entry a write to `target` on `t` changes.
    fn is_for(&self, t: Tracker, target: &Targets) -> bool {
        if self.tracker != t || self.profile != target.profile {
            return false;
        }
        match (self.target().id_for(t), target.id_for(t)) {
            (Some(mine), Some(theirs)) => mine == theirs,
            // A MAL id still to be looked up goes by the show's AniList id
            _ => self.anilist.is_some() && self.anilist == target.anilist,
        }
    }

    /// Whether `action` says all this mark would have.
    fn covered_by(&self, action: &Action) -> bool {
        match action {
            Action::Progress { .. } | Action::Rewatch { .. } => true,
            Action::Mark { episode, again, .. } => {
                *episode >= self.episode && (*again || !self.again)
            }
            _ => false,
        }
    }
}

fn list(conn: &Connection) -> Result<Vec<Owed>, CoreError> {
    settings::get_or_default(conn, settings::TRACKER_OWED)
}

fn save(tx: &Transaction, list: &[Owed]) -> Result<(), CoreError> {
    if list.is_empty() {
        settings::remove(tx, settings::TRACKER_OWED)
    } else {
        settings::set(tx, settings::TRACKER_OWED, &list)
    }
}

/// Writes a mark down, in place of one owed to the same entry.
async fn keep(trackers: &Trackers, mark: Owed) -> Result<(), CoreError> {
    trackers
        .services
        .store
        .tx_async(move |tx| {
            let mut owed = list(tx)?;
            let target = mark.target();
            owed.retain(|o| !o.is_for(mark.tracker, &target));
            owed.push(mark);
            let over = owed.len().saturating_sub(MOST);
            owed.drain(..over);
            save(tx, &owed)
        })
        .await
}

/// Crosses off what is owed to one entry.
async fn cross_off(trackers: &Trackers, t: Tracker, target: &Targets) -> Result<(), CoreError> {
    let target = target.clone();
    trackers
        .services
        .store
        .tx_async(move |tx| {
            let mut owed = list(tx)?;
            owed.retain(|o| !o.is_for(t, &target));
            save(tx, &owed)
        })
        .await
}

/// Whether a failure is the tracker's last word on this write. Everything
/// else may go through later: no answer, a server's own error, a pace that
/// was too fast, garbage, and an account signed out, which can be signed in
/// again.
fn lasting(e: &CoreError) -> bool {
    matches!(e, CoreError::Provider { status: Some(s), .. }
        if (400..500).contains(s) && !matches!(s, 401 | 403 | 408 | 429))
}

/// The rewatches the list last read counts for this entry.
fn repeats(conn: &Connection, t: Tracker, target: &Targets) -> Result<Option<u32>, CoreError> {
    let Some(id) = target.id_for(t) else {
        return Ok(None);
    };
    let repeat = conn
        .query_row(
            "SELECT repeat FROM tracker_entries
              WHERE tracker = ?1 AND media_id = ?2 AND profile_id = ?3",
            params![t.as_str(), id as i64, target.profile as i64],
            |r| r.get::<_, i64>(0),
        )
        .optional()?;
    Ok(repeat.and_then(|n| u32::try_from(n).ok()))
}

/// One tracker's half of a write a person asked for: what is owed to the
/// entry first, then the write itself, and a mark that fails is kept. The
/// caller holds the entry's place in line.
pub(crate) async fn write(
    trackers: &Trackers,
    ctx: &Arc<JobCtx>,
    t: Tracker,
    target: &Targets,
    user: Option<u64>,
    action: &Action,
) -> Result<Option<TrackerOutcome>, CoreError> {
    let before = trackers
        .services
        .store
        .read(list)?
        .into_iter()
        .find(|o| o.is_for(t, target) && o.user == user);
    if let Some(owed) = &before
        && !owed.covered_by(action)
    {
        let sent = writes::write_one(trackers, ctx, t, target, user, &owed.action()).await;
        if let Err(e) = sent
            && !lasting(&e)
        {
            return Err(e);
        }
        cross_off(trackers, t, target).await?;
    }
    let sent = writes::write_one(trackers, ctx, t, target, user, action).await;
    match (&sent, action) {
        (Ok(_), _) if before.is_some() => cross_off(trackers, t, target).await?,
        (Err(e), Action::Mark { episode, again, .. }) if !lasting(e) => {
            let repeat = match again {
                true => trackers.services.store.read(|c| repeats(c, t, target))?,
                false => None,
            };
            let mark = Owed {
                profile: target.profile,
                tracker: t,
                user,
                series: target.series,
                anilist: target.anilist,
                mal: target.mal,
                total: target.total,
                name: target.folder_name.clone(),
                episode: *episode,
                // Without the count there is no telling a rewatch that did
                // land from one that did not, and one too few is the lesser
                // harm.
                again: *again && repeat.is_some(),
                kept: Kept {
                    at: time::now_secs(),
                    repeat,
                },
            };
            keep(trackers, mark).await?;
        }
        _ => {}
    }
    sent
}

/// Sends everything owed to one tracker, oldest first, and stops at the
/// first sign that it is down again.
pub(crate) async fn send(
    trackers: &Arc<Trackers>,
    ctx: &Arc<JobCtx>,
    t: Tracker,
) -> Result<(), CoreError> {
    for owed in trackers.services.store.read(list)? {
        if owed.tracker != t {
            continue;
        }
        ctx.checkpoint()?;
        let Some(row) = accounts::connected_async(&trackers.services, t, owed.profile).await?
        else {
            continue;
        };
        let target = owed.target();
        let mut turn = trackers.write_line.join(&target);
        turn.come().await;
        // A write that was ahead in line may have covered this one, and a
        // show hidden since is absent from every write.
        let (still, hidden) = trackers.services.store.read(|c| {
            Ok((
                list(c)?.contains(&owed),
                writes::any_hidden(c, owed.anilist, owed.mal)?,
            ))
        })?;
        if !still {
            continue;
        }
        if hidden || row.user_id != owed.user {
            cross_off(trackers, t, &target).await?;
            continue;
        }
        let sent = writes::write_one(trackers, ctx, t, &target, row.user_id, &owed.action()).await;
        let landed = match sent {
            Ok(outcome) => outcome.is_some_and(|o| o.ok),
            Err(e) => {
                ctx.emit(
                    Level::Debug,
                    format!(
                        "{} still owed episode {} of {}: {}",
                        t.as_str(),
                        owed.episode,
                        owed.name,
                        message_of(&e)
                    ),
                    EventBody::Notice,
                );
                if !lasting(&e) {
                    return Ok(());
                }
                false
            }
        };
        cross_off(trackers, t, &target).await?;
        if !landed || owed.profile != OWNER {
            continue;
        }
        if let Some(sites) = writes::sites_of([t].into_iter()) {
            ctx.say(
                Level::Info,
                anibeam_contract::words!(
                    "core-trackers-marked",
                    episode = owed.episode,
                    show = &owed.name,
                    sites = sites
                ),
                format!(
                    "Marked episode {} of {}, kept from before",
                    owed.episode, owed.name
                ),
                EventBody::Notice,
            );
        }
        if let Some(card) = card_for(&trackers.services, owed.series).await? {
            ctx.changed(card);
        }
    }
    Ok(())
}

/// After a write a person asked for: a tracker that just answered gets the
/// rest of what it is owed, and anything still owed is tried later.
pub(crate) async fn after(trackers: &Arc<Trackers>, outcomes: &[TrackerOutcome]) {
    let Ok(owed) = trackers.services.store.read(list) else {
        return;
    };
    let answered = outcomes
        .iter()
        .filter(|o| o.ok)
        .any(|o| owed.iter().any(|m| m.tracker == o.tracker));
    if answered {
        cache::start_refresh(trackers, None, false);
    }
    try_later(trackers);
}

/// While anything is owed, a list refresh every so often, whose end sends
/// it: a minute from now, and then further and further apart. One wait at a
/// time, and none once nothing is owed.
pub(crate) fn try_later(trackers: &Arc<Trackers>) {
    let any = |trackers: &Trackers| {
        trackers
            .services
            .store
            .read(|c| Ok(!list(c)?.is_empty()))
            .unwrap_or(false)
    };
    if !any(trackers) || trackers.owed_waiting.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut wait = Duration::from_millis(trackers.owed_retry_ms.load(Ordering::SeqCst));
    let weak = Arc::downgrade(trackers);
    trackers.services.handle.spawn(async move {
        loop {
            tokio::time::sleep(wait).await;
            let Some(trackers) = weak.upgrade() else {
                return;
            };
            if !any(&trackers) {
                trackers.owed_waiting.store(false, Ordering::SeqCst);
                // One kept between the look and the store found the wait
                // taken, so it is looked for once more.
                try_later(&trackers);
                return;
            }
            cache::start_refresh(&trackers, None, false);
            wait = (wait * 5).min(LONGEST_WAIT);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owed() -> Owed {
        Owed {
            profile: OWNER,
            tracker: Tracker::Mal,
            user: Some(1),
            series: 7,
            anilist: Some(10),
            mal: Some(20),
            total: Some(12),
            name: "Example Show".into(),
            episode: 6,
            again: false,
            kept: Kept {
                at: 0,
                repeat: None,
            },
        }
    }

    fn mark(episode: u32) -> Action {
        Action::Mark {
            episode,
            again: false,
            kept: None,
        }
    }

    /// The entry is the tracker's own, whichever series wrote to it, and a
    /// MAL id not found yet goes by the show.
    #[test]
    fn a_mark_is_owed_to_one_entry() {
        let o = owed();
        let same = Targets {
            series: 8,
            anilist: None,
            ..o.target()
        };
        assert!(o.is_for(Tracker::Mal, &same));
        assert!(!o.is_for(Tracker::Anilist, &same));
        assert!(!o.is_for(
            Tracker::Mal,
            &Targets {
                profile: 2,
                ..same.clone()
            }
        ));
        let mut unfound = owed();
        unfound.mal = None;
        assert!(unfound.is_for(Tracker::Mal, &o.target()));
        assert!(!unfound.is_for(Tracker::Mal, &same));
    }

    /// Only a write that says as much replaces the mark.
    #[test]
    fn what_covers_a_mark() {
        let o = owed();
        assert!(o.covered_by(&mark(6)));
        assert!(!o.covered_by(&mark(5)));
        assert!(o.covered_by(&Action::Progress { progress: 2 }));
        assert!(!o.covered_by(&Action::Score { score: 8.0 }));
        let rewatch = Owed {
            again: true,
            ..owed()
        };
        assert!(!rewatch.covered_by(&mark(6)));
    }

    #[test]
    fn a_refusal_is_final_and_an_outage_is_not() {
        let said = |status| CoreError::provider(Provider::Anilist, status, "no");
        for s in [
            None,
            Some(401),
            Some(403),
            Some(408),
            Some(429),
            Some(500),
            Some(502),
        ] {
            assert!(!lasting(&said(s)), "{s:?}");
        }
        for s in [400, 404, 422] {
            assert!(lasting(&said(Some(s))), "{s}");
        }
    }
}
