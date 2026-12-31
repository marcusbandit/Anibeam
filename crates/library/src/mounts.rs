//! Where a source really is, and how the library hears that a drive came or
//! went (#1191). A mount makes no event inotify can see, so on Linux the
//! kernel's own mount table says it. Elsewhere, and for a plain folder, a
//! watch on the folders [`above`] a source does.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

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

/// The folders whose events say that `source`, which is really at `real`,
/// came or went. For a `missing` one that is the folder `near` above it, and none
/// when that one is asleep: a watch on it would wait like any look. For one
/// that is there it is, on Linux, every folder above it, since its own watch is
/// silent about a rename further up. On a Mac it is the one every volume is
/// mounted in, since a source's own watch is silent about its unmount.
pub fn above(source: &Path, real: &Path, near: Option<&Path>, missing: bool) -> Vec<PathBuf> {
    // A watch there holds a folder open, which keeps a USB stick from being ejected (#1688).
    if cfg!(windows) {
        return Vec::new();
    }
    let mac = cfg!(target_os = "macos");
    let volumes = Path::new("/Volumes");
    let mut dirs = Vec::new();
    if mac && real != volumes && real.starts_with(volumes) {
        dirs.push(volumes.to_path_buf());
    }
    if let Some(near) = near.filter(|n| !n.as_os_str().is_empty())
        // FSEvents has no shallow watch: one on `/` takes in the whole disk.
        && !(mac && near.parent().is_none())
        && !dirs.iter().any(|d| d == near)
    {
        dirs.push(near.to_path_buf());
    }
    if cfg!(target_os = "linux") && !missing {
        // Nothing renames `/`, and the watch on a folder says when it moves.
        let up = |p: &'_ Path| -> Vec<PathBuf> {
            let folders = p.ancestors().skip(1).filter(|a| a.parent().is_some());
            folders.map(Path::to_path_buf).collect()
        };
        dirs.extend(up(real));
        for dir in up(source) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

/// Whether a folder can be listed.
pub fn readable(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok()
}

/// How often a source that is away on a mounted network share is looked for.
const LOOK: Duration = Duration::from_secs(60);

/// A look now and then at one source that is away on a mounted network share:
/// nothing says that a server is back, or that another computer made a folder
/// on it. On a thread of its own that nobody waits for, since a look can take
/// as long as the server is gone.
pub struct ShareWait {
    /// Dropped with this, which ends the thread after the look it is in.
    _stop: Sender<()>,
    over: Arc<AtomicBool>,
}

impl ShareWait {
    /// Calls `back` once, when the source is `ready`. The first look is at once,
    /// or after a wait when it has only just failed.
    pub fn new(
        ready: impl Fn() -> bool + Send + 'static,
        just_failed: bool,
        back: impl FnOnce() + Send + 'static,
    ) -> Self {
        Self::looking(ready, just_failed, LOOK, back)
    }

    fn looking(
        read: impl Fn() -> bool + Send + 'static,
        just_failed: bool,
        every: Duration,
        back: impl FnOnce() + Send + 'static,
    ) -> Self {
        let (stop, stopped) = channel::<()>();
        let over = Arc::new(AtomicBool::new(false));
        let ended = over.clone();
        let wait = move || {
            let mut found = !just_failed && read();
            // Asked after each look too: it may have outlived the one who asked.
            while let Err(RecvTimeoutError::Timeout) =
                stopped.recv_timeout(if found { Duration::ZERO } else { every })
            {
                if found {
                    // First, so that whoever `back` wakes starts a new wait.
                    ended.store(true, Ordering::SeqCst);
                    return back();
                }
                found = read();
            }
        };
        let name = "network share".to_string();
        if let Err(e) = std::thread::Builder::new().name(name).spawn(wait) {
            tracing::warn!("a network share cannot be waited for: {e}");
            over.store(true, Ordering::SeqCst);
        }
        ShareWait { _stop: stop, over }
    }

    /// Whether it has found the source, and looks no more.
    pub fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst)
    }
}

