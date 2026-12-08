//! Single instance, spec 4.5: a flock the window takes before anything else, and the
//! service takes in its place. The core knows nothing of any of this.

use std::fs::{File, OpenOptions};
use std::path::Path;

/// The open file is the lock: closing it releases the flock, so this is held for as long as
/// the library is open and never read from.
pub struct Lock(#[allow(dead_code)] File);

fn lock_file(path: &Path) -> std::io::Result<File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

pub fn try_lock(path: &Path) -> std::io::Result<Option<Lock>> {
    let file = lock_file(path)?;
    // flock on Linux and the Mac, LockFileEx on Windows.
    match file.try_lock() {
        Ok(()) => Ok(Some(Lock(file))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Blocks until the lock is free and takes it: the headless service waiting out a window.
#[cfg(unix)]
pub fn wait_lock(path: &Path) -> std::io::Result<Lock> {
    let file = lock_file(path)?;
    file.lock()?;
    Ok(Lock(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_second_lock_on_one_file_is_refused_until_the_first_drops() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.lock");
        let first = try_lock(&path).unwrap();
        assert!(first.is_some());
        assert!(try_lock(&path).unwrap().is_none(), "held");
        drop(first);
        assert!(free_soon(&path).is_some(), "free again");
    }

    /// The lock once it is free, waiting a bounded while for it. A drop closes the file at
    /// once, but a process another test forks in that moment carries a copy of the open
    /// file, and the lock holds until that copy closes too (#645).
    fn free_soon(path: &Path) -> Option<Lock> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(lock) = try_lock(path).unwrap() {
                return Some(lock);
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
