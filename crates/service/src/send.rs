//! One call and the jobs it starts, the same whether the CLI's own core runs it or the
//! service's core runs it for the CLI.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use anibeam_core::events::Subscription;
use anibeam_core::{Call, Core, CoreError, Event, EventListener, JobKind, Reply};

/// Forwards every event it sees into a channel, which the follower reads with a blocking
/// `recv`, so nothing ever sleep-polls.
pub struct ChannelListener(pub Sender<Event>);

impl EventListener for ChannelListener {
    fn on_event(&self, event: Event) {
        // Nowhere useful to report a closed receiver; the reader has already stopped
        // listening on purpose.
        let _ = self.0.send(event);
    }
}

/// Every event from here on, until the subscription is dropped.
pub fn subscribe(core: &Core) -> (Arc<Subscription>, Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    (core.subscribe(Arc::new(ChannelListener(tx))), rx)
}

/// A call that went in: its reply, the jobs it started, and the events that tell how they
/// end. The events flow for as long as this is held.
pub struct Sent {
    pub reply: Reply,
    pub jobs: HashSet<u64>,
    pub events: Receiver<Event>,
    _sub: Arc<Subscription>,
}

/// The kinds of job a call starts on the side, beside what its reply says: the scan behind
/// adding or moving a source. Only these are looked for, so a job the core started for its
/// own reasons meanwhile (a catch-up scan, the schedule agent, another client's call) is
/// never taken for this call's.
fn side_jobs(call: &Call) -> &'static [JobKind] {
    match call {
        Call::AddSource { .. } | Call::MoveSource { .. } => &[JobKind::Scan],
        _ => &[],
    }
}

/// Sends one call and works out which jobs it started: the reply's own `Started` job, and
/// any job it starts on the side (`side_jobs`), such as the scan behind `AddSource`.
pub fn send(core: &Core, call: Call) -> Result<Sent, CoreError> {
    // Subscribed before the call goes in, so a fast job's first events are never missed
    // racing the reply.
    let (sub, events) = subscribe(core);
    let kinds = side_jobs(&call);
    // A job is registered as running before the call that starts it returns, so the
    // difference between these two lists, of the kinds the call starts, is what it started.
    let before = running_jobs(core, kinds);
    let reply = core.call(call)?;
    let mut jobs: HashSet<u64> = running_jobs(core, kinds)
        .difference(&before)
        .copied()
        .collect();
    // Listed even when it already finished, or joined a run that was going before the
    // call: its Finished event is still on its way.
    if let Reply::Started { job } = reply {
        jobs.insert(job);
    }
    Ok(Sent {
        reply,
        jobs,
        events,
        _sub: sub,
    })
}

fn running_jobs(core: &Core, kinds: &[JobKind]) -> HashSet<u64> {
    if kinds.is_empty() {
        return HashSet::new();
    }
    match core.call(Call::ListJobs) {
        Ok(Reply::Jobs { jobs }) => jobs
            .into_iter()
            .filter(|j| kinds.contains(&j.kind))
            .map(|j| j.id)
            .collect(),
        _ => HashSet::new(),
    }
}

/// A call the service ran: its answer, the jobs it started, and their events as they come
/// over the connection, until the last job finishes or the service goes away.
pub struct Remote {
    pub answer: Result<Reply, CoreError>,
    pub jobs: HashSet<u64>,
    pub events: Box<dyn Iterator<Item = Event> + Send>,
}
