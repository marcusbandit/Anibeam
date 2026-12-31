mod common;
use anibeam_core::*;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// Two shows and a film, the smallest library that is worth walking.
fn library(root: &Path) -> String {
    for show in ["Show A", "Show B"] {
        fs::create_dir_all(root.join(show)).unwrap();
        fs::write(root.join(show).join(format!("{show} - 01.mkv")), b"x").unwrap();
    }
    fs::create_dir_all(root.join("Movies")).unwrap();
    fs::write(root.join("Movies").join("A Film (2019).mkv"), b"x").unwrap();
    root.to_string_lossy().into_owned()
}

/// Every reply an auto-match search can get is an empty page, so every
/// series misses and is stamped, which is the quietest outcome the chain
/// has: nothing is fetched and nothing is written.
fn misses() -> Arc<anibeam_core::net::FakeHttp> {
    let http = anibeam_core::net::FakeHttp::new();
    for _ in 0..12 {
        http.push_for(
            "graphql.anilist.co",
            200,
            serde_json::json!({ "data": { "Page": { "media": [] } } }).to_string(),
        );
    }
    http
}

/// The six kinds the launch owes a session, in the order it starts them.
/// The stub backfill is a plain `Refresh`, which is not one at a time and so
/// is not something a test can wait on by kind alone.
const LAUNCH_JOBS: [JobKind; 6] = [
    JobKind::AutoMatch,
    JobKind::Crawl,
    JobKind::RefreshAiring,
    JobKind::RefreshImdb,
    JobKind::RefreshProgress,
    JobKind::FillImages,
];

/// The whole launch: the catch-up scan walks the library, and the moment it
/// finishes every job the core owes a fresh start goes out at once. Nothing
/// here is on a timer; the scan's own terminal event is the trigger.
///
/// The network is canned, because the auto-match on that list ends in a
/// search. Every reply is an empty page, so every series misses and is
/// stamped, which is the quietest outcome the chain has.
#[test]
fn the_launch_queues_every_catch_up_job_once_the_scan_finishes() {
    let (dir, core, c) = common::open_core_with_http(misses());
    let path = library(&dir.path().join("lib"));
    core.call(Call::AddSource { path }).unwrap();

    core.start().unwrap();
    let ready = common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::Ready),
        Duration::from_secs(5),
    );
    // The catch-up scan is the one that follows the launch, whatever the
    // AddSource above had already finished.
    let scan = common::wait_for(
        &c,
        |e| e.seq > ready.seq && matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    for kind in LAUNCH_JOBS {
        common::wait_for(
            &c,
            |e| {
                e.seq > scan.seq
                    && matches!(&e.body, EventBody::JobStarted { kind: k } if *k == kind)
            },
            Duration::from_secs(10),
        );
    }

    // The library the walk found: two shows and the film.
    let cards = common::cards(&core, Tab::All, false);
    assert_eq!(cards.len(), 3, "{cards:?}");

    // A second start says nothing and starts nothing.
    let readies = c
        .events()
        .iter()
        .filter(|e| matches!(e.body, EventBody::Ready))
        .count();
    core.start().unwrap();
    assert_eq!(
        c.events()
            .iter()
            .filter(|e| matches!(e.body, EventBody::Ready))
            .count(),
        readies
    );

    let began = Instant::now();
    core.shutdown();
    assert!(
        began.elapsed() < Duration::from_secs(3),
        "shutdown took {:?}",
        began.elapsed()
    );
    // Idempotent, and a call afterwards fails rather than hanging.
    core.shutdown();
    let err = core
        .call(Call::ListSeries {
            tab: Tab::All,
            query: String::new(),
            sort: Sort::Alpha,
            direction: Direction::Asc,
            reveal_hidden: false,
        })
        .unwrap_err();
    assert!(matches!(err, CoreError::Internal { .. }), "{err:?}");
}

/// Cancels the first Scan it sees start, from inside the emit itself: the
/// `JobStarted` goes out on the thread that started the job and before the
/// body is spawned, so the job is registered and the cancel can never race
/// past a walk that finished first.
struct CancelFirstScan {
    core: Weak<Core>,
    done: AtomicBool,
}

impl EventListener for CancelFirstScan {
    fn on_event(&self, event: Event) {
        if !matches!(
            event.body,
            EventBody::JobStarted {
                kind: JobKind::Scan
            }
        ) {
            return;
        }
        if self.done.swap(true, Ordering::SeqCst) {
            return;
        }
        let (Some(core), Some(job)) = (self.core.upgrade(), event.job) else {
            return;
        };
        let _ = core.call(Call::CancelJob { job: job.id });
    }
}

