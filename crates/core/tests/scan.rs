mod common;
use anibeam_core::*;
use common::started;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

fn touch(p: &Path) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b"x").unwrap();
}

/// When a source was last walked in full. Only a full walk stamps it, so a
/// NULL here is proof that no pass covered the source.
fn scanned_at(core: &Core, source: u64) -> Option<i64> {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT scanned_at FROM sources WHERE id = ?1",
                [source as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

fn clear_scanned_at(core: &Core, source: u64) {
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE sources SET scanned_at = NULL WHERE id = ?1",
                [source as i64],
            )?;
            Ok(())
        })
        .unwrap();
}

/// The id of the first Scan job the collector saw start, which is the one
/// `AddSource` kicks off on its way out.
fn first_scan(c: &events::Collector) -> u64 {
    common::wait_for(
        c,
        |e| {
            matches!(
                e.body,
                EventBody::JobStarted {
                    kind: JobKind::Scan
                }
            )
        },
        std::time::Duration::from_secs(5),
    )
    .job
    .unwrap()
    .id
}

/// How many `SourceChanged` events the collector has seen. A pass over a
/// source that did not change its availability emits none.
#[cfg(unix)]
fn source_changes(c: &events::Collector) -> usize {
    c.bodies()
        .iter()
        .filter(|b| matches!(b, EventBody::SourceChanged { .. }))
        .count()
}

/// A view of episode 1, the smallest history Anibeam keeps for a series.
fn watched(core: &Core, series: u64) {
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO views (series_id, episode_key, at) VALUES (?1, '1', 1)",
                [series as i64],
            )?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn add_source_scans_reconciles_marks_missing_and_forgets() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    for n in 1..=3 {
        touch(&lib.join("Show A").join(format!("Show A - {n:02}.mkv")));
    }
    touch(&lib.join("Movies").join("Film (2001).mkv"));

    let source = match core
        .call(Call::AddSource {
            path: lib.to_string_lossy().into_owned(),
        })
        .unwrap()
    {
        Reply::Source { source } => {
            assert!(source.available);
            source.id
        }
        other => panic!("{other:?}"),
    };
    let scan = common::wait_for(
        &c,
        |e| {
            matches!(
                e.body,
                EventBody::JobStarted {
                    kind: JobKind::Scan
                }
            )
        },
        std::time::Duration::from_secs(5),
    )
    .job
    .unwrap()
    .id;
    let done = common::wait_job(&c, scan);
    assert!(
        matches!(
            done.body,
            EventBody::ScanFinished {
                added: 2,
                changed: 0,
                removed: 0,
                ..
            }
        ),
        "{done:?}"
    );
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SeriesChanged { series } if series.len() == 2))
    );

    match core.call(Call::ListSources).unwrap() {
        Reply::Sources { sources } => {
            assert_eq!(sources[0].series_count, 2);
            assert_eq!(
                sources[0].movie_folders,
                vec![lib.join("Movies").to_string_lossy().into_owned()]
            );
        }
        other => panic!("{other:?}"),
    }
    let cards = common::cards(&core, Tab::All, false);
    let show = cards.iter().find(|s| s.kind == SeriesKind::Show).unwrap();
    assert_eq!((show.title.as_str(), show.episodes_on_disk), ("Show A", 3));
    let film = cards.iter().find(|s| s.kind == SeriesKind::Movie).unwrap();
    assert_eq!(film.title, "Film");
    // The shells read the card's film flag instead of repeating `is_film` (#186)
    assert!(film.film && !show.film);

    // A fourth file lands, one is deleted: a rescan is "changed", not "added".
    touch(&lib.join("Show A").join("Show A - 04.mkv"));
    fs::remove_file(lib.join("Show A").join("Show A - 01.mkv")).unwrap();
    let job = started(
        &core,
        Call::Scan {
            source: Some(source),
        },
    );
    assert!(matches!(
        common::wait_job(&c, job).body,
        EventBody::ScanFinished {
            added: 0,
            changed: 1,
            removed: 0,
            ..
        }
    ));

    // The folder goes away: watched here and on no tracker list, the series
    // stays as previously tracked with its history, and Forget removes it.
    watched(&core, show.id);
    fs::remove_dir_all(lib.join("Show A")).unwrap();
    let job = started(&core, Call::Scan { source: None });
    assert!(matches!(
        common::wait_job(&c, job).body,
        EventBody::ScanFinished {
            added: 0,
            changed: 0,
            removed: 1,
            ..
        }
    ));
    // The series that went missing leaves in the scan's own batch, card and
    // all, so a shell patching its grid from events can drop it.
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SeriesChanged { series }
            if series.iter().any(|s| s.title == "Show A" && s.missing && s.episodes_on_disk == 0))),
        "{:?}",
        c.bodies()
    );
    let all = common::cards(&core, Tab::All, false);
    assert_eq!(all.len(), 1);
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
    assert_eq!(missing.len(), 1);
    assert!(missing[0].series.missing);
    let film = all[0].id;
    assert!(matches!(
        core.call(Call::ForgetSeries { series: film }),
        Err(CoreError::Refused {
            reason: Refusal::OnDisk
        })
    ));
    assert!(matches!(
        core.call(Call::ForgetSeries {
            series: missing[0].series.id
        })
        .unwrap(),
        Reply::Ok
    ));
    assert!(c.bodies().iter().any(
        |b| matches!(b, EventBody::SeriesRemoved { ids } if ids == &vec![missing[0].series.id])
    ));

    // The folder returns: the row reattaches.
    for n in 2..=4 {
        touch(&lib.join("Show B").join(format!("Show B - {n:02}.mkv")));
    }
    let job = started(&core, Call::RescanSeries { series: film });
    assert!(matches!(
        common::wait_job(&c, job).body,
        EventBody::ScanFinished {
            added: 0,
            changed: 0,
            removed: 0,
            ..
        }
    ));
    let job = started(&core, Call::Scan { source: None });
    assert!(matches!(
        common::wait_job(&c, job).body,
        EventBody::ScanFinished { added: 1, .. }
    ));

    // Removing the source takes its series with it.
    assert!(matches!(
        core.call(Call::RemoveSource { source }).unwrap(),
        Reply::Ok
    ));
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SourceRemoved { source: s } if *s == source))
    );
    assert!(
        matches!(core.call(Call::ListSources).unwrap(), Reply::Sources { sources } if sources.is_empty())
    );
}

