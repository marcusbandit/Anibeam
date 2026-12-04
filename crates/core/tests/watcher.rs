#![cfg(any(target_os = "linux", target_os = "macos"))]

mod common;
use anibeam_core::events::Collector;
use anibeam_core::*;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The watcher end to end on inotify, and on FSEvents: a finished write is
/// ingested, a folder that appears is walked, the settle timer fires for a
/// series that has never been matched and hands it to the auto-match, and a
/// deleted file takes its episode away again. On a Mac "finished" means the
/// size held still, since FSEvents has no close-write.
///
/// The network is canned, because the settle timer's whole point is that it
/// ends in a search. Every reply is an empty page, so every series the
/// walks produce misses and is stamped, which is the quietest outcome the
/// chain has: nothing is fetched and nothing is written.
#[test]
fn a_file_landing_in_a_watched_source_is_ingested_once_written() {
    let (dir, core, c) = common::open_core_with_http(canned());
    // Canonical, because a Mac's temp directory sits behind the /var ->
    // /private/var link and FSEvents reports the real path.
    let lib = dir.path().canonicalize().unwrap().join("lib");
    fs::create_dir_all(lib.join("Show")).unwrap();
    fs::write(lib.join("Show").join("Show - 01.mkv"), b"x").unwrap();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    core.start().unwrap();
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { .. }),
        Duration::from_secs(10),
    );

    // Written in two goes with a pause between them: only the close (or on
    // a Mac the size holding still), not either write, may be taken as the
    // file being ready.
    {
        let mut f = fs::File::create(lib.join("Show").join("Show - 02.mkv")).unwrap();
        f.write_all(b"partial").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        f.write_all(b"more").unwrap();
    }
    let changed = common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SeriesChanged { series } if series.iter().any(|s| s.title == "Show" && s.episodes_on_disk == 2)),
        Duration::from_secs(10),
    );
    assert!(changed.job.is_some());

    // A whole folder appears at once: the file inside it may well land
    // before notify has a watch on the new directory, so the directory
    // itself is what gets walked.
    fs::create_dir_all(lib.join("Other")).unwrap();
    fs::write(lib.join("Other").join("Other - 01.mkv"), b"x").unwrap();
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SeriesChanged { series } if series.iter().any(|s| s.title == "Other")),
        Duration::from_secs(10),
    );
    // The settle timer's end of the chain: a folder that has stopped
    // changing and has never been matched is handed to the auto-match.
    common::wait_for(
        &c,
        |e| {
            matches!(
                &e.body,
                EventBody::JobStarted {
                    kind: JobKind::AutoMatch
                }
            )
        },
        Duration::from_secs(10),
    );

    fs::remove_file(lib.join("Show").join("Show - 02.mkv")).unwrap();
    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SeriesChanged { series } if series.iter().any(|s| s.title == "Show" && s.episodes_on_disk == 1)),
        Duration::from_secs(10),
    );

    // A folder that goes away under a watched source goes missing on the
    // scan the watcher starts, not only on the next full one. The card
    // leaves in the same batch every other change does, carrying
    // `missing`, so a grid patched from events can drop it.
    fs::remove_dir_all(lib.join("Other")).unwrap();
    common::wait_for(
        &c,
        |e| {
            matches!(&e.body, EventBody::SeriesChanged { series }
                if series.iter().any(|s| s.title == "Other" && s.missing && s.episodes_on_disk == 0))
        },
        Duration::from_secs(10),
    );
    let listed = common::cards(&core, Tab::All, false);
    assert!(!listed.iter().any(|s| s.title == "Other"), "{listed:?}");
    let missing = match core
        .call(Call::ListMetadata {
            filter: MetadataFilter::MissingFiles,
            query: String::new(),
            reveal_hidden: false,
        })
        .unwrap()
    {
        Reply::Metadata { rows, .. } => rows,
        other => panic!("{other:?}"),
    };
    assert!(
        missing
            .iter()
            .any(|r| r.series.title == "Other" && r.series.missing),
        "{missing:?}"
    );

    // Emptied by hand, the folder is still the source: a new show saved
    // there appears without a rescan (#1701).
    let from = c.events().len();
    fs::remove_dir_all(lib.join("Show")).unwrap();
    then(
        &c,
        from,
        "the emptied source stayed available",
        |b| matches!(b, EventBody::SourceChanged { source } if !source.available),
    );
    let from = c.events().len();
    fs::create_dir_all(lib.join("New")).unwrap();
    fs::write(lib.join("New").join("New - 01.mkv"), b"x").unwrap();
    then(
        &c,
        from,
        "the new show never appeared",
        |b| matches!(b, EventBody::SeriesChanged { series } if series.iter().any(|s| s.title == "New")),
    );
    let listed = common::cards(&core, Tab::All, false);
    assert!(!listed.iter().any(|s| s.title == "Show"), "{listed:?}");
    core.shutdown();
}

