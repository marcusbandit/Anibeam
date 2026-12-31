//! A library source on a drive that comes and goes while Anibeam runs (#1191, #1691), with
//! real mounts. Mounting takes root, so a test that mounts runs itself again in a user
//! namespace where it is root. On a machine that allows none it passes untried, except in CI,
//! where the workflow allows them.
#![cfg(target_os = "linux")]

mod common;
use anibeam_core::events::Collector;
use anibeam_core::*;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

const INSIDE: &str = "ANIBEAM_TEST_MAY_MOUNT";

/// Whether the test may mount. When not, it has just run where it may.
fn may_mount(test: &str) -> bool {
    if std::env::var_os(INSIDE).is_some() {
        return true;
    }
    let allowed = Command::new("unshare")
        .args(["-rm", "mount", "-t", "tmpfs", "drive", "/tmp"])
        .output()
        .is_ok_and(|out| out.status.success());
    if !allowed {
        assert!(std::env::var_os("CI").is_none(), "CI allows no mounts");
        eprintln!("skipped: no user namespace to mount in");
        return false;
    }
    let status = Command::new("unshare")
        .arg("-rm")
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture", test])
        .env(INSIDE, "1")
        .status()
        .unwrap();
    assert!(status.success());
    false
}

fn run(program: &str, args: &[&str]) {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(out.status.success(), "{program} {args:?}: {out:?}");
}

/// Mounts a drive at `at` with `fill` already on it: filled out of sight and moved into
/// place, so the mount is the only thing there is to notice. `-n` keeps `mount` from its
/// own list in `/run/mount`, which root in a user namespace may not write.
fn plug(at: &Path, fill: impl Fn(&Path)) {
    let staging = tempfile::tempdir().unwrap();
    let from = staging.path().to_str().unwrap();
    run("mount", &["-n", "-t", "tmpfs", "drive", from]);
    fill(staging.path());
    run("mount", &["-n", "--move", from, at.to_str().unwrap()]);
}

fn unplug(at: &Path) {
    run("umount", &["-n", "--lazy", at.to_str().unwrap()]);
}

fn episode(show: &Path, number: u32) {
    fs::create_dir_all(show).unwrap();
    let name = show.file_name().unwrap().to_str().unwrap();
    fs::write(show.join(format!("{name} - {number:02}.mkv")), b"x").unwrap();
}

/// Waits for an event that came after the first `from` of them.
fn then(c: &Collector, from: usize, what: &str, pred: impl Fn(&EventBody) -> bool) {
    let came = c.wait_for(
        |events| events.iter().skip(from).any(|e| pred(&e.body)),
        Duration::from_secs(20),
    );
    assert!(came, "{what}; saw {:#?}", &c.events()[from..]);
}

fn holds(title: &'static str, episodes: u64) -> impl Fn(&EventBody) -> bool {
    move |body| {
        matches!(body, EventBody::SeriesChanged { series }
            if series.iter().any(|s| s.title == title && s.episodes_on_disk == episodes))
    }
}

fn source_is(available: bool) -> impl Fn(&EventBody) -> bool {
    move |body| matches!(body, EventBody::SourceChanged { source } if source.available == available)
}

/// A core whose one source is `lib`, and its launch scan done.
fn running(lib: impl Fn(&Path) -> std::path::PathBuf) -> Opened {
    let http = anibeam_core::net::FakeHttp::new();
    for _ in 0..6 {
        let empty = serde_json::json!({ "data": { "Page": { "media": [] } } });
        http.push_for("graphql.anilist.co", 200, empty.to_string());
    }
    let (dir, core, events) = common::open_core_with_http(http);
    let lib = lib(&dir.path().canonicalize().unwrap());
    let path = lib.to_string_lossy().into_owned();
    core.call(Call::AddSource { path }).unwrap();
    let scanned = |b: &EventBody| matches!(b, EventBody::ScanFinished { .. });
    then(&events, 0, "no first scan", scanned);
    let from = events.events().len();
    core.start().unwrap();
    then(&events, from, "no launch scan", scanned);
    Opened {
        lib,
        core,
        events,
        _dir: dir,
    }
}

struct Opened {
    lib: std::path::PathBuf,
    core: Arc<Core>,
    events: Arc<Collector>,
    _dir: common::Dir,
}

impl Opened {
    fn now(&self) -> usize {
        self.events.events().len()
    }

