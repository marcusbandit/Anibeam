//! Which drive a folder was on when it was last seen whole (#1690). The mount point of an
//! unmounted drive may still be there as a folder, with a stray show in it, and only the mount
//! tells it from the drive. The mount point is what is remembered, not the device's number,
//! which can be another one after a restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use anibeam_contract::CoreError;
use anibeam_foundation::paths::{normalise, under};
use anibeam_foundation::store::Store;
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

/// Whether `mount` is below `folder`, links followed: a drive mounted inside it.
pub fn below(mount: &Path, folder: &Path) -> bool {
    let (real, _) = mounts::locate(folder, &mounts::asleep());
    mount != real && mount.starts_with(real)
}

/// How many videos the library has on record for a source.
pub(crate) fn on_record(conn: &Connection, source: u64) -> Result<u64, CoreError> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM files f JOIN series s ON s.id = f.series_id WHERE s.source_id = ?1",
        [source as i64],
        |r| r.get(0),
    )?;
    Ok(n as u64)
}

/// Remembers the drive a full scan of the library folder `source` read, `videos` files on
/// `mount`. With the drive it was on before gone, a few files are a bare mount point's strays
/// and change nothing; most of the videos are the library, moved to another disk. `held` is
/// how many were on record before this scan: downloads came in since the last full one. A scan
/// a person `asked` for takes the videos that are there for the library, however few.
pub(crate) fn remember(
    conn: &Connection,
    source: &str,
    mount: Option<&Path>,
    videos: u64,
    held: u64,
    asked: bool,
) -> Result<(), CoreError> {
    let mut all: Remembered = kv::get_or_default(conn, kv::LIBRARY_DRIVES)?;
    let before = all.get(source).cloned();
    let gone = before
        .as_ref()
        .filter(|(was, _)| mount.is_none_or(|now| !now.starts_with(was)));
    let now = match gone {
        // Kept, with the larger count: the scan of the strays may take the rest off record
        Some((was, count)) if !(asked && videos > 0) && videos * 2 <= held.max(*count) => {
            Some((was.clone(), held.max(*count)))
        }
        _ => mount.map(|m| (m.to_string_lossy().into_owned(), videos)),
    };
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

/// A save folder picked in Settings, and the mount point it was on when it was last seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub folder: String,
    /// `SYSTEM_DISK` on the system disk. None when it is not known: the folder was picked
    /// before this was kept, and was not there when it was looked up.
    pub mount: Option<String>,
}

/// The mount of a pick that was on no drive of its own.
const SYSTEM_DISK: &str = "/";

impl Pick {
    /// A folder that is there now, with the mount it is on.
    pub fn of(folder: &str) -> Pick {
        let mount = mount_of(Path::new(folder));
        Pick {
            folder: normalise(folder),
            mount: Some(mount.map_or(SYSTEM_DISK.to_string(), |m| {
                m.to_string_lossy().into_owned()
            })),
        }
    }

    /// Whether it was on a drive that is not connected.
    pub fn out(&self) -> bool {
        let mount = self.mount.as_deref().filter(|m| *m != SYSTEM_DISK);
        mount.is_some_and(|m| left(Path::new(&self.folder), Path::new(m)))
    }
}

/// The save folders picked so far, the newest last.
pub fn picks(conn: &Connection) -> Result<Vec<Pick>, CoreError> {
    let all: Vec<(String, Option<String>)> = kv::get_or_default(conn, kv::SAVE_FOLDERS_PICKED)?;
    let each = all.into_iter();
    Ok(each.map(|(folder, mount)| Pick { folder, mount }).collect())
}

pub fn set_picks(conn: &Connection, picks: Vec<Pick>) -> Result<(), CoreError> {
    let all: Vec<_> = picks.into_iter().map(|p| (p.folder, p.mount)).collect();
    kv::set(conn, kv::SAVE_FOLDERS_PICKED, &all)
}

/// A download goes to the picked `folder`: the pick as it is now, for `take_picks`, when its
/// mount was not known or a drive was mounted there since. Looked up with the store let go: a
/// mount that hangs would hold it.
pub fn pick_used(store: &Store, folder: &str) -> Result<Option<Pick>, CoreError> {
    let folder = normalise(folder);
    let kept = store.read(picks)?.into_iter().rfind(|p| p.folder == folder);
    let was = kept.and_then(|p| p.mount).map(PathBuf::from);
    let now = Pick::of(&folder);
    let on = PathBuf::from(now.mount.as_deref().unwrap_or(SYSTEM_DISK));
    let news = was.is_none_or(|was| on != was && on.starts_with(was));
    Ok(news.then_some(now))
}

/// Keeps each of `now` in place of what was kept of the same folder, if anything was.
pub fn take_picks(conn: &Connection, now: &[Pick]) -> Result<(), CoreError> {
    let mut all = picks(conn)?;
    for now in now {
        let mut known = false;
        for pick in all.iter_mut().filter(|p| p.folder == now.folder) {
            *pick = now.clone();
            known = true;
        }
        if !known {
            all.push(now.clone());
        }
    }
    set_picks(conn, all)
}