/// Found empty at launch, a folder may be an unmounted drive's mount point:
/// an episode saved there does not make it the source (#1701).
#[test]
fn a_file_saved_in_a_source_found_empty_does_not_replace_it() {
    let (dir, core, c) = common::open_core_with_http(canned());
    let lib = dir.path().canonicalize().unwrap().join("lib");
    let show = lib.join("Show");
    let fill = || {
        fs::create_dir_all(&show).unwrap();
        for n in 1..=4 {
            fs::write(show.join(format!("Show - 0{n}.mkv")), b"x").unwrap();
        }
    };
    fill();
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    then(&c, 0, "no first scan", |b| {
        matches!(b, EventBody::ScanFinished { .. })
    });
    fs::remove_dir_all(&show).unwrap();
    let from = c.events().len();
    core.start().unwrap();
    then(&c, from, "no launch scan", |b| {
        matches!(b, EventBody::ScanFinished { .. })
    });

    let from = c.events().len();
    fs::create_dir_all(&show).unwrap();
    fs::write(show.join("Show - 05.mkv"), b"a new episode").unwrap();
    then(&c, from, "the new file was never looked at", |b| {
        matches!(b, EventBody::ScanFinished { .. })
    });
    std::thread::sleep(Duration::from_millis(1500));
    match core.call(Call::ListSources).unwrap() {
        Reply::Sources { sources } => assert!(!sources[0].available, "{sources:?}"),
        other => panic!("{other:?}"),
    }

    let from = c.events().len();
    fill();
    then(&c, from, "never came back", |b| holds(b, 5));
    core.shutdown();
}

/// Waits for an event that came after the first `from` of them.
fn then(c: &Collector, from: usize, what: &str, pred: impl Fn(&EventBody) -> bool) {
    let came = c.wait_for(
        |events| events.iter().skip(from).any(|e| pred(&e.body)),
        Duration::from_secs(15),
    );
    assert!(came, "{what}; saw {:#?}", &c.events()[from..]);
}

fn holds(body: &EventBody, episodes: u64) -> bool {
    matches!(body, EventBody::SeriesChanged { series }
        if series.iter().any(|s| s.title == "Show" && s.episodes_on_disk == episodes))
}

