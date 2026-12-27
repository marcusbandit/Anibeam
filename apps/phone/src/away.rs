//! The other computer's episodes on a TV. The core plays an episode on a linked TV by its
//! file, and opens its session, ticks it and closes it itself. The files of the computer
//! whose library this phone shows are not in the core here, so they go to it under an id of
//! their own, and what the core then asks about them is asked of that computer.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anibeam_companion::api;
use anibeam_core::{Call, Core, CoreError, EventBody, PlaybackSession, Reply, Stage};

use crate::stream::Host;

/// Set on the id of a file, a session or a series that is the other computer's.
const AWAY: u64 = 1 << 62;

/// The other computer's id as the link knows it.
pub fn id(theirs: u64) -> u64 {
    theirs | AWAY
}

/// The other computer's own id, when it is one of theirs.
fn theirs(id: u64) -> Option<u64> {
    (id & AWAY != 0).then_some(id & !AWAY)
}

/// The computer of each session open on it, and of each series one is of.
#[derive(Default)]
struct Open {
    sessions: HashMap<u64, Arc<Host>>,
    series: Option<(u64, Arc<Host>)>,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

fn host_of(session: u64) -> Result<Arc<Host>, CoreError> {
    open()
        .as_ref()
        .and_then(|o| o.sessions.get(&session).cloned())
        .ok_or_else(|| CoreError::internal("no such session on the other computer"))
}

pub fn install(core: &Arc<Core>) {
    let weak = Arc::downgrade(core);
    core.set_cast_elsewhere(Arc::new(move |call| answer(&weak, call)));
}

fn answer(core: &std::sync::Weak<Core>, call: &Call) -> Option<Result<Reply, CoreError>> {
    match call {
        Call::OpenPlayback { file } => Some(open_playback(theirs(*file)?)),
        Call::Tick {
            session,
            position,
            paused,
        } => {
            let session = theirs(*session)?;
            Some(host_of(session).map(|host| {
                host.send(Call::Tick {
                    session,
                    position: *position,
                    paused: *paused,
                });
                Reply::Ok
            }))
        }
        Call::ClosePlayback {
            session,
            position,
            reason,
        } => {
            let session = theirs(*session)?;
            let host = open().as_mut().and_then(|o| o.sessions.remove(&session));
            // Closed once already.
            let Some(host) = host else {
                return Some(Ok(Reply::Ok));
            };
            // Waited for: the next episode may be this one again, from where it closed.
            let closed = host.send_and_wait(Call::ClosePlayback {
                session,
                position: *position,
                reason: *reason,
            });
            crate::local::touch();
            Some(closed)
        }
        Call::ReportChapters {
            session,
            chapters,
            duration,
        } => {
            let session = theirs(*session)?;
            Some(host_of(session).map(|host| {
                host.send(Call::ReportChapters {
                    session,
                    chapters: chapters.clone(),
                    duration: *duration,
                });
                ask_for_windows(core.clone(), host, session);
                Reply::Ok
            }))
        }
        Call::SetTrackChoice {
            series,
            audio,
            subtitle,
        } => {
            let series = theirs(*series)?;
            let host = open()
                .as_ref()
                .and_then(|o| o.series.clone())
                .filter(|(of, _)| *of == series);
            if let Some((_, host)) = host {
                host.send(Call::SetTrackChoice {
                    series,
                    audio: audio.clone(),
                    subtitle: subtitle.clone(),
                });
            }
            Some(Ok(Reply::Ok))
        }
        _ => None,
    }
}

fn open_playback(file: u64) -> Result<Reply, CoreError> {
    let host = Arc::new(Host::connect(file).map_err(CoreError::internal)?);
    let Reply::Playback { session } = host.call(&Call::OpenPlayback { file })? else {
        return Err(CoreError::internal(tr!("stream-no-session")));
    };
    {
        let mut open = open();
        let open = open.get_or_insert_with(Open::default);
        open.sessions.insert(session.session, host.clone());
        open.series = Some((session.series, host.clone()));
    }
    let poster = crate::stream::poster(session.series);
    Ok(Reply::Playback {
        session: Box::new(as_ours(
            *session,
            host.url(&api::file_path(file)),
            poster.map(|p| p.to_string_lossy().into_owned()),
        )),
    })
}

/// The session as the link takes it: its ids marked as the other computer's, the file at
/// its address there and the poster this phone keeps.
fn as_ours(session: PlaybackSession, path: String, artwork: Option<String>) -> PlaybackSession {
    PlaybackSession {
        session: id(session.session),
        file: id(session.file),
        series: id(session.series),
        prev: session.prev.map(id),
        next: session.next.map(id),
        // The computer lists them among the file's own tracks, or not at all.
        sidecars: Vec::new(),
        path,
        artwork,
        ..session
    }
}

/// The computer finds the skip windows a few seconds after it hears of the chapters, and its
/// own event for them never comes here, so it is asked a few times.
fn ask_for_windows(core: std::sync::Weak<Core>, host: Arc<Host>, session: u64) {
    std::thread::spawn(move || {
        for _ in 0..6 {
            std::thread::sleep(Duration::from_secs(3));
            if host_of(session).is_err() {
                return;
            }
            let Some(windows) = host.skip_windows(session).filter(|w| !w.is_empty()) else {
                continue;
            };
            if let Some(core) = core.upgrade() {
                core.services().bus.debug(
                    Stage::Playback,
                    "skip windows from the other computer",
                    EventBody::SkipWindowsReady {
                        session: id(session),
                        windows,
                    },
                );
            }
            return;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_computers_ids_never_pass_for_this_phones() {
        assert_eq!(theirs(7), None);
        assert_eq!(theirs(id(7)), Some(7));
        // A call about this phone's own file is left to its core.
        let none = std::sync::Weak::new();
        assert!(answer(&none, &Call::OpenPlayback { file: 7 }).is_none());
        let tick = |session| Call::Tick {
            session,
            position: 1.0,
            paused: false,
        };
        assert!(answer(&none, &tick(7)).is_none());
        // Nothing is open there, so a late tick is refused rather than sent to a stranger.
        assert!(matches!(answer(&none, &tick(id(7))), Some(Err(_))));
    }
}