    fn then(&self, from: usize, what: &str, pred: impl Fn(&EventBody) -> bool) {
        then(&self.events, from, what, pred);
    }

    /// Long enough for every scan the last change asked for, so that only a
    /// watch can find what comes next.
    fn settle(&self) {
        std::thread::sleep(Duration::from_millis(1500));
    }

    fn nothing_went_missing(&self) {
        let missing = |b: &EventBody| {
            matches!(b, EventBody::SeriesRemoved { .. })
                || matches!(b, EventBody::SeriesChanged { series } if series.iter().any(|s| s.missing))
        };
        let seen = self.events.events();
        assert!(!seen.iter().any(|e| missing(&e.body)), "{seen:#?}");
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.core.shutdown();
        // A folder with a drive on it cannot be deleted.
        let table = fs::read_to_string("/proc/self/mounts").unwrap_or_default();
        let points = table.lines().filter_map(|line| line.split(' ').nth(1));
        let dir = self._dir.path().canonicalize().unwrap_or_default();
        let drives: Vec<&str> = points
            .filter(|at| Path::new(at).starts_with(&dir))
            .collect();
        for at in drives.into_iter().rev() {
            let _ = Command::new("umount").args(["-n", "--lazy", at]).status();
        }
    }
}

/// On a folder that is there all along, as an fstab entry's is: nothing in any folder
/// changes, only the mount table does.
#[test]
fn a_drive_that_comes_and_goes_is_read_watched_and_left_alone() {
    if !may_mount("a_drive_that_comes_and_goes_is_read_watched_and_left_alone") {
        return;
    }
    let a = running(|root| {
        fs::create_dir(root.join("drive")).unwrap();
        root.join("drive/Anime")
    });
    let drive = a.lib.parent().unwrap();
    for round in 1..=2 {
        let from = a.now();
        plug(drive, |d| episode(&d.join("Anime/Show"), 1));
        a.then(from, &format!("never back, round {round}"), source_is(true));
        a.settle();
        let from = a.now();
        episode(&a.lib.join("Show"), 2);
        a.then(from, "not watched", holds("Show", 2));
        a.settle();

        // One saved in the bare mount point while the drive is out is not the library, and
        // the log says why the folder stays away.
        let from = a.now();
        unplug(drive);
        a.then(from, "never away", source_is(false));
        a.settle();
        let from = a.now();
        episode(&a.lib.join("Stray"), 1);
        let reason = |b: &EventBody| matches!(b, EventBody::Notice);
        a.then(from, "no reason given", reason);
        a.settle();
        fs::remove_dir_all(&a.lib).unwrap();
        a.settle();
        let said: Vec<Event> = a.events.events().split_off(from);
        let reasons = said.iter().filter_map(|e| e.plain.as_deref());
        let reasons: Vec<&str> = reasons.filter(|p| p.contains("is there")).collect();
        assert_eq!(reasons.len(), 1, "{said:#?}");
        a.nothing_went_missing();
    }
    let seen = a.events.events();
    for line in seen.iter().filter_map(|e| e.plain.as_deref()) {
        assert!(!line.contains("wrong with your library"), "{seen:#?}");
    }
}

#[test]
fn a_drive_mounted_on_a_folder_inside_a_source_is_read_and_watched() {
    if !may_mount("a_drive_mounted_on_a_folder_inside_a_source_is_read_and_watched") {
        return;
    }
    let a = running(|root| {
        episode(&root.join("lib/Show"), 1);
        fs::create_dir(root.join("lib/Other")).unwrap();
        root.join("lib")
    });
    let other = a.lib.join("Other");
    let from = a.now();
    plug(&other, |d| {
        fs::write(d.join("Other - 01.mkv"), b"x").unwrap()
    });
    a.then(from, "never noticed", holds("Other", 1));
    a.settle();
    let from = a.now();
    episode(&other, 2);
    a.then(from, "not watched", holds("Other", 2));
    // What was watched before still is.
    let from = a.now();
    episode(&a.lib.join("Show"), 2);
    a.then(from, "no longer watched", holds("Show", 2));
    a.settle();

    // Another drive in its place is not the one whose shows are on record.
    unplug(&other);
    a.settle();
    let from = a.now();
    plug(&other, |d| episode(&d.join("Stray"), 1));
    let said = |e: &Event| {
        let words = e.plain.as_deref().unwrap_or_default();
        words.contains("Other") && words.contains("is there")
    };
    let came = a.events.wait_for(
        |events| events.iter().skip(from).any(said),
        Duration::from_secs(20),
    );
    assert!(came, "no reason given");
    a.nothing_went_missing();
    // Unless a person says that it is.
    let from = a.now();
    a.core.call(Call::Scan { source: None }).unwrap();
    a.then(from, "never taken", holds("Other", 1));
}

