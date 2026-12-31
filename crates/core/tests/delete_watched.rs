//! What the disk holds, watched against not (#266), and Delete watched: every watched
//! episode, or every show confirmed done with. A show whose end is only guessed, or that
//! is still airing, is never taken as finished.

mod common;
mod fixtures;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anibeam_core::*;

/// Sends the trash to the test's own data home. The variable is the whole process's, so
/// the tests that trash files hold this and run one at a time.
fn own_trash(dir: &Path) -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    unsafe { std::env::set_var("XDG_DATA_HOME", dir.join("share")) };
    turn
}

fn cards(core: &Core) -> Vec<SeriesCard> {
    let mut out = Vec::new();
    for tab in [Tab::All, Tab::Watched, Tab::Hidden] {
        out.extend(common::cards(core, tab, true));
    }
    out
}

fn card(core: &Core, id: u64) -> SeriesCard {
    cards(core)
        .into_iter()
        .find(|c| c.id == id)
        .expect("the series is listed")
}

/// A show folder under `lib` with episodes 1 to `files` on disk, `bytes` each, matched to
/// AniList `anilist` with `status` and `total`, and tracker progress `progress`.
#[allow(clippy::too_many_arguments)]
fn show(
    core: &Core,
    src: u64,
    lib: &Path,
    name: &str,
    anilist: u64,
    status: &str,
    total: Option<u32>,
    files: u32,
    progress: Option<u32>,
) -> u64 {
    let dir = lib.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let id = fixtures::insert_series(core, src, SeriesKind::Show, &dir.to_string_lossy(), name);
    fixtures::media(anilist, name)
        .episodes(total)
        .status(status)
        .insert(core);
    fixtures::match_series(core, id, Some(anilist), None);
    for n in 1..=files {
        let p = dir.join(format!("{name} - {n:02}.mkv"));
        std::fs::write(&p, vec![0u8; 100]).unwrap();
        let f = fixtures::insert_episode_file(core, id, &p.to_string_lossy(), n as f64, 0);
        set_size(core, f, 100);
    }
    if let Some(w) = progress {
        fixtures::insert_tracker_entry(core, "anilist", anilist, w, "current", None);
    }
    id
}

fn set_size(core: &Core, file: u64, size: i64) {
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE files SET size = ?2 WHERE id = ?1",
                rusqlite::params![file as i64, size],
            )?;
            Ok(())
        })
        .unwrap()
}

#[test]
fn usage_counts_watched_files_and_only_a_confirmed_end_is_finished() {
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());

    // Every episode tracked as watched, and the provider says it finished
    let done = show(&core, src, &lib, "Done", 1, "FINISHED", Some(3), 3, Some(3));
    // One tracked, one played to the end here, one not watched
    let part = show(&core, src, &lib, "Part", 2, "FINISHED", Some(3), 3, Some(1));
    fixtures::insert_completed(&core, part, "2", 0);
    // Watched as far as it goes, but still airing
    let airing = show(&core, src, &lib, "Airing", 3, "RELEASING", None, 2, Some(2));
    // Finished, but no published count: its end is a guess
    let guess = show(&core, src, &lib, "Guess", 4, "FINISHED", None, 2, Some(2));

    let c = card(&core, done);
    assert_eq!(
        (c.bytes_on_disk, c.watched_bytes, c.watched_on_disk),
        (300, 300, 3)
    );
    assert!(c.finished_watched);

    let c = card(&core, part);
    assert_eq!(
        (c.bytes_on_disk, c.watched_bytes, c.watched_on_disk),
        (300, 200, 2)
    );
    assert!(!c.finished_watched);

    let c = card(&core, airing);
    assert_eq!(c.watched_bytes, 200);
    assert!(!c.finished_watched, "a show still airing is not finished");

    let c = card(&core, guess);
    assert_eq!(c.watched_bytes, 200);
    assert!(
        !c.finished_watched,
        "a show with no published count is not finished"
    );
}

/// `show`, with every file of season 1 or 2 as `(season, number)` says. Returns the files'
/// ids and paths in the same order.
#[allow(clippy::too_many_arguments)]
fn seasons(
    core: &Core,
    src: u64,
    lib: &Path,
    name: &str,
    anilist: u64,
    total: u32,
    progress: Option<u32>,
    files: &[(u32, u32)],
) -> (u64, Vec<u64>, Vec<PathBuf>) {
    let id = show(
        core,
        src,
        lib,
        name,
        anilist,
        "FINISHED",
        Some(total),
        0,
        progress,
    );
    let (mut ids, mut paths) = (Vec::new(), Vec::new());
    for &(season, n) in files {
        let p = lib
            .join(name)
            .join(format!("{name} S{season:02}E{n:02}.mkv"));
        std::fs::write(&p, vec![0u8; 100]).unwrap();
        let at = p.to_string_lossy();
        let f = fixtures::insert_file(core, id, &at, f64::from(n), Some(season), "episode", 0);
        set_size(core, f, 100);
        ids.push(f);
        paths.push(p);
    }
    (id, ids, paths)
}

