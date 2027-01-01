//! One run of the player over one file: where `OpenPlayback` places the
//! episode in its series, and what a close leaves behind.

mod common;
mod fixtures;

use anibeam_core::*;

/// Three episodes under a matched series, twelve episodes
/// published, both tracker ids carried.
struct Library {
    series: u64,
    ep1: u64,
    ep2: u64,
    ep3: u64,
}

fn library(core: &Core) -> Library {
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Bebop", "Cowboy Bebop");
    let ep1 = fixtures::insert_episode_file(core, series, "/lib/Bebop/Episode 1.mkv", 1.0, now);
    let ep2 = fixtures::insert_episode_file(core, series, "/lib/Bebop/Episode 2.mkv", 2.0, now);
    let ep3 = fixtures::insert_episode_file(core, series, "/lib/Bebop/Episode 3.mkv", 3.0, now);
    fixtures::media(1, "Cowboy Bebop")
        .episodes(12)
        .score(86)
        .insert(core);
    fixtures::insert_episode(core, 1, 2, Some("Stray Dog Strut"), None);
    fixtures::match_series(core, series, Some(1), Some(21));
    Library {
        series,
        ep1,
        ep2,
        ep3,
    }
}

fn open(core: &Core, file: u64) -> PlaybackSession {
    match core.call(Call::OpenPlayback { file }).unwrap() {
        Reply::Playback { session } => *session,
        other => panic!("{other:?}"),
    }
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

fn resume_row(core: &Core, series: u64, key: &str) -> Option<(f64, f64)> {
    let key = key.to_string();
    // The resume upsert is posted, not written, so a read straight after a
    // tick can beat it to the connection. An empty write is the barrier:
    // the writer thread runs its queue in order, so this one lands last.
    core.store().write(|_| Ok(())).unwrap();
    core.store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT position, duration FROM resume_points WHERE series_id = ?1 AND episode_key = ?2",
                rusqlite::params![series as i64, key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok())
        })
        .unwrap()
}

fn put_resume_row(core: &Core, series: u64, key: &str, position: f64) {
    let key = key.to_string();
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (?1, ?2, ?3, 1400, ?4)",
                rusqlite::params![series as i64, key, position, anibeam_core::time::now_secs()],
            )?;
            Ok(())
        })
        .unwrap();
}

/// Where an episode sits in its series: the published total decides the last
/// one, the disk decides when no total is known and the show is not airing,
/// a film is the whole of what it is, and a half-numbered recap stands
/// outside the running order.
#[test]
fn the_last_episode_and_the_neighbours_follow_the_total_and_the_disk() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    let now = anibeam_core::time::now_secs();
    assert!(!open(&core, lib.ep3).is_last_episode);

    let twelfth =
        fixtures::insert_episode_file(&core, lib.series, "/lib/Bebop/Episode 12.mkv", 12.0, now);
    let thirteenth =
        fixtures::insert_episode_file(&core, lib.series, "/lib/Bebop/Episode 13.mkv", 13.0, now);
    let recap =
        fixtures::insert_episode_file(&core, lib.series, "/lib/Bebop/Episode 12.5.mkv", 12.5, now);
    // Twelve of twelve published, whatever else turned up on disk.
    assert!(open(&core, twelfth).is_last_episode);
    // The thirteenth is no part of the twelve, so the disk speaks for it.
    assert!(open(&core, thirteenth).is_last_episode);
    // The recap takes the whole episodes either side of it, and is never a
    // neighbour itself.
    let r = open(&core, recap);
    assert_eq!(r.code, "EP 12.5");
    assert_eq!(r.prev, Some(twelfth));
    assert_eq!(r.next, Some(thirteenth));
    assert_eq!(open(&core, thirteenth).prev, Some(twelfth));

    // No published total: the last episode is the last one on disk.
    let src = fixtures::insert_source(&core, "/other");
    let unmatched = fixtures::insert_series(&core, src, SeriesKind::Show, "/other/Show", "Show");
    fixtures::insert_episode_file(&core, unmatched, "/other/Show/Episode 1.mkv", 1.0, now);
    let last =
        fixtures::insert_episode_file(&core, unmatched, "/other/Show/Episode 2.mkv", 2.0, now);
    assert!(open(&core, last).is_last_episode);

    // Numbered on from the season before, on an entry of twelve: only the
    // last on disk is the last, once the show has ended (#2239).
    let second = fixtures::insert_series(&core, src, SeriesKind::Show, "/other/Two", "Two");
    let run: Vec<u64> = (13..=24)
        .map(|n| {
            let path = format!("/other/Two/Episode {n}.mkv");
            fixtures::insert_episode_file(&core, second, &path, f64::from(n), now)
        })
        .collect();
    for (status, ended) in [("FINISHED", true), ("RELEASING", false)] {
        fixtures::media(3, "Two")
            .episodes(12)
            .status(status)
            .insert(&core);
        fixtures::match_series(&core, second, Some(3), None);
        assert!(!open(&core, run[0]).is_last_episode, "{status}");
        assert_eq!(open(&core, run[11]).is_last_episode, ended, "{status}");
    }

    // Still airing with no count published: the newest episode on disk is
    // only the newest so far, never the last. Ranma 1/2 (2024) S3 at
    // episode 3 asked to be rated.
    let airing = fixtures::insert_series(&core, src, SeriesKind::Show, "/other/Ranma", "Ranma");
    fixtures::media(2, "Ranma 1/2 (2024) 3rd Season")
        .status("RELEASING")
        .insert(&core);
    fixtures::match_series(&core, airing, Some(2), None);
    let newest =
        fixtures::insert_episode_file(&core, airing, "/other/Ranma/Episode 3.mkv", 3.0, now);
    assert!(!open(&core, newest).is_last_episode);

    // A film has nothing either side of it and is always its own last.
    let film_series =
        fixtures::insert_series(&core, src, SeriesKind::Movie, "/other/Film.mkv", "Film");
    let film = fixtures::insert_episode_file(&core, film_series, "/other/Film.mkv", 1.0, now);
    let f = open(&core, film);
    assert!(f.is_last_episode);
    assert_eq!(f.prev, None);
    assert_eq!(f.next, None);
}

