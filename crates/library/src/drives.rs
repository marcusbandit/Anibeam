//! Which drive a folder was on when it was last seen whole (#1690). The mount point of an
//! unmounted drive may still be there as a folder, with a stray show in it, and only the mount
//! tells it from the drive. The mount point is what is remembered, not the device's number,
//! which can be another one after a restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use anibeam_contract::CoreError;
use anibeam_foundation::store::settings as kv;

use crate::mounts;

/// What the last full scan of each library folder saw: the mount point it was on, and how many
/// videos were in it. A folder on the system disk is not in it.
type Remembered = BTreeMap<String, (String, u64)>;

/// The mount point `folder` is on, links followed: of the nearest folder above it when it is
/// not there itself. None on the system disk. On Windows it is the drive's root.
pub fn mount_of(folder: &Path) -> Option<PathBuf> {
    mount_above(&mounts::locate(folder, &mounts::asleep()).0)
}

#[cfg(unix)]
fn mount_above(real: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    // The dot asks for what is mounted there, which an automount only mounts when asked
    let device = |at: &Path| std::fs::metadata(at.join(".")).ok().map(|m| m.dev());
    let (at, on) = real.ancestors().find_map(|at| Some((at, device(at)?)))?;
    at.ancestors()
        .zip(at.ancestors().skip(1))
        .find(|(_, up)| device(up) != Some(on))
        .map(|(at, _)| at.to_path_buf())
}

#[cfg(not(unix))]
fn mount_above(real: &Path) -> Option<PathBuf> {
    let root = real.ancestors().last()?;
    root.is_dir().then(|| root.to_path_buf())
}

/// Whether `folder` was on the drive mounted at `mount` and is not on it now.
pub fn left(folder: &Path, mount: &Path) -> bool {
    mount_of(folder).is_none_or(|now| !now.starts_with(mount))
}

/// Remembers the drive a full scan of the library folder `source` read, `videos` files on
/// `mount`. With the drive it was on before gone, a few files are a bare mount point's strays
/// and change nothing; most of the videos are the library, moved to another disk.
pub(crate) fn remember(
    conn: &Connection,
    source: &str,
    mount: Option<&Path>,
    videos: u64,
) -> Result<(), CoreError> {
    let mut all: Remembered = kv::get_or_default(conn, kv::LIBRARY_DRIVES)?;
    let before = all.get(source).cloned();
    let gone = before
        .as_ref()
        .filter(|(was, _)| mount.is_none_or(|now| !now.starts_with(was)));
    if gone.is_some_and(|(_, held)| videos * 2 <= *held) {
        return Ok(());
    }
    let now = mount.map(|m| (m.to_string_lossy().into_owned(), videos));
    if before == now {
        return Ok(());
    }
    match now {
        Some(seen) => all.insert(source.to_string(), seen),
        None => all.remove(source),
    };
    kv::set(conn, kv::LIBRARY_DRIVES, &all)
}

/// Forgets a library folder that was removed.
pub(crate) fn forget(conn: &Connection, source: &str) -> Result<(), CoreError> {
    let mut all: Remembered = kv::get_or_default(conn, kv::LIBRARY_DRIVES)?;
    if all.remove(source).is_some() {
        kv::set(conn, kv::LIBRARY_DRIVES, &all)?;
    }
    Ok(())
}

/// The mount points the library's folders were on.
#[derive(Clone, Debug, Default)]
pub struct Drives(Vec<PathBuf>);

impl Drives {
    pub fn load(conn: &Connection) -> Result<Drives, CoreError> {
        let all: Remembered = kv::get_or_default(conn, kv::LIBRARY_DRIVES)?;
        Ok(Drives(
            all.into_values().map(|(mount, _)| mount.into()).collect(),
        ))
    }

    /// Whether `folder` belongs on one of these drives and that drive is not connected.
    pub fn out(&self, folder: &str) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let (real, _) = mounts::locate(Path::new(folder), &mounts::asleep());
        self.0
            .iter()
            .filter(|mount| real.starts_with(mount))
            .max_by_key(|mount| mount.components().count())
            .is_some_and(|mount| left(&real, mount))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::store::testing::conn;

    fn mounts(conn: &Connection) -> Vec<PathBuf> {
        Drives::load(conn).unwrap().0
    }

    /// `/dev/shm` is a file system of its own on every Linux machine.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_is_on_the_drive_mounted_above_it() {
        let shm = Path::new("/dev/shm");
        let on = tempfile::tempdir_in(shm).unwrap();
        assert_eq!(mount_of(on.path()).as_deref(), Some(shm));
        assert_eq!(mount_of(&on.path().join("not/made")).as_deref(), Some(shm));
        assert!(!left(on.path(), shm));
        assert_eq!(mount_of(Path::new("/")), None);

        // Through a link from another disk
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(on.path(), &link).unwrap();
        assert_eq!(mount_of(&link).as_deref(), Some(shm));

        // A folder that is there with nothing mounted on it
        let bare = dir.path().join("drive");
        std::fs::create_dir(&bare).unwrap();
        assert!(left(&bare, &bare));
        let drives = Drives(vec![shm.to_path_buf(), bare.clone()]);
        assert!(drives.out(&bare.join("Show").to_string_lossy()));
        assert!(!drives.out(&link.to_string_lossy()));
        assert!(!drives.out(&dir.path().to_string_lossy()));
    }

    #[test]
    fn a_few_files_on_the_bare_mount_point_do_not_replace_the_drive() {
        let c = &conn();
        let (drive, lib) = (Path::new("/mnt/drive"), "/mnt/drive/Anime");
        remember(c, lib, Some(drive), 40).unwrap();
        for strays in [0, 3, 20] {
            remember(c, lib, None, strays).unwrap();
            assert_eq!(mounts(c), [drive]);
        }
        // The library itself, now on the system disk
        remember(c, lib, None, 30).unwrap();
        assert!(mounts(c).is_empty());

        // On a drive again, with everything deleted there
        remember(c, lib, Some(drive), 40).unwrap();
        remember(c, lib, Some(drive), 0).unwrap();
        remember(c, lib, None, 0).unwrap();
        assert_eq!(mounts(c), [drive]);
        forget(c, lib).unwrap();
        assert!(mounts(c).is_empty());
    }
}