/// A file only ever moves between series by being reclassified, since a
/// move on disk changes its path and nothing collides. One season under a
/// folder makes the folder itself the series; the other season makes it a
/// wrapper. When the first season was there first, the row goes along to its
/// folder, history and all (#2238).
#[test]
fn a_show_that_splits_into_seasons_goes_to_the_first_one() {
    let (core, _dir, show, first) = split_into_seasons([1, 2], (1, 1, 0));
    let cards = common::cards(&core, Tab::All, false);
    let season = cards.iter().find(|s| s.id == first).unwrap();
    assert_eq!(season.path, show.join("Season 1").to_string_lossy());
    assert_eq!(season.episodes_on_disk, 3);
    assert!(missing(&core).is_empty());
    let views: i64 = core
        .store()
        .read(move |c| {
            Ok(c.query_row(
                "SELECT count(*) FROM views WHERE series_id = ?1",
                [first as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(views, 1);
}

/// When the later season was there first, its files, at the very same paths,
/// belong to a new row. Both rows exist inside one transaction, so the scan
/// has to hand the paths over rather than trip `files.path`'s UNIQUE constraint.
#[test]
fn a_reclassified_file_changes_series_without_colliding_on_its_path() {
    let (core, _dir, show, _) = split_into_seasons([2, 1], (2, 0, 1));
    // The folder that used to be the series is previously tracked, not deleted.
    let missing = missing(&core);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].series.path, show.to_string_lossy());
}

/// A show with three episodes in one season folder, watched, and two in the
/// next, scanned after each. Checks that the second scan reports `counts`,
/// added, changed and removed, and that both seasons are there after it.
/// Answers the show's folder and the row it had after the first.
fn split_into_seasons(
    seasons: [u32; 2],
    counts: (u64, u64, u64),
) -> (Arc<Core>, common::Dir, std::path::PathBuf, u64) {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    let show = lib.join("Show A");
    let put = |season: u32, episodes: u32| {
        for n in 1..=episodes {
            touch(
                &show
                    .join(format!("Season {season}"))
                    .join(format!("Show A - S{season:02}E{n:02}.mkv")),
            );
        }
    };
    put(seasons[0], 3);
    let source = match core
        .call(Call::AddSource {
            path: lib.to_string_lossy().into_owned(),
        })
        .unwrap()
    {
        Reply::Source { source } => source.id,
        other => panic!("{other:?}"),
    };
    let done = common::wait_job(&c, first_scan(&c));
    assert!(
        matches!(done.body, EventBody::ScanFinished { added: 1, .. }),
        "{done:?}"
    );
    // Watched here, so a row is kept when its folder stops being one
    let first = common::cards(&core, Tab::All, false)[0].id;
    watched(&core, first);

    put(seasons[1], 2);
    let job = started(
        &core,
        Call::Scan {
            source: Some(source),
        },
    );
    let done = common::wait_job(&c, job);
    match done.body {
        EventBody::ScanFinished {
            added,
            changed,
            removed,
            ..
        } => assert_eq!((added, changed, removed), counts),
        other => panic!("{other:?}"),
    }
    let cards = common::cards(&core, Tab::All, false);
    let mut on_disk: Vec<(String, u64)> = cards
        .iter()
        .map(|s| (s.path.clone(), s.episodes_on_disk))
        .collect();
    on_disk.sort_unstable();
    let mut expected = [(seasons[0], 3), (seasons[1], 2)].map(|(season, episodes)| {
        let folder = show.join(format!("Season {season}"));
        (folder.to_string_lossy().into_owned(), episodes)
    });
    expected.sort_unstable();
    assert_eq!(on_disk, expected);
    (core, dir, show, first)
}

fn missing(core: &Core) -> Vec<MetadataRow> {
    match core
        .call(Call::ListMetadata {
            filter: MetadataFilter::MissingFiles,
            query: String::new(),
            reveal_hidden: false,
        })
        .unwrap()
    {
        Reply::Metadata { rows, .. } => rows,
        other => panic!("{other:?}"),
    }
}

/// Two sources that overlap would walk one tree twice and fight over every
/// file in it, so the second one is refused when it is added rather than
/// left to fail the reconcile. A trailing separator is not a difference.
#[test]
fn an_overlapping_source_is_refused_at_the_door() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    for n in 1..=2 {
        touch(&lib.join("Show A").join(format!("Show A - {n:02}.mkv")));
    }
    // Added with a trailing slash: the column holds the path without one.
    match core
        .call(Call::AddSource {
            path: format!("{}/", lib.to_string_lossy()),
        })
        .unwrap()
    {
        Reply::Source { source } => assert_eq!(source.path, lib.to_string_lossy()),
        other => panic!("{other:?}"),
    }

    let refusal = |path: String| match core.call(Call::AddSource { path }) {
        Err(CoreError::Invalid { field, message }) => {
            assert_eq!(field, "path");
            message
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refusal(lib.to_string_lossy().into_owned()),
        "already a source"
    );
    assert_eq!(
        refusal(format!("{}/", lib.to_string_lossy())),
        "already a source"
    );
    assert_eq!(
        refusal(lib.join("Show A").to_string_lossy().into_owned()),
        "nested inside an existing source"
    );
    assert_eq!(
        refusal(dir.path().to_string_lossy().into_owned()),
        "nested inside an existing source"
    );

    match core.call(Call::ListSources).unwrap() {
        Reply::Sources { sources } => assert_eq!(sources.len(), 1),
        other => panic!("{other:?}"),
    }
    // A source beside the first one, sharing no tree, is still fine.
    let other = dir.path().join("other");
    fs::create_dir_all(&other).unwrap();
    assert!(matches!(
        core.call(Call::AddSource {
            path: other.to_string_lossy().into_owned()
        })
        .unwrap(),
        Reply::Source { .. }
    ));

    let job = started(&core, Call::Scan { source: None });
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::ScanFinished { .. }),
        "{done:?}"
    );
}

/// A root the process cannot read says nothing about what is under it. It
/// used to say "nothing at all", because the walk treats an unreadable
/// directory as an empty one, and every series under the source went
/// missing on the strength of it. Now the source is unavailable for the
/// pass and its series are left exactly where they were.
#[test]
#[cfg(unix)]
fn an_unreadable_root_is_unavailable_and_marks_nothing_missing() {
    use std::os::unix::fs::PermissionsExt;

    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    touch(&lib.join("Show A").join("Show A - 01.mkv"));
    touch(&lib.join("Show B").join("Show B - 01.mkv"));
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_job(&c, first_scan(&c));

    fs::set_permissions(&lib, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads it anyway, and then there is nothing to test.
    if fs::read_dir(&lib).is_ok() {
        fs::set_permissions(&lib, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }

    let job = started(&core, Call::Scan { source: None });
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::ScanFinished { removed: 0, .. }),
        "{done:?}"
    );
    assert!(
        c.events()
            .iter()
            .any(|e| e.level == Level::Warn && e.message.starts_with("cannot read ")),
        "{:#?}",
        c.events()
    );
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SourceChanged { source } if !source.available)),
        "the source never went unavailable"
    );

    // A second pass over the same unreadable root says nothing new. The
    // availability used to be decided twice, before the walk off `is_dir`
    // and again after it off the read, so a drive that never came back was
    // announced as back and then gone again, every pass.
    let quiet = source_changes(&c);
    let job = started(&core, Call::Scan { source: None });
    common::wait_job(&c, job);
    assert_eq!(
        source_changes(&c),
        quiet,
        "an unreadable root flipped its availability again"
    );

    fs::set_permissions(&lib, fs::Permissions::from_mode(0o755)).unwrap();
    let both = common::cards(&core, Tab::All, false);
    assert_eq!(both.len(), 2);
    assert!(both.iter().all(|s| !s.missing), "{both:?}");

    // Readable again: the pass finds both series where it left them, and
    // says the source is back exactly once.
    let before = source_changes(&c);
    let job = started(&core, Call::Scan { source: None });
    let done = common::wait_job(&c, job);
    assert_eq!(source_changes(&c), before + 1);
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SourceChanged { source } if source.available)),
        "the source never came back"
    );
    assert!(
        matches!(
            done.body,
            EventBody::ScanFinished {
                added: 0,
                removed: 0,
                ..
            }
        ),
        "{done:?}"
    );
    core.shutdown();
}

