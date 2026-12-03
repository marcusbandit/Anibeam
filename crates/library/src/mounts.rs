//! Where a source really is, and how the library hears that a drive came or
//! went (#1191). A mount makes no event inotify can see, so on Linux the
//! kernel's own mount table says it. Elsewhere, and for a plain folder, a
//! watch on the folders [`above`] a source does.

use std::path::{Component, Path, PathBuf};

/// Where a source that is not there will be once its drive is, links followed, and the nearest
/// folder above it that is there now. Nothing is looked for on the mount points in `asleep`
/// ([`asleep`]): each look there can wait for a drive that is not plugged in.
pub fn locate(source: &Path, asleep: &[PathBuf]) -> (PathBuf, PathBuf) {
    let parts = |p: &Path| -> Vec<_> {
        let each = p.components().map(|c| c.as_os_str().to_owned());
        each.rev().collect()
    };
    let (mut real, mut near) = (PathBuf::new(), PathBuf::new());
    let (mut todo, mut links, mut there) = (parts(source), 0, true);
    while let Some(part) = todo.pop() {
        match Path::new(&part).components().next() {
            Some(Component::Normal(_)) => {
                there &= !asleep.contains(&real);
                let at = real.join(&part);
                // Looking at the mount point itself would wake it too.
                if there && asleep.contains(&at) {
                    real = at;
                    near.clone_from(&real);
                    continue;
                }
                let kind = there.then(|| at.symlink_metadata().ok()).flatten();
                // At most this many links, so a loop of them ends.
                if kind.as_ref().is_some_and(|k| k.is_symlink())
                    && links < 40
                    && let Ok(to) = at.read_link()
                {
                    links += 1;
                    todo.extend(parts(&to));
                    continue;
                }
                there = kind.is_some_and(|k| k.is_dir());
                real = at;
            }
            Some(Component::ParentDir) => {
                real.pop();
            }
            Some(Component::CurDir) | None => {}
            // A Windows drive letter with no drive has no root.
            Some(Component::RootDir) => {
                real.push(&part);
                there = real.is_dir();
            }
            Some(Component::Prefix(_)) => {
                real.push(&part);
                there = false;
            }
        }
        if there {
            near.clone_from(&real);
        }
    }
    // Back already: what says it goes again is the folder it is in.
    if near == real {
        near.pop();
    }
    (real, near)
}

/// The folders whose events say that the source at `real` came or went: for
/// a missing one the folder `near` above it, and on a Mac the one every
/// volume is mounted in, since a source's own watch is silent about its
/// unmount.
pub fn above(real: &Path, near: Option<&Path>) -> Vec<PathBuf> {
    let mac = cfg!(target_os = "macos");
    let volumes = Path::new("/Volumes");
    let mut dirs = Vec::new();
    if mac && real != volumes && real.starts_with(volumes) {
        dirs.push(volumes.to_path_buf());
    }
    if let Some(near) = near.filter(|n| !n.as_os_str().is_empty())
        // FSEvents has no shallow watch: one on `/` takes in the whole disk.
        // On Windows a watch on a drive's root keeps it from being ejected.
        && !(cfg!(any(target_os = "macos", windows)) && near.parent().is_none())
        && !dirs.iter().any(|d| d == near)
    {
        dirs.push(near.to_path_buf());
    }
    dirs
}

#[cfg(target_os = "linux")]
pub use table::{MountWatch, asleep, has_left, mount_of};

/// The automounts with nothing mounted on them now. The mount table says when that changes.
#[cfg(not(target_os = "linux"))]
pub fn asleep() -> Vec<PathBuf> {
    Vec::new()
}

/// A mount, by its ID in the mount table and its mount point.
pub type Mounted = (Vec<u8>, PathBuf);

/// The mount the folder at `real` is on.
#[cfg(not(target_os = "linux"))]
pub fn mount_of(_real: &Path) -> Option<Mounted> {
    None
}

/// Whether that mount is gone and left a bare mount point.
#[cfg(not(target_os = "linux"))]
pub fn has_left(_mount: &Mounted) -> bool {
    false
}

#[cfg(target_os = "linux")]
mod table {
    use super::*;
    use rustix::event::{PollFd, PollFlags, poll};
    use std::collections::HashSet;
    use std::fs::File;
    use std::io::{self, Read, Seek};
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::net::UnixStream;
    use std::thread::JoinHandle;

    const TABLE: &str = "/proc/self/mountinfo";

