//! An episode with no still gets a frame from its own file (#1469): the
//! episode a Continue card shows is framed off the read that finds it bare,
//! the series is announced again, and the next read hands the frame out.

mod common;
mod fixtures;
use anibeam_core::*;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// A short colourful clip at `path`, or false without ffmpeg.
fn clip(path: &std::path::Path) -> bool {
    Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args(["-f", "lavfi", "-i", "testsrc2=s=320x180:r=25:d=10"])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success())
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_next_episode_with_no_still_gets_a_frame_from_its_own_file() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    let show = lib.join("Show");
    std::fs::create_dir_all(&show).unwrap();
    let next = show.join("02.mkv");
    if !clip(&next) {
        eprintln!("skipped: no ffmpeg");
        return;
    }
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let series = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        &show.to_string_lossy(),
        "Show",
    );
    fixtures::insert_episode_file(
        &core,
        series,
        &show.join("01.mkv").to_string_lossy(),
        1.0,
        now,
    );
    let file = fixtures::insert_episode_file(&core, series, &next.to_string_lossy(), 2.0, now);
    fixtures::insert_completed(&core, series, "1", now - 10);
    fixtures::insert_view(&core, series, "1", now - 10);

    let first = detail(&core, series);
    assert_eq!(first.next_up, Some(file));
    assert!(first.episodes.iter().all(|e| e.frame.is_none()));

    common::wait_for(
        &c,
        |e| matches!(&e.body, EventBody::SeriesChanged { series: cards } if cards.iter().any(|s| s.id == series)),
        Duration::from_secs(60),
    );
    let again = detail(&core, series);
    let ep = again.episodes.iter().find(|e| e.file == file).unwrap();
    let frame = ep.frame.as_deref().expect("a frame");
    assert!(frame.ends_with(".jpg"), "{frame}");
    assert_eq!(&std::fs::read(frame).unwrap()[..2], &[0xff, 0xd8]);
    // Only the episode Continue shows is framed
    assert!(again.episodes.iter().filter(|e| e.frame.is_some()).count() == 1);
}

/// The decision itself, off a real read: Continue, and so the frame, takes
/// only a series Home's `startedOf` would put there. The detail's next up is
/// pinned to its one file, so the started test is all that decides.
#[test]
fn only_a_series_home_puts_in_continue_takes_a_frame() {
    use anibeam_core::library::frames::continue_episode;
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let show = lib.join("Show");
    std::fs::create_dir_all(&show).unwrap();
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let series = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        &show.to_string_lossy(),
        "Show",
    );
    let file = fixtures::insert_episode_file(
        &core,
        series,
        &show.join("01.mkv").to_string_lossy(),
        1.0,
        now,
    );
    let mut d = detail(&core, series);
    d.next_up = Some(file);
    let at = |status: Option<ListStatus>, viewed: bool, watched: Option<u32>, rewatching: bool| {
        let mut d = d.clone();
        d.card.list_status = status;
        d.card.last_viewed_at = viewed.then(SystemTime::now);
        d.card.watched = watched;
        d.card.rewatching = rewatching;
        continue_episode(&d)
    };
    let with = |status: Option<ListStatus>, viewed: bool, watched: Option<u32>| {
        at(status, viewed, watched, false)
    };

    // Never started: no view here, nothing seen on the tracker
    assert_eq!(with(None, false, None), None);
    assert_eq!(with(Some(ListStatus::Watching), false, Some(0)), None);
    // Played here
    assert_eq!(with(None, true, None), Some(0));
    assert_eq!(with(Some(ListStatus::Planning), true, None), Some(0));
    // Seen on the tracker counts only while watching or rewatching there
    assert_eq!(with(Some(ListStatus::Watching), false, Some(3)), Some(0));
    assert_eq!(with(Some(ListStatus::Repeating), false, Some(3)), Some(0));
    assert_eq!(with(Some(ListStatus::Planning), false, Some(3)), None);
    assert_eq!(with(None, false, Some(3)), None);
    // Dropped and paused never, even played here
    for status in [ListStatus::Dropped, ListStatus::Paused] {
        assert_eq!(with(Some(status), true, Some(3)), None, "{status:?}");
    }
    // Completed only while the core calls it a rewatch (#1677)
    assert_eq!(with(Some(ListStatus::Completed), true, Some(3)), None);
    assert_eq!(
        at(Some(ListStatus::Completed), true, Some(3), true),
        Some(0)
    );
}