#[cfg(target_os = "linux")]
pub use table::{MountWatch, Moved, Table, automounts, on_share};

/// Whether `path` is on a mounted network share.
#[cfg(not(target_os = "linux"))]
pub fn on_share(_path: &Path) -> bool {
    false
}

/// The mount points a missing source is not looked for on: an automount with nothing mounted
/// on it, and a network share. A look there can wait for a drive or a server that is not there.
pub fn asleep() -> Vec<PathBuf> {
    let now = Table::read().points();
    [now.idle, now.shares].concat()
}

/// The mount points of one reading of the mount table.
#[derive(Default)]
pub struct Points {
    /// Those with something mounted on them, an automount that waits not being one.
    pub mounted: HashSet<PathBuf>,
    /// The automounts with nothing mounted on them.
    pub idle: Vec<PathBuf>,
    /// The mounted network shares.
    pub shares: Vec<PathBuf>,
}

/// One reading of the mount table, which only Linux has.
#[cfg(not(target_os = "linux"))]
pub struct Table;

#[cfg(not(target_os = "linux"))]
impl Table {
    pub fn read() -> Table {
        Table
    }

    pub fn points(&self) -> Points {
        Points::default()
    }

    pub fn points_since(&self, _before: &Table) -> Points {
        Points::default()
    }
}

/// Where the automounts are: autofs says "not there" of what it could not mount.
#[cfg(not(target_os = "linux"))]
pub fn automounts() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(target_os = "linux")]
mod table {
    use super::*;
    use rustix::event::{PollFd, PollFlags, poll};
    use std::collections::HashMap;
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::io::{self, Read, Seek};
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::net::UnixStream;
    use std::thread::JoinHandle;

    const TABLE: &str = "/proc/self/mountinfo";

    /// One line of the mount table. The options are left out: a drive
    /// remounted read-only has not gone anywhere.
    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    struct Mount {
        id: Vec<u8>,
        /// The `id` of the mount this one is on.
        parent: Vec<u8>,
        device: Vec<u8>,
        root: Vec<u8>,
        at: PathBuf,
        /// An automount, which mounts the real thing once it is looked at.
        auto: bool,
        /// No drive and no share, as a container and the system itself mount them.
        scratch: bool,
        /// The drive, or the server and its folder.
        from: Vec<u8>,
        /// A network share, by its kind and its server: it mounts the server's
        /// other shares inside it the same way.
        share: Option<Vec<u8>>,
    }

    /// A mount point where something changed, and whether something is mounted
    /// there now that was not before.
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Moved {
        pub at: PathBuf,
        pub came: bool,
        /// It is what an automount had there before it let it go idle.
        pub again: bool,
        /// It is no drive and no share.
        pub scratch: bool,
    }

    /// By mount point, the drive an automount let go idle there: its name, its ids and its
    /// root.
    type LetGo = HashMap<PathBuf, (Vec<u8>, Vec<OsString>, Vec<u8>)>;

    /// The ids of the filesystem on a drive, since another one can get its name. udev
    /// lists them, so the drive itself is not asked.
    fn ids(from: &[u8]) -> Vec<OsString> {
        let from = Path::new(OsStr::from_bytes(from));
        let Some(Ok(drive)) = from.starts_with("/dev").then(|| from.canonicalize()) else {
            return Vec::new();
        };
        let all = std::fs::read_dir("/dev/disk/by-uuid").into_iter().flatten();
        let mut ids: Vec<OsString> = all
            .flatten()
            .filter(|id| id.path().canonicalize().is_ok_and(|to| to == drive))
            .map(|id| id.file_name())
            .collect();
        ids.sort_unstable();
        ids
    }

    fn read() -> HashSet<Mount> {
        parse(&std::fs::read(TABLE).unwrap_or_default())
    }