/// A source that is not there at launch, and then comes and goes (#1191).
/// Each time it is back it is available, scanned and watched, with no
/// restart; each time it goes the source is unavailable, and the show in it
/// is not missing. `plug` puts a show with one episode at `lib`.
fn comes_and_goes(
    core: &Core,
    c: &Collector,
    lib: &Path,
    plug: impl Fn(),
    unplug: Option<&dyn Fn()>,
) {
    let path = lib.to_string_lossy().into_owned();
    core.call(Call::AddSource { path: path.clone() }).unwrap();
    then(c, 0, "no first scan", |b| {
        matches!(b, EventBody::ScanFinished { .. })
    });
    let from = c.events().len();
    core.start().unwrap();
    then(c, from, "no launch scan", |b| {
        matches!(b, EventBody::ScanFinished { .. })
    });
    for round in 1..=3 {
        let from = c.events().len();
        plug();
        then(c, from, &format!("never came back, round {round}"), |b| {
            holds(b, 1)
        });
        match core.call(Call::ListSources).unwrap() {
            Reply::Sources { sources } => assert!(sources[0].available, "{sources:?}"),
            other => panic!("{other:?}"),
        }
        // Long enough for every scan the return itself asked for, so that
        // only a watch can find the file below.
        std::thread::sleep(Duration::from_millis(1500));
        let from = c.events().len();
        fs::write(lib.join("Show").join("Show - 02.mkv"), b"x").unwrap();
        then(c, from, &format!("not watched, round {round}"), |b| {
            holds(b, 2)
        });

        let Some(unplug) = unplug else { return };
        let from = c.events().len();
        unplug();
        then(
            c,
            from,
            &format!("never unavailable, round {round}"),
            |b| matches!(b, EventBody::SourceChanged { source } if source.path == path && !source.available),
        );
        assert!(
            !c.events().iter().any(|e| matches!(&e.body, EventBody::SeriesChanged { series } if series.iter().any(|s| s.title == "Show" && s.missing))),
            "the show read as missing instead of its source as unavailable"
        );
    }
}

fn canned() -> Arc<anibeam_core::net::FakeHttp> {
    let http = anibeam_core::net::FakeHttp::new();
    for _ in 0..6 {
        http.push_for(
            "graphql.anilist.co",
            200,
            serde_json::json!({ "data": { "Page": { "media": [] } } }).to_string(),
        );
    }
    http
}

#[test]
fn a_source_that_comes_back_is_scanned_and_watched_again() {
    let (dir, core, c) = common::open_core_with_http(canned());
    // Canonical for the same reason as above: FSEvents reports real paths.
    let root = dir.path().canonicalize().unwrap();
    let drive = root.join("drive");
    let lib = drive.join("Anime");
    let plug = || {
        fs::create_dir_all(lib.join("Show")).unwrap();
        fs::write(lib.join("Show").join("Show - 01.mkv"), b"x").unwrap();
    };
    let unplug = || fs::remove_dir_all(&drive).unwrap();
    // FSEvents stays silent about a watched folder deleted with its parent.
    // A Mac sees an unmount through its watch on /Volumes, which a temp
    // directory on the boot volume has nothing to stand for.
    let unplug: Option<&dyn Fn()> = cfg!(target_os = "linux").then_some(&unplug);
    comes_and_goes(&core, &c, &lib, plug, unplug);
    core.shutdown();
}