/// A Completed series played again (#1677): the card says rewatching, next
/// up follows what the rewatch finished rather than the first watch, the
/// resume point the rewatch left counts though the episode was watched, and
/// one left from before does not. A list write, a step back to an earlier
/// episode or an extra played in the middle changes nothing; finishing the
/// last episode ends it, with two releases of it and a recap after it.
#[test]
fn a_rewatch_goes_on_from_its_own_history() {
    use anibeam_core::library::frames::continue_episode;
    let (dir, core, _c) = common::open_core();
    let lib = dir.path().join("lib");
    let show = lib.join("Show");
    std::fs::create_dir_all(&show).unwrap();
    let now = anibeam_core::time::now_secs();
    let day = 86_400;
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let series = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        &show.to_string_lossy(),
        "Show",
    );
    let files: Vec<u64> = (1..=6)
        .map(|n| {
            fixtures::insert_episode_file(
                &core,
                series,
                &show.join(format!("{n:02}.mkv")).to_string_lossy(),
                f64::from(n),
                now,
            )
        })
        .collect();
    // A second release of the last episode, a recap after it and an opening
    fixtures::insert_episode_file(
        &core,
        series,
        &show.join("06 v2.mkv").to_string_lossy(),
        6.0,
        now,
    );
    fixtures::insert_episode_file(
        &core,
        series,
        &show.join("06.5.mkv").to_string_lossy(),
        6.5,
        now,
    );
    fixtures::insert_file(
        &core,
        series,
        &show.join("NCOP.mkv").to_string_lossy(),
        0.0,
        None,
        "extra",
        now,
    );
    let file_ep = |d: &SeriesDetail, at: usize| {
        let e = &d.episodes[at];
        (e.file, e.stopped_short)
    };
    // Filed away on this device's list; `at` is when the entry was last written
    let filed_at = |at: i64| {
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT OR REPLACE INTO local_entries (series_id, status, score, updated_at)
                     VALUES (?1, 'completed', NULL, ?2)",
                    rusqlite::params![series as i64, at],
                )?;
                Ok(())
            })
            .unwrap()
    };
    let resume = |key: &'static str, at: i64| {
        core.store()
            .write(move |c| {
                c.execute(
                    "INSERT OR REPLACE INTO resume_points (series_id, episode_key, position, duration, at)
                     VALUES (?1, ?2, 300.0, 1400.0, ?3)",
                    rusqlite::params![series as i64, key, at],
                )?;
                Ok(())
            })
            .unwrap()
    };
    // The first watch: one to six, finished here a month ago, then filed
    for n in 1..=6 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - 30 * day + n);
    }
    filed_at(now - 30 * day + 10);
    // Episode five was opened again later and left part played
    resume("5", now - 25 * day);
    // The rewatch: one and two finished again, three stopped short today
    fixtures::insert_completed(&core, series, "1", now - 2 * day);
    fixtures::insert_completed(&core, series, "2", now - day);
    fixtures::insert_view(&core, series, "3", now - 120);
    resume("3", now - 60);

    let d = detail(&core, series);
    assert!(d.card.rewatching);
    assert_eq!(d.next_up, Some(files[2]));
    assert_eq!(file_ep(&d, 2), (files[2], true));
    assert_eq!(file_ep(&d, 4), (files[4], false));
    assert_eq!(continue_episode(&d), Some(2));

    // A score edit writes the list entry; the rewatch goes on all the same
    filed_at(now - 30);
    let d = detail(&core, series);
    assert!(d.card.rewatching);
    assert_eq!(continue_episode(&d), Some(2));

    // Two opened again for a moment: the rewatch still goes on from three
    fixtures::insert_view(&core, series, "2", now - 40);
    resume("2", now - 30);
    let d = detail(&core, series);
    assert!(d.card.rewatching);
    assert_eq!(d.next_up, Some(files[2]));
    assert_eq!(file_ep(&d, 2), (files[2], true));
    assert_eq!(continue_episode(&d), Some(2));

    // The opening played on its own: still the same rewatch
    fixtures::insert_view(&core, series, "NCOP.mkv", now - 25);
    let d = detail(&core, series);
    assert!(d.card.rewatching);
    assert_eq!(continue_episode(&d), Some(2));

    // Three to six finished again: the rewatch is over, whatever release of
    // six it was and whatever recap sorts after it
    for n in 3..=6 {
        fixtures::insert_completed(&core, series, &n.to_string(), now - 10 + n);
    }
    fixtures::insert_view(&core, series, "6", now - 20);
    let d = detail(&core, series);
    assert!(!d.card.rewatching);
    assert_eq!(continue_episode(&d), None);
}