    /// Whether `path` is on a mounted network share.
    pub fn on_share(path: &Path) -> bool {
        nearest(&read(), path).is_some_and(|m| m.share.is_some())
    }

    /// Where the automounts are.
    pub fn automounts() -> Vec<PathBuf> {
        let all = read().into_iter().filter(|m| m.auto);
        all.map(|m| m.at).collect()
    }

    /// One reading of the mount table.
    pub struct Table(HashSet<Mount>);

    impl Table {
        pub fn read() -> Table {
            Table(read())
        }

        #[cfg(test)]
        pub fn of(text: &str) -> Table {
            Table(parse(text.as_bytes()))
        }

        pub fn points(&self) -> Points {
            let used = |at: &Path| self.0.iter().any(|m| !m.auto && m.at.starts_with(at));
            let at = |which: &dyn Fn(&Mount) -> bool| -> Vec<PathBuf> {
                let those = self.0.iter().filter(|m| which(m));
                those.map(|m| m.at.clone()).collect()
            };
            Points {
                mounted: at(&|m| !m.auto).into_iter().collect(),
                idle: at(&|m| m.auto && !used(&m.at)),
                shares: at(&|m| m.share.is_some()),
            }
        }

        /// The same, with what was mounted in the reading `before` and has only been let
        /// go for being idle since still counted as mounted.
        pub fn points_since(&self, before: &Table) -> Points {
            let mut points = self.points();
            let gone = before.0.difference(&self.0).filter(|m| !m.auto);
            let let_go = gone.filter(|m| idle(&before.0, &self.0, m));
            points.mounted.extend(let_go.map(|m| m.at.clone()));
            points
        }
    }

