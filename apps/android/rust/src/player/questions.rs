//! The two questions the player asks about the show (#1997), as the desktop's player does:
//! whether an episode of a show already finished is a rewatch (#1915), and a score once the
//! last episode is marked. The rating holds the next episode back until it is answered.

use std::time::Duration;

use anibeam_core::{Call, Core, Reply, SkipKind, TrackerOutcome};

use super::shown::RateAsk;
use super::{NOTICE_FOR, Player, State, after, change, neighbour, word};

/// The rewatch question goes by itself this long after the episode shows, unpressed.
const REWATCH_FOR: Duration = Duration::from_secs(8);
/// The rating prompt goes by itself this long after it came, unless the score sheet is open,
/// as the desktop's does; the next episode it held back goes then.
const RATE_FOR: Duration = Duration::from_secs(15);
/// A pressed rewatch shows its check this long.
const CHECK_FOR: Duration = Duration::from_millis(900);

/// What the rewatch question would start: the episode it counts from.
#[derive(Clone, Debug)]
pub(super) struct Rewatch {
    series: u64,
    number: f64,
    season: Option<u32>,
    started: bool,
    /// Its time to go runs: the episode shows.
    armed: bool,
}

/// A show whose last episode was marked, until it is rated or put off.
#[derive(Clone, Debug)]
pub(super) struct Rate {
    series: u64,
    title: String,
}

/// The episode counts as watched from its ending or 85 percent on: a rewatch started after
/// that would be one behind.
fn counted(p: &Player) -> bool {
    let d = p.rules.duration;
    if d <= 0.0 {
        return false;
    }
    let from = p
        .rules
        .windows
        .iter()
        .filter(|w| w.kind == SkipKind::Outro)
        .fold(d * 0.85, |from, w| from.min(w.start));
    p.rules.position >= from
}

/// The rewatch question as the page shows it: `true` once pressed.
pub(super) fn rewatch_shown(p: &Player) -> Option<bool> {
    p.rewatch
        .as_ref()
        .filter(|r| p.rules.loaded && (r.started || !counted(p)))
        .map(|r| r.started)
}

/// The rating prompt as the page shows it: the show's title when another show is on by now,
/// none for the one playing, or the one still on while the next opens.
pub(super) fn rate_shown(st: &State) -> Option<RateAsk> {
    let r = st.rate.as_ref()?;
    let here = match &st.player {
        Some(p) => Some(p.session.series),
        None if st.opening.is_some() => st.was,
        None => None,
    };
    Some(RateAsk {
        series: r.series,
        title: if here == Some(r.series) {
            String::new()
        } else {
            r.title.clone()
        },
    })
}

/// Reads the series of the episode that just opened, for its number and whether it asks
/// about a rewatch. The question comes once for a run of episodes, which an episode a page
/// opened starts anew (`open`).
pub(super) fn read(core: &Core, session: u64, series: u64, file: u64) {
    let detail = match core.call(Call::GetSeries { series }) {
        Ok(Reply::SeriesDetail { detail }) => detail,
        _ => return,
    };
    let ep = detail.episodes.iter().find(|e| e.file == file);
    let number = ep.map(|e| e.number);
    let asks = ep.is_some() && detail.asks_rewatch.contains(&file);
    let season = ep.and_then(|e| e.season);
    change(|st| {
        let run = st.run;
        let Some(p) = st.player.as_mut().filter(|p| p.session.session == session) else {
            return;
        };
        p.number = number;
        let finale = number
            .filter(|_| p.session.is_last_episode)
            .map(|n| (series, p.session.series_title.clone(), n.floor() as u32));
        if finale.is_some() {
            st.finale = finale;
        }
        let Some(p) = st.player.as_mut() else { return };
        if !asks {
            st.run = None;
            return;
        }
        if run != Some(series) && !counted(p) {
            p.rewatch = number.map(|number| Rewatch {
                series,
                number,
                season,
                started: false,
                armed: false,
            });
            arm(p);
        }
        st.run = Some(series);
    });
}

/// Starts the rewatch question's time to go once the episode shows, as the desktop's card
/// counts from the picture, not from the open.
pub(super) fn arm(p: &mut Player) {
    let Some(r) = p.rewatch.as_mut().filter(|r| !r.armed) else {
        return;
    };
    if !p.rules.loaded {
        return;
    }
    r.armed = true;
    let session = p.session.session;
    after(REWATCH_FOR, move || {
        change(|st| {
            if let Some(p) = st.player.as_mut()
                && p.session.session == session
                && p.rewatch.as_ref().is_some_and(|r| !r.started)
            {
                p.rewatch = None;
            }
        })
    });
}

/// The rewatch question was pressed: the rewatch starts from this episode.
pub(super) fn start_rewatch(core: &Core) {
    let asked = change(|st| {
        let p = st.player.as_mut()?;
        let r = p.rewatch.as_mut().filter(|r| !r.started)?;
        r.started = true;
        Some((p.session.session, r.series, r.number, r.season))
    });
    let Some((session, series, episode, season)) = asked else {
        return;
    };
    let done = core.call(Call::StartRewatch {
        series,
        episode,
        season,
    });
    match done {
        Ok(_) => after(CHECK_FOR, move || {
            change(|st| {
                gone(st, session);
            })
        }),
        Err(e) => change(|st| {
            if let Some(p) = gone(st, session) {
                p.flash(e.to_string(), None, NOTICE_FOR);
            }
        }),
    }
}