/// An unplugged drive's mount point is a directory that reads as empty,
/// which is indistinguishable from a library somebody deleted. Marking a
/// whole source missing is the expensive way to be wrong, so an empty
/// reading of a source that holds series is treated as unavailable; a
/// source that genuinely holds nothing is not.
#[test]
fn a_root_that_reads_as_empty_while_it_holds_series_is_unavailable() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    touch(&lib.join("Show A").join("Show A - 01.mkv"));
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    common::wait_job(&c, first_scan(&c));

    fs::remove_dir_all(lib.join("Show A")).unwrap();
    let job = started(&core, Call::Scan { source: None });
    let done = common::wait_job(&c, job);
    assert!(
        matches!(done.body, EventBody::ScanFinished { removed: 0, .. }),
        "{done:?}"
    );
    assert!(
        c.events()
            .iter()
            .any(|e| e.level == Level::Warn && e.message.contains("read as empty")),
        "{:#?}",
        c.events()
    );
    let cards = common::cards(&core, Tab::All, false);
    assert_eq!(cards.len(), 1);
    assert!(!cards[0].missing);
    core.shutdown();
}

/// Asks for a second scope from inside the first scan's `JobStarted`, which
/// is emitted on the calling thread before the body is spawned: by then the
/// job is registered, so the second call is handed the running job's id and
/// nothing of its own. The running pass had already resolved its targets,
/// so without a queue that request is simply lost.
struct RescanFromInsideTheStart {
    core: Weak<Core>,
    source: u64,
    fired: AtomicBool,
}

