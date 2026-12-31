//! The drives inside a source (#2142): one mounted on a folder in it, or behind a
//! link in it. What such a drive leaves behind when it is out may be an empty folder or no
//! folder at all, and only the mount table tells that from shows that were deleted. Which
//! drives there were is kept, since one may go while Anibeam is closed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use anibeam_contract::CoreError;
use anibeam_foundation::paths::under;
use anibeam_foundation::store::settings as kv;

use crate::mounts::{self, Points, Table};

/// The folders of one source that were on a drive of their own, each with the mount point
/// of that drive.
pub(crate) type Drives = BTreeMap<String, String>;

type BySource = BTreeMap<String, Drives>;

pub(crate) fn kept(conn: &Connection, source: &str) -> Result<Drives, CoreError> {
    let mut all: BySource = kv::get_or_default(conn, kv::DRIVES_INSIDE)?;
    Ok(all.remove(source).unwrap_or_default())
}

/// Those of every source that hold one of these paths.
pub(crate) fn holding(conn: &Connection, paths: &[&str]) -> Result<Drives, CoreError> {
    those(conn, |at| paths.iter().any(|path| under(path, at)))
}

/// Those of every source that hold this path or are further in.
pub(crate) fn around(conn: &Connection, path: &str) -> Result<Drives, CoreError> {
    those(conn, |at| under(path, at) || under(at, path))
}

fn those(conn: &Connection, take: impl Fn(&str) -> bool) -> Result<Drives, CoreError> {
    let all: BySource = kv::get_or_default(conn, kv::DRIVES_INSIDE)?;
    let all = all.into_values().flatten();
    Ok(all.filter(|(at, _)| take(at)).collect())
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

/// The source at `from` is at `to` now, and so is what is mounted in it. Its links still
/// lead where they did.
pub(crate) fn follow(conn: &Connection, from: &str, to: &str) -> Result<(), CoreError> {
    let drives = kept(conn, from)?;
    keep(conn, from, Drives::new())?;
    let moved = drives.into_iter().filter_map(|(at, mount)| {
        let moved = |path: &str| {
            let rest = Path::new(path).strip_prefix(from).ok()?;
            Some(Path::new(to).join(rest).to_string_lossy().into_owned())
        };
        Some((moved(&at)?, moved(&mount).unwrap_or(mount)))
    });
    keep(conn, to, moved.collect())
}

/// The folders whose drive is not mounted. Only those that still lead to where
/// it was mounted, there or not, since a desktop removes that folder with the drive: a link
/// that is gone or leads elsewhere was changed by somebody.
pub(crate) fn out(drives: &Drives, now: &Points) -> Vec<String> {
    let away = |(at, mount): &(&String, &String)| {
        let (at, mount) = (Path::new(at), Path::new(mount));
        if now.mounted.contains(mount) {
            return false;
        }
        // A scan reads the folder a link is in, so the share that one is on is not left
        // asleep. The one the link leads to is.
        let folder = at.parent().unwrap_or(at);
        let folder = mounts::locate(folder, &now.idle).0;
        let shares = now.shares.iter().filter(|s| !folder.starts_with(s));
        let asleep: Vec<PathBuf> = now.idle.iter().chain(shares).cloned().collect();
        mounts::locate(at, &asleep).0.starts_with(mount)
    };
    let drives = drives.iter().filter(away);
    drives.map(|(at, _)| at.clone()).collect()
}

/// The folders whose drive is not there even for somebody who looks.
#[derive(Default)]
pub(crate) struct Away {
    pub out: Vec<String>,
    /// Those of them that cannot be listed, so there is nothing in the drive's place. Each
    /// further look at an automount among them would wait for the drive again.
    nothing: Vec<String>,
}

impl Away {
    /// Looks once in each folder whose drive is out, which mounts one that an automount had
    /// let go.
    pub(crate) fn look(drives: &Drives, table: impl Fn() -> Table) -> Away {
        let mut out = out(drives, &table().points());
        if out.is_empty() {
            return Away::default();
        }
        let shut = |at: &&String| std::fs::read_dir(at).is_err();
        let mut nothing: Vec<String> = out.iter().filter(shut).cloned().collect();
        let still = self::out(drives, &table().points());
        out.retain(|at| still.contains(at));
        nothing.retain(|at| still.contains(at));
        Away { out, nothing }
    }

    /// Whether `path` was on one of those drives, and nothing else can be there now.
    pub(crate) fn took(&self, path: &str) -> bool {
        self.nothing.iter().any(|at| under(path, at))
    }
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
        assert_eq!(out(&all, &Points::default()), want);
        let mounted = Points {
            mounted: [bare, usb.clone()].into(),
            ..Points::default()
        };
        assert_eq!(out(&all, &mounted), want[1..2]);
        // The same in a source on a network share, and with one the drive is no part of.
        let share = Points {
            shares: vec![top.join("lib"), top.join("other")],
            ..Points::default()
        };
        assert_eq!(out(&all, &share), want);
        // A link into a share or an idle automount is not followed further than that.
        for (shares, idle) in [(vec![usb.clone()], vec![]), (vec![], vec![usb])] {
            let asleep = Points {
                shares,
                idle,
                ..Points::default()
            };
            assert_eq!(out(&all, &asleep), want);
        }
    }

    /// The look mounts a drive that an automount had let go. One that stays out leaves
    /// nothing behind, or a folder somebody can save in.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_look_tells_a_drive_that_is_out_from_one_that_was_idle() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        let [bare, gone, idle] = ["bare", "gone", "idle"].map(|at| top.join(at));
        fs::create_dir(&bare).unwrap();
        let all = drives(&[(&bare, &bare), (&gone, &gone), (&idle, &idle)]);
        let reads = std::cell::Cell::new(0);
        let away = Away::look(&all, || {
            reads.set(reads.get() + 1);
            let mounted = format!("90 80 8:17 / {} rw - ext4 /dev/sdb1 rw\n", idle.display());
            Table::of(if reads.get() == 1 { "" } else { &mounted })
        });
        let text = |p: &Path| p.to_string_lossy().into_owned();
        assert_eq!(away.out, [text(&bare), text(&gone)]);
        let took = [&bare, &gone, &idle].map(|at| away.took(&text(&at.join("Show/01.mkv"))));
        assert_eq!(took, [false, true, false]);
    }

    #[test]
    fn the_drives_of_a_source_move_and_go_with_it() {
        let c = &conn();
        let path = Path::new;
        let one = drives(&[
            (path("/lib/disk"), path("/lib/disk")),
            (path("/lib/usb"), path("/mnt/usb")),
        ]);
        keep(c, "/lib", one.clone()).unwrap();
        keep(c, "/lib2", one.clone()).unwrap();
        follow(c, "/lib", "/new/place").unwrap();
        assert!(kept(c, "/lib").unwrap().is_empty());
        let moved = drives(&[
            (path("/new/place/disk"), path("/new/place/disk")),
            (path("/new/place/usb"), path("/mnt/usb")),
        ]);
        assert_eq!(kept(c, "/new/place").unwrap(), moved);
        let holding = holding(c, &["/new/place/disk/Show/01.mkv", "/lib2/usb2/01.mkv"]);
        assert_eq!(
            holding.unwrap().into_keys().collect::<Vec<_>>(),
            ["/new/place/disk"]
        );
        keep(c, "/new/place", Drives::new()).unwrap();
        assert!(kept(c, "/new/place").unwrap().is_empty());
        assert_eq!(kept(c, "/lib2").unwrap(), one);
    }
}