/// The way a desktop does it: a folder first, then the drive on it, and the folder goes
/// after the drive.
#[test]
fn a_mount_point_made_for_its_drive_is_not_a_drive_without_shows() {
    if !may_mount("a_mount_point_made_for_its_drive_is_not_a_drive_without_shows") {
        return;
    }
    let a = running(|root| root.join("Drive"));
    let from = a.now();
    fs::create_dir(&a.lib).unwrap();
    plug(&a.lib, |d| episode(&d.join("Show"), 1));
    a.then(from, "never read", holds("Show", 1));
    a.settle();
    let from = a.now();
    unplug(&a.lib);
    std::thread::sleep(Duration::from_millis(300));
    fs::remove_dir(&a.lib).unwrap();
    a.then(from, "never away", source_is(false));
    a.settle();
    let back = a.now();
    fs::create_dir(&a.lib).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    plug(&a.lib, |d| episode(&d.join("Show"), 1));
    a.then(back, "never back", source_is(true));
    let said = a.events.events().split_off(from);
    let wrong = |e: &Event| e.plain.as_deref().is_some_and(|p| p.contains("is there"));
    assert!(!said.iter().any(wrong), "{said:#?}");
    a.nothing_went_missing();
}

#[test]
fn a_folder_renamed_above_a_source_takes_it_away_and_back() {
    let a = running(|root| {
        episode(&root.join("disk/media/Anime/Show"), 1);
        root.join("disk/media/Anime")
    });
    let disk = a.lib.ancestors().nth(2).unwrap();
    let elsewhere = disk.with_file_name("elsewhere");
    for round in 1..=2 {
        let from = a.now();
        fs::rename(disk, &elsewhere).unwrap();
        a.then(
            from,
            &format!("never away, round {round}"),
            source_is(false),
        );
        let from = a.now();
        fs::rename(&elsewhere, disk).unwrap();
        a.then(from, &format!("never back, round {round}"), source_is(true));
    }
    a.settle();
    let from = a.now();
    episode(&a.lib.join("Show"), 2);
    a.then(from, "not watched", holds("Show", 2));
    a.nothing_went_missing();
}

/// A source on one drive with a second drive mounted inside it, both pulled at once.
#[test]
fn a_drive_inside_a_drive_keeps_its_shows_while_only_the_outer_one_is_back() {
    if !may_mount("a_drive_inside_a_drive_keeps_its_shows_while_only_the_outer_one_is_back") {
        return;
    }
    let a = running(|root| {
        fs::create_dir(root.join("lib")).unwrap();
        root.join("lib")
    });
    let disk = a.lib.join("disk");
    let outer = |d: &Path| {
        (1..=3).for_each(|n| episode(&d.join("Show"), n));
        fs::create_dir(d.join("disk")).unwrap();
    };
    let from = a.now();
    plug(&a.lib, outer);
    a.then(from, "outer drive never read", holds("Show", 3));
    a.settle();
    let from = a.now();
    plug(&disk, |d| fs::write(d.join("disk - 01.mkv"), b"x").unwrap());
    a.then(from, "inner drive never read", holds("disk", 1));
    a.settle();
    let from = a.now();
    unplug(&a.lib);
    a.then(from, "never away", source_is(false));
    a.settle();
    let from = a.now();
    plug(&a.lib, outer);
    a.then(from, "never back", source_is(true));
    std::thread::sleep(Duration::from_secs(4));
    a.nothing_went_missing();
}