impl EventListener for RescanFromInsideTheStart {
    fn on_event(&self, event: Event) {
        if !matches!(
            event.body,
            EventBody::JobStarted {
                kind: JobKind::Scan
            }
        ) || self.fired.swap(true, Ordering::SeqCst)
        {
            return;
        }
        let Some(core) = self.core.upgrade() else {
            return;
        };
        let reply = core.call(Call::Scan {
            source: Some(self.source),
        });
        assert!(matches!(reply, Ok(Reply::Started { .. })), "{reply:?}");
    }
}

#[test]
fn a_scope_asked_for_during_a_running_scan_is_not_lost() {
    let (dir, core, c) = common::open_core();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    touch(&a.join("Show A").join("Show A - 01.mkv"));
    touch(&b.join("Show B").join("Show B - 01.mkv"));
    let first = match core
        .call(Call::AddSource {
            path: a.to_string_lossy().into_owned(),
        })
        .unwrap()
    {
        Reply::Source { source } => source.id,
        other => panic!("{other:?}"),
    };
    common::wait_job(&c, first_scan(&c));
    let second = match core
        .call(Call::AddSource {
            path: b.to_string_lossy().into_owned(),
        })
        .unwrap()
    {
        Reply::Source { source } => source.id,
        other => panic!("{other:?}"),
    };
    let second_scan = common::wait_for(
        &c,
        |e| {
            e.job.as_ref().is_some_and(|j| {
                j.kind == JobKind::Scan && j.phase == JobPhase::Started && j.id > 1
            })
        },
        std::time::Duration::from_secs(5),
    )
    .job
    .unwrap()
    .id;
    common::wait_job(&c, second_scan);

    // Only a full walk of a source stamps it, so an empty stamp is proof
    // the second scope never ran.
    clear_scanned_at(&core, second);
    assert_eq!(scanned_at(&core, second), None);

    let _sub = core.subscribe(Arc::new(RescanFromInsideTheStart {
        core: Arc::downgrade(&core),
        source: second,
        fired: AtomicBool::new(false),
    }));
    let job = started(
        &core,
        Call::Scan {
            source: Some(first),
        },
    );
    common::wait_job(&c, job);
    assert!(
        scanned_at(&core, second).is_some(),
        "the scope asked for mid-scan was dropped"
    );
    core.shutdown();
}