fn entry_format(core: &Core, anilist: u64, format: &'static str) {
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE anilist_media SET format = ?2 WHERE id = ?1",
                rusqlite::params![anilist as i64, format],
            )?;
            Ok(())
        })
        .unwrap()
}

/// The files the series page ticks, which are the ones its Delete watched sends.
fn ticked(core: &Core, series: u64) -> Vec<u64> {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => {
            let watched = detail.episodes.iter().filter(|e| e.watched);
            watched.map(|e| e.file).collect()
        }
        other => panic!("{other:?}"),
    }
}

/// The files a host's read says are watched.
fn on_the_wire(core: &Core, series: u64) -> Vec<u64> {
    let images = core.services().paths.images_dir();
    let now = std::time::SystemTime::now();
    let all = core
        .store()
        .read(|c| {
            let snap = anibeam_core::library::snapshot::Snapshot::load(c, &images, now, None)?;
            Ok(snap.host_series())
        })
        .unwrap();
    let s = all.iter().find(|s| s.series.id == series).unwrap();
    let watched = s.series.episodes.iter().filter(|e| e.watched);
    watched.filter_map(|e| e.file).collect()
}

/// A tracker's progress counts the first season on disk, from episode 1. The page and the
/// host's read agree on it, and an episode finished here counts in any season (#2155). The
/// disk counts are what a delete across the library takes, which in a folder with two seasons
/// is only what was finished here.
#[test]
fn progress_covers_the_first_season_on_disk_only() {
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let two = [(1, 0), (1, 1), (1, 2), (2, 1), (2, 2)];
    let (id, files, _) = seasons(&core, src, &lib, "Two", 5, 2, Some(2), &two);
    assert_eq!(ticked(&core, id), files[1..3]);
    assert_eq!(on_the_wire(&core, id), files[1..3]);
    let c = card(&core, id);
    assert_eq!((c.watched_bytes, c.watched_on_disk), (0, 0));

    fixtures::insert_completed(&core, id, "S02E02", 0);
    let seen = [files[1], files[2], files[4]];
    assert_eq!(ticked(&core, id), seen);
    assert_eq!(on_the_wire(&core, id), seen);
    assert_eq!(card(&core, id).watched_on_disk, 1);

    // One of specials alone to the special's
    let (id, files, _) = seasons(&core, src, &lib, "Special", 7, 1, Some(1), &[(0, 1)]);
    entry_format(&core, 7, "SPECIAL");
    assert_eq!(ticked(&core, id), files);
    assert_eq!(on_the_wire(&core, id), files);
    assert!(card(&core, id).finished_watched);
    assert_eq!(card(&core, id).watched_on_disk, 1);

    // A folder of season 2 alone is matched to season 2's own entry
    let (id, files, _) = seasons(&core, src, &lib, "Later", 6, 2, Some(1), &[(2, 1), (2, 2)]);
    assert_eq!(ticked(&core, id), files[..1]);
    assert_eq!(on_the_wire(&core, id), files[..1]);
}

/// One record over two seasons whose numbers run on: the progress covers both, and the show is
/// done with once all of it was finished here.
#[test]
fn progress_runs_on_into_a_season_numbered_on_from_the_first() {
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let on = [(1, 1), (1, 2), (2, 3), (2, 4)];
    let (id, files, _) = seasons(&core, src, &lib, "On", 5, 4, Some(3), &on);
    assert_eq!(ticked(&core, id), files[..3]);
    assert_eq!(on_the_wire(&core, id), files[..3]);
    for key in ["1", "2", "S02E03"] {
        fixtures::insert_completed(&core, id, key, 0);
    }
    assert!(!card(&core, id).finished_watched);
    fixtures::insert_completed(&core, id, "S02E04", 0);
    assert!(card(&core, id).finished_watched);
    // A recap numbered past the count is no episode left to watch
    let recap = lib.join("On").join("On S02E05.mkv");
    let recap = recap.to_string_lossy();
    fixtures::insert_file(&core, id, &recap, 5.0, Some(2), "episode", 0);
    assert!(card(&core, id).finished_watched);

    // A record of the first season alone, with the one numbered on from it unwatched
    let (id, ..) = seasons(&core, src, &lib, "Half", 6, 2, None, &on);
    fixtures::insert_completed(&core, id, "1", 0);
    fixtures::insert_completed(&core, id, "2", 0);
    assert!(!card(&core, id).finished_watched);
}

