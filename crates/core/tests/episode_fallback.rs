//! The episode fallback (#1461): a season ani.zip has not mapped yet borrows
//! a logo from another season of its franchise. Every id, title and address
//! here is invented.

mod common;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

/// The franchise: season 1 is mapped by ani.zip, season 2 is not and is
/// only known as season 3's prequel, and season 3 is the one in the library.
const S1: u64 = 900_010;
const S2: u64 = 900_011;
const S3: u64 = 900_012;
const LOGO: &str = "https://images.example.com/series/10/clearlogo/s1.png";

/// Season 3 on disk, episodes 1 to 3, and no match yet.
fn show(core: &Core) -> u64 {
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Toudai 3", "Toudai 3");
    for n in 1..=3 {
        fixtures::insert_episode_file(
            core,
            series,
            &format!("/lib/Toudai 3/{n:02}.mkv"),
            f64::from(n),
            1,
        );
    }
    series
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// A season with no logo of its own takes the previous season's, walking
/// back the chain first even past a nearer sequel that has one (#1463).
/// Everything is known already, so nothing is asked.
#[test]
fn the_logo_walks_back_the_chain_before_forward() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);
    let now = time::now_secs();
    // S1 has a logo two seasons back, S2 just before has none, and the
    // sequel right after has one too.
    const S4: u64 = 900_013;
    for id in [S1, S2, S3, S4] {
        fixtures::media(id, &format!("Toudai {id}")).insert(&core);
    }
    fixtures::match_series(&core, series, Some(S3), None);
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "UPDATE anilist_media SET relations_fetched_at = {now};
                 INSERT INTO relations (from_id, to_id, relation) VALUES
                    ({S2}, {S1}, 'PREQUEL'), ({S3}, {S2}, 'PREQUEL'), ({S3}, {S4}, 'SEQUEL');
                 INSERT INTO anizip_shows (anilist_id, found, fetched_at) VALUES
                    ({S1}, 1, {now}), ({S2}, 0, {now}), ({S3}, 0, {now}), ({S4}, 1, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, rank) VALUES
                    ({S1}, 'Clearlogo', '{LOGO}', 0),
                    ({S4}, 'Clearlogo', 'https://images.example.com/series/13/clearlogo/s4.png', 0);"
            ))?;
            Ok(())
        })
        .unwrap();
    http.push_for(LOGO, 200, b"image".to_vec());

    let job = anibeam_core::metadata::fallback::start(core.metadata()).expect("a season due");
    common::wait_job(&c, job);
    let borrowed: Option<String> = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT logo_url FROM fallback_shows WHERE anilist_id = ?1",
                [S3 as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(borrowed.as_deref(), Some(LOGO));
    assert!(detail(&core, series).logo.is_some());
    assert!(
        http.requests().iter().all(|r| r.url == LOGO),
        "{:#?}",
        http.requests()
    );

    // The show's own choice is remembered, and None follows the setting again.
    assert!(matches!(
        core.call(Call::SetSeriesLogo {
            series,
            logo: Some(false)
        }),
        Ok(Reply::Ok)
    ));
    assert_eq!(detail(&core, series).logo_choice, Some(false));
    core.call(Call::SetSeriesLogo { series, logo: None })
        .unwrap();
    assert_eq!(detail(&core, series).logo_choice, None);

    core.shutdown();
}

/// A season whose own clear logo the image cache turned away as a card
/// (#1470) has no logo of its own: it borrows the previous season's.
#[test]
fn a_season_whose_own_logo_is_a_card_borrows_the_previous_seasons() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let series = show(&core);
    let now = time::now_secs();
    const CARD: &str = "https://images.example.com/series/12/clearlogo/card.png";
    for id in [S1, S2, S3] {
        fixtures::media(id, &format!("Toudai {id}")).insert(&core);
    }
    fixtures::match_series(&core, series, Some(S3), None);
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "UPDATE anilist_media SET relations_fetched_at = {now};
                 INSERT INTO relations (from_id, to_id, relation) VALUES
                    ({S2}, {S1}, 'PREQUEL'), ({S3}, {S2}, 'PREQUEL');
                 INSERT INTO anizip_shows (anilist_id, found, fetched_at) VALUES
                    ({S1}, 1, {now}), ({S2}, 0, {now}), ({S3}, 1, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, rank) VALUES
                    ({S1}, 'Clearlogo', '{LOGO}', 0), ({S3}, 'Clearlogo', '{CARD}', 0);
                 INSERT INTO logo_checks (url, verdict, checked_at) VALUES ('{CARD}', 0, {now});"
            ))?;
            Ok(())
        })
        .unwrap();
    http.push_for(LOGO, 200, b"image".to_vec());

    let job = anibeam_core::metadata::fallback::start(core.metadata()).expect("a logo wanted");
    common::wait_job(&c, job);
    let borrowed: Option<String> = core
        .store()
        .read(|c| {
            Ok(c.query_row(
                "SELECT logo_url FROM fallback_shows WHERE anilist_id = ?1",
                [S3 as i64],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(borrowed.as_deref(), Some(LOGO));
    let path: String = core
        .store()
        .read(|c| {
            Ok(
                c.query_row("SELECT path FROM images WHERE url = ?1", [LOGO], |r| {
                    r.get(0)
                })?,
            )
        })
        .unwrap();
    assert!(
        detail(&core, series)
            .logo
            .is_some_and(|l| l.ends_with(&path))
    );

    core.shutdown();
}