/// The same with a real mount, on a folder that is there all along (an fstab
/// entry's): nothing in any folder changes, only the mount table does.
/// Mounting takes root, so the test runs itself again in a user namespace
/// where it is root, and passes untried on a machine that allows none.
#[cfg(target_os = "linux")]
#[test]
fn a_drive_mounted_on_a_folder_that_is_always_there_comes_back() {
    use std::process::Command;
    const INSIDE: &str = "ANIBEAM_TEST_MAY_MOUNT";
    let run = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).output().unwrap();
        assert!(out.status.success(), "{program} {args:?}: {out:?}");
    };
    if std::env::var_os(INSIDE).is_none() {
        let allowed = Command::new("unshare")
            .args(["-rm", "mount", "-t", "tmpfs", "drive", "/tmp"])
            .output()
            .is_ok_and(|out| out.status.success());
        if !allowed {
            eprintln!("skipped: no user namespace to mount in");
            return;
        }
        let status = Command::new("unshare")
            .arg("-rm")
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture"])
            .arg("a_drive_mounted_on_a_folder_that_is_always_there_comes_back")
            .env(INSIDE, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    // The source is the drive itself, then a folder on it.
    for folder in ["", "Anime"] {
        let (dir, core, c) = common::open_core_with_http(canned());
        let root = dir.path().canonicalize().unwrap();
        let (drive, staging) = (root.join("drive"), root.join("staging"));
        fs::create_dir(&drive).unwrap();
        fs::create_dir(&staging).unwrap();
        let lib: std::path::PathBuf = drive.join(folder).components().collect();
        let (at, from) = (drive.to_str().unwrap(), staging.to_str().unwrap());
        // Filled out of sight and moved into place, so the mount is the
        // only thing there is to notice.
        let plug = || {
            run("mount", &["-t", "tmpfs", "drive", from]);
            let show = staging.join(folder).join("Show");
            fs::create_dir_all(&show).unwrap();
            fs::write(show.join("Show - 01.mkv"), b"x").unwrap();
            run("mount", &["--move", from, at]);
        };
        let view = root.join("view");
        fs::create_dir(&view).unwrap();
        let unplug = || {
            // One saved in the bare mount point while the drive was out is
            // not the source either. Written past the drive that covers it.
            if folder.is_empty() {
                let (top, view) = (root.to_str().unwrap(), view.to_str().unwrap());
                run("mount", &["--bind", top, view]);
                let stray = Path::new(view).join("drive/Stray");
                fs::create_dir_all(&stray).unwrap();
                fs::write(stray.join("Stray - 01.mkv"), b"x").unwrap();
                run("umount", &["--lazy", view]);
            }
            run("umount", &["--lazy", at]);
        };
        comes_and_goes(&core, &c, &lib, plug, Some(&unplug));
        core.shutdown();
    }

    // Every show is on a drive mounted in a folder of the source, or linked
    // to from it: one saved beside it while it is out does not make them
    // missing.
    for (linked, local) in [(false, false), (true, false), (true, true)] {
        let (dir, core, c) = common::open_core_with_http(canned());
        let root = dir.path().canonicalize().unwrap();
        let lib = root.join("lib");
        fs::create_dir(&lib).unwrap();
        let drive = if linked { &root } else { &lib }.join("Drive");
        fs::create_dir(&drive).unwrap();
        if linked {
            std::os::unix::fs::symlink(&drive, lib.join("Linked")).unwrap();
        }
        run("mount", &["-t", "tmpfs", "drive", drive.to_str().unwrap()]);
        fs::create_dir(drive.join("Show")).unwrap();
        for n in 1..=4 {
            fs::write(drive.join(format!("Show/Show - 0{n}.mkv")), b"x").unwrap();
        }
        // One show beside the drive, deleted while it is out
        if local {
            fs::create_dir(lib.join("Local")).unwrap();
            fs::write(lib.join("Local").join("Local - 01.mkv"), b"x").unwrap();
        }
        core.call(Call::AddSource {
            path: lib.to_string_lossy().into_owned(),
        })
        .unwrap();
        then(&c, 0, "no first scan", |b| {
            matches!(b, EventBody::ScanFinished { .. })
        });
        let from = c.events().len();
        core.start().unwrap();
        then(&c, from, "no launch scan", |b| {
            matches!(b, EventBody::ScanFinished { .. })
        });
        let from = c.events().len();
        run("umount", &["--lazy", drive.to_str().unwrap()]);
        std::thread::sleep(Duration::from_millis(1500));
        if local {
            fs::remove_dir_all(lib.join("Local")).unwrap();
        } else {
            fs::create_dir(lib.join("New")).unwrap();
        }
        then(
            &c,
            from,
            "the emptied source stayed available",
            |b| matches!(b, EventBody::SourceChanged { source } if !source.available),
        );
        fs::create_dir_all(lib.join("New")).unwrap();
        fs::write(lib.join("New").join("New - 01.mkv"), b"x").unwrap();
        // Loose in the source, so the whole of it is looked at
        fs::write(lib.join("Film.mkv"), b"x").unwrap();
        std::thread::sleep(Duration::from_millis(2500));
        assert!(
        !c.events().iter().any(|e| matches!(&e.body, EventBody::SeriesChanged { series } if series.iter().any(|s| s.missing && s.title != "Local"))),
        "the shows on the drive read as missing"
    );
        core.shutdown();
    }
}
