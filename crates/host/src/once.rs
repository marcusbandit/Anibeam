//! The calls a device sent to count once (#1919, `wire::call_once_path`): a close or a mark
//! it may send again when the first answer never came. The host keeps the id of each one it
//! took, on disk so a restart between the two does not forget it, and the same id again
//! does nothing.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use anibeam_foundation::sync::recover;

/// The ids kept at most. A phone keeps a call it could not send for thirty days, far fewer
/// than this many.
const KEPT: usize = 4096;
/// How long an id is kept: past the thirty days a phone keeps a call it could not send.
const KEPT_FOR: i64 = 40 * 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Taken {
    profile: u64,
    id: String,
    at: i64,
}

pub(crate) struct Onces {
    path: PathBuf,
    /// Read from the file on first use, oldest first.
    taken: Mutex<Option<VecDeque<Taken>>>,
    /// The ids running now: the same id sent twice at once waits for the first to end, so
    /// it runs once; any other goes on beside it.
    running: Mutex<HashSet<(u64, String)>>,
    ended: Condvar,
}

impl Onces {
    pub(crate) fn new(data_dir: &str) -> Onces {
        Onces {
            path: Path::new(data_dir).join("host-once.json"),
            taken: Mutex::new(None),
            running: Mutex::new(HashSet::new()),
            ended: Condvar::new(),
        }
    }

    /// Runs `call` unless `profile` already sent a call with `id` that went through, and
    /// keeps the id when `kept` says this answer counts it. With no id it just runs.
    pub(crate) fn run<T, E>(
        &self,
        profile: u64,
        id: Option<&str>,
        done: impl FnOnce() -> T,
        call: impl FnOnce() -> Result<T, E>,
        kept: impl FnOnce(&T) -> bool,
    ) -> Result<T, E> {
        let Some(id) = id else {
            return call();
        };
        let _turn = self.turn(profile, id);
        if self.has(profile, id) {
            tracing::debug!("host: a call sent again, taken once already");
            return Ok(done());
        }
        let answer = call()?;
        if kept(&answer) {
            self.keep(profile, id);
        }
        Ok(answer)
    }

    /// Waits until no call with this id runs, and marks it running until the turn drops.
    fn turn(&self, profile: u64, id: &str) -> Turn<'_> {
        let key = (profile, id.to_string());
        let mut running = recover(&self.running);
        while running.contains(&key) {
            running = self
                .ended
                .wait(running)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        running.insert(key.clone());
        Turn { onces: self, key }
    }

    fn has(&self, profile: u64, id: &str) -> bool {
        let mut taken = recover(&self.taken);
        let taken = taken.get_or_insert_with(|| load(&self.path));
        taken.iter().any(|t| t.profile == profile && t.id == id)
    }

    fn keep(&self, profile: u64, id: &str) {
        let now = anibeam_foundation::time::now_secs();
        let mut taken = recover(&self.taken);
        let taken = taken.get_or_insert_with(|| load(&self.path));
        taken.retain(|t| now - t.at < KEPT_FOR);
        taken.push_back(Taken {
            profile,
            id: id.to_string(),
            at: now,
        });
        while taken.len() > KEPT {
            taken.pop_front();
        }
        save(&self.path, taken);
    }
}

struct Turn<'a> {
    onces: &'a Onces,
    key: (u64, String),
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        recover(&self.onces.running).remove(&self.key);
        self.onces.ended.notify_all();
    }
}

fn load(path: &Path) -> VecDeque<Taken> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Through a file beside it, so a crash midway leaves the old list whole.
fn save(path: &Path, taken: &VecDeque<Taken>) {
    let Ok(bytes) = serde_json::to_vec(taken) else {
        return;
    };
    let next = path.with_extension("json.new");
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&next, bytes))
        .and_then(|()| std::fs::rename(&next, path));
    if let Err(e) = written {
        tracing::warn!("host: the calls taken once were not kept: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(onces: &Onces, profile: u64, id: Option<&str>, ran: &mut u32) -> &'static str {
        onces
            .run(
                profile,
                id,
                || "done",
                || {
                    *ran += 1;
                    Ok::<_, ()>("ran")
                },
                |_| true,
            )
            .unwrap()
    }

    #[test]
    fn an_id_sent_again_runs_once_and_a_restart_remembers_it() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().to_str().unwrap();
        let mut ran = 0;
        let onces = Onces::new(data);
        assert_eq!(run(&onces, 1, Some("close-0001"), &mut ran), "ran");
        assert_eq!(run(&onces, 1, Some("close-0001"), &mut ran), "done");
        // Another person's call with the same id is theirs
        assert_eq!(run(&onces, 2, Some("close-0001"), &mut ran), "ran");
        // A call with no id runs every time
        assert_eq!(run(&onces, 1, None, &mut ran), "ran");
        assert_eq!(run(&onces, 1, None, &mut ran), "ran");
        assert_eq!(ran, 4);

        let later = Onces::new(data);
        assert_eq!(run(&later, 1, Some("close-0001"), &mut ran), "done");
        assert_eq!(ran, 4);
    }

    #[test]
    fn the_same_id_sent_twice_at_once_runs_once() {
        let dir = tempfile::tempdir().unwrap();
        let onces = std::sync::Arc::new(Onces::new(dir.path().to_str().unwrap()));
        let ran = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let both: Vec<_> = (0..2)
            .map(|_| {
                let (onces, ran) = (onces.clone(), ran.clone());
                std::thread::spawn(move || {
                    onces
                        .run(
                            1,
                            Some("close-0002"),
                            || (),
                            || {
                                ran.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                                std::thread::sleep(std::time::Duration::from_millis(100));
                                Ok::<_, ()>(())
                            },
                            |_| true,
                        )
                        .unwrap();
                })
            })
            .collect();
        for one in both {
            one.join().unwrap();
        }
        assert_eq!(ran.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn a_call_that_failed_or_did_not_count_is_taken_again() {
        let dir = tempfile::tempdir().unwrap();
        let onces = Onces::new(dir.path().to_str().unwrap());
        let failed = onces.run(
            1,
            Some("mark-0001"),
            || 0,
            || Err::<u32, _>("refused"),
            |_| true,
        );
        assert_eq!(failed, Err("refused"));
        let uncounted = onces.run(1, Some("mark-0001"), || 0, || Ok::<_, ()>(1), |_| false);
        assert_eq!(uncounted, Ok(1));
        let counted = onces.run(1, Some("mark-0001"), || 0, || Ok::<_, ()>(2), |_| true);
        assert_eq!(counted, Ok(2));
        let again = onces.run(1, Some("mark-0001"), || 0, || Ok::<_, ()>(3), |_| true);
        assert_eq!(again, Ok(0));
    }
}
