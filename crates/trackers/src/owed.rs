//! The marks a tracker could not be told of (#2082).
//!
//! A mark that fails because the tracker is down, answers garbage or has
//! signed the person out is kept here instead of given up, and sent once the
//! tracker answers again: after the next list refresh, which is the
//! launch's, a Sync's or a sign-in's, after the next write that lands, and on
//! a timer while any are owed. Only marks are kept. A score, a status or a
//! corrected count is set by hand, and the person sees it fail. A
//! MyAnimeList account a launch signed out (#1416) is the exception
//! (`keep_for_sign_in`): how far the owner has got is kept for it, set by hand
//! or not. A score or a status set meanwhile stays off that list.
//!
//! A kept mark goes through the same write as any other, so it only ever
//! moves a list up, and one that did land before its answer was lost is
//! crossed off with nothing sent. A write asked for later on the same entry
//! waits for the mark owed before it, so the two arrive in the order they
//! were made; a count set by hand replaces it.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::Trackers;
use crate::writes::{self, Action, Targets};
use crate::{accounts, cache, on_hold};
use anibeam_contract::*;
use anibeam_foundation::jobs::{Finished, JobCtx};
use anibeam_foundation::store::settings;
use anibeam_foundation::sync::recover;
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
    /// Unix seconds: the day a finish is dated.
    pub at: i64,
    /// When the first of the marks it stands for was made, for the start.
    pub first: i64,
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
            Action::Progress { .. } => true,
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