/// Next and Previous walk (season, number), a file that names no season
/// being season 1: the last of the first season steps to the first of the
/// second, and a lower number in a later season is never a Previous.
#[test]
fn next_and_previous_walk_the_seasons_in_order() {
    let (_dir, core, _c) = common::open_core();
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, "/tv");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/tv/Show", "Show");
    let mut ep = std::collections::HashMap::new();
    // The second season goes in first, so id order alone would mix them.
    for season in [2u32, 1] {
        for n in 1..=12u32 {
            // The first season names none, the way a lone season often does.
            let named = (season == 2).then_some(season);
            let id = fixtures::insert_file(
                &core,
                series,
                &format!("/tv/Show/Show S{season:02}E{n:02}.mkv"),
                f64::from(n),
                named,
                "episode",
                now,
            );
            ep.insert((season, n), id);
        }
    }
    let s1e12 = open(&core, ep[&(1, 12)]);
    assert_eq!(s1e12.next, Some(ep[&(2, 1)]));
    assert_eq!(s1e12.prev, Some(ep[&(1, 11)]));
    let s1e5 = open(&core, ep[&(1, 5)]);
    assert_eq!(s1e5.prev, Some(ep[&(1, 4)]));
    assert_eq!(s1e5.next, Some(ep[&(1, 6)]));
    let s2e3 = open(&core, ep[&(2, 3)]);
    assert_eq!(s2e3.next, Some(ep[&(2, 4)]));
    assert_eq!(s2e3.prev, Some(ep[&(2, 2)]));
    assert_eq!(open(&core, ep[&(2, 1)]).prev, Some(ep[&(1, 12)]));
    assert_eq!(open(&core, ep[&(2, 12)]).next, None);

    // A published total counts the first season on disk: twelve of twelve
    // ends it, and a later season ends where the disk does.
    fixtures::media(3, "Show").episodes(12).insert(&core);
    fixtures::match_series(&core, series, Some(3), None);
    assert!(open(&core, ep[&(1, 12)]).is_last_episode);
    assert!(!open(&core, ep[&(2, 11)]).is_last_episode);
    assert!(open(&core, ep[&(2, 12)]).is_last_episode);
}