    /// One line of the mount table. The options are left out: a drive
    /// remounted read-only has not gone anywhere.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    struct Mount {
        id: Vec<u8>,
        device: Vec<u8>,
        root: Vec<u8>,
        at: PathBuf,
        /// An automount, which mounts the real thing once it is looked at.
        auto: bool,
        /// A network share, which mounts the shares inside it the same way.
        share: bool,
    }

    /// The automounts with nothing mounted on them now. [`MountWatch`] says when that changes.
    pub fn asleep() -> Vec<PathBuf> {
        let now = parse(&std::fs::read(TABLE).unwrap_or_default());
        let used = |at: &Path| now.iter().any(|m| !m.auto && m.at.starts_with(at));
        let idle = |m: &&Mount| m.auto && !used(&m.at);
        now.iter().filter(idle).map(|m| m.at.clone()).collect()
    }

    /// The nearest mount at or above `path`, a real one before the automount under it.
    fn nearest<'a>(now: &'a HashSet<Mount>, path: &Path) -> Option<&'a Mount> {
        now.iter()
            .filter(|m| path.starts_with(&m.at))
            .max_by_key(|m| (m.at.components().count(), !m.auto, &m.id))
    }

    pub fn mount_of(real: &Path) -> Option<Mounted> {
        let now = parse(&std::fs::read(TABLE).ok()?);
        nearest(&now, real).map(|m| (m.id.clone(), m.at.clone()))
    }

    pub fn has_left(mount: &Mounted) -> bool {
        std::fs::read(TABLE).is_ok_and(|table| left(&parse(&table), mount))
    }

    /// Not when something else is mounted there, nor when looking there would mount it again.
    fn left(now: &HashSet<Mount>, (id, at): &Mounted) -> bool {
        !now.iter().any(|m| m.id == *id && m.at == *at)
            && nearest(now, at).is_some_and(|m| m.at != *at && !m.auto && !m.share)
    }

    /// A thread asleep until the kernel says the mount table changed.
    pub struct MountWatch {
        stop: UnixStream,
        thread: JoinHandle<()>,
    }

    impl MountWatch {
        /// Hands `changed` the mount points that came or went, each time
        /// some do.
        pub fn new(changed: impl Fn(Vec<PathBuf>) + Send + 'static) -> io::Result<MountWatch> {
            // Opened before it is first read, so no change falls between.
            let table = File::open(TABLE)?;
            let mut before = parse(&std::fs::read(TABLE)?);
            let (stop, stopped) = UnixStream::pair()?;
            let thread = std::thread::Builder::new()
                .name("mount table".into())
                .spawn(move || {
                    loop {
                        let mut fds = [
                            PollFd::new(&table, PollFlags::PRI),
                            PollFd::new(&stopped, PollFlags::IN),
                        ];
                        match poll(&mut fds, None) {
                            Err(rustix::io::Errno::INTR) => continue,
                            Err(_) => return,
                            Ok(_) => {}
                        }
                        // The other end was dropped.
                        if !fds[1].revents().is_empty() {
                            return;
                        }
                        // Through the open file, which needs no new descriptor.
                        let mut now = Vec::new();
                        if (&table).rewind().is_err() || (&table).read_to_end(&mut now).is_err() {
                            continue;
                        }
                        let now = parse(&now);
                        let points = difference(&before, &now);
                        before = now;
                        if !points.is_empty() {
                            changed(points);
                        }
                    }
                })?;
            Ok(MountWatch { stop, thread })
        }

        /// Ends the thread and waits for it.
        pub fn stop(self) {
            drop(self.stop);
            let _ = self.thread.join();
        }
    }

    /// `36 35 98:0 /root /mount/point rw shared:1 - ext4 /dev/sda1 rw`, with
    /// any number of optional fields before the dash.
    fn parse(table: &[u8]) -> HashSet<Mount> {
        table
            .split(|b| *b == b'\n')
            .filter_map(|line| {
                let mut fields = line.split(|b| *b == b' ');
                let id = fields.next()?.to_vec();
                let device = fields.nth(1)?.to_vec();
                let root = fields.next()?.to_vec();
                let at = std::ffi::OsString::from_vec(unescape(fields.next()?)).into();
                let kind = fields.skip_while(|f| *f != b"-").nth(1)?;
                Some(Mount {
                    id,
                    device,
                    root,
                    at,
                    auto: kind == b"autofs",
                    share: [&b"nfs"[..], b"cifs", b"smb3"]
                        .iter()
                        .any(|s| kind.starts_with(s)),
                })
            })
            .collect()
    }

    /// The table writes a space, a tab, a newline and a backslash in octal.
    fn unescape(field: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(field.len());
        let mut rest = field;
        while let Some((first, after)) = rest.split_first() {
            let code = (*first == b'\\')
                .then(|| after.get(..3))
                .flatten()
                .and_then(|o| u8::from_str_radix(std::str::from_utf8(o).ok()?, 8).ok());
            out.push(code.unwrap_or(*first));
            rest = if code.is_some() { &after[3..] } else { after };
        }
        out
    }

    /// The mount points that differ between two readings of the table. Not
    /// those an automount has only let go idle: looking at one would mount
    /// it again, and its drive would never spin down.
    fn difference(before: &HashSet<Mount>, now: &HashSet<Mount>) -> Vec<PathBuf> {
        let idle = |m: &Mount| nearest(now, &m.at).is_some_and(|n| n.auto || n.share);
        let mut points: Vec<PathBuf> = before
            .symmetric_difference(now)
            .filter(|m| now.contains(*m) || !(m.auto || idle(m)))
            .map(|m| m.at.clone())
            .collect();
        points.sort_unstable();
        points.dedup();
        points
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const ROOT: &str = "29 1 0:26 / / rw,noatime shared:1 - btrfs /dev/sda2 rw\n";

        fn points(before: &str, now: &str) -> Vec<PathBuf> {
            difference(&parse(before.as_bytes()), &parse(now.as_bytes()))
        }

        #[test]
        fn a_drive_that_comes_or_goes_names_its_mount_point() {
            let with = format!(
                "{ROOT}90 29 8:17 / /run/media/me/My\\040Drive rw shared:7 master:2 - ext4 /dev/sdb1 rw\n"
            );
            let drive = vec![PathBuf::from("/run/media/me/My Drive")];
            assert_eq!(points(ROOT, &with), drive);
            assert_eq!(points(&with, ROOT), drive);
        }

        #[test]
        fn a_drive_swapped_between_two_readings_is_seen() {
            let one = format!("{ROOT}90 29 8:17 / /mnt/drive rw - ext4 /dev/sdb1 rw\n");
            let two = format!("{ROOT}90 29 8:33 / /mnt/drive rw - ext4 /dev/sdc1 rw\n");
            assert_eq!(points(&one, &two), vec![PathBuf::from("/mnt/drive")]);
        }

        #[test]
        fn a_remount_with_other_options_is_no_change() {
            let rw = format!("{ROOT}90 29 8:17 / /mnt/drive rw - ext4 /dev/sdb1 rw\n");
            let ro = format!("{ROOT}90 29 8:17 / /mnt/drive ro shared:9 - ext4 /dev/sdb1 ro\n");
            assert!(points(&rw, &ro).is_empty());
        }

        #[test]
        fn an_automount_is_seen_mounting_but_left_alone_once_idle() {
            let idle = format!("{ROOT}80 29 0:50 / /mnt/drive rw - autofs systemd-1 rw\n");
            let busy = format!("{idle}90 80 8:17 / /mnt/drive rw - ext4 /dev/sdb1 rw\n");
            assert_eq!(points(ROOT, &idle), vec![PathBuf::from("/mnt/drive")]);
            assert_eq!(points(&idle, &busy), vec![PathBuf::from("/mnt/drive")]);
            assert!(points(&busy, &idle).is_empty());
        }

        #[test]
        fn only_a_mount_that_is_gone_leaves_a_bare_mount_point() {
            let left = |now: &str, at: &str| {
                let drive = (b"90".to_vec(), PathBuf::from(at));
                super::left(&parse(now.as_bytes()), &drive)
            };
            let drive = format!("{ROOT}90 29 8:17 / /mnt/drive rw - ext4 /dev/sdb1 rw\n");
            assert!(!left(&drive, "/mnt/drive"));
            assert!(left(ROOT, "/mnt/drive"));
            // Covered for a moment by a stick on /mnt
            let covered = format!("{drive}91 29 8:33 / /mnt rw - vfat /dev/sdc1 rw\n");
            assert!(!left(&covered, "/mnt/drive"));
            // Swapped for another drive, or for an automount of the same one
            let swapped = format!("{ROOT}92 29 8:49 / /mnt/drive rw - ext4 /dev/sdd1 rw\n");
            assert!(!left(&swapped, "/mnt/drive"));
            let auto = format!("{ROOT}80 29 0:50 / /mnt/drive rw - autofs systemd-1 rw\n");
            assert!(!left(&auto, "/mnt/drive"));
            // A share inside a share, which the kernel lets go of when idle
            let nas = format!("{ROOT}93 29 0:60 / /mnt/nas rw - nfs4 nas:/ rw\n");
            assert!(!left(&nas, "/mnt/nas/media"));
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_missing_source_behind_a_link_has_a_real_place() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        std::fs::create_dir(top.join("media")).unwrap();
        // A link to a folder that is there, and one to a drive that is not.
        symlink(top.join("media"), top.join("mnt")).unwrap();
        symlink("media/DRIVE/Anime", top.join("Anime")).unwrap();
        let drive = top.join("media/DRIVE/Anime");
        let missing = (drive.clone(), top.join("media"));
        assert_eq!(locate(&top.join("mnt/DRIVE/Anime"), &[]), missing);
        assert_eq!(locate(&top.join("Anime"), &[]), missing);
        // A link up and over, the way a relative one to a drive reads
        symlink("../gone/Anime", top.join("media/up")).unwrap();
        assert_eq!(
            locate(&top.join("media/up"), &[]),
            (top.join("gone/Anime"), top.clone())
        );

        std::fs::create_dir_all(&drive).unwrap();
        assert_eq!(
            locate(&top.join("Anime"), &[]),
            (drive.clone(), top.join("media/DRIVE"))
        );
        // An automount with its drive out is never looked through
        assert_eq!(locate(&drive, &[top.join("media")]), missing);
        assert!(above(&drive, None).is_empty());
    }

    #[test]
    fn links_in_a_loop_end() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        symlink(&a, &b).unwrap();
        symlink(&b, &a).unwrap();
        locate(&a.join("Anime"), &[]);
    }
}
