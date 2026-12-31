//! The drives inside a source (#2142): one mounted on a folder in it, or behind a
//! link in it. What such a drive leaves behind when it is out may be an empty folder or no
//! folder at all, and only the mount table tells that from shows that were deleted. Which
//! drives there were is kept, since one may go while Anibeam is closed.

use std::cell::LazyCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use anibeam_contract::CoreError;
use anibeam_foundation::store::settings as kv;

use crate::mounts;

/// The folders of one source that were on a drive of their own, each with the mount point
/// of that drive.
pub(crate) type Drives = BTreeMap<String, String>;

type BySource = BTreeMap<String, Drives>;

pub(crate) fn kept(conn: &Connection, source: &str) -> Result<Drives, CoreError> {
    let mut all: BySource = kv::get_or_default(conn, kv::DRIVES_INSIDE)?;
    Ok(all.remove(source).unwrap_or_default())
}

/// Those of every source.
pub(crate) fn all_kept(conn: &Connection) -> Result<Drives, CoreError> {
    let all: BySource = kv::get_or_default(conn, kv::DRIVES_INSIDE)?;
    Ok(all.into_values().flatten().collect())
}

pub(crate) fn keep(conn: &Connection, source: &str, drives: Drives) -> Result<(), CoreError> {
    let mut all: BySource = kv::get_or_default(conn, kv::DRIVES_INSIDE)?;
    let before = if drives.is_empty() {
        all.remove(source)
    } else {
        all.insert(source.to_string(), drives)
    };
    if before.as_ref() == all.get(source) {
        return Ok(());
    }
    kv::set(conn, kv::DRIVES_INSIDE, &all)
}

/// The source at `from` is at `to` now. Its links still lead where they did.
pub(crate) fn follow(conn: &Connection, from: &str, to: &str) -> Result<(), CoreError> {
    let drives = kept(conn, from)?;
    keep(conn, from, Drives::new())?;
    let moved = drives.into_iter().filter_map(|(at, mount)| {
        let at = Path::new(to).join(Path::new(&at).strip_prefix(from).ok()?);
        Some((at.to_string_lossy().into_owned(), mount))
    });
    keep(conn, to, moved.collect())
}

/// The folders whose drive is not among the `mounted`. Only those that still lead to where
/// it was mounted, there or not, since a desktop removes that folder with the drive: a link
/// that is gone or leads elsewhere was changed by somebody.
pub(crate) fn out(drives: &Drives, mounted: &HashSet<PathBuf>) -> Vec<String> {
    let asleep = LazyCell::new(mounts::asleep);
    let away = |(at, mount): &(&String, &String)| {
        let mount = Path::new(mount);
        !mounted.contains(mount) && mounts::locate(Path::new(at), &asleep).0.starts_with(mount)
    };
    let drives = drives.iter().filter(away);
    drives.map(|(at, _)| at.clone()).collect()
}

/// The drives a walk came upon, from the `folders` it looked in: each that is on another
/// mount than the folder it is in.
pub(crate) fn seen(folders: &HashMap<PathBuf, PathBuf>, mounted: &HashSet<PathBuf>) -> Drives {
    let mount = |real: &Path| {
        real.ancestors()
            .find(|at| mounted.contains(*at))
            .map(Path::to_path_buf)
    };
    let on: HashMap<&Path, Option<PathBuf>> = folders
        .iter()
        .map(|(real, at)| (at.as_path(), mount(real)))
        .collect();
    on.iter()
        .filter_map(|(at, mount)| {
            let mount = mount.as_ref()?;
            let above = on.get(at.parent()?)?;
            // The system disk is never out.
            (above.as_ref() != Some(mount) && mount.parent().is_some()).then(|| {
                let text = |p: &Path| p.to_string_lossy().into_owned();
                (text(at), text(mount))
            })
        })
        .collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use anibeam_foundation::store::testing::conn;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn drives(of: &[(&Path, &Path)]) -> Drives {
        let text = |p: &Path| p.to_string_lossy().into_owned();
        of.iter().map(|(at, m)| (text(at), text(m))).collect()
    }

    #[test]
    fn a_walk_sees_the_drives_mounted_in_a_source_and_behind_its_links() {
        let folders = [
            ("/data/lib", "/data/lib"),
            ("/data/lib/Show", "/data/lib/Show"),
            ("/data/lib/disk", "/data/lib/disk"),
            ("/data/lib/disk/Show", "/data/lib/disk/Show"),
            ("/mnt/usb/Anime", "/data/lib/Linked"),
            ("/mnt/usb/Anime/Show", "/data/lib/Linked/Show"),
            ("/srv/Other", "/data/lib/System"),
        ];
        let folders = folders.map(|(real, at)| (real.into(), at.into())).into();
        let mounted = ["/", "/data", "/data/lib/disk", "/mnt/usb", "/mnt/unused"];
        let want = [
            ("/data/lib/Linked", "/mnt/usb"),
            ("/data/lib/disk", "/data/lib/disk"),
        ];
        let want = want.map(|(at, m)| (Path::new(at), Path::new(m)));
        assert_eq!(
            seen(&folders, &mounted.map(PathBuf::from).into()),
            drives(&want)
        );
    }

    #[test]
    fn a_drive_is_out_until_it_is_mounted_or_its_link_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        let (bare, gone) = (top.join("lib/bare"), top.join("lib/gone"));
        let (link, removed) = (top.join("lib/link"), top.join("lib/removed"));
        let (moved, folder) = (top.join("lib/moved"), top.join("lib/folder"));
        let usb = top.join("usb");
        fs::create_dir_all(&bare).unwrap();
        // One link leads to another place now, and one is a plain folder.
        fs::create_dir_all(&folder).unwrap();
        symlink(top.join("other"), &moved).unwrap();
        symlink(usb.join("Anime"), &link).unwrap();
        let all = drives(&[
            (&bare, &bare),
            (&gone, &gone),
            (&link, &usb),
            (&removed, &usb),
            (&moved, &usb),
            (&folder, &usb),
        ]);
        let want = [&bare, &gone, &link].map(|p| p.to_string_lossy().into_owned());
        assert_eq!(out(&all, &HashSet::new()), want);
        assert_eq!(out(&all, &[bare, usb].into()), want[1..2]);
    }

    #[test]
    fn the_drives_of_a_source_move_and_go_with_it() {
        let c = &conn();
        let one = drives(&[(Path::new("/lib/usb"), Path::new("/mnt/usb"))]);
        keep(c, "/lib", one.clone()).unwrap();
        keep(c, "/lib2", one.clone()).unwrap();
        follow(c, "/lib", "/new/place").unwrap();
        assert!(kept(c, "/lib").unwrap().is_empty());
        let moved = drives(&[(Path::new("/new/place/usb"), Path::new("/mnt/usb"))]);
        assert_eq!(kept(c, "/new/place").unwrap(), moved);
        keep(c, "/new/place", Drives::new()).unwrap();
        assert_eq!(all_kept(c).unwrap(), one);
    }
}