/// Drives that go while Anibeam is closed, in a source where each leaves something else
/// behind (#2142): one an empty folder with a stray file, one no folder, and one that is
/// linked to an empty folder. What takes their shows off the record is a drive that is there
/// without them, a link that leads elsewhere, or a person.
#[test]
fn a_drive_inside_a_source_that_went_while_closed_keeps_its_shows() {
    if !may_mount("a_drive_inside_a_source_that_went_while_closed_keeps_its_shows") {
        return;
    }
    // Two shows on each, since one alone would be named for the folder it is mounted on.
    let drive = |shows: &'static [&str]| {
        move |d: &Path| shows.iter().for_each(|show| episode(&d.join(show), 1))
    };
    let a = running(|root| {
        let lib = root.join("lib");
        for at in ["bare", "removed", "Deleted"] {
            fs::create_dir_all(lib.join(at)).unwrap();
        }
        episode(&lib.join("Show"), 1);
        episode(&lib.join("Deleted"), 1);
        for (drive, link) in [("usb", "linked"), ("old", "replaced")] {
            fs::create_dir(root.join(drive)).unwrap();
            std::os::unix::fs::symlink(root.join(drive), lib.join(link)).unwrap();
        }
        plug(&root.join("old"), drive(&["Blue Lantern", "Old Mill"]));
        plug(&lib.join("bare"), drive(&["Moon Garden", "Night Train"]));
        plug(
            &lib.join("removed"),
            drive(&["Rain City", "Silver Mask", "Slow River"]),
        );
        plug(
            &root.join("usb"),
            drive(&["Gone", "Quiet Harbor", "Tea House"]),
        );
        lib
    });
    let usb = a.lib.with_file_name("usb");
    let paths = CorePaths::under(a.lib.parent().unwrap());
    let titles = |core: &Core| -> Vec<(String, u64)> {
        let cards = common::cards(core, Tab::All, true).into_iter();
        let mut titles: Vec<_> = cards.map(|s| (s.title, s.episodes_on_disk)).collect();
        titles.sort();
        titles
    };
    let of = |names: &[&str]| -> Vec<(String, u64)> {
        names.iter().map(|n| (n.to_string(), 1)).collect()
    };
    let all = [
        "Blue Lantern",
        "Deleted",
        "Gone",
        "Moon Garden",
        "Night Train",
        "Old Mill",
        "Quiet Harbor",
        "Rain City",
        "Show",
        "Silver Mask",
        "Slow River",
        "Tea House",
    ];
    assert_eq!(titles(&a.core), of(&all));
    // Matched, and on a tracker list
    let sql = "UPDATE series SET provider = 'mal', mal_id = 100 + id;
               INSERT INTO tracker_entries (tracker, media_id, status, fetched_at)
               SELECT 'mal', mal_id, 'watching', 1 FROM series";
    let store = a.core.store();
    store.tx(move |tx| Ok(tx.execute_batch(sql)?)).unwrap();
    let open = || {
        let secrets = trackers::Secrets::file_only(paths.secrets_path());
        let http = anibeam_core::net::FakeHttp::new();
        let core = Core::open_with_http_and_secrets(paths.clone(), http, secrets).unwrap();
        core.use_own_qbittorrent(None);
        core
    };
    let scanned = |core: &Arc<Core>, scan: &dyn Fn()| {
        let events = Arc::new(Collector::default());
        let _sub = core.subscribe(events.clone());
        scan();
        let done = |b: &EventBody| matches!(b, EventBody::ScanFinished { .. });
        then(&events, 0, "no scan", done);
        events.events()
    };
    // Deleted while its drive is there, a show goes.
    fs::remove_dir_all(usb.join("Gone")).unwrap();
    scanned(&a.core, &|| {
        a.core.call(Call::Scan { source: None }).unwrap();
    });
    assert_eq!(titles(&a.core).len(), all.len() - 1);
    a.core.shutdown();

    let old = a.lib.with_file_name("old");
    for at in [&a.lib.join("bare"), &a.lib.join("removed"), &usb, &old] {
        unplug(at);
    }
    fs::remove_dir(a.lib.join("removed")).unwrap();
    fs::write(a.lib.join("bare/.directory"), b"").unwrap();
    fs::remove_dir_all(a.lib.join("Deleted")).unwrap();
    let mut left = of(&all);
    left.retain(|(title, _)| title != "Deleted" && title != "Gone");
    // Twice, since what is known of the drives has to outlive a scan without them.
    for _ in 0..2 {
        let core = open();
        scanned(&core, &|| core.start().unwrap());
        assert_eq!(titles(&core), left, "after the launch scan");
        scanned(&core, &|| {
            core.call(Call::Scan { source: None }).unwrap();
        });
        assert_eq!(titles(&core), left, "after a scan by hand");
        core.shutdown();
    }

    // Emptied with the drive there, a video in the place of another, and a link to a new one.
    plug(&usb, |_| {});
    episode(&a.lib.join("bare/Stray"), 1);
    let new = a.lib.with_file_name("new");
    episode(&new.join("Amber Road"), 1);
    fs::remove_file(a.lib.join("replaced")).unwrap();
    std::os::unix::fs::symlink(&new, a.lib.join("replaced")).unwrap();
    let core = open();
    let seen = scanned(&core, &|| core.start().unwrap());
    let went = ["Quiet Harbor", "Tea House", "Blue Lantern", "Old Mill"];
    left.retain(|(title, _)| !went.contains(&title.as_str()));
    let mut now = titles(&core);
    now.retain(|(title, _)| title != "replaced");
    assert_eq!(now, left, "a stray is not the drive");
    assert_eq!(titles(&core).len(), left.len() + 1, "the new link is read");
    let reasons = seen.iter().filter_map(|e| e.plain.as_deref());
    let reasons: Vec<&str> = reasons.filter(|p| p.contains("is there")).collect();
    assert!(
        reasons.len() == 1 && reasons[0].contains("bare"),
        "{reasons:?}"
    );

    // A drive that never comes back: its shows go when a person deletes them.
    let cards = common::cards(&core, Tab::All, true);
    let series = cards.iter().find(|s| s.title == "Rain City").unwrap().id;
    let Reply::SeriesDetail { detail } = core.call(Call::GetSeries { series }).unwrap() else {
        panic!("no show");
    };
    let files: Vec<u64> = detail.episodes.iter().map(|e| e.file).collect();
    scanned(&core, &|| {
        core.call(Call::DeleteEpisodes {
            series,
            files: files.clone(),
            stop_following: false,
            stop_downloading: Vec::new(),
        })
        .unwrap();
    });
    left.retain(|(title, _)| title != "Rain City");
    now = titles(&core);
    now.retain(|(title, _)| title != "replaced");
    assert_eq!(now, left, "deleted by hand");
    scanned(&core, &|| {
        core.call(Call::Scan { source: None }).unwrap();
    });
    let taken = of(&["Show", "Silver Mask", "Slow River", "bare", "replaced"]);
    assert_eq!(titles(&core), taken);
    core.shutdown();
}

