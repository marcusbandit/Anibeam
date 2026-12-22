//! Moving the list kept on this phone up to a tracker (#749). A shown that has a status or a
//! score only here is not on the tracker; once a tracker connects and its list is read, the
//! sheet offers to move them, one row a show, what is kept here beside what the tracker has
//! now. `PreviewListMove` reads that off the cache and sends nothing; `MoveLists` is the one
//! call that sends the list anywhere, and only when Move is pressed.

use std::cell::RefCell;

use anibeam_core::{Call, Event, EventBody, JobKind, ListStatus, MoveRow, Reply, Tracker};
use slint::{ComponentHandle, ModelRc, VecModel, Weak};

use crate::{AppWindow, MoveData, MoveLine};

struct Page {
    window: Weak<AppWindow>,
    /// The sign-in job of each tracker whose first read list should open the sheet.
    offered: Offers,
    /// The sheet's tracker and rows while it is up.
    open: Option<(Tracker, Vec<MoveRow>)>,
    /// How many shows wait for each tracker, AniList then MyAnimeList.
    waiting: [usize; 2],
    /// A count is on its way; another waits for it.
    counting: bool,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut Page)) {
    PAGE.with(|cell| {
        if let Some(p) = cell.borrow_mut().as_mut() {
            f(p);
        }
    });
}

fn slot(t: Tracker) -> usize {
    usize::from(t == Tracker::Mal)
}

fn site(t: Tracker) -> &'static str {
    if t == Tracker::Mal {
        "MyAnimeList"
    } else {
        "AniList"
    }
}

/// The language changed: the open sheet and Accounts' row are worded again. A note under the
/// row is a few seconds old and stays as it was.
pub fn relocalize() {
    with(|p| p.refill());
}

pub fn install(window: &AppWindow) {
    PAGE.with(|cell| {
        *cell.borrow_mut() = Some(Page {
            window: window.as_weak(),
            offered: Offers::default(),
            open: None,
            waiting: [0; 2],
            counting: false,
        })
    });
    let d = window.global::<MoveData>();
    d.on_read(|| with(Page::count));
    d.on_review(|| {
        with(|p| {
            let to = if p.waiting[0] > 0 {
                Tracker::Anilist
            } else {
                Tracker::Mal
            };
            p.preview(to, false);
        })
    });
    d.on_move(|| with(Page::move_up));
    d.on_later(|| with(Page::close));
}

/// The sign-ins whose trackers' lists have not been read yet, AniList then MyAnimeList.
#[derive(Default)]
struct Offers([Option<u64>; 2]);

impl Offers {
    fn start(&mut self, tracker: Tracker, job: u64) {
        self.0[slot(tracker)] = Some(job);
    }

    /// Whether `tracker`'s list was waited for; it no longer is.
    fn take(&mut self, tracker: Tracker) -> bool {
        self.0[slot(tracker)].take().is_some()
    }

    /// `job` did not finish. A newer sign-in to the same tracker keeps its own offer: starting
    /// it is what cancels the older one, whose end is heard after.
    fn drop_job(&mut self, job: u64) {
        for offer in &mut self.0 {
            offer.take_if(|j| *j == job);
        }
    }
}

/// Sign-in `job` to `tracker` started: its first read list is when the list kept here is
/// offered to it. One tracker's offer never takes another's place.
pub fn offer(tracker: Tracker, job: u64) {
    with(|p| p.offered.start(tracker, job));
}

/// Every event the core sends, from whichever thread sent it.
pub fn core_event(event: &Event) {
    match &event.body {
        EventBody::ProgressRefreshed { tracker } => {
            let tracker = *tracker;
            let _ = slint::invoke_from_event_loop(move || {
                with(|p| {
                    if p.offered.take(tracker) {
                        p.preview(tracker, true);
                    }
                    p.count();
                })
            });
        }
        // A sign-in that did not finish leaves no offer waiting for the next list read.
        EventBody::JobFailed { .. } | EventBody::JobCancelled => {
            if let Some(job) = &event.job
                && job.kind == JobKind::ConnectTracker
            {
                let job = job.id;
                let _ = slint::invoke_from_event_loop(move || with(|p| p.offered.drop_job(job)));
            }
        }
        EventBody::ListsMoved {
            tracker,
            moved,
            failed,
        } => {
            let (tracker, moved, failed) = (*tracker, *moved, *failed);
            let _ = slint::invoke_from_event_loop(move || {
                with(|p| {
                    p.note(&moved_line(tracker, moved, failed));
                    p.count();
                })
            });
        }
        _ => {}
    }
}

impl Page {
    fn data<R>(&self, f: impl FnOnce(MoveData) -> R) -> Option<R> {
        self.window.upgrade().map(|w| f(w.global::<MoveData>()))
    }

    fn note(&self, text: &str) {
        self.data(|d| d.set_note(text.into()));
    }