/// An episode whose still is known but not fetched yet waits for the still:
/// the read says a still is coming for its file, and only for that one.
#[test]
fn an_episode_with_a_still_on_the_way_is_not_framed() {
    use anibeam_core::library::snapshot::Snapshot;
    let (dir, core, _c) = common::open_core();
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    let cached = fixtures::insert_episode_file(&core, series, "/lib/Show/01.mkv", 1.0, 1);
    let coming = fixtures::insert_episode_file(&core, series, "/lib/Show/02.mkv", 2.0, 1);
    let bare = fixtures::insert_episode_file(&core, series, "/lib/Show/03.mkv", 3.0, 1);
    fixtures::media(10, "Show").episodes(3).insert(&core);
    fixtures::match_series(&core, series, Some(10), None);
    core.store()
        .write(|c| {
            c.execute_batch(
                "INSERT INTO anizip_shows (anilist_id, found, fetched_at) VALUES (10, 1, 0);
                 INSERT INTO anizip_episodes (anilist_id, key, number, still_url) VALUES
                     (10, '1', 1, 'https://images.example.com/1.jpg'),
                     (10, '2', 2, 'https://images.example.com/2.jpg'),
                     (10, '3', 3, NULL);
                 INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES
                     ('https://images.example.com/1.jpg', 'aa/1.jpg', 4, 0, 0);",
            )?;
            Ok(())
        })
        .unwrap();
    let images = dir.path().join("cache").join("images");
    let (detail, stills) = core
        .store()
        .read(|c| {
            let snap = Snapshot::load(c, &images, std::time::SystemTime::now(), Some(&[series]))?;
            snap.detail_and_stills(c, series)
        })
        .unwrap()
        .unwrap();
    let still = |file: u64| {
        detail
            .episodes
            .iter()
            .find(|e| e.file == file)
            .unwrap()
            .still
            .is_some()
    };
    assert!(still(cached));
    assert!(!still(coming) && !still(bare));
    assert_eq!(stills, std::collections::HashSet::from([coming]));
}

fn page(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeriesPage { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// The series page frames every episode on disk with no still, started or
/// not (#1653), where Home's read of the same series frames none of them:
/// it is not in Continue.
#[test]
fn the_series_page_frames_every_episode_with_no_still() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("lib");
    let show = lib.join("Show");
    std::fs::create_dir_all(&show).unwrap();
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, &lib.to_string_lossy());
    let series = fixtures::insert_series(
        &core,
        src,
        SeriesKind::Show,
        &show.to_string_lossy(),
        "Show",
    );
    let mut files = Vec::new();
    for n in 1..=3 {
        let path = show.join(format!("0{n}.mkv"));
        if !clip(&path) {
            eprintln!("skipped: no ffmpeg");
            return;
        }
        files.push(fixtures::insert_episode_file(
            &core,
            series,
            &path.to_string_lossy(),
            f64::from(n),
            now,
        ));
    }

    // Home's read: never started, so nothing is framed or asked for
    assert!(
        detail(&core, series)
            .episodes
            .iter()
            .all(|e| e.frame.is_none())
    );
    assert!(
        page(&core, series)
            .episodes
            .iter()
            .all(|e| e.frame.is_none())
    );

    let announced = |events: &[Event]| {
        events
            .iter()
            .filter(|e| matches!(&e.body, EventBody::SeriesChanged { series: cards } if cards.iter().any(|s| s.id == series)))
            .count()
    };
    let mut seen = 0;
    let framed = loop {
        assert!(
            c.wait_for(|events| announced(events) > seen, Duration::from_secs(60)),
            "no frames announced"
        );
        seen = announced(&c.events());
        let d = page(&core, series);
        if d.episodes.iter().all(|e| e.frame.is_some()) {
            break d;
        }
    };
    for file in &files {
        let ep = framed.episodes.iter().find(|e| e.file == *file).unwrap();
        let frame = ep.frame.as_deref().unwrap();
        assert_eq!(&std::fs::read(frame).unwrap()[..2], &[0xff, 0xd8]);
    }
    // Home still frames only what Continue shows, and this series shows nothing there
    assert!(
        detail(&core, series)
            .episodes
            .iter()
            .all(|e| e.frame.is_none())
    );
}