/// Cancelling the catch-up scan does not cost the session its launch. The
/// scan ends in `JobCancelled` rather than `ScanFinished`, which is a
/// terminal event like any other, and everything the launch owes still goes
/// out behind it.
#[test]
fn a_cancelled_catch_up_scan_still_starts_the_rest_of_the_launch() {
    let (dir, core, c) = common::open_core_with_http(misses());
    let path = library(&dir.path().join("lib"));
    core.call(Call::AddSource { path }).unwrap();
    // AddSource's own scan is out of the way before the launch's starts, so
    // the listener below can only be looking at the catch-up scan.
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    let killer = Arc::new(CancelFirstScan {
        core: Arc::downgrade(&core),
        done: AtomicBool::new(false),
    });
    let _sub = core.subscribe(killer);
    core.start().unwrap();

    let cancelled = common::wait_for(
        &c,
        |e| {
            matches!(e.body, EventBody::JobCancelled)
                && e.job
                    .as_ref()
                    .is_some_and(|j| j.kind == JobKind::Scan && j.phase == JobPhase::Finished)
        },
        Duration::from_secs(10),
    );
    for kind in LAUNCH_JOBS {
        common::wait_for(
            &c,
            |e| {
                e.seq > cancelled.seq
                    && matches!(&e.body, EventBody::JobStarted { kind: k } if *k == kind)
            },
            Duration::from_secs(10),
        );
    }
    core.shutdown();
}

/// Another core on what the last one left in `dir`, not started.
fn open_again(dir: &Path) -> Arc<Core> {
    let paths = CorePaths::under(dir);
    let secrets = trackers::Secrets::file_only(paths.secrets_path());
    let core = Core::open_with_http_and_secrets(paths, misses(), secrets).unwrap();
    core.use_own_qbittorrent(None);
    core
}

/// The same, started, with its launch scan over.
fn started_again(dir: &Path) -> (Arc<Core>, Arc<events::Collector>, Arc<events::Subscription>) {
    let core = open_again(dir);
    let c = Arc::new(events::Collector::default());
    let sub = core.subscribe(c.clone());
    core.start().unwrap();
    wait_scan(&c);
    (core, c, sub)
}

fn wait_scan(c: &events::Collector) {
    let over = |e: &Event| matches!(e.body, EventBody::ScanFinished { .. });
    common::wait_for(c, over, Duration::from_secs(20));
}

/// Each show with its match, whether it is there, and its episodes.
fn shows(core: &Core) -> Vec<String> {
    core.store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT s.folder_name || ' ' || coalesce(s.anilist_id, 0) || ' '
                     || (s.missing_since IS NULL) || ' '
                     || (SELECT count(*) FROM files f WHERE f.series_id = s.id)
                 FROM series s ORDER BY s.folder_name",
            )?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap()
}

fn is_available(core: &Core) -> bool {
    core.store()
        .read(|c| Ok(c.query_row("SELECT available FROM sources", [], |r| r.get(0))?))
        .unwrap()
}

/// A library of two matched shows of two episodes each, scanned and closed.
fn closed_library() -> (common::Dir, std::path::PathBuf) {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    for (show, size) in [("Harbor", 100), ("Rain City", 200)] {
        fs::create_dir_all(lib.join(show)).unwrap();
        for n in 1..=2 {
            let file = lib.join(show).join(format!("{show} - {n:02}.mkv"));
            fs::write(file, vec![0; size + n]).unwrap();
        }
    }
    let path = lib.to_string_lossy().into_owned();
    core.call(Call::AddSource { path }).unwrap();
    wait_scan(&c);
    core.store()
        .write(|c| {
            c.execute_batch(
                "INSERT INTO anilist_media (id, fetched_at) VALUES (11, 1), (12, 1);
                 UPDATE series SET provider = 'anilist', confirmed = 1,
                     anilist_id = CASE folder_name WHEN 'Harbor' THEN 11 ELSE 12 END;",
            )?;
            Ok(())
        })
        .unwrap();
    core.shutdown();
    (dir, lib)
}

const KEPT: [&str; 2] = ["Harbor 11 1 2", "Rain City 12 1 2"];

/// How often the log warned about the library.
fn warnings(c: &events::Collector) -> usize {
    let said = c.events();
    let said = said.iter().filter(|e| e.stage == Stage::Library);
    said.filter(|e| e.level == Level::Warn).count()
}

/// The drive went while Anibeam was closed, and a video was saved in its bare mount point
/// (#2144). That is not the library, however often the app is started, until a person asks
/// for a scan.
#[test]
fn a_launch_does_not_take_a_bare_mount_point_for_the_library() {
    let (dir, lib) = closed_library();
    let (drive, stray) = (dir.path().join("drive"), dir.path().join("stray"));
    fs::rename(&lib, &drive).unwrap();
    fs::create_dir_all(lib.join("Stray")).unwrap();
    fs::write(lib.join("Stray/Stray - 01.mkv"), b"stray").unwrap();
    // The first start finds it marked available, the second one unavailable.
    for start in ["first", "second"] {
        let (core, c, _sub) = started_again(dir.path());
        assert_eq!(shows(&core), KEPT, "{start} start");
        assert!(!is_available(&core));
        assert_eq!(warnings(&c), 1, "{start} start: {:#?}", c.events());
        core.shutdown();
    }

    // The drive is back at the next start, and the library with it.
    fs::rename(&lib, &stray).unwrap();
    fs::rename(&drive, &lib).unwrap();
    let (core, _c, _sub) = started_again(dir.path());
    assert_eq!(shows(&core), KEPT);
    assert!(is_available(&core));
    core.shutdown();

    // A person who scans gets what is there.
    fs::rename(&lib, &drive).unwrap();
    fs::rename(&stray, &lib).unwrap();
    let (core, c, _sub) = started_again(dir.path());
    assert_eq!(shows(&core), KEPT);
    let job = common::started(&core, Call::Scan { source: None });
    common::wait_job(&c, job);
    assert!(is_available(&core));
    let now = shows(&core);
    assert!(now.contains(&"Stray 0 1 1".to_string()), "{now:?}");
    core.shutdown();
}