    /// Reads what moving to `to` would change and opens the sheet when it is anything.
    /// `offer` says the sheet came up by itself, so an empty answer stays quiet.
    fn preview(&mut self, to: Tracker, offer: bool) {
        // A test hook for captures, like the seed list: the rows as JSON.
        if let Some(rows) = std::fs::read("/data/local/tmp/anibeam-demo/move.json")
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<MoveRow>>(&b).ok())
        {
            return self.show(to, rows);
        }
        let Some(core) = crate::local::core() else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("listmove".into())
            .spawn(move || {
                let answer = core.call(Call::PreviewListMove { tracker: to });
                let _ = slint::invoke_from_event_loop(move || {
                    with(|p| match answer {
                        Ok(Reply::ListMove { rows }) if !rows.is_empty() => p.show(to, rows),
                        // The offer after a sign-in stays quiet when there is nothing to move.
                        Ok(_) if offer => {}
                        Ok(_) => p.note(&tr!("move-nothing-left")),
                        Err(e) if !offer => p.note(&e.to_string()),
                        Err(_) => {}
                    })
                });
            });
    }

    fn show(&mut self, to: Tracker, rows: Vec<MoveRow>) {
        self.fill(to, &rows);
        self.data(|d| d.set_open(true));
        self.open = Some((to, rows));
    }

    /// Puts the sheet's words and rows in place.
    fn fill(&self, to: Tracker, rows: &[MoveRow]) {
        let nothing = tr!("move-nothing");
        let absent = tr!("move-not-on-list");
        let lines: Vec<MoveLine> = rows
            .iter()
            .map(|r| MoveLine {
                title: r.title.as_str().into(),
                here: side(r.status, r.score, &nothing).into(),
                there: side(r.tracker_status, r.tracker_score, &absent).into(),
            })
            .collect();
        let n = rows.len();
        self.data(|d| {
            d.set_site(site(to).into());
            d.set_lead(lead(n, site(to)).into());
            d.set_move_label(move_label(n).into());
            d.set_rows(ModelRc::new(VecModel::from(lines)));
        });
    }

    /// Words what is up again: the open sheet, and Accounts' row from the counts it has.
    fn refill(&self) {
        if let Some((to, rows)) = &self.open {
            self.fill(*to, rows);
        }
        let (n, to) = if self.waiting[0] > 0 {
            (self.waiting[0], Tracker::Anilist)
        } else {
            (self.waiting[1], Tracker::Mal)
        };
        self.data(|d| d.set_waiting_line(waiting_line(n, site(to)).into()));
    }

    fn close(&mut self) {
        self.open = None;
        self.data(|d| d.set_open(false));
    }

    fn move_up(&mut self) {
        let Some((tracker, rows)) = self.open.take() else {
            return;
        };
        self.data(|d| d.set_open(false));
        let Some(core) = crate::local::core() else {
            return;
        };
        let ids: Vec<u64> = rows.iter().map(|r| r.series).collect();
        let n = ids.len();
        match core.call(Call::MoveLists {
            tracker,
            series: ids,
        }) {
            Ok(_) => self.note(&tr!("move-moving", count = n, site = site(tracker))),
            Err(e) => self.note(&e.to_string()),
        }
    }

    /// Counts what waits for each connected tracker, for Accounts' row.
    fn count(&mut self) {
        // The capture hook of `preview`: those rows wait for AniList.
        if let Some(rows) = std::fs::read("/data/local/tmp/anibeam-demo/move.json")
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<MoveRow>>(&b).ok())
        {
            self.waiting = [rows.len(), 0];
            return self
                .data(|d| {
                    d.set_waiting(rows.len() as i32);
                    d.set_waiting_line(waiting_line(rows.len(), "AniList").into());
                })
                .unwrap_or(());
        }
        let Some(core) = crate::local::core() else {
            return;
        };
        if std::mem::replace(&mut self.counting, true) {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("listmove".into())
            .spawn(move || {
                let mut counts = [0usize; 2];
                if let Ok(Reply::Trackers { state }) = core.call(Call::GetTrackers) {
                    for (t, on) in [
                        (Tracker::Anilist, state.anilist.connected),
                        (Tracker::Mal, state.mal.connected),
                    ] {
                        if on
                            && let Ok(Reply::ListMove { rows }) =
                                core.call(Call::PreviewListMove { tracker: t })
                        {
                            counts[slot(t)] = rows.len();
                        }
                    }
                }
                let _ = slint::invoke_from_event_loop(move || {
                    with(|p| {
                        p.counting = false;
                        p.waiting = counts;
                        let (n, to) = if counts[0] > 0 {
                            (counts[0], Tracker::Anilist)
                        } else {
                            (counts[1], Tracker::Mal)
                        };
                        p.data(|d| {
                            d.set_waiting(n as i32);
                            d.set_waiting_line(waiting_line(n, site(to)).into());
                        });
                    })
                });
            });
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

/// One side of a row: the status and the score, or `empty` for neither.
fn side(status: Option<ListStatus>, score_of: Option<f64>, empty: &str) -> String {
    match (status, score_of) {
        (Some(s), Some(x)) => tr!(
            "move-side-status-score",
            status = crate::show::status_word(s),
            score = score(x)
        ),
        (Some(s), None) => crate::show::status_word(s),
        (None, Some(x)) => tr!("move-side-score", score = score(x)),
        (None, None) => empty.to_string(),
    }
}

fn lead(n: usize, site: &str) -> String {
    tr!("move-lead", count = n, site = site)
}

fn move_label(n: usize) -> String {
    tr!("move-label", count = n)
}

fn waiting_line(n: usize, site: &str) -> String {
    tr!("move-waiting", count = n, site = site)
}

fn moved_line(t: Tracker, moved: u32, failed: u32) -> String {
    if failed > 0 {
        tr!("move-failed", count = failed, site = site(t))
    } else if moved > 0 {
        tr!("move-moved", count = moved, site = site(t))
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_that_ends_early_drops_only_its_own_offer() {
        let mut offers = Offers::default();
        offers.start(Tracker::Anilist, 1);
        offers.start(Tracker::Mal, 2);
        offers.drop_job(1);
        assert!(!offers.take(Tracker::Anilist));
        assert!(offers.take(Tracker::Mal));
        assert!(!offers.take(Tracker::Mal));
    }

    #[test]
    fn the_end_of_a_replaced_sign_in_keeps_the_newer_offer() {
        let mut offers = Offers::default();
        offers.start(Tracker::Anilist, 1);
        offers.start(Tracker::Anilist, 2);
        offers.drop_job(1);
        assert!(offers.take(Tracker::Anilist));
    }
}