/// A show's own Delete watched sends what its page ticks (#2155).
#[test]
fn a_shows_delete_watched_leaves_the_season_nobody_has_watched() {
    let (dir, core, _c) = common::open_core();
    let _turn = own_trash(dir.path());
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let two = [(1, 1), (1, 2), (2, 1), (2, 2)];
    let (series, _, paths) = seasons(&core, src, &lib, "Two", 5, 2, Some(2), &two);
    core.call(Call::DeleteEpisodes {
        series,
        files: ticked(&core, series),
        stop_following: false,
        stop_downloading: Vec::new(),
    })
    .unwrap();
    let left: Vec<_> = paths.iter().map(|p| p.exists()).collect();
    assert_eq!(left, [false, false, true, true]);
    core.shutdown();
}

/// Delete watched across the library leaves the season nobody has watched, however often it
/// runs, and Delete finished shows leaves a show with one alone (#2155, #2136). A folder with
/// two seasons may be matched to either, so the tracker's word is not enough to delete one.
#[test]
fn library_deletes_leave_the_season_nobody_has_watched() {
    let (dir, core, _c) = common::open_core();
    let _turn = own_trash(dir.path());
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let two = [(1, 1), (1, 2), (2, 1), (2, 2)];
    let on_disk = |paths: &[PathBuf]| paths.iter().map(|p| p.exists()).collect::<Vec<_>>();

    // One season watched on the tracker, and in another show season 2 alone, finished here
    let (first, _, first_paths) = seasons(&core, src, &lib, "First", 5, 2, Some(2), &two);
    let (second, _, second_paths) = seasons(&core, src, &lib, "Second", 6, 2, None, &two);
    fixtures::insert_completed(&core, second, "S02E01", 0);
    fixtures::insert_completed(&core, second, "S02E02", 0);
    // Season 1 finished here
    let (here, _, here_paths) = seasons(&core, src, &lib, "Here", 7, 2, None, &two);
    fixtures::insert_completed(&core, here, "1", 0);
    fixtures::insert_completed(&core, here, "2", 0);
    for id in [first, second, here] {
        assert!(!card(&core, id).finished_watched);
    }
    let delete = |finished_shows| match core.call(Call::DeleteWatched { finished_shows }) {
        Ok(Reply::Deleted {
            series, episodes, ..
        }) => (series, episodes),
        other => panic!("{other:?}"),
    };
    assert_eq!(delete(true), (0, 0));
    for paths in [&first_paths, &second_paths, &here_paths] {
        assert_eq!(on_disk(paths), [true; 4]);
    }

    assert_eq!(delete(false), (2, 4));
    assert_eq!(delete(false), (0, 0));
    assert_eq!(on_disk(&first_paths), [true; 4]);
    assert_eq!(on_disk(&second_paths), [true, true, false, false]);
    assert_eq!(on_disk(&here_paths), [false, false, true, true]);
    core.shutdown();
}

/// With only a show's specials left on disk, the count on its entry is of episodes that are
/// gone, so nothing says they were watched and no delete takes them (#2155).
#[test]
fn no_delete_takes_the_specials_a_shows_count_does_not_reach() {
    let (dir, core, _c) = common::open_core();
    let _turn = own_trash(dir.path());
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let left = [(0, 1), (0, 2), (0, 3)];
    // Nor beside an entry of one, whose page ticks them for the person to look at
    let (web, _, web_paths) = seasons(&core, src, &lib, "Web", 6, 12, Some(12), &left);
    entry_format(&core, 6, "ONA");
    assert_eq!(card(&core, web).watched_on_disk, 0);
    let (id, files, paths) = seasons(&core, src, &lib, "Left", 5, 12, Some(12), &left);
    fixtures::insert_completed(&core, id, "S00E02", 0);
    assert_eq!(ticked(&core, id), files[1..2]);
    assert_eq!(on_the_wire(&core, id), files[1..2]);
    assert_eq!(card(&core, id).watched_on_disk, 1);
    for finished_shows in [false, true] {
        core.call(Call::DeleteWatched { finished_shows }).unwrap();
        let there: Vec<_> = paths.iter().map(|p| p.exists()).collect();
        assert_eq!(there, [true, false, true]);
        assert!(web_paths.iter().all(|p| p.exists()));
    }
    core.shutdown();
}