/// A drive that stays off is said once, not at every start, also when its mount point has
/// a note in it.
#[test]
fn a_launch_does_not_repeat_that_a_drive_is_off() {
    for note in [false, true] {
        let (dir, lib) = closed_library();
        fs::remove_dir_all(&lib).unwrap();
        fs::create_dir(&lib).unwrap();
        if note {
            fs::write(lib.join("not mounted.txt"), b"x").unwrap();
        }
        for (start, said) in [("first", 1), ("second", 0)] {
            let (core, c, _sub) = started_again(dir.path());
            assert_eq!(shows(&core), KEPT, "{start} start");
            assert!(!is_available(&core));
            assert_eq!(warnings(&c), said, "{start} start: {:#?}", c.events());
            core.shutdown();
        }
    }
}

/// Folders renamed while Anibeam was closed are the same shows (#2146), and the folder they
/// are in is still the library, though nothing is where it was.
#[test]
fn a_launch_knows_the_shows_that_were_renamed_while_it_was_closed() {
    let (dir, lib) = closed_library();
    fs::rename(lib.join("Harbor"), lib.join("Harbor 2001")).unwrap();
    fs::rename(lib.join("Rain City"), lib.join("Rain City 2002")).unwrap();
    let (core, _c, _sub) = started_again(dir.path());
    assert_eq!(
        shows(&core),
        ["Harbor 2001 11 1 2", "Rain City 2002 12 1 2"]
    );
    assert!(is_available(&core));
    core.shutdown();
}

/// The same when the launch scan was cancelled: the next one has not seen the folder either.
#[test]
fn renamed_shows_are_known_after_a_cancelled_launch_scan() {
    let (dir, lib) = closed_library();
    fs::rename(lib.join("Harbor"), lib.join("Harbor 2001")).unwrap();
    fs::rename(lib.join("Rain City"), lib.join("Rain City 2002")).unwrap();
    let core = open_again(dir.path());
    let c = Arc::new(events::Collector::default());
    let _sub = core.subscribe(c.clone());
    let _killer = core.subscribe(Arc::new(CancelFirstScan {
        core: Arc::downgrade(&core),
        done: AtomicBool::new(false),
    }));
    core.start().unwrap();
    let cancelled = |e: &Event| {
        matches!(e.body, EventBody::JobCancelled)
            && e.job.as_ref().is_some_and(|j| j.kind == JobKind::Scan)
    };
    common::wait_for(&c, cancelled, Duration::from_secs(10));
    assert_eq!(shows(&core), KEPT);

    let paths = vec![lib.join("Harbor 2001").to_string_lossy().into_owned()];
    let scope = library::scan::ScanScope::Paths(paths);
    common::wait_job(&c, library::scan::start(core.library(), scope));
    assert_eq!(
        shows(&core),
        ["Harbor 2001 11 1 2", "Rain City 2002 12 1 2"]
    );
    assert!(is_available(&core));
    core.shutdown();
}

/// Of four episodes one was retagged where it is and one is in a renamed folder: neither
/// alone is half of them.
#[test]
fn a_launch_adds_up_the_episodes_that_stayed_and_those_that_moved() {
    let (dir, lib) = closed_library();
    fs::write(lib.join("Harbor/Harbor - 01.mkv"), [1; 150]).unwrap();
    fs::remove_file(lib.join("Harbor/Harbor - 02.mkv")).unwrap();
    fs::remove_file(lib.join("Rain City/Rain City - 02.mkv")).unwrap();
    fs::rename(lib.join("Rain City"), lib.join("Rain City 2002")).unwrap();
    let (core, _c, _sub) = started_again(dir.path());
    assert!(is_available(&core), "{:?}", shows(&core));
    core.shutdown();
}

/// A folder the drive fails to give is not a folder without its shows. A link to a name too
/// long to be there fails to read as one on a damaged disk does.
#[cfg(unix)]
#[test]
fn a_launch_reads_a_library_that_half_fails_to_read() {
    let (dir, lib) = closed_library();
    fs::remove_dir_all(lib.join("Harbor")).unwrap();
    std::os::unix::fs::symlink("n".repeat(300), lib.join("Harbor")).unwrap();
    fs::remove_file(lib.join("Rain City/Rain City - 02.mkv")).unwrap();
    let (core, _c, _sub) = started_again(dir.path());
    assert_eq!(shows(&core), ["Harbor 11 1 2", "Rain City 12 1 1"]);
    assert!(is_available(&core));
    core.shutdown();
}