/// The id of the newest Scan job the collector saw start other than `not`.
fn scan_after(c: &events::Collector, not: u64) -> u64 {
    common::wait_for(
        c,
        |e| {
            matches!(
                e.body,
                EventBody::JobStarted {
                    kind: JobKind::Scan
                }
            ) && e.job.as_ref().is_some_and(|j| j.id != not)
        },
        std::time::Duration::from_secs(5),
    )
    .job
    .unwrap()
    .id
}

#[test]
fn move_source_keeps_its_series_at_the_new_folder() {
    let (dir, core, c) = common::open_core();
    let old = dir.path().join("old").join("Anime");
    for n in 1..=3 {
        touch(&old.join("Show A").join(format!("Show A - {n:02}.mkv")));
    }
    let source = match core
        .call(Call::AddSource {
            path: old.to_string_lossy().into_owned(),
        })
        .unwrap()
    {
        Reply::Source { source } => source.id,
        other => panic!("{other:?}"),
    };
    let first = first_scan(&c);
    common::wait_job(&c, first);
    let before = common::cards(&core, Tab::All, false);
    let show = before.iter().find(|s| s.title == "Show A").unwrap().id;
    // Watched, so that no scan writes afresh the folder its history was made with (#2238)
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO views (series_id, episode_key, at) VALUES (?1, '1', 12)",
                [show as i64],
            )?;
            Ok(())
        })
        .unwrap();

    // The container moves: the files sit under a new root, the old one is gone.
    let new = dir.path().join("new").join("Anime");
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::rename(&old, &new).unwrap();
    let moved = core
        .call(Call::MoveSource {
            source,
            path: new.to_string_lossy().into_owned(),
        })
        .unwrap();
    match moved {
        Reply::Source { source: s } => {
            assert_eq!((s.id, s.path.as_str()), (source, &*new.to_string_lossy()));
            assert!(s.available);
        }
        other => panic!("{other:?}"),
    }
    let scan = scan_after(&c, first);
    assert!(matches!(
        common::wait_job(&c, scan).body,
        EventBody::ScanFinished {
            added: 0,
            removed: 0,
            ..
        }
    ));
    match core.call(Call::ListSources).unwrap() {
        Reply::Sources { sources } => {
            assert_eq!(sources.len(), 1);
            assert_eq!(sources[0].path, new.to_string_lossy());
            assert_eq!(sources[0].series_count, 1);
        }
        other => panic!("{other:?}"),
    }
    let after = common::cards(&core, Tab::All, false);
    let card = after.iter().find(|s| s.title == "Show A").unwrap();
    assert_eq!(
        (card.id, card.missing, card.episodes_on_disk),
        (show, false, 3)
    );
    let folder: String = core
        .store()
        .read(|c| Ok(c.query_row("SELECT files_folder FROM series", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(Path::new(&folder), new.join("Show A"));

    // A path inside another source is refused, as AddSource refuses it.
    let other = dir.path().join("other");
    fs::create_dir_all(&other).unwrap();
    core.call(Call::AddSource {
        path: other.to_string_lossy().into_owned(),
    })
    .unwrap();
    assert!(matches!(
        core.call(Call::MoveSource {
            source,
            path: other.join("inside").to_string_lossy().into_owned(),
        }),
        Err(CoreError::Invalid { .. })
    ));
}

/// The episodes on disk of the series named `name`, or None when it is not listed.
fn on_disk(core: &Core, name: &str) -> Option<u64> {
    common::cards(core, Tab::All, true)
        .into_iter()
        .find(|c| c.title == name)
        .map(|c| c.episodes_on_disk)
}

/// The phone removes a download's files where no watcher may tell the library (iOS), and
/// rescans the removed torrents' paths after. A `Paths` scan of a deleted file takes its
/// episode off the card, and one of a deleted folder takes its series' episodes, with no
/// watcher running and no restart.
#[test]
fn a_paths_scan_after_files_are_deleted_drops_their_episodes() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    for n in 1..=3 {
        touch(&lib.join("Show A").join(format!("Show A - {n:02}.mkv")));
    }
    for n in 1..=2 {
        touch(&lib.join("Show B").join(format!("Show B - {n:02}.mkv")));
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    let first = first_scan(&c);
    common::wait_job(&c, first);
    assert_eq!(on_disk(&core, "Show A"), Some(3));
    assert_eq!(on_disk(&core, "Show B"), Some(2));

    // What a removed single-file torrent and a removed batch leave behind.
    let file = lib.join("Show A").join("Show A - 03.mkv");
    let folder = lib.join("Show B");
    fs::remove_file(&file).unwrap();
    fs::remove_dir_all(&folder).unwrap();
    // Nothing tells the library yet: no watcher runs in this core.
    assert_eq!(on_disk(&core, "Show A"), Some(3));

    let job = library::scan::start(
        core.library(),
        library::scan::ScanScope::Paths(vec![
            file.to_string_lossy().into_owned(),
            folder.to_string_lossy().into_owned(),
        ]),
    );
    assert_ne!(job, first);
    common::wait_job(&c, job);
    assert_eq!(on_disk(&core, "Show A"), Some(2));
    assert_eq!(on_disk(&core, "Show B").unwrap_or(0), 0);
    core.shutdown();
}

/// A subtitle often lands beside a film long after the film did. The watcher takes it in
/// by itself, and takes it off again when it is deleted.
#[test]
fn a_subtitle_put_beside_a_film_later_is_taken_in_by_the_watcher() {
    let (dir, core, c) = common::open_core();
    let film = dir.path().join("lib").join("Movies").join("Akira");
    touch(&film.join("Akira.1988.mkv"));
    core.start().unwrap();
    core.call(Call::AddSource {
        path: dir.path().join("lib").to_string_lossy().into_owned(),
    })
    .unwrap();
    // The scan that finds the film installs the watch, so nothing before its end counts as
    // later. It is the launch's own only when that one still ran as the source came in.
    common::wait_for(
        &c,
        |e| matches!(e.body, EventBody::ScanFinished { added, .. } if added > 0),
        std::time::Duration::from_secs(10),
    );
    let sidecars = || -> String {
        core.store()
            .read(|c| Ok(c.query_row("SELECT sidecars FROM files", [], |r| r.get(0))?))
            .unwrap()
    };
    assert_eq!(sidecars(), "[]");

    let changes = |n: usize| {
        let arrived = c.wait_for(
            |events| {
                let changed = |e: &&Event| {
                    matches!(e.body, EventBody::ScanFinished { changed, .. } if changed > 0)
                };
                events.iter().filter(changed).count() >= n
            },
            std::time::Duration::from_secs(10),
        );
        assert!(arrived, "no scan saw the change: {:#?}", c.events());
    };
    let subtitle = film.join("Akira.1988.da.srt");
    touch(&subtitle);
    changes(1);
    assert!(sidecars().contains("Akira.1988.da.srt"), "{}", sidecars());

    fs::remove_file(&subtitle).unwrap();
    changes(2);
    assert_eq!(sidecars(), "[]");
    core.shutdown();
}

/// Each series that has files: its path below `lib`, its name, whether it is matched, its
/// views, and its files.
fn library_of(core: &Core, lib: &Path) -> Vec<String> {
    let slashes = |path: &str| path.replace('\\', "/");
    let root = slashes(&format!("{}/", lib.to_string_lossy()));
    core.store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT s.path || ' | ' || s.folder_name || ' | ' || s.confirmed
                     || ' | ' || (SELECT count(*) FROM views v WHERE v.series_id = s.id)
                     || ' | ' || group_concat(f.path, ', ' ORDER BY f.path)
                 FROM series s JOIN files f ON f.series_id = s.id GROUP BY s.id ORDER BY s.path",
            )?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .map(|rows: Vec<String>| {
            let below = rows.iter().map(|r| slashes(r).replace(&root, ""));
            below.collect()
        })
        .unwrap()
}

/// A path in the library as the walk writes it, which has no `/` on Windows.
fn at(lib: &Path, path: &str) -> PathBuf {
    lib.join(path).components().collect()
}

/// A library with these videos, scanned.
fn core_with(videos: &[&str]) -> (common::Dir, Arc<Core>, Arc<events::Collector>) {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    for video in videos {
        touch(&at(&lib, video));
    }
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    let first = first_scan(&c);
    common::wait_job(&c, first);
    (dir, core, c)
}

/// A second season folder makes a show two series, and a second show folder gives the one
/// beside it another name. A scan of the new folder alone leaves the library as a full scan
/// does, with every file on disk in a series (#2143).
#[test]
fn a_folder_added_beside_a_show_is_the_same_by_a_paths_scan_as_by_a_full_one() {
    let cases: [(&[&str], &str, &str, usize); 4] = [
        (
            &["Rain City/Season 1/01.mkv", "Rain City/Season 1/02.mkv"],
            "Rain City/Season 2",
            "Rain City - S02E01.mkv",
            2,
        ),
        (
            &["Shows/Rain City/01.mkv", "Shows/Rain City/02.mkv"],
            "Shows/Harbor",
            "Harbor - 01.mkv",
            2,
        ),
        (
            &["Shows/Rain City/Season 1/01.mkv", "Other/01.mkv"],
            "Shows/Harbor/Season 1",
            "Harbor - 01.mkv",
            3,
        ),
        // Too deep to be read as a show until another season is beside it
        (
            &[
                "Shows/Harbor/01.mkv",
                "Shows/Tide/01.mkv",
                "Shows/Rain City/Season 1/Disc 1/01.mkv",
            ],
            "Shows/Rain City/Season 2",
            "01.mkv",
            4,
        ),
    ];
    for (before, folder, file, series) in cases {
        let after = [false, true].map(|full| {
            let (dir, core, c) = core_with(before);
            let lib = dir.path().join("lib");
            let new = at(&lib, folder);
            touch(&new.join(file));
            let scope = if full {
                library::scan::ScanScope::All
            } else {
                library::scan::ScanScope::Paths(vec![new.to_string_lossy().into_owned()])
            };
            common::wait_job(&c, library::scan::start(core.library(), scope));
            let after = library_of(&core, &lib);
            core.shutdown();
            after
        });
        assert_eq!(after[0], after[1]);
        assert_eq!(after[0].len(), series, "{after:?}");
        let files = after[0].iter().map(|s| s.matches(".mkv").count());
        assert_eq!(files.sum::<usize>(), before.len() + 1, "{after:?}");
    }
}

/// Once season 2 is deleted the show is one series again, and season 1's row goes on as it,
/// whether the scan was of the deleted season's series or of its folder (#2143).
#[test]
fn deleting_the_second_season_keeps_the_first_ones_match_and_history() {
    for by_series in [false, true] {
        let (dir, core, c) = core_with(&[
            "Rain City/Season 1/01.mkv",
            "Rain City/Season 1/02.mkv",
            "Rain City/Season 2/01.mkv",
        ]);
        let lib = dir.path().join("lib");
        let [first, second] = [1, 2].map(|n| {
            let path = at(&lib, &format!("Rain City/Season {n}"));
            let path = path.to_string_lossy().into_owned();
            core.store()
                .read(|c| {
                    Ok(
                        c.query_row("SELECT id FROM series WHERE path = ?1", [path], |r| {
                            r.get::<_, i64>(0)
                        })? as u64,
                    )
                })
                .unwrap()
        });
        watched(&core, first);
        core.store()
            .write(move |c| {
                Ok(c.execute(
                    "UPDATE series SET provider = 'anilist', confirmed = 1 WHERE id = ?1",
                    [first as i64],
                )?)
            })
            .unwrap();

        let gone = at(&lib, "Rain City/Season 2");
        fs::remove_file(gone.join("01.mkv")).unwrap();
        let scope = if by_series {
            library::scan::ScanScope::Series(second)
        } else {
            library::scan::ScanScope::Paths(vec![gone.to_string_lossy().into_owned()])
        };
        common::wait_job(&c, library::scan::start(core.library(), scope));
        assert_eq!(
            library_of(&core, &lib),
            [
                "Rain City | Rain City | 1 | 1 | Rain City/Season 1/01.mkv, Rain City/Season 1/02.mkv"
            ]
        );
        let ids: Vec<u64> = common::cards(&core, Tab::All, true)
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, [first]);
        core.shutdown();
    }
}