    /// The nearest mount at or above `path`, a real one before the automount under it,
    /// and of two at one place the one that covers the other.
    fn nearest<'a>(now: &'a HashSet<Mount>, path: &Path) -> Option<&'a Mount> {
        let covered = |m: &Mount| {
            now.iter()
                .any(|o| o.at == m.at && o.parent == m.id && o != m)
        };
        now.iter()
            .filter(|m| path.starts_with(&m.at))
            .max_by_key(|m| (m.at.components().count(), !m.auto, !covered(m)))
    }

    /// A thread asleep until the kernel says the mount table changed.
    pub struct MountWatch {
        stop: UnixStream,
        thread: JoinHandle<()>,
    }

    impl MountWatch {
        /// Hands `changed` the mount points where something came or went, each
        /// time it does.
        pub fn new(changed: impl Fn(Vec<Moved>) + Send + 'static) -> io::Result<MountWatch> {
            // Opened before it is first read, so no change falls between.
            let table = File::open(TABLE)?;
            let mut before = parse(&std::fs::read(TABLE)?);
            let mut let_go = LetGo::new();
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
                        let moved = difference(&before, &now, &mut let_go, ids);
                        before = now;
                        if !moved.is_empty() {
                            changed(moved);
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
                let parent = fields.next()?.to_vec();
                let device = fields.next()?.to_vec();
                let root = fields.next()?.to_vec();
                let at = std::ffi::OsString::from_vec(unescape(fields.next()?)).into();
                let mut after = fields.skip_while(|f| *f != b"-").skip(1);
                let kind = after.next()?;
                let from = after.next().unwrap_or_default();
                Some(Mount {
                    id,
                    parent,
                    device,
                    root,
                    at,
                    auto: kind == b"autofs",
                    scratch: scratch(kind, from),
                    from: from.to_vec(),
                    share: share(kind, from),
                })
            })
            .collect()
    }

    fn scratch(kind: &[u8], from: &[u8]) -> bool {
        // `shm` is the memory each container gets.
        let own = kind == b"tmpfs" && from == b"shm";
        let kinds = [
            &b"overlay"[..],
            b"aufs",
            b"fuse.fuse-overlayfs",
            b"nsfs",
            b"proc",
            b"sysfs",
            b"cgroup",
            b"cgroup2",
            b"devpts",
            b"devtmpfs",
            b"mqueue",
        ];
        own || kinds.contains(&kind)
    }

    fn share(kind: &[u8], from: &[u8]) -> Option<Vec<u8>> {
        if kind.starts_with(b"nfs") {
            // `server:/export`, the server alone in brackets when it is an IPv6 address
            let end = from.windows(2).position(|w| w == b":/");
            return Some([b"nfs ", &from[..end.unwrap_or(from.len())]].concat());
        }
        if kind == b"cifs" || kind == b"smb3" {
            // `//server/share`
            let server = from.split(|b| *b == b'/').find(|part| !part.is_empty());
            return Some([b"smb ", server.unwrap_or_default()].concat());
        }
        // These mount nothing by themselves, so each is one of its own.
        let kinds = [
            &b"fuse.sshfs"[..],
            b"fuse.rclone",
            b"fuse.gvfsd-fuse",
            b"fuse.kio-fuse",
            b"fuse.davfs",
            b"fuse.glusterfs",
            b"ceph",
        ];
        kinds.contains(&kind).then(|| [kind, b" ", from].concat())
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

    /// Whether `gone` was let go for being idle, by the automount or the share
    /// that had mounted it. One mounted by hand further down is on another mount.
    fn idle(before: &HashSet<Mount>, now: &HashSet<Mount>, gone: &Mount) -> bool {
        let mut on = gone;
        while let Some(under) = before.iter().find(|m| m.id == on.parent && *m != on) {
            let same_share = gone.share.is_some() && under.share == gone.share;
            if !(under.auto || same_share) {
                return false;
            }
            if now.contains(under) {
                return true;
            }
            on = under;
        }
        false
    }

    /// The mount points that differ between two readings of the table. Not
    /// those an automount has only let go idle: looking at one would mount
    /// it again, and its drive would never spin down. `let_go` keeps those
    /// from one call to the next.
    fn difference(
        before: &HashSet<Mount>,
        now: &HashSet<Mount>,
        let_go: &mut LetGo,
        ids: impl Fn(&[u8]) -> Vec<OsString>,
    ) -> Vec<Moved> {
        let mut moved = Vec::new();
        for m in before.difference(now).filter(|m| !m.auto) {
            if idle(before, now, m) {
                let was = (m.from.clone(), ids(&m.from), m.root.clone());
                let_go.insert(m.at.clone(), was);
            } else {
                moved.push(Moved {
                    at: m.at.clone(),
                    came: false,
                    again: false,
                    scratch: m.scratch,
                });
            }
        }
        for m in now.difference(before) {
            let was = (!m.auto).then(|| let_go.remove(&m.at)).flatten();
            moved.push(Moved {
                at: m.at.clone(),
                came: true,
                again: was.is_some_and(|(from, was, root)| {
                    from == m.from && root == m.root && was == ids(&m.from)
                }),
                scratch: m.scratch,
            });
        }
        // Of those at one place, one that came is kept, and first one that is new.
        moved.sort_unstable_by(|a, b| {
            let rank = |m: &Moved| (!m.came, m.scratch, m.again);
            a.at.cmp(&b.at).then(rank(a).cmp(&rank(b)))
        });
        moved.dedup_by(|b, a| a.at == b.at);
        moved
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const ROOT: &str = "29 1 0:26 / / rw,noatime shared:1 - btrfs /dev/sda2 rw\n";

        #[test]
        fn a_share_mounted_over_a_drive_is_the_nearest() {
            let table = "99 29 8:1 / /mnt/anime rw - ext4 /dev/sdb1 rw\n\
                         100 99 0:50 / /mnt/anime rw - nfs4 nas:/anime rw\n";
            let now = parse(format!("{ROOT}{table}").as_bytes());
            let on = nearest(&now, Path::new("/mnt/anime/Show")).unwrap();
            assert!(on.share.is_some());
        }

        fn points(before: &str, now: &str) -> Vec<(PathBuf, bool)> {
            let (before, now) = (parse(before.as_bytes()), parse(now.as_bytes()));
            let moved = difference(&before, &now, &mut LetGo::new(), ids);
            moved.into_iter().map(|m| (m.at, m.came)).collect()
        }

        fn at(place: &str, came: bool) -> Vec<(PathBuf, bool)> {
            vec![(place.into(), came)]
        }

        #[test]
        fn a_drive_that_comes_or_goes_names_its_mount_point() {
            let with = format!(
                "{ROOT}90 29 8:17 / /run/media/me/My\\040Drive rw shared:7 master:2 - ext4 /dev/sdb1 rw\n"
            );
            let drive = "/run/media/me/My Drive";
            assert_eq!(points(ROOT, &with), at(drive, true));
            assert_eq!(points(&with, ROOT), at(drive, false));
            // Another drive in its place, between two readings
            let other = with.replace("8:17", "8:33");
            assert_eq!(points(&with, &other), at(drive, true));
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
            assert_eq!(points(ROOT, &idle), at("/mnt/drive", true));
            assert_eq!(points(&idle, &busy), at("/mnt/drive", true));
            assert!(points(&busy, &idle).is_empty());
        }

        /// Over a scan, one that was idle at its end was there, and one that was pulled was not.
        #[test]
        fn a_drive_let_go_idle_still_counts_as_mounted() {
            let auto = format!("{ROOT}80 29 0:50 / /mnt/drive rw - autofs systemd-1 rw\n");
            let busy = format!(
                "{auto}90 80 8:17 / /mnt/drive rw - ext4 /dev/sdb1 rw\n\
                 91 29 8:33 / /mnt/usb rw - ext4 /dev/sdc1 rw\n\
                 92 29 0:60 / /mnt/nas rw - nfs4 nas:/anime rw\n"
            );
            let (busy, auto) = (Table::of(&busy), Table::of(&auto));
            let paths = |of: &[&str]| of.iter().map(PathBuf::from).collect::<Vec<_>>();
            let set = |of: &[&str]| paths(of).into_iter().collect::<HashSet<_>>();
            let now = busy.points();
            assert_eq!(
                now.mounted,
                set(&["/", "/mnt/drive", "/mnt/usb", "/mnt/nas"])
            );
            assert!(now.idle.is_empty());
            assert_eq!(now.shares, paths(&["/mnt/nas"]));
            assert_eq!(auto.points().mounted, set(&["/"]));
            let since = auto.points_since(&busy);
            assert_eq!(since.mounted, set(&["/", "/mnt/drive"]));
            assert_eq!(since.idle, paths(&["/mnt/drive"]));
        }

        #[test]
        fn an_automount_that_wakes_with_the_same_drive_says_so() {
            let idle = format!("{ROOT}80 29 0:50 / /mnt/disk rw - autofs systemd-1 rw\n");
            let busy = |id: u32, from: &str| {
                format!("{idle}{id} 80 0:{id} / /mnt/disk rw - btrfs {from} rw\n")
            };
            let mut let_go = LetGo::new();
            let id = std::cell::Cell::new("one");
            let mut then = |before: &str, now: &str| {
                let (before, now) = (parse(before.as_bytes()), parse(now.as_bytes()));
                let moved = difference(&before, &now, &mut let_go, |_| vec![id.get().into()]);
                moved.iter().map(|m| (m.came, m.again)).collect::<Vec<_>>()
            };
            let one = busy(90, "/dev/sdb1");
            assert_eq!(then(&idle, &one), [(true, false)]);
            assert!(then(&one, &idle).is_empty());
            let woken = busy(91, "/dev/sdb1");
            assert_eq!(then(&idle, &woken), [(true, true)]);
            assert!(then(&woken, &idle).is_empty());
            assert_eq!(then(&idle, &busy(92, "/dev/sdc1")), [(true, false)]);
            // Another drive under the name of the first
            assert!(then(&one, &idle).is_empty());
            id.set("two");
            assert_eq!(then(&idle, &woken), [(true, false)]);
        }

        #[test]
        fn what_a_container_mounts_is_no_drive() {
            let kinds = ["overlay overlay", "tmpfs shm", "nsfs nsfs", "tmpfs drive"];
            let scratch = kinds.map(|kind| {
                let table = format!("90 29 0:60 / /mnt/data/x rw - {kind} rw\n");
                parse(table.as_bytes()).iter().all(|m| m.scratch)
            });
            assert_eq!(scratch, [true, true, true, false]);
        }

        /// `/homes` is an automount of network homes, and a share is mounted by
        /// hand on a folder in one of them.
        #[test]
        fn a_share_mounted_by_hand_below_an_automount_is_seen_going() {
            let auto = format!("{ROOT}80 29 0:50 / /homes rw - autofs auto.homes rw\n");
            let home = format!("{auto}90 80 0:60 / /homes/sam rw - nfs4 nas:/sam rw\n");
            for share in ["cifs //nas/anime", "nfs4 other:/anime"] {
                let line = format!("95 90 0:70 / /homes/sam/Anime rw - {share} rw\n");
                let with = format!("{home}{line}");
                assert_eq!(points(&with, &home), at("/homes/sam/Anime", false));
                // Both at once: the home was idle, the share was not
                assert_eq!(points(&with, &auto), at("/homes/sam/Anime", false));
            }
            // One the server's own share mounted, let go alone or with it
            let inner =
                format!("{home}95 90 0:70 / /homes/sam/Anime rw - nfs4 nas:/sam/Anime rw\n");
            assert!(points(&inner, &home).is_empty());
            assert!(points(&inner, &auto).is_empty());
        }

        /// Without an automount, only what the outer share mounted itself is idle.
        #[test]
        fn a_share_mounted_by_hand_inside_another_is_seen_going() {
            let inside = |outer: &str, inner: &str| {
                let outer = format!("{ROOT}80 29 0:50 / /mnt/nas rw - {outer} rw\n");
                let with = format!("{outer}90 80 0:60 / /mnt/nas/anime rw - {inner} rw\n");
                points(&with, &outer)
            };
            let gone = at("/mnt/nas/anime", false);
            assert_eq!(inside("cifs //nas/media", "cifs //other/anime"), gone);
            assert_eq!(inside("fuse.sshfs nas:/a", "fuse.sshfs nas:/b"), gone);
            assert!(inside("cifs //nas/media", "cifs //nas/anime").is_empty());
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
        // and never watched through, which would look at it too
        assert!(above(&top.join("Anime"), &drive, None, true).is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_source_that_is_there_has_every_folder_above_it_watched() {
        let dirs = above(
            Path::new("/homes/sam/Anime"),
            Path::new("/mnt/drive/Anime"),
            None,
            false,
        );
        let want = ["/mnt/drive", "/mnt", "/homes/sam", "/homes"];
        assert_eq!(dirs, want.map(PathBuf::from));
    }

    #[test]
    fn a_share_is_looked_at_until_it_can_be_read_or_nobody_waits() {
        let tick = Duration::from_millis(5);
        let looks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let read = |from: u32| {
            let looks = looks.clone();
            move || looks.fetch_add(1, Ordering::SeqCst) + 1 >= from
        };
        let (back, came) = channel();
        let told = back.clone();
        let wait = ShareWait::looking(read(3), false, tick, move || told.send(()).unwrap());
        came.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(looks.load(Ordering::SeqCst), 3);
        assert!(wait.is_over());

        // Dropped while it waits: the sender goes with the thread, unused
        drop(ShareWait::looking(read(0), true, LOOK, move || {
            back.send(()).unwrap()
        }));
        let ended = came.recv_timeout(Duration::from_secs(10));
        assert_eq!(ended, Err(RecvTimeoutError::Disconnected));
        assert_eq!(looks.load(Ordering::SeqCst), 3);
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
