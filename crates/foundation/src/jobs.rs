use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::task::Poll;
use std::time::{Duration, Instant, SystemTime};

use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;

use crate::events::EventBus;
use crate::sync::recover;
use crate::time;
use anibeam_contract::*;

/// The throttle window for both `JobProgress` and batched `SeriesChanged`:
/// at most four events a second per job, latest value always flushed.
pub const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// What a job body returns on success. The runner emits it verbatim as the
/// terminal event.
pub struct Finished {
    pub level: Level,
    /// The line a person reads in the plain log; `None` keeps the moment
    /// to the developer log.
    pub plain: Option<Words>,
    pub message: String,
    pub body: EventBody,
}

struct Running {
    kind: JobKind,
    started_at: SystemTime,
    cancel: CancellationToken,
    progress: Arc<Mutex<Option<Progress>>>,
}

/// The reply of a call that started a job: the job's id, which the shell
/// follows through the job's events.
pub fn started(job: u64) -> Reply {
    Reply::Started { job }
}

/// The reply of a call that starts a job only when there is one to run, such
/// as a tracker write for a series no connected tracker carries, which is kept
/// on this device: Ok with no job (#213).
pub fn started_or_ok(job: Option<u64>) -> Reply {
    job.map_or(Reply::Ok, started)
}

/// The job registry: one at a time per `JobKind::one_at_a_time`, every job
/// cancellable, every job's terminal event guaranteed.
pub struct Jobs {
    runtime: Handle,
    next_id: AtomicU64,
    running: Mutex<HashMap<u64, Running>>,
    bus: Arc<EventBus>,
}

/// Lent to a job body. `progress` and `changed` are throttled to four
/// events a second; `checkpoint` is how a tight loop notices cancellation.
///
/// A body only ever borrows it, so nothing can push once the job is over: a
/// task that could outlive the body cannot hold it (#1361).
///
/// ```no_run
/// use anibeam_foundation::jobs::Jobs;
/// use anibeam_contract::{CoreError, JobKind};
///
/// fn in_time(jobs: &std::sync::Arc<Jobs>) {
///     jobs.start(JobKind::Scan, async move |ctx| {
///         ctx.progress(1, None, "in time");
///         Err(CoreError::internal("over"))
///     });
/// }
/// ```
///
/// The same body with that push in a task of its own does not compile. Stable
/// does not check the error's code, so the one above shows it is the task.
///
/// ```compile_fail,E0521
/// use anibeam_foundation::jobs::Jobs;
/// use anibeam_contract::{CoreError, JobKind};
///
/// fn late(jobs: &std::sync::Arc<Jobs>) {
///     jobs.start(JobKind::Scan, async move |ctx| {
///         tokio::spawn(async move { ctx.progress(1, None, "late") });
///         Err(CoreError::internal("over"))
///     });
/// }
/// ```
pub struct JobCtx {
    pub id: u64,
    pub kind: JobKind,
    pub cancel: CancellationToken,
    bus: Arc<EventBus>,
    runtime: Handle,
    /// Itself, for a scheduled flush to find while the job still runs.
    me: Weak<JobCtx>,
    progress: Arc<Mutex<Option<Progress>>>,
    throttle: Mutex<Throttle>,
    changed: Mutex<ChangedThrottle>,
    /// Set by the runner, under the same locks the scheduled flushes drain
    /// with, before the terminal event. A scheduled flush that observes
    /// this checks it while holding that lock, so it can never emit after
    /// the runner has already flushed and moved on to the terminal event.
    finished: AtomicBool,
}

#[derive(Default)]
struct Throttle {
    last_emit: Option<Instant>,
    pending: Option<Progress>,
    flush_scheduled: bool,
}

#[derive(Default)]
struct ChangedThrottle {
    last_emit: Option<Instant>,
    pending: HashMap<u64, SeriesCard>,
    flush_scheduled: bool,
}

impl JobCtx {
    fn job_ref(&self, phase: JobPhase) -> JobRef {
        JobRef {
            id: self.id,
            kind: self.kind,
            phase,
        }
    }

    /// A line for the developer log. Inside a job the person started, a
    /// warning or an error also reaches the plain log in general words
    /// (`EventBus::emit`); inside a chore it stays with the developer.
    pub fn emit(&self, level: Level, message: impl Into<String>, body: EventBody) {
        let job = Some(self.job_ref(JobPhase::Running));
        if self.kind.chore() {
            self.bus
                .emit_said(level, self.kind.stage(), None, message, job, body);
        } else {
            self.bus.emit(level, self.kind.stage(), message, job, body);
        }
    }

