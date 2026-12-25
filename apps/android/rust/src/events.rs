//! What the core says, on its way to the app. A scan or a sync changes hundreds of cards in
//! a beat, each a whole record: those go over as one line of ids, a moment after the first,
//! and a page reads again what it shows. Everything else goes as the core said it.

use std::collections::BTreeSet;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_core::{Event, EventBody, EventListener};
use serde::Serialize;

/// How long the first changed card waits for the rest of its beat.
const BEAT: Duration = Duration::from_millis(80);

/// One line to the app.
#[derive(Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Line<'a> {
    /// These series changed or went.
    Series { ids: Vec<u64> },
    /// The core's own event.
    Event { event: &'a Event },
}

enum Heard {
    Series(Vec<u64>),
    Event(Box<Event>),
}

/// Hands the core's events to `say`, as JSON, on a thread of its own.
pub struct Teller {
    heard: Mutex<Sender<Heard>>,
}

impl Teller {
    pub fn new(say: impl Fn(&[u8]) + Send + 'static) -> Arc<Teller> {
        let (tx, rx) = channel::<Heard>();
        let told = std::thread::Builder::new()
            .name("core-events".into())
            .spawn(move || {
                let tell = |line: Line| {
                    if let Ok(bytes) = serde_json::to_vec(&line) {
                        say(&bytes);
                    }
                };
                let mut ids = BTreeSet::new();
                let mut due: Option<Instant> = None;
                loop {
                    let next = match due {
                        Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                        None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    };
                    match next {
                        Ok(Heard::Series(more)) => {
                            ids.extend(more);
                            due.get_or_insert_with(|| Instant::now() + BEAT);
                        }
                        Ok(Heard::Event(event)) => tell(Line::Event { event: &event }),
                        Err(RecvTimeoutError::Timeout) => {
                            due = None;
                            let ids = std::mem::take(&mut ids).into_iter().collect();
                            tell(Line::Series { ids });
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
        if let Err(e) = told {
            crate::log(&format!("events: no thread: {e}"));
        }
        Arc::new(Teller {
            heard: Mutex::new(tx),
        })
    }
}

impl EventListener for Teller {
    fn on_event(&self, event: Event) {
        // Kept before the app hears of it, so the read the event sets off has the TVs
        crate::views::cast::heard(&event.body);
        let heard = match event.body {
            EventBody::SeriesChanged { series } => {
                Heard::Series(series.into_iter().map(|s| s.id).collect())
            }
            EventBody::SeriesRemoved { ids } => Heard::Series(ids),
            _ => Heard::Event(Box::new(event)),
        };
        let _ = self
            .heard
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(heard);
    }
}