/// One whose folders all fail while it is still mounted, as links that lead nowhere do
/// here, is out like any other once it is unplugged (#2142).
#[test]
fn a_drive_that_gave_nothing_before_it_was_unplugged_keeps_its_shows() {
    if !may_mount("a_drive_that_gave_nothing_before_it_was_unplugged_keeps_its_shows") {
        return;
    }
    let a = running(|root| {
        let (lib, off) = (root.join("lib"), root.join("off"));
        episode(&lib.join("Show"), 1);
        fs::create_dir(lib.join("usb")).unwrap();
        for show in ["Moon Garden", "Night Train"] {
            episode(&off.join(show), 1);
        }
        plug(&lib.join("usb"), |d| {
            for show in ["Moon Garden", "Night Train"] {
                std::os::unix::fs::symlink(off.join(show), d.join(show)).unwrap();
            }
        });
        lib
    });
    let paths = CorePaths::under(a.lib.parent().unwrap());
    let count = |core: &Core| common::cards(core, Tab::All, true).len();
    assert_eq!(count(&a.core), 3);
    let from = a.now();
    fs::remove_dir_all(a.lib.with_file_name("off")).unwrap();
    a.core.call(Call::Scan { source: None }).unwrap();
    let done = |b: &EventBody| matches!(b, EventBody::ScanFinished { .. });
    a.then(from, "no scan", done);
    assert_eq!(count(&a.core), 3, "still plugged in");
    a.core.shutdown();

    unplug(&a.lib.join("usb"));
    let secrets = trackers::Secrets::file_only(paths.secrets_path());
    let http = anibeam_core::net::FakeHttp::new();
    let core = Core::open_with_http_and_secrets(paths, http, secrets).unwrap();
    core.use_own_qbittorrent(None);
    let events = Arc::new(Collector::default());
    let _sub = core.subscribe(events.clone());
    core.start().unwrap();
    then(&events, 0, "no launch scan", done);
    assert_eq!(count(&core), 3, "after the launch scan");
    core.shutdown();
}