    /// `emit` with the line a person reads in the plain activity log.
    pub fn say(&self, level: Level, plain: Words, message: impl Into<String>, body: EventBody) {
        self.bus.emit_said(
            level,
            self.kind.stage(),
            Some(plain),
            message,
            Some(self.job_ref(JobPhase::Running)),
            body,
        );
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Resolves once the job is cancelled, for a job that waits on something
    /// else and must stop the moment it is (an agent session, #419).
    pub async fn cancelled(&self) {
        self.cancel.cancelled().await
    }

    /// `?` on this at the top of every loop body; the runner turns the
    /// error into `JobCancelled`.
    pub fn checkpoint(&self) -> Result<(), CoreError> {
        if self.is_cancelled() {
            Err(cancelled())
        } else {
            Ok(())
        }
    }

    /// At most four `JobProgress` events a second per job. A burst of calls
    /// keeps only the latest value, flushed 250 ms after the last emit.
    pub fn progress(&self, done: u64, total: Option<u64>, label: &str) {
        let p = Progress {
            done,
            total,
            label: label.to_string(),
        };
        *recover(&self.progress) = Some(p.clone());
        let mut t = recover(&self.throttle);
        let due = t.last_emit.is_none_or(|l| l.elapsed() >= PROGRESS_INTERVAL);
        if due {
            t.last_emit = Some(Instant::now());
            t.pending = None;
            // Emitted under the lock, as the scheduled flush does, so a newer
            // value cannot overtake this one.
            self.emit_progress(p);
        } else {
            t.pending = Some(p);
            if !t.flush_scheduled {
                t.flush_scheduled = true;
                let wait = PROGRESS_INTERVAL.saturating_sub(t.last_emit.unwrap().elapsed());
                let me = self.me.clone();
                self.runtime.spawn(async move {
                    tokio::time::sleep(wait).await;
                    let Some(me) = me.upgrade() else {
                        return;
                    };
                    // Held for the whole check-drain-emit: whichever of this
                    // task and the runner's `flush_progress` reaches the
                    // lock first completes entirely, emit included, before
                    // the other can start, so a flush from here can never
                    // land after the terminal event.
                    let mut t = recover(&me.throttle);
                    t.flush_scheduled = false;
                    if me.finished.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Some(p) = t.pending.take() {
                        t.last_emit = Some(Instant::now());
                        me.emit_progress(p);
                    }
                });
            }
        }
    }

    fn emit_progress(&self, p: Progress) {
        self.emit(
            Level::Debug,
            format!("{} {}", self.kind.as_str(), p.label),
            EventBody::JobProgress {
                done: p.done,
                total: p.total,
                label: p.label,
            },
        );
    }

    /// Emits whatever progress is buffered right now, so a job never ends
    /// with a value still waiting on a scheduled flush. A no-op when
    /// nothing is pending. Holds the throttle lock through the emit for
    /// the same reason the scheduled flush above does.
    pub fn flush_progress(&self) {
        let mut t = recover(&self.throttle);
        if let Some(p) = t.pending.take() {
            t.last_emit = Some(Instant::now());
            self.emit_progress(p);
        }
    }

    /// At most four `SeriesChanged` events a second per job, batching every
    /// card pushed in between. A card for the same series id pushed twice
    /// in one window keeps only the latest.
    pub fn changed(&self, card: SeriesCard) {
        self.changed_all(vec![card]);
    }

    /// The batch form of `changed`, for a job step that produced several
    /// cards at once: they leave together as one event, rather than the
    /// first immediately and the rest on the next flush. Same window and
    /// same guarantees.
    pub fn changed_all(&self, cards: Vec<SeriesCard>) {
        if cards.is_empty() {
            return;
        }
        let mut t = recover(&self.changed);
        let due = t.last_emit.is_none_or(|l| l.elapsed() >= PROGRESS_INTERVAL);
        if due {
            t.last_emit = Some(Instant::now());
            // Drain whatever is already buffered into the same batch as
            // the new cards (the new ones winning on a same-id collision),
            // so a due emission never leaves an older card behind for a
            // scheduled flush to deliver stale, after this one.
            let mut batch = std::mem::take(&mut t.pending);
            for card in cards {
                batch.insert(card.id, card);
            }
            // Under the lock, for the same reason `progress` emits there.
            self.emit_changed(batch.into_values().collect());
        } else {
            for card in cards {
                t.pending.insert(card.id, card);
            }
            if !t.flush_scheduled {
                t.flush_scheduled = true;
                let wait = PROGRESS_INTERVAL.saturating_sub(t.last_emit.unwrap().elapsed());
                let me = self.me.clone();
                self.runtime.spawn(async move {
                    tokio::time::sleep(wait).await;
                    let Some(me) = me.upgrade() else {
                        return;
                    };
                    // Held for the whole check-drain-emit, for the same
                    // reason `progress`'s scheduled flush holds it.
                    let mut t = recover(&me.changed);
                    t.flush_scheduled = false;
                    if me.finished.load(Ordering::SeqCst) {
                        return;
                    }
                    let cards: Vec<SeriesCard> =
                        std::mem::take(&mut t.pending).into_values().collect();
                    if !cards.is_empty() {
                        t.last_emit = Some(Instant::now());
                        me.emit_changed(cards);
                    }
                });
            }
        }
    }

    /// Emits whatever is buffered right now, so a job never ends with cards
    /// still waiting on a scheduled flush. A no-op when nothing is pending.
    /// Holds the lock through the emit for the same reason the scheduled
    /// flush above does.
    pub fn flush_changed(&self) {
        let mut t = recover(&self.changed);
        let cards: Vec<SeriesCard> = std::mem::take(&mut t.pending).into_values().collect();
        if !cards.is_empty() {
            t.last_emit = Some(Instant::now());
            self.emit_changed(cards);
        }
    }

    fn emit_changed(&self, cards: Vec<SeriesCard>) {
        let n = cards.len();
        self.emit(
            Level::Debug,
            format!("{} updated {n} series", self.kind.as_str()),
            EventBody::SeriesChanged { series: cards },
        );
    }

    /// Called once, after the job's own future has completed or been dropped,
    /// which ends every borrow a push could come through, and before the
    /// terminal event: marks the job finished so no scheduled flush can land
    /// after it, then flushes whatever is still buffered. A listener that
    /// panics on one of those must not cost the job its terminal event, so
    /// each flush is caught on its own.
    fn finish(&self) {
        self.finished.store(true, Ordering::SeqCst);
        let _ = catch_unwind(AssertUnwindSafe(|| self.flush_progress()));
        let _ = catch_unwind(AssertUnwindSafe(|| self.flush_changed()));
    }
}

/// What a person reads when a job ends in an error or a panic: nothing for
/// a chore the app runs on its own, whose failure the next run retries.
fn stopped_line(kind: JobKind) -> Option<Words> {
    (!kind.chore()).then(|| Words::new(format!("{}.stopped", kind.words_id())))
}

/// Guarantees a job's registry entry, its last pushes and its terminal event
/// are never lost to a runtime shutdown, which drops the job's task without
/// running it to an end. Every other ending, a panic in the body included,
/// comes back to the runner, which disarms this by setting `done`.
struct JobGuard {
    jobs: Arc<Jobs>,
    ctx: Arc<JobCtx>,
    done: bool,
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        if !self.done {
            self.jobs.end(&self.ctx, Some(Err(cancelled())));
        }
    }
}