/// A file with a size of its own, as a video has.
fn video(p: &Path, size: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![0; size]).unwrap();
}

/// What a person gave or made with each series, and where it is now.
fn held(core: &Core) -> Vec<String> {
    core.store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT s.id || ' ' || s.folder_name || ' ' || s.anilist_id || ' ' || s.track_choice
                     || ' ' || s.episodes_set || ' ' || (s.missing_since IS NULL)
                     || ' ' || (SELECT count(*) FROM resume_points r JOIN files f
                                  ON f.series_id = r.series_id AND f.episode_key = r.episode_key
                                 WHERE r.series_id = s.id)
                     || ' ' || (SELECT count(*) FROM file_fixes x JOIN files f ON f.path = x.path
                                 WHERE f.series_id = s.id)
                 FROM series s ORDER BY s.kind DESC",
            )?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap()
}

/// A show's folder and a film's file under new names stay the show and the film they were
/// (#2146), on a tracker list or not, by a full scan and by the watcher's scan of the paths
/// it was told of: the folder's new name, and the folder a film is in.
#[test]
fn a_renamed_show_and_film_keep_their_match_and_history() {
    for listed in [false, true] {
        for by_watcher in [false, true] {
            let (dir, core, c) = common::open_core();
            let lib = dir.path().join("lib");
            let old = lib.join("Rain City [BD 1080p]");
            let film = lib.join("Movies").join("Harbor.2001.1080p.mkv");
            for n in 1..=3 {
                video(&old.join(format!("Rain City - {n:02}.mkv")), 100 + n);
            }
            video(&film, 200);
            core.call(Call::AddSource {
                path: lib.to_string_lossy().into_owned(),
            })
            .unwrap();
            let first = first_scan(&c);
            common::wait_job(&c, first);
            core.store()
                .write(move |c| {
                    c.execute_batch(
                        "INSERT INTO anilist_media (id, fetched_at) VALUES (11, 1), (12, 1);
                         UPDATE series SET provider = 'anilist', confirmed = 1, track_choice = '{}',
                             episodes_set = 12, anilist_id = CASE kind WHEN 'show' THEN 11 ELSE 12 END;
                         INSERT INTO resume_points (series_id, episode_key, position, duration, at)
                             SELECT series_id, episode_key, 5, 9, 1 FROM files
                              WHERE path LIKE '%02.mkv' OR path LIKE '%Harbor%';
                         INSERT INTO file_fixes (path, reading, was, fixed_at)
                             SELECT path, '{\"type\":\"none\"}', '{}', 1 FROM files
                              WHERE path LIKE '%03.mkv' OR path LIKE '%Harbor%';",
                    )?;
                    if listed {
                        c.execute_batch(
                            "INSERT INTO tracker_entries (profile_id, tracker, media_id, status, progress, fetched_at)
                             VALUES (1, 'anilist', 11, 'CURRENT', 1, 1), (1, 'anilist', 12, 'CURRENT', 0, 1)",
                        )?;
                    }
                    Ok(())
                })
                .unwrap();
            let before = held(&core);

            let new = lib.join("Rain City");
            fs::rename(&old, &new).unwrap();
            fs::rename(&film, film.with_file_name("Harbor.mkv")).unwrap();
            let scope = if by_watcher {
                library::scan::ScanScope::Paths(vec![
                    new.to_string_lossy().into_owned(),
                    lib.join("Movies").to_string_lossy().into_owned(),
                ])
            } else {
                library::scan::ScanScope::All
            };
            let done = common::wait_job(&c, library::scan::start(core.library(), scope));
            assert!(
                matches!(
                    done.body,
                    EventBody::ScanFinished {
                        added: 0,
                        changed: 2,
                        removed: 0,
                        ..
                    }
                ),
                "{done:?}"
            );
            let after = held(&core);
            assert_eq!(before[0].replace(" [BD 1080p]", ""), after[0]);
            assert!(after[0].ends_with(" Rain City 11 {} 12 1 1 1"), "{after:?}");
            assert_eq!(before[1], after[1]);
            assert!(after[1].ends_with(" Harbor 12 {} 12 1 1 1"), "{after:?}");
            assert_eq!(after.len(), 2);
            core.shutdown();
        }
    }
}