/// A scan a person asked for found `videos` in a library folder: a pick with some of them in
/// it is taken where it is now, its old drive gone or not.
pub(crate) fn picks_found<'a>(
    conn: &Connection,
    videos: impl Iterator<Item = &'a str> + Clone,
) -> Result<(), CoreError> {
    // Only a pick the scan just read is looked up, so none of them is on a mount that hangs.
    let found = |p: &Pick| videos.clone().any(|v| under(v, &p.folder));
    let mut now = picks(conn)?;
    now.retain(|p| found(p) && p.out());
    if now.is_empty() {
        return Ok(());
    }
    let now: Vec<_> = now.iter().map(|p| Pick::of(&p.folder)).collect();
    take_picks(conn, &now)
}

/// The mount point each of the library's folders was on.
#[derive(Clone, Debug, Default)]
pub struct Drives(BTreeMap<String, PathBuf>);

impl Drives {
    pub fn load(conn: &Connection) -> Result<Drives, CoreError> {
        let all: Remembered = kv::get_or_default(conn, kv::LIBRARY_DRIVES)?;
        let each = all.into_iter();
        Ok(Drives(
            each.map(|(source, (mount, _))| (source, mount.into()))
                .collect(),
        ))
    }

    /// Whether the drive the library folder `source` was on is not connected. Its own scans
    /// decide: another folder that was on the same drive may be gone for good.
    pub fn source_out(&self, source: &str) -> bool {
        let mount = self.0.get(source);
        mount.is_some_and(|mount| left(Path::new(source), mount))
    }

    /// Whether `folder`, in no library folder, belongs on one of these drives and that drive
    /// is not connected.
    pub fn out(&self, folder: &str) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let (real, _) = mounts::locate(Path::new(folder), &mounts::asleep());
        self.above(&real).is_some_and(|mount| left(&real, mount))
    }

    /// Whether `folder`, inside `outer`, belongs on one of these drives and `outer` does not:
    /// the drive was mounted between them, or a link in `outer` leads to it.
    pub fn between(&self, outer: &str, folder: &str) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let asleep = mounts::asleep();
        let (real, _) = mounts::locate(Path::new(folder), &asleep);
        let (outer, _) = mounts::locate(Path::new(outer), &asleep);
        self.above(&real)
            .is_some_and(|mount| !outer.starts_with(mount))
    }

    /// The nearest of these mount points that `real` is under.
    fn above(&self, real: &Path) -> Option<&PathBuf> {
        let above = self.0.values().filter(|mount| real.starts_with(mount));
        above.max_by_key(|mount| mount.components().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::store::testing::conn;

    fn mounts(conn: &Connection) -> Vec<PathBuf> {
        Drives::load(conn).unwrap().0.into_values().collect()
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
        let drives = Drives(BTreeMap::from([
            ("shm".to_string(), shm.to_path_buf()),
            (bare.to_string_lossy().into_owned(), bare.clone()),
        ]));
        assert!(drives.out(&bare.join("Show").to_string_lossy()));
        assert!(!drives.out(&link.to_string_lossy()));
        assert!(!drives.out(&dir.path().to_string_lossy()));
        // A library folder goes by its own record alone
        assert!(drives.source_out(&bare.to_string_lossy()));
        assert!(!drives.source_out(&bare.join("Show").to_string_lossy()));

        assert!(below(shm, Path::new("/dev")));
        assert!(!below(shm, shm));
        assert!(!below(shm, on.path()));
    }

    #[test]
    fn a_few_files_on_the_bare_mount_point_do_not_replace_the_drive() {
        let c = &conn();
        let (drive, lib) = (Path::new("/mnt/drive"), "/mnt/drive/Anime");
        remember(c, lib, Some(drive), 40, 0, false).unwrap();
        for strays in [0, 3, 20] {
            remember(c, lib, None, strays, 40, false).unwrap();
            assert_eq!(mounts(c), [drive]);
        }
        // The library itself, now on the system disk
        remember(c, lib, None, 30, 40, false).unwrap();
        assert!(mounts(c).is_empty());

        // On a drive again, with everything deleted there
        remember(c, lib, Some(drive), 40, 40, false).unwrap();
        remember(c, lib, Some(drive), 0, 40, false).unwrap();
        remember(c, lib, None, 0, 0, false).unwrap();
        assert_eq!(mounts(c), [drive]);

        // Twelve came in since that scan. The one that reads a stray may take them off record,
        // and the stray still is not the library the next time.
        remember(c, lib, None, 1, 12, false).unwrap();
        remember(c, lib, None, 1, 1, false).unwrap();
        assert_eq!(mounts(c), [drive]);

        // Asked for by hand, a folder started anew is the library, and an empty one is not
        remember(c, lib, None, 0, 1, true).unwrap();
        assert_eq!(mounts(c), [drive]);
        remember(c, lib, None, 1, 1, true).unwrap();
        assert!(mounts(c).is_empty());
        remember(c, lib, Some(drive), 40, 40, false).unwrap();
        forget(c, lib).unwrap();
        assert!(mounts(c).is_empty());
    }
}