/// What a body returns when `checkpoint` stops it, and what stands for one
/// dropped because its job was cancelled.
fn cancelled() -> CoreError {
    CoreError::internal("cancelled")
}

/// What `Jobs::start` runs: `async move |ctx| { ... }`, lent its context for
/// as long as it runs. `Run` is named here so it can be asked to be `Send`,
/// which an `AsyncFnOnce` bound alone has no stable way to say.
pub trait JobBody<'a>: FnOnce(&'a JobCtx) -> Self::Run + Send {
    type Run: Future<Output = Result<Finished, CoreError>> + Send + 'a;
}

impl<'a, F, Run> JobBody<'a> for F
where
    F: FnOnce(&'a JobCtx) -> Run + Send,
    Run: Future<Output = Result<Finished, CoreError>> + Send + 'a,
{
    type Run = Run;
}

impl Jobs {
    pub fn new(runtime: Handle, bus: Arc<EventBus>) -> Arc<Jobs> {
        Arc::new(Jobs {
            runtime,
            next_id: AtomicU64::new(1),
            running: Mutex::new(HashMap::new()),
            bus,
        })
    }

    pub fn running(&self, kind: JobKind) -> Option<u64> {
        recover(&self.running)
            .iter()
            .find(|(_, r)| r.kind == kind)
            .map(|(id, _)| *id)
    }

    /// Starts `f` on the runtime under a fresh id, unless `kind` runs one at
    /// a time and one is already running, in which case that job's id comes
    /// back and nothing new starts.
    pub fn start<F>(self: &Arc<Self>, kind: JobKind, f: F) -> u64
    where
        F: AsyncFnOnce(&JobCtx) -> Result<Finished, CoreError> + for<'a> JobBody<'a> + 'static,
    {
        self.start_reporting(kind, f).0
    }

    /// `start`, and whether this call is what started the job. The id alone
    /// cannot say: a caller whose kind runs one at a time gets the running
    /// job's id back, and that job resolved its own scope before this
    /// request existed, so it is no promise that this request is covered.
    /// A caller that asked for something in particular keeps it and hands
    /// it to the running job.
    pub fn start_reporting<F>(self: &Arc<Self>, kind: JobKind, f: F) -> (u64, bool)
    where
        F: AsyncFnOnce(&JobCtx) -> Result<Finished, CoreError> + for<'a> JobBody<'a> + 'static,
    {
        let mut running = recover(&self.running);
        if kind.one_at_a_time()
            && let Some((id, _)) = running.iter().find(|(_, r)| r.kind == kind)
        {
            return (*id, false);
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let cancel = CancellationToken::new();
        let progress = Arc::new(Mutex::new(None));
        running.insert(
            id,
            Running {
                kind,
                started_at: time::now(),
                cancel: cancel.clone(),
                progress: progress.clone(),
            },
        );
        drop(running);

        let ctx = Arc::new_cyclic(|me| JobCtx {
            id,
            kind,
            cancel,
            me: me.clone(),
            bus: self.bus.clone(),
            runtime: self.runtime.clone(),
            progress,
            throttle: Mutex::new(Throttle::default()),
            changed: Mutex::new(ChangedThrottle::default()),
            finished: AtomicBool::new(false),
        });
        self.bus.emit(
            Level::Debug,
            kind.stage(),
            format!("{} started", kind.as_str()),
            Some(JobRef {
                id,
                kind,
                phase: JobPhase::Started,
            }),
            EventBody::JobStarted { kind },
        );

        let jobs = self.clone();
        self.runtime.spawn(async move {
            // Armed before the body runs; disarmed the instant it ends,
            // whatever the outcome.
            let mut guard = JobGuard {
                jobs: jobs.clone(),
                ctx: ctx.clone(),
                done: false,
            };
            let outcome = {
                let mut run = pin!(async {
                    tokio::select! {
                        _ = ctx.cancel.cancelled() => Err(cancelled()),
                        r = f(&ctx) => r,
                    }
                });
                // A panic is caught here, so the last pushes and the terminal
                // event reach the bus after the unwind and not during it, where
                // a listener that panics too would abort the app.
                poll_fn(|cx| {
                    catch_unwind(AssertUnwindSafe(|| run.as_mut().poll(cx)))
                        .map_or(Poll::Ready(None), |poll| poll.map(Some))
                })
                .await
            };
            guard.done = true;
            jobs.end(&ctx, outcome);
        });
        (id, true)
    }

    /// Frees the job's slot, delivers what it pushed last, and sends its
    /// terminal event. No outcome means the body panicked.
    fn end(&self, ctx: &JobCtx, outcome: Option<Result<Finished, CoreError>>) {
        let kind = ctx.kind;
        recover(&self.running).remove(&ctx.id);
        ctx.finish();
        let (level, plain, message, body) = match outcome {
            Some(Ok(done)) => (done.level, done.plain, done.message, done.body),
            Some(Err(e)) if e != cancelled() => (
                Level::Error,
                stopped_line(kind),
                format!("{} failed: {e}", kind.as_str()),
                EventBody::JobFailed { error: e },
            ),
            Some(Err(_)) => (
                Level::Info,
                None,
                format!("{} cancelled", kind.as_str()),
                EventBody::JobCancelled,
            ),
            None => (
                Level::Error,
                stopped_line(kind),
                format!("{} panicked", kind.as_str()),
                EventBody::JobFailed {
                    error: CoreError::internal("job panicked"),
                },
            ),
        };
        let job = Some(ctx.job_ref(JobPhase::Finished));
        self.bus
            .emit_said(level, kind.stage(), plain, message, job, body);
    }

    pub fn cancel(&self, id: u64) -> Result<(), CoreError> {
        match recover(&self.running).get(&id) {
            Some(r) => {
                r.cancel.cancel();
                Ok(())
            }
            None => Err(CoreError::NotFound {
                what: Entity::Job,
                id,
            }),
        }
    }

    pub fn cancel_all(&self) {
        for r in recover(&self.running).values() {
            r.cancel.cancel();
        }
    }

    pub fn list(&self) -> Vec<JobInfo> {
        let mut out: Vec<JobInfo> = recover(&self.running)
            .iter()
            .map(|(id, r)| JobInfo {
                id: *id,
                kind: r.kind,
                started_at: r.started_at,
                progress: recover(&r.progress).clone(),
            })
            .collect();
        out.sort_by_key(|j| j.id);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::{Collector, EventBus};
    use crate::store::Store;
    use std::time::Duration;

    fn setup() -> (
        tempfile::TempDir,
        tokio::runtime::Runtime,
        Arc<Jobs>,
        Arc<Collector>,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        let bus = EventBus::new(store).unwrap();
        let collector = Arc::new(Collector::default());
        bus.subscribe(collector.clone());
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let jobs = Jobs::new(rt.handle().clone(), bus);
        (dir, rt, jobs, collector)
    }

    /// Blocks on the bus's own condvar rather than sleep-polling.
    fn wait_for_finished(c: &Collector, id: u64) {
        let arrived = c.wait_for(
            |events| {
                events.iter().any(|e| {
                    e.job
                        .as_ref()
                        .is_some_and(|j| j.id == id && j.phase == JobPhase::Finished)
                })
            },
            Duration::from_secs(2),
        );
        if !arrived {
            panic!("job {id} never finished; events seen: {:?}", c.events());
        }
    }

    fn card(id: u64) -> SeriesCard {
        SeriesCard {
            places: Vec::new(),
            id,
            kind: SeriesKind::Show,
            path: format!("/lib/series-{id}"),
            title: format!("Series {id}"),
            titles: Titles {
                romaji: None,
                english: None,
                native: None,
                folder: format!("series-{id}"),
            },
            poster: None,
            format: None,
            film: false,
            genres: Vec::new(),
            status: None,
            hidden: false,
            missing: false,
            match_info: None,
            episodes_on_disk: 0,
            extras_on_disk: 0,
            total_episodes: None,
            total_is_estimate: false,
            episodes_set: None,
            episodes_set_applied: false,
            count_season: None,
            bytes_on_disk: 0,
            watched_bytes: 0,
            watched_on_disk: 0,
            finished_watched: false,
            code: None,
            watched: None,
            watched_state: WatchedState::Unknown,
            strip: Strip {
                watched: 0.0,
                aired_unwatched: 0.0,
                unknown: 0.0,
            },
            cubes: String::new(),
            episodes_here: Vec::new(),
            distinct_episodes: 0,
            community_score: None,
            my_score: None,
            list_status: None,
            next_airing: None,
            week_airings: Vec::new(),
            last_viewed_at: None,
            rewatching: false,
            latest_activity_at: time::now(),
            added_at: time::now(),
            downloaded_at: None,
            downloading: Vec::new(),
            franchise: None,
            previous_season_finished_at: None,
            year: None,
            season: None,
            imdb_id: None,
            imdb_score: None,
            imdb_votes: None,
            mal_score: None,
        }
    }

    #[test]
    fn a_job_starts_runs_and_finishes_with_its_own_terminal_event() {
        let (_d, _rt, jobs, c) = setup();
        let id = jobs.start(JobKind::Search, async move |ctx| {
            ctx.emit(Level::Debug, "half way", EventBody::Notice);
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message: "search done".into(),
                body: EventBody::SearchFinished { results: vec![] },
            })
        });
        wait_for_finished(&c, id);
        let mine: Vec<Event> = c
            .events()
            .into_iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .collect();
        assert_eq!(mine[0].job.as_ref().unwrap().phase, JobPhase::Started);
        assert!(matches!(
            mine[0].body,
            EventBody::JobStarted {
                kind: JobKind::Search
            }
        ));
        assert_eq!(mine[1].job.as_ref().unwrap().phase, JobPhase::Running);
        assert!(matches!(
            mine.last().unwrap().body,
            EventBody::SearchFinished { .. }
        ));
        assert!(jobs.list().is_empty());
    }

    #[test]
    fn a_failed_job_has_a_plain_line_and_a_cancelled_one_stays_quiet() {
        let (_d, _rt, jobs, c) = setup();
        let failed = jobs.start(JobKind::Search, async move |_ctx| {
            Err(CoreError::internal("nope"))
        });
        wait_for_finished(&c, failed);
        let cancelled = jobs.start(JobKind::Scan, async move |ctx| {
            loop {
                ctx.checkpoint()?;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        std::thread::sleep(Duration::from_millis(30));
        jobs.cancel(cancelled).unwrap();
        wait_for_finished(&c, cancelled);
        let last = |id: u64| {
            c.events()
                .into_iter()
                .rfind(|e| e.job.as_ref().is_some_and(|j| j.id == id))
                .unwrap()
        };
        let failed = last(failed);
        assert!(matches!(failed.body, EventBody::JobFailed { .. }));
        assert_eq!(failed.level, Level::Error);
        assert!(failed.plain.is_some(), "a failed job reaches the plain log");
        // The person cancelled it, or a newer job replaced it: not news
        let cancelled_event = last(cancelled);
        assert!(matches!(cancelled_event.body, EventBody::JobCancelled));
        assert_eq!(cancelled_event.plain, None);
        assert!(matches!(
            jobs.cancel(cancelled),
            Err(CoreError::NotFound {
                what: Entity::Job,
                ..
            })
        ));
    }

    #[test]
    fn a_chore_that_fails_stays_in_the_developer_log() {
        let (_d, _rt, jobs, c) = setup();
        let id = jobs.start(JobKind::FillImages, async move |ctx| {
            ctx.emit(Level::Warn, "one image failed", EventBody::Notice);
            Err(CoreError::internal("nope"))
        });
        wait_for_finished(&c, id);
        let mine: Vec<_> = c
            .events()
            .into_iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .collect();
        assert!(mine.iter().any(|e| e.level == Level::Error));
        assert!(mine.iter().all(|e| e.plain.is_none()));
    }

    #[test]
    fn one_at_a_time_kinds_return_the_running_id() {
        let (_d, _rt, jobs, c) = setup();
        let first = jobs.start(JobKind::Scan, async move |ctx| {
            while !ctx.is_cancelled() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            Ok(Finished {
                plain: None,
                level: Level::Info,
                message: "".into(),
                body: EventBody::ScanFinished {
                    source: None,
                    added: 0,
                    changed: 0,
                    removed: 0,
                },
            })
        });
        let second = jobs.start(JobKind::Scan, async move |_ctx| panic!("must not run"));
        assert_eq!(first, second);
        let other = jobs.start(JobKind::Search, async move |_ctx| {
            Ok(Finished {
                plain: None,
                level: Level::Debug,
                message: "".into(),
                body: EventBody::SearchFinished { results: vec![] },
            })
        });
        assert_ne!(other, first);
        jobs.cancel(first).unwrap();
        wait_for_finished(&c, first);
    }

    #[test]
    fn changed_batches_and_flushes_before_the_terminal_event() {
        let (_d, _rt, jobs, c) = setup();
        let id = jobs.start(JobKind::Scan, async move |ctx| {
            for i in 0..50u64 {
                ctx.changed(card(i));
            }
            Ok(Finished {
                plain: None,
                level: Level::Info,
                message: "".into(),
                body: EventBody::ScanFinished {
                    source: None,
                    added: 0,
                    changed: 0,
                    removed: 0,
                },
            })
        });
        wait_for_finished(&c, id);
        let events = c.events();
        let mine: Vec<&Event> = events
            .iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .collect();
        let changed_events: Vec<&Event> = mine
            .iter()
            .filter(|e| matches!(e.body, EventBody::SeriesChanged { .. }))
            .copied()
            .collect();
        assert!(changed_events.len() <= 3, "{changed_events:?}");

        let mut ids: Vec<u64> = changed_events
            .iter()
            .flat_map(|e| match &e.body {
                EventBody::SeriesChanged { series } => {
                    series.iter().map(|c| c.id).collect::<Vec<_>>()
                }
                _ => vec![],
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 50, "{ids:?}");

        let last_changed_seq = changed_events.last().unwrap().seq;
        let terminal_seq = mine
            .iter()
            .find(|e| e.job.as_ref().unwrap().phase == JobPhase::Finished)
            .unwrap()
            .seq;
        assert!(last_changed_seq < terminal_seq);
    }

    #[test]
    fn a_panicking_job_ends_in_job_failed_and_frees_the_slot() {
        let (_d, _rt, jobs, c) = setup();
        let id = jobs.start(JobKind::Scan, async move |_ctx| {
            panic!("boom");
        });
        wait_for_finished(&c, id);
        let last = c
            .events()
            .into_iter()
            .rfind(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .unwrap();
        assert!(
            matches!(last.body, EventBody::JobFailed { .. }),
            "{:?}",
            last.body
        );
        assert_eq!(last.level, Level::Error);
        assert!(jobs.list().is_empty());
        assert!(matches!(
            jobs.cancel(id),
            Err(CoreError::NotFound {
                what: Entity::Job,
                ..
            })
        ));

        // The slot is free: the same one-at-a-time kind starts a new job
        // under a new id rather than handing back the dead one.
        let second = jobs.start(JobKind::Scan, async move |_ctx| {
            Ok(Finished {
                plain: None,
                level: Level::Info,
                message: "".into(),
                body: EventBody::ScanFinished {
                    source: None,
                    added: 0,
                    changed: 0,
                    removed: 0,
                },
            })
        });
        assert_ne!(id, second);
        wait_for_finished(&c, second);
    }

    #[test]
    fn a_job_dropped_by_runtime_shutdown_ends_cancelled_not_failed() {
        let (_d, rt, jobs, c) = setup();
        let id = jobs.start(JobKind::Scan, async move |ctx| {
            ctx.checkpoint()?;
            ctx.emit(Level::Debug, "about to hang", EventBody::Notice);
            // Never resolves: the only way this task ends is by being
            // dropped, either by `cancel` (not exercised here) or by the
            // runtime shutting down out from under it, which is what this
            // test does below.
            std::future::pending::<Result<Finished, CoreError>>().await
        });

        // Wait until the body has actually been polled and reached the
        // pending await, so shutting the runtime down below drops a task
        // that genuinely started running rather than one that was queued
        // but never polled even once.
        let started = c.wait_for(
            |events| {
                events.iter().any(|e| {
                    e.job.as_ref().is_some_and(|j| j.id == id)
                        && matches!(e.body, EventBody::Notice)
                })
            },
            Duration::from_secs(2),
        );
        assert!(
            started,
            "job never reached the pending await; events seen: {:?}",
            c.events()
        );

        // Drops the still-pending task without ever resuming it: the
        // `JobGuard`'s `done` flag is never set on this path, so its
        // `Drop` is what sends the terminal event.
        rt.shutdown_timeout(Duration::from_millis(100));

        // The store's writer thread is a plain OS thread independent of
        // the tokio runtime just shut down, so the bus and its listeners
        // are unaffected; assert on the collector, not `bus.recent`, since
        // the point of this test is what the shell saw, not the ring.
        let arrived = c.wait_for(
            |events| {
                events.iter().any(|e| {
                    e.job
                        .as_ref()
                        .is_some_and(|j| j.id == id && j.phase == JobPhase::Finished)
                })
            },
            Duration::from_secs(2),
        );
        assert!(
            arrived,
            "job never got a terminal event; events seen: {:?}",
            c.events()
        );
        let last = c
            .events()
            .into_iter()
            .rfind(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .unwrap();
        assert!(
            matches!(last.body, EventBody::JobCancelled),
            "{:?}",
            last.body
        );
        assert_eq!(last.level, Level::Info);
    }

    fn events_of(c: &Collector, id: u64) -> Vec<Event> {
        c.events()
            .into_iter()
            .filter(|e| e.job.as_ref().is_some_and(|j| j.id == id))
            .collect()
    }

    /// The first push of each kind goes out at once and the second waits in
    /// the window, which is where a job that ends badly could lose it.
    #[test]
    fn what_a_job_pushed_last_is_delivered_however_it_ends() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Ending {
            Panic,
            Cancel,
            Shutdown,
        }
        for ending in [Ending::Panic, Ending::Cancel, Ending::Shutdown] {
            let (_d, rt, jobs, c) = setup();
            let id = jobs.start(JobKind::Scan, async move |ctx| {
                for i in 1..=2 {
                    ctx.progress(i, Some(2), "reading");
                    ctx.changed(card(i));
                }
                if ending == Ending::Panic {
                    panic!("boom");
                }
                ctx.emit(Level::Debug, "pushed", EventBody::Notice);
                std::future::pending::<Result<Finished, CoreError>>().await
            });
            if ending != Ending::Panic {
                assert!(c.wait_for(
                    |events| events.iter().any(|e| matches!(e.body, EventBody::Notice)),
                    Duration::from_secs(2),
                ));
            }
            match ending {
                Ending::Panic => {}
                Ending::Cancel => jobs.cancel(id).unwrap(),
                Ending::Shutdown => rt.shutdown_timeout(Duration::from_millis(100)),
            }
            wait_for_finished(&c, id);

            let mine = events_of(&c, id);
            let progress: Vec<u64> = mine
                .iter()
                .filter_map(|e| match e.body {
                    EventBody::JobProgress { done, .. } => Some(done),
                    _ => None,
                })
                .collect();
            assert_eq!(progress, [1, 2], "{ending:?}");
            let cards: Vec<u64> = mine
                .iter()
                .filter_map(|e| match &e.body {
                    EventBody::SeriesChanged { series } => Some(series.iter().map(|c| c.id)),
                    _ => None,
                })
                .flatten()
                .collect();
            assert_eq!(cards, [1, 2], "{ending:?}");
            let last = &mine.last().unwrap().body;
            let ended = match ending {
                Ending::Panic => matches!(last, EventBody::JobFailed { .. }),
                Ending::Cancel | Ending::Shutdown => matches!(last, EventBody::JobCancelled),
            };
            assert!(ended, "{ending:?}: {last:?}");
        }
    }

    /// The last pushes go out before the terminal event, so a listener that
    /// panics on one of them stands between the job and its end.
    #[test]
    fn a_listener_that_panics_on_the_last_pushes_does_not_cost_the_terminal_event() {
        struct Fragile;
        impl EventListener for Fragile {
            fn on_event(&self, event: Event) {
                match event.body {
                    EventBody::JobProgress { done: 2, .. } => panic!("on the last progress"),
                    EventBody::SeriesChanged { series } if series[0].id == 2 => {
                        panic!("on the last card")
                    }
                    _ => {}
                }
            }
        }
        let (_d, _rt, jobs, c) = setup();
        jobs.bus.subscribe(Arc::new(Fragile));
        let id = jobs.start(JobKind::Scan, async move |ctx| {
            for i in 1..=2 {
                ctx.progress(i, Some(2), "reading");
                ctx.changed(card(i));
            }
            Err(cancelled())
        });
        wait_for_finished(&c, id);
        let mine = events_of(&c, id);
        assert!(
            mine.iter().any(
                |e| matches!(&e.body, EventBody::SeriesChanged { series } if series[0].id == 2)
            )
        );
        assert!(matches!(mine.last().unwrap().body, EventBody::JobCancelled));
    }

    /// Several threads push until the body's last line, across a few windows,
    /// so immediate and scheduled emits meet each other and the end.
    #[test]
    fn pushes_up_to_the_last_line_arrive_in_order_before_the_terminal_event() {
        let (_d, _rt, jobs, c) = setup();
        let last: Arc<[AtomicU64; 4]> = Arc::default();
        let pushed = last.clone();
        let id = jobs.start(JobKind::Scan, async move |ctx| {
            let started = Instant::now();
            std::thread::scope(|threads| {
                for (id, last) in (0..).zip(pushed.iter()) {
                    threads.spawn(move || {
                        while started.elapsed() < PROGRESS_INTERVAL * 2 {
                            ctx.changed(SeriesCard {
                                bytes_on_disk: last.fetch_add(1, Ordering::SeqCst) + 1,
                                ..card(id)
                            });
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    });
                }
            });
            Err(CoreError::internal("cancelled"))
        });
        wait_for_finished(&c, id);
        // Past the window, for a flush still scheduled when the job ended
        std::thread::sleep(PROGRESS_INTERVAL * 2);

        let mine = events_of(&c, id);
        assert!(matches!(mine.last().unwrap().body, EventBody::JobCancelled));
        for (id, last) in (0..).zip(last.iter()) {
            let seen: Vec<u64> = mine
                .iter()
                .filter_map(|e| match &e.body {
                    EventBody::SeriesChanged { series } => series
                        .iter()
                        .find(|card| card.id == id)
                        .map(|card| card.bytes_on_disk),
                    _ => None,
                })
                .collect();
            assert!(seen.is_sorted(), "{seen:?}");
            assert_eq!(seen.last(), Some(&last.load(Ordering::SeqCst)));
        }
    }
}