/// Nothing was scanned since the drive went, and the first delete lets go of the show. The one
/// left beside it is the same show when the drive is back, though its folder reads as that
/// one show meanwhile.
#[test]
fn a_show_of_a_drive_that_just_went_is_deleted_at_once() {
    if !may_mount("a_show_of_a_drive_that_just_went_is_deleted_at_once") {
        return;
    }
    let drive = |d: &Path| {
        for show in ["Moon Garden", "Night Train"] {
            episode(&d.join(show), 1);
        }
    };
    let a = running(|root| {
        let lib = root.join("lib");
        episode(&lib.join("Show"), 1);
        fs::create_dir(lib.join("usb")).unwrap();
        plug(&lib.join("usb"), drive);
        lib
    });
    let shows = || -> Vec<(String, u64)> {
        let cards = common::cards(&a.core, Tab::All, true).into_iter();
        let mut shows: Vec<_> = cards.map(|s| (s.title, s.id)).collect();
        shows.sort();
        shows
    };
    let done = |b: &EventBody| matches!(b, EventBody::ScanFinished { .. });
    a.settle();
    unplug(&a.lib.join("usb"));
    a.settle();
    let mut left = shows();
    let (_, series) = left.remove(0);
    let Reply::SeriesDetail { detail } = a.core.call(Call::GetSeries { series }).unwrap() else {
        panic!("no show");
    };
    let files = detail.episodes.iter().map(|e| e.file).collect();
    let from = a.now();
    let delete = Call::DeleteEpisodes {
        series,
        files,
        stop_following: false,
        stop_downloading: Vec::new(),
    };
    a.core.call(delete).unwrap();
    a.then(from, "no scan", done);
    assert_eq!(shows(), left);
    let events = a.events.events().split_off(from);
    let said: Vec<&str> = events.iter().filter_map(|e| e.plain.as_deref()).collect();
    assert!(
        said.iter()
            .any(|p| p.contains("Moon Garden") && p.contains("library"))
            && !said.iter().any(|p| p.contains("trash")),
        "{said:?}"
    );

    // A person who asks gets no other reading either.
    let from = a.now();
    a.core.call(Call::Scan { source: None }).unwrap();
    a.then(from, "no scan by hand", done);
    assert_eq!(shows(), left);
    a.settle();
    let from = a.now();
    plug(&a.lib.join("usb"), drive);
    a.then(from, "never back", holds("Moon Garden", 1));
    let back: Vec<_> = shows()
        .into_iter()
        .filter(|s| s.0 != "Moon Garden")
        .collect();
    assert_eq!(back, left);
}

/// The link died after the last scan, and nothing on record says it led to a drive. The first
/// delete lets go of the show, and says so. One that leads round in a circle is no different.
#[test]
fn a_show_behind_a_link_that_just_died_is_deleted_at_once() {
    let a = running(|root| {
        let lib = root.join("lib");
        episode(&lib.join("Show"), 1);
        for show in ["Moon Garden", "Night Train"] {
            episode(&root.join("off").join(show), 1);
            std::os::unix::fs::symlink(root.join("off").join(show), lib.join(show)).unwrap();
        }
        lib
    });
    a.settle();
    let shows = || common::cards(&a.core, Tab::All, true);
    let link = a.lib.join("Night Train");
    fs::remove_dir_all(a.lib.parent().unwrap().join("off")).unwrap();
    fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink("Night Train", &link).unwrap();
    a.settle();
    assert_eq!(shows().len(), 3, "kept by the scans");
    for (left, title) in [(2, "Moon Garden"), (1, "Night Train")] {
        let series = shows().iter().find(|s| s.title == title).unwrap().id;
        let Reply::SeriesDetail { detail } = a.core.call(Call::GetSeries { series }).unwrap()
        else {
            panic!("no show");
        };
        let from = a.now();
        let delete = Call::DeleteEpisodes {
            series,
            files: detail.episodes.iter().map(|e| e.file).collect(),
            stop_following: false,
            stop_downloading: Vec::new(),
        };
        a.core.call(delete).unwrap();
        a.then(from, "no scan", |b| {
            matches!(b, EventBody::ScanFinished { .. })
        });
        assert_eq!(shows().len(), left, "{title}");
        let events = a.events.events().split_off(from);
        let said: Vec<&str> = events.iter().filter_map(|e| e.plain.as_deref()).collect();
        assert!(
            said.iter()
                .any(|p| p.contains(title) && p.contains("library"))
        );
        assert!(!said.iter().any(|p| p.contains("trash")), "{said:?}");
    }
}