/// The rewatch question of `session` goes.
fn gone(st: &mut State, session: u64) -> Option<&mut Player> {
    let p = st
        .player
        .as_mut()
        .filter(|p| p.session.session == session)?;
    p.rewatch = None;
    Some(p)
}

/// A mark landed: the last episode of the show playing now asks for a score.
pub(super) fn marked(series: u64, episode: u32, outcomes: &[TrackerOutcome]) {
    if !outcomes.iter().any(|o| o.ok) {
        return;
    }
    change(|st| {
        // The finale played here, which may have given way to the next season by now
        let this = st
            .finale
            .as_ref()
            .is_some_and(|(s, _, n)| *s == series && *n == episode);
        let Some((series, title, _)) = st.finale.take().filter(|_| this) else {
            return;
        };
        if let Some(p) = st.player.as_mut()
            && p.session.series == series
        {
            p.rewatch = None;
        }
        st.rate = Some(Rate { series, title });
        expire(st);
    });
}

/// Starts the rating prompt's time to go again.
fn expire(st: &mut State) {
    st.rate_gen += 1;
    let gen_ = st.rate_gen;
    after(RATE_FOR, move || {
        let gone = change(|st| {
            let due = st.rate_gen == gen_ && !st.picking && st.rate.is_some();
            if due {
                st.rate = None;
            }
            due
        });
        if gone && let Some(core) = crate::open::opened() {
            go_on(core);
        }
    });
}

/// The score sheet opened or closed over the prompt: open, the prompt waits; closed without a
/// score, its time to go starts over.
pub(super) fn picking(open: bool) {
    change(|st| {
        st.picking = open;
        if !open && st.rate.is_some() {
            expire(st);
        }
    });
}

/// The score picked for `series` on the sheet the rating prompt opened, or none for a score
/// taken away. The prompt may have gone while the sheet was open; the score goes all the same.
pub(super) fn rate(core: &Core, series: u64, score: Option<f64>) {
    change(|st| {
        if st.rate.as_ref().is_some_and(|r| r.series == series) {
            st.rate = None;
        }
        st.scoring = Some(series);
    });
    go_on(core);
    let line = match core.call(Call::SetScore { series, score }) {
        // A tracker answers later, in `Scored`
        Ok(Reply::Started { .. }) => return,
        // Kept on this phone, with nothing to report back (#213)
        Ok(_) => rated(score),
        Err(e) => e.to_string(),
    };
    change(|st| {
        st.scoring = None;
        if let Some(p) = st.player.as_mut() {
            p.flash(line, None, NOTICE_FOR);
        }
    });
}

/// The prompt put off.
pub(super) fn not_now(core: &Core) {
    change(|st| st.rate = None);
    go_on(core);
}

/// The trackers answered a score: the one sent from here says how it went, and a show rated
/// anywhere is not asked about again.
pub(super) fn scored(series: u64, score: Option<f64>, outcomes: &[TrackerOutcome]) {
    let ok = outcomes.iter().all(|o| o.ok);
    let dropped = change(|st| {
        if st.scoring == Some(series) {
            st.scoring = None;
            let line = if ok {
                rated(score)
            } else {
                word("player-score-failed", &[])
            };
            if let Some(p) = st.player.as_mut() {
                p.flash(line, None, NOTICE_FOR);
            }
        }
        let asked = st.rate.as_ref().is_some_and(|r| r.series == series);
        if ok && asked {
            st.rate = None;
        }
        ok && asked
    });
    if dropped && let Some(core) = crate::open::opened() {
        go_on(core);
    }
}

fn rated(score: Option<f64>) -> String {
    match score {
        Some(s) => word("player-rated", &[("score", crate::views::show::score(s))]),
        None => word("show-score-cleared", &[]),
    }
}

/// The next episode the rating held back goes now, if this episode still counts down to it.
fn go_on(core: &Core) {
    let go = change(|st| {
        let held = st.held.take()?;
        let p = st.player.as_ref()?;
        (p.session.session == held && st.rate.is_none() && p.rules.next_counting).then_some(())
    });
    if go.is_some() {
        let _ = neighbour(core, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_score_reads_as_the_desktop_writes_it() {
        assert_eq!(rated(Some(8.5)), "Rated 8.5");
    }

    #[test]
    fn the_prompt_names_a_show_no_longer_on() {
        let mut st = State {
            player: None,
            opening: None,
            failed: None,
            page: 0,
            last: Vec::new(),
            run: None,
            rate: None,
            held: None,
            scoring: None,
            was: None,
            finale: None,
            picking: false,
            rate_gen: 0,
        };
        assert_eq!(rate_shown(&st), None);
        st.rate = Some(Rate {
            series: 2,
            title: "Sample Show".into(),
        });
        let shown = |st: &State| rate_shown(st).map(|r| r.title);
        assert_eq!(shown(&st).as_deref(), Some("Sample Show"));
        // Replay: nothing plays while the same show opens again
        st.opening = Some(41);
        st.was = Some(2);
        assert_eq!(shown(&st).as_deref(), Some(""));
        st.was = Some(3);
        assert_eq!(shown(&st).as_deref(), Some("Sample Show"));
    }
}