/// With both seasons finished here the show is done with. One the tracker alone says was
/// watched is not enough.
#[test]
fn a_show_with_every_season_watched_is_finished() {
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let two = [(1, 1), (1, 2), (2, 1), (2, 2)];
    let (id, ..) = seasons(&core, src, &lib, "Two", 5, 2, Some(2), &two);
    for key in ["S02E01", "S02E02", "1"] {
        fixtures::insert_completed(&core, id, key, 0);
        assert!(!card(&core, id).finished_watched);
    }
    fixtures::insert_completed(&core, id, "2", 0);
    assert!(card(&core, id).finished_watched);
}

#[test]
fn delete_watched_takes_watched_episodes_or_finished_shows_only() {
    let (dir, core, _c) = common::open_core();
    let _turn = own_trash(dir.path());
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let done = show(&core, src, &lib, "Done", 1, "FINISHED", Some(2), 2, Some(2));
    let part = show(&core, src, &lib, "Part", 2, "FINISHED", Some(3), 3, Some(1));
    let ep = |name: &str, n: u32| lib.join(name).join(format!("{name} - {n:02}.mkv"));

    match core
        .call(Call::DeleteWatched {
            finished_shows: true,
        })
        .unwrap()
    {
        Reply::Deleted {
            series,
            episodes,
            bytes,
        } => assert_eq!((series, episodes, bytes), (1, 2, 200)),
        other => panic!("{other:?}"),
    }
    assert!(!ep("Done", 1).exists() && !ep("Done", 2).exists());
    assert!(ep("Part", 1).exists(), "a show not finished stays whole");

    match core
        .call(Call::DeleteWatched {
            finished_shows: false,
        })
        .unwrap()
    {
        Reply::Deleted { episodes, .. } => assert_eq!(episodes, 1),
        other => panic!("{other:?}"),
    }
    assert!(!ep("Part", 1).exists());
    assert!(
        ep("Part", 2).exists() && ep("Part", 3).exists(),
        "unwatched episodes stay"
    );
    let _ = (done, part);
    core.shutdown();
}

/// Two seasons number their episodes from 1 again, so a delete counts by season and number;
/// two releases of one episode are still one (#1242).
#[test]
fn deletes_count_episodes_across_seasons() {
    let (dir, core, c) = common::open_core();
    let _turn = own_trash(dir.path());
    let lib = dir.path().join("lib");
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    // S01E01 in two releases, and S02E01
    let two_seasons = |name: &str| -> (u64, Vec<u64>, Vec<std::path::PathBuf>) {
        let dir = lib.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let id =
            fixtures::insert_series(&core, src, SeriesKind::Show, &dir.to_string_lossy(), name);
        let (mut files, mut paths) = (Vec::new(), Vec::new());
        for (file, season) in [
            ("S01E01 (720p)", 1),
            ("S01E01 (1080p)", 1),
            ("S02E01 (1080p)", 2),
        ] {
            let p = dir.join(format!("{name} {file}.mkv"));
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            files.push(fixtures::insert_file(
                &core,
                id,
                &p.to_string_lossy(),
                1.0,
                Some(season),
                "episode",
                0,
            ));
            paths.push(p);
        }
        (id, files, paths)
    };

    let (series, files, paths) = two_seasons("Picked");
    core.call(Call::DeleteEpisodes {
        series,
        files,
        stop_following: false,
        stop_downloading: Vec::new(),
    })
    .unwrap();
    assert!(paths.iter().all(|p| !p.exists()));
    let line = common::wait_for(
        &c,
        |e| e.message.contains("of Picked"),
        std::time::Duration::from_secs(5),
    )
    .message;
    assert!(line.starts_with("2 episodes of Picked"), "{line}");

    let (series, _, paths) = two_seasons("Watched");
    fixtures::insert_completed(&core, series, "1", 0);
    fixtures::insert_completed(&core, series, "S02E01", 0);
    match core
        .call(Call::DeleteWatched {
            finished_shows: false,
        })
        .unwrap()
    {
        Reply::Deleted {
            series, episodes, ..
        } => assert_eq!((series, episodes), (1, 2)),
        other => panic!("{other:?}"),
    }
    assert!(paths.iter().all(|p| !p.exists()));
    core.shutdown();
}