/// A session the player never reported on says nothing about where the
/// playhead is, so it must not wipe a real resume point with a zero.
#[test]
fn a_close_with_no_tick_leaves_the_resume_point_alone() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    put_resume_row(&core, lib.series, "1", 500.0);

    let s = open(&core, lib.ep1);
    let reply = core
        .call(Call::ClosePlayback {
            session: s.session,
            position: 3.0,
            reason: CloseReason::Stopped,
        })
        .unwrap();
    assert_eq!(reply, Reply::Ok);
    assert_eq!(resume_row(&core, lib.series, "1"), Some((500.0, 1400.0)));
}

/// A resume point is "stopped short" only before the episode's end line:
/// the outro's start when the cached skip windows name one, else 85
/// percent. A stop in the credits of a file with no known outro is seen to
/// its end; a stop past 85 percent but before a known outro is not.
#[test]
fn a_resume_point_before_the_outro_is_stopped_short() {
    let (_dir, core, _c) = common::open_core();
    let lib = library(&core);
    // 1300 of 1400 with no outro known: past 85 percent, so not short.
    put_resume_row(&core, lib.series, "1", 1300.0);
    // 1250 of 1400 before an outro at 1280: short, though past 85 percent.
    put_resume_row(&core, lib.series, "2", 1250.0);
    let series = lib.series;
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO skip_windows (series_id, episode_key, windows, source, fetched_at) VALUES (?1, '2', ?2, 'chapters', 0)",
                rusqlite::params![
                    series as i64,
                    r#"[{"kind":"Outro","start":1280.0,"end":1370.0,"source":"Chapters"}]"#
                ],
            )?;
            Ok(())
        })
        .unwrap();
    // 600 of 1400 with no outro: short.
    put_resume_row(&core, lib.series, "3", 600.0);

    let d = detail(&core, lib.series);
    let short = |file: u64| {
        d.episodes
            .iter()
            .find(|e| e.file == file)
            .unwrap()
            .stopped_short
    };
    assert!(!short(lib.ep1));
    assert!(short(lib.ep2));
    assert!(short(lib.ep3));
}

/// The finale of a season leads into the next one when that is a series of
/// its own in the library, for the player, the series page and Home (#1697).
#[test]
fn a_finished_season_goes_on_with_the_next_one_on_disk() {
    let (_dir, core, _c) = common::open_core();
    let now = anibeam_core::time::now_secs();
    let src = fixtures::insert_source(&core, "/lib");
    let season = |name: &str, entry: u64| {
        let path = format!("/lib/{name}");
        let id = fixtures::insert_series(&core, src, SeriesKind::Show, &path, name);
        let files: Vec<u64> = [1.0, 2.0]
            .iter()
            .map(|n| {
                let file = format!("{path}/Episode {n}.mkv");
                fixtures::insert_episode_file(&core, id, &file, *n, now)
            })
            .collect();
        fixtures::media(entry, name)
            .episodes(2)
            .status("FINISHED")
            .format("TV")
            .insert(&core);
        fixtures::match_series(&core, id, Some(entry), None);
        (id, files)
    };
    let (one, first) = season("Example Show", 1);
    let (two, second) = season("Example Show 2", 2);
    core.store()
        .write(|c| {
            c.execute(
                "INSERT INTO relations (from_id, to_id, relation) VALUES (1, 2, 'SEQUEL')",
                [],
            )?;
            Ok(())
        })
        .unwrap();

    let early = open(&core, first[0]);
    assert_eq!((early.next, early.next_is_season), (Some(first[1]), false));
    let finale = open(&core, first[1]);
    assert_eq!(
        (finale.next, finale.next_is_season),
        (Some(second[0]), true)
    );
    assert!(finale.is_last_episode, "the rating prompt still comes");
    let end = open(&core, second[1]);
    assert_eq!((end.next, end.next_is_season), (None, false));

    let detail = |id: u64| match core.call(Call::GetSeries { series: id }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    };
    assert_eq!(detail(one).next_season, None, "season 1 is not finished");
    fixtures::insert_completed(&core, one, "1", now - 10);
    fixtures::insert_completed(&core, one, "2", now - 5);
    let done = detail(one);
    assert_eq!((done.next_up, done.next_season), (None, Some(two)));
    let next = detail(two);
    assert_eq!(next.next_up, Some(second[0]));
    assert!(next.card.previous_season_finished_at.is_some());
    assert!(done.card.previous_season_finished_at.is_none());
}