/// Crosses off one mark that neither tracker is ever sent. The folder may have
/// been matched to another entry since, whose marks stay.
pub(crate) async fn drop_mark(
    trackers: &Trackers,
    target: &Targets,
    episode: u32,
) -> Result<(), CoreError> {
    let gone = (target.profile, target.series, target.anilist, episode);
    trackers
        .services
        .store
        .tx_async(move |tx| {
            let mut owed = list(tx)?;
            owed.retain(|o| (o.profile, o.series, o.anilist, o.episode) != gone);
            save(tx, &owed)
        })
        .await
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

/// How far the owner has got in a show, kept for the MyAnimeList account a
/// launch signed them out of (#1416): they did not choose that, are being
/// asked to sign in again, and nothing else would send it there. A mark leaves
/// a further one already kept, and a count set `by_hand` replaces it, nought
/// with nothing, unless it counts a rewatch. Once the notice is closed nothing
/// new is kept, but a lower count still takes back what was. No rewatch is
/// told apart, since the list that counted them went with the sign-in. What
/// cannot be kept is still worth sending to the trackers that are connected,
/// so a failure is only logged.
pub(crate) fn keep_for_sign_in(trackers: &Trackers, target: &Targets, episode: u32, by_hand: bool) {
    if let Err(e) = try_keep_for_sign_in(trackers, target, episode, by_hand) {
        tracing::warn!("a mark for mal could not be kept: {e}");
    }
}

fn try_keep_for_sign_in(
    trackers: &Trackers,
    target: &Targets,
    episode: u32,
    by_hand: bool,
) -> Result<(), CoreError> {
    let t = Tracker::Mal;
    if target.profile != OWNER || (target.mal.is_none() && target.anilist.is_none()) {
        return Ok(());
    }
    let target = target.clone();
    let now = time::now_secs();
    let dropped = trackers.services.store.tx(move |tx| {
        // A connected account hears of it from the write itself
        if accounts::connected_for(tx, t, OWNER)?.is_some() || (by_hand && rewatching(tx, &target)?)
        {
            return Ok(None);
        }
        let mut owed = list(tx)?;
        let at = owed.iter().position(|o| o.is_for(t, &target));
        let Some(waiting) = accounts::sign_in_again(tx)? else {
            if let Some(at) = at.filter(|at| by_hand && owed[*at].episode > episode) {
                let mut lower = owed.remove(at);
                if episode > 0 {
                    lower.episode = episode;
                    lower.again = false;
                    owed.push(lower);
                }
                save(tx, &owed)?;
            }
            return Ok(None);
        };
        let before = at.map(|at| owed.remove(at));
        let mut before = before.filter(|o| o.user == waiting.user);
        // One an older version kept past the entry's count is never sent, and
        // must not hide the ones after it (#2239)
        let mut dropped = None;
        if let Some(o) = &before
            && let Some(total) = writes::past_the_count(tx, &o.target(), o.episode)?
        {
            dropped = before.take().map(|o| (o.target(), o.episode, total));
        }
        match before {
            Some(further) if !by_hand && further.episode >= episode => owed.push(further),
            _ if episode == 0 => {}
            before => owed.push(Owed {
                profile: target.profile,
                tracker: t,
                user: waiting.user,
                series: target.series,
                anilist: target.anilist,
                mal: target.mal,
                total: target.total,
                name: target.folder_name,
                episode,
                again: false,
                kept: Kept {
                    at: now,
                    first: before.map_or(now, |o| o.kept.first),
                    repeat: None,
                },
            }),
        }
        let over = owed.len().saturating_sub(MOST);
        owed.drain(..over);
        save(tx, &owed)?;
        Ok(dropped)
    })?;
    if let Some((target, episode, total)) = dropped {
        writes::say_past_the_count(&trackers.services, &target, episode, total);
    }
    Ok(())
}

/// Whether AniList has the show on a rewatch, whose count says nothing about
/// how far the first watch got.
fn rewatching(conn: &Connection, target: &Targets) -> Result<bool, CoreError> {
    let Some(id) = target.anilist else {
        return Ok(false);
    };
    let entry = cache::cached(conn, target.profile, Tracker::Anilist, id)?;
    Ok(entry.is_some_and(|e| e.status == Some(ListStatus::Repeating)))
}

/// Puts a mark that failed again behind the others, so one its tracker can
/// never answer for does not keep the rest of the account's waiting.
async fn put_last(trackers: &Trackers, mark: Owed) -> Result<(), CoreError> {
    trackers
        .services
        .store
        .tx_async(move |tx| {
            let mut owed = list(tx)?;
            if let Some(at) = owed.iter().position(|o| *o == mark) {
                owed[at..].rotate_left(1);
                save(tx, &owed)?;
            }
            Ok(())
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
    !signed_out(e)
        && matches!(e, CoreError::Provider { status: Some(s), .. }
            if (400..500).contains(s) && !matches!(s, 403 | 408 | 429))
}

/// Whether a failure says the account has to sign in again: there is no
/// token to send, or the tracker takes it no more. AniList says that with a
/// 400.
fn signed_out(e: &CoreError) -> bool {
    match e {
        CoreError::Provider {
            status, message, ..
        } => match status {
            None => *message == crate::no_token(),
            Some(400) => message.to_lowercase().contains("invalid token"),
            Some(s) => *s == 401,
        },
        _ => false,
    }
}

/// One write to one tracker, and whether it found the account signed out.
async fn tell(
    trackers: &Trackers,
    ctx: &JobCtx,
    t: Tracker,
    target: &Targets,
    user: Option<u64>,
    action: &Action,
) -> Result<Option<TrackerOutcome>, CoreError> {
    let sent = writes::write_one(trackers, ctx, t, target, user, action).await;
    let account = (target.profile, t);
    let mut out = recover(&trackers.signed_out);
    if sent.as_ref().is_err_and(signed_out) {
        out.insert(account);
    } else {
        out.remove(&account);
    }
    drop(out);
    sent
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
/// entry first, then the write itself. The caller holds the entry's place in
/// line.
///
/// A mark is written down before it is sent and crossed off once the tracker
/// has answered for it, so an app closed while the tracker hangs still has
/// it at the next start.
pub(crate) async fn write(
    trackers: &Arc<Trackers>,
    ctx: &JobCtx,
    t: Tracker,
    target: &Targets,
    user: Option<u64>,
    action: &Action,
) -> Result<Option<TrackerOutcome>, CoreError> {
    let mut before = trackers
        .services
        .store
        .read(list)?
        .into_iter()
        .find(|o| o.is_for(t, target) && o.user == user);
    if let Some(owed) = &before {
        let covered = owed.covered_by(action);
        if !covered {
            let sent = tell(trackers, ctx, t, target, user, &owed.action()).await;
            if let Err(e) = sent
                && !lasting(&e)
            {
                return Err(e);
            }
        }
        // A lower count set by hand takes the mark back even when it does not
        // land: the person sees it fail, and must not find what they
        // corrected on their list later.
        let corrects = matches!(action, Action::Progress { progress } if *progress < owed.episode);
        if !covered || corrects {
            cross_off(trackers, t, target).await?;
            before = None;
        }
    }
    let &Action::Mark { episode, again, .. } = action else {
        let sent = tell(trackers, ctx, t, target, user, action).await;
        if before.is_some() && !sent.as_ref().is_err_and(|e| !lasting(e)) {
            cross_off(trackers, t, target).await?;
        }
        return sent;
    };

    // The same rewatch asked for twice is still the one the first try may
    // have landed, so it goes with what was known then.
    let rewatch = before.as_ref().filter(|o| again && o.again).map(|o| o.kept);
    let at = rewatch.map_or_else(time::now_secs, |k| k.at);
    let kept = Kept {
        at,
        first: before.as_ref().map_or(at, |o| o.kept.first),
        repeat: match (rewatch, again) {
            (Some(k), _) => k.repeat,
            (None, true) => trackers.services.store.read(|c| repeats(c, t, target))?,
            (None, false) => None,
        },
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
        episode,
        // Without the count there is no telling a rewatch that did land from
        // one that did not, and one too few is the lesser harm.
        again: again && kept.repeat.is_some(),
        kept,
    };
    // A mark that cannot be written down is still worth sending
    if let Err(e) = keep(trackers, mark).await {
        tracing::warn!("a mark for {} could not be kept: {e}", t.as_str());
    }
    let action = Action::Mark {
        episode,
        again,
        kept: before.map(|_| Kept {
            repeat: rewatch.and(kept.repeat),
            ..kept
        }),
    };
    let sent = tell(trackers, ctx, t, target, user, &action).await;
    if sent.as_ref().is_err_and(|e| !lasting(e)) {
        set_alarm(trackers, true);
    } else if let Err(e) = cross_off(trackers, t, target).await {
        // Left in the list, it is found to have landed the next time
        tracing::warn!("a mark for {} could not be crossed off: {e}", t.as_str());
    }
    sent
}

/// Starts sending what is owed to `asked`, in a job of its own: the
/// trackers' pace makes many marks take minutes, and a list refresh that
/// waited for them would turn away a Sync asked for meanwhile. `sweep` runs
/// On hold after it, which reads how far each show has got, and at once when
/// nothing is owed.
pub(crate) async fn start(trackers: &Arc<Trackers>, asked: Vec<Tracker>, sweep: bool) {
    let any = trackers
        .services
        .store
        .read(|c| Ok(list(c)?.iter().any(|o| asked.contains(&o.tracker))))
        .unwrap_or(false);
    if !any {
        if sweep {
            on_hold::after_refresh(trackers).await;
        }
        return;
    }
    let owner = trackers.clone();
    let jobs = trackers.services.jobs.clone();
    jobs.start(JobKind::Mark, async move |ctx| {
        let mut done = Ok(());
        for t in asked {
            done = done.and(send(&owner, ctx, t).await);
        }
        set_alarm(&owner, false);
        if sweep {
            on_hold::after_refresh(&owner).await;
        }
        done.map(|()| Finished {
            plain: None,
            level: Level::Debug,
            message: "sent what the trackers were owed".into(),
            body: EventBody::Notice,
        })
    });
}

/// Sends everything owed to one tracker, a profile's until the first one
/// that fails: another profile's account may be fine.
async fn send(trackers: &Arc<Trackers>, ctx: &JobCtx, t: Tracker) -> Result<(), CoreError> {
    let mut failing: HashSet<u64> = HashSet::new();
    for owed in trackers.services.store.read(list)? {
        if owed.tracker != t || failing.contains(&owed.profile) {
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
        let sent = tell(trackers, ctx, t, &target, row.user_id, &owed.action()).await;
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
                    failing.insert(owed.profile);
                    put_last(trackers, owed).await?;
                    continue;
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

/// The trackers with something owed to an account that can take it: still
/// connected as it was, and not waiting for a sign-in.
fn waiting(trackers: &Trackers) -> HashSet<Tracker> {
    let out = recover(&trackers.signed_out).clone();
    trackers
        .services
        .store
        .read(|c| {
            let mut found = HashSet::new();
            for o in list(c)? {
                if !out.contains(&(o.profile, o.tracker))
                    && accounts::connected_for(c, o.tracker, o.profile)?
                        .is_some_and(|row| row.user_id == o.user)
                {
                    found.insert(o.tracker);
                }
            }
            Ok(found)
        })
        .unwrap_or_default()
}

/// After a write a person asked for: a tracker it landed on gets the rest of
/// what it is owed.
pub(crate) fn after(trackers: &Arc<Trackers>, landed: &[Tracker]) {
    if landed.is_empty() {
        return;
    }
    let waiting = waiting(trackers);
    if landed.iter().any(|t| waiting.contains(t)) {
        cache::start_refresh(trackers, None, false);
    }
}

/// While anything is owed, a list refresh every so often, whose end sends
/// it: a minute from now, and then further and further apart. One wait at a
/// time, `anew` starting it over, and none once nothing is owed.
fn set_alarm(trackers: &Arc<Trackers>, anew: bool) {
    let mut alarm = recover(&trackers.owed_alarm);
    if let Some(old) = alarm.as_ref()
        && !old.is_finished()
    {
        if !anew {
            return;
        }
        old.abort();
    }
    *alarm = None;
    if waiting(trackers).is_empty() {
        return;
    }
    let mut wait = Duration::from_millis(trackers.owed_retry_ms.load(Ordering::SeqCst));
    let weak = Arc::downgrade(trackers);
    *alarm = Some(trackers.services.handle.spawn(async move {
        loop {
            tokio::time::sleep(wait).await;
            let Some(trackers) = weak.upgrade() else {
                return;
            };
            if waiting(&trackers).is_empty() {
                return;
            }
            cache::start_refresh(&trackers, None, false);
            wait = (wait * 5).min(LONGEST_WAIT);
        }
    }));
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
                first: 0,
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
        assert!(!o.covered_by(&Action::Rewatch {
            season: None,
            progress: None
        }));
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

    /// AniList turns an expired token away with a 400, which a sign-in puts
    /// right.
    #[test]
    fn a_lost_sign_in_is_not_final() {
        let expired = CoreError::provider(Provider::Anilist, Some(400), "Invalid token");
        for e in [
            expired,
            CoreError::provider(Provider::Mal, Some(401), "no"),
            accounts::tracker_error(Tracker::Mal, crate::no_token()),
        ] {
            assert!(signed_out(&e) && !lasting(&e), "{e:?}");
        }
        for status in [None, Some(400), Some(403), Some(502)] {
            let e = CoreError::provider(Provider::Anilist, status, "no");
            assert!(!signed_out(&e), "{status:?}");
        }
    }
}