/// What the page's read asks for, off a real read: Continue's episode first,
/// then the rest in order (the batch cap is the queue's, which knows what was
/// asked already this launch); a cached frame is laid on,
/// a remembered miss is not asked again, a still or a still on its way
/// takes no frame. Home's read asks for Continue's episode alone.
#[test]
fn the_page_asks_for_continue_first_then_the_rest() {
    use anibeam_core::library::frames::{self, Reach};
    use std::collections::{HashMap, HashSet};
    let (dir, core, _c) = common::open_core();
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    let files: Vec<u64> = (1..=30)
        .map(|n| {
            fixtures::insert_episode_file(
                &core,
                series,
                &format!("/lib/Show/{n:02}.mkv"),
                f64::from(n),
                1,
            )
        })
        .collect();
    let mut d = detail(&core, series);
    let at = |d: &SeriesDetail, file: u64| d.episodes.iter().position(|e| e.file == file).unwrap();
    // Started, with episode 5 next up
    d.next_up = Some(files[4]);
    d.card.last_viewed_at = Some(std::time::SystemTime::now());
    // Episode 1 has a still, episode 2 a still on its way
    let one = at(&d, files[0]);
    d.episodes[one].still = Some("still.jpg".into());
    let coming = HashSet::from([files[1]]);
    let stamps: HashMap<u64, (u64, i64)> = files.iter().map(|f| (*f, (100, 1))).collect();
    let frames_dir = dir.path().join("frames");
    std::fs::create_dir_all(&frames_dir).unwrap();
    let out_of = |d: &SeriesDetail, file: u64| {
        frames::file_for(&frames_dir, &d.episodes[at(d, file)].path, 100, 1)
    };
    // Episode 3 framed already, episode 4 a miss
    std::fs::write(out_of(&d, files[2]), [0xff, 0xd8]).unwrap();
    std::fs::write(frames::miss_for(&out_of(&d, files[3])), []).unwrap();

    let mut home = d.clone();
    let wants = frames::lay_on(&mut home, &stamps, &coming, &frames_dir, Reach::Continue);
    assert_eq!(wants.len(), 1);
    assert_eq!(wants[0].out, out_of(&d, files[4]));
    assert_eq!(wants[0].reach, Reach::Continue);
    assert!(home.episodes.iter().all(|e| e.frame.is_none()));

    let mut shown = d.clone();
    let wants = frames::lay_on(&mut shown, &stamps, &coming, &frames_dir, Reach::Page);
    assert_eq!(wants.len(), files.len() - 4);
    // Continue's episode 5 first, then 6 onwards: 1 to 4 are a still, a
    // still coming, a frame and a miss
    let expected: Vec<_> = std::iter::once(files[4])
        .chain(files[5..].iter().copied())
        .map(|f| out_of(&d, f))
        .collect();
    assert_eq!(
        wants.iter().map(|w| w.out.clone()).collect::<Vec<_>>(),
        expected
    );
    assert!(
        wants
            .iter()
            .all(|w| w.series == series && w.reach == Reach::Page)
    );
    let framed: Vec<u64> = shown
        .episodes
        .iter()
        .filter(|e| e.frame.is_some())
        .map(|e| e.file)
        .collect();
    assert_eq!(framed, vec![files[2]]);
}

/// Two releases of one episode are one row on the page, so the page's read
/// frames only the file that row plays, never the second release.
#[test]
fn the_page_frames_one_file_of_an_episode_on_disk_twice() {
    use anibeam_core::library::frames::{self, Reach};
    use std::collections::{HashMap, HashSet};
    let (dir, core, _c) = common::open_core();
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Show", "Show");
    let first = fixtures::insert_episode_file(&core, series, "/lib/Show/01 [A].mkv", 1.0, 1);
    let second = fixtures::insert_episode_file(&core, series, "/lib/Show/01 [B].mkv", 1.0, 1);
    let other = fixtures::insert_episode_file(&core, series, "/lib/Show/02.mkv", 2.0, 1);
    let mut d = detail(&core, series);
    assert!(
        d.episodes.iter().any(|e| e.versions.len() == 2),
        "the two files read as one episode"
    );
    let stamps: HashMap<u64, (u64, i64)> = [first, second, other]
        .iter()
        .map(|f| (*f, (100, 1)))
        .collect();
    let frames_dir = dir.path().join("frames");
    let wants = frames::lay_on(&mut d, &stamps, &HashSet::new(), &frames_dir, Reach::Page);
    let sources: Vec<String> = wants
        .iter()
        .map(|w| w.source.to_string_lossy().into_owned())
        .collect();
    assert_eq!(sources.len(), 2, "{sources:?}");
    assert!(sources.contains(&"/lib/Show/02.mkv".to_string()));
    assert_eq!(
        sources
            .iter()
            .filter(|s| s.starts_with("/lib/Show/01"))
            .count(),
        1
    );
}
