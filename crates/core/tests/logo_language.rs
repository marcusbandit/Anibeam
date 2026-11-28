//! Logo languages (#1470): TheTVDB's pages name each clear logo's language,
//! and the series page draws the one the logo language setting wants,
//! following the title language unless the person picked one. Every id,
//! title, page and address here is invented.

mod common;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

const SHOW: u64 = 900_020;
const TVDB: u64 = 9_000_020;
const LOGO_JA: &str = "https://artworks.thetvdb.com/banners/v4/series/9000020/clearlogo/ja.png";
const LOGO_EN: &str = "https://artworks.thetvdb.com/banners/v4/series/9000020/clearlogo/en.png";

/// The series page: the Japanese logo first, then the English one.
fn series_page() -> String {
    format!(
        r#"<div id="artwork-clearlogo">
             <a href="{LOGO_JA}" class="lightbox" data-id="7001"><img data-src="{LOGO_JA}"></a>
             <a href="{LOGO_EN}" class="lightbox" data-id="7002"><img data-src="{LOGO_EN}"></a>
           </div>"#
    )
}

fn artwork_page(language: &str) -> String {
    format!(
        "<li><strong>Format</strong> <span>ClearLogo</span></li>
         <li><strong>Language</strong> <span>{language}</span></li>"
    )
}

fn detail(core: &Core, series: u64) -> SeriesDetail {
    match core.call(Call::GetSeries { series }).unwrap() {
        Reply::SeriesDetail { detail } => *detail,
        other => panic!("{other:?}"),
    }
}

/// Whether the series page draws the file the image cache keeps for `url`.
fn logo_is(core: &Core, series: u64, url: &'static str) -> bool {
    let path: String = core
        .store()
        .read(move |c| {
            Ok(
                c.query_row("SELECT path FROM images WHERE url = ?1", [url], |r| {
                    r.get(0)
                })?,
            )
        })
        .unwrap();
    detail(core, series)
        .logo
        .is_some_and(|logo| logo.ends_with(&path))
}

fn set_logo_language(core: &Core, logo_language: LogoLanguage) {
    let Reply::Preferences { preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!("no preferences");
    };
    core.call(Call::SetPreferences {
        preferences: Preferences {
            logo_language,
            ..preferences
        },
    })
    .unwrap();
}

#[test]
fn the_logo_follows_the_title_language_and_the_setting() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    fixtures::media(SHOW, "Toudai").insert(&core);
    fixtures::match_series(&core, series, Some(SHOW), None);
    let now = time::now_secs();
    // ani.zip knows the English logo only, and says it is English.
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO anizip_shows (anilist_id, found, tvdb_id, fetched_at) VALUES ({SHOW}, 1, {TVDB}, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES
                    ({SHOW}, 'Clearlogo', '{LOGO_EN}', 'en', 0);"
            ))?;
            Ok(())
        })
        .unwrap();
    http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
    http.push_for("thetvdb.com/artwork/7001", 200, artwork_page("Japanese"));
    http.push_for("thetvdb.com/artwork/7002", 200, artwork_page("English"));
    http.push_for(LOGO_JA, 200, b"image".to_vec());
    http.push_for(LOGO_EN, 200, b"image".to_vec());

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);

    // Romaji titles, the default, want the Japanese logo.
    assert!(logo_is(&core, series, LOGO_JA));
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, LOGO_EN));
    set_logo_language(&core, LogoLanguage::Titles);
    let Reply::Preferences { preferences } = core.call(Call::GetPreferences).unwrap() else {
        panic!("no preferences");
    };
    core.call(Call::SetPreferences {
        preferences: Preferences {
            title_language: TitleLanguage::English,
            ..preferences
        },
    })
    .unwrap();
    assert!(logo_is(&core, series, LOGO_EN));

    // One ask: the same logos never ask again, and no walk starts.
    let asked = http.requests().len();
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    assert_eq!(http.requests().len(), asked);

    core.shutdown();
}

#[test]
fn a_tvdb_that_does_not_answer_leaves_the_ani_zip_pick() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    fixtures::media(SHOW, "Toudai").insert(&core);
    fixtures::match_series(&core, series, Some(SHOW), None);
    let now = time::now_secs();
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO anizip_shows (anilist_id, found, tvdb_id, fetched_at) VALUES ({SHOW}, 1, {TVDB}, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES
                    ({SHOW}, 'Clearlogo', '{LOGO_EN}', 'en', 0);"
            ))?;
            Ok(())
        })
        .unwrap();
    http.push_for("thetvdb.com/dereferrer", 503, "down");
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES (?1, 'aa/en.png', 5, ?2, ?2)",
                rusqlite::params![LOGO_EN, now],
            )?;
            Ok(())
        })
        .unwrap();
    core.call(Call::SetPreferences {
        preferences: Preferences {
            logo_language: LogoLanguage::Japanese,
            ..Preferences::default()
        },
    })
    .unwrap();

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    let asks: i64 = core
        .store()
        .read(|c| Ok(c.query_row("SELECT count(*) FROM tvdb_logo_asks", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(asks, 0, "an outage writes nothing");
    // ani.zip's English logo, on disk, is what the page draws.
    assert!(logo_is(&core, series, LOGO_EN));

    core.shutdown();
}

/// With no answer from TheTVDB at all, the setting still picks, by ani.zip's
/// own languages (`en-US` is English), among the logos on disk (#1475 review).
#[test]
fn without_tvdb_the_setting_picks_by_ani_zips_languages() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http);
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    fixtures::media(SHOW, "Toudai").insert(&core);
    fixtures::match_series(&core, series, Some(SHOW), None);
    let now = time::now_secs();
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO anizip_shows (anilist_id, found, fetched_at) VALUES ({SHOW}, 1, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES
                    ({SHOW}, 'Clearlogo', '{LOGO_EN}', 'en-US', 0),
                    ({SHOW}, 'Clearlogo', '{LOGO_JA}', 'ja', 1);
                 INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES
                    ('{LOGO_EN}', 'aa/en.png', 5, {now}, {now}),
                    ('{LOGO_JA}', 'aa/ja.png', 5, {now}, {now});"
            ))?;
            Ok(())
        })
        .unwrap();

    set_logo_language(&core, LogoLanguage::Japanese);
    assert!(logo_is(&core, series, LOGO_JA));
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, LOGO_EN));

    core.shutdown();
}

/// A logo on a solid rectangle is no logo: the pick passes over it to the
/// next, then to a franchise season's, then to the title.
#[test]
fn a_logo_that_is_not_clear_gives_way_to_the_next() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http);
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    fixtures::media(SHOW, "Toudai").insert(&core);
    fixtures::match_series(&core, series, Some(SHOW), None);
    let now = time::now_secs();
    // TheTVDB named both; the Japanese one, which romaji titles want, turned
    // out to be a picture when it was cached.
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO anizip_shows (anilist_id, found, tvdb_id, fetched_at) VALUES ({SHOW}, 1, {TVDB}, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES
                    ({SHOW}, 'Clearlogo', '{LOGO_JA}', 'ja', 0), ({SHOW}, 'Clearlogo', '{LOGO_EN}', 'en', 1);
                 INSERT INTO tvdb_logo_asks (anilist_id, tvdb_id, logo_set, fetched_at) VALUES ({SHOW}, {TVDB}, '', {now});
                 INSERT INTO tvdb_logos (tvdb_id, url, lang, rank) VALUES
                    ({TVDB}, '{LOGO_JA}', 'ja', 0), ({TVDB}, '{LOGO_EN}', 'en', 1);
                 INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES
                    ('{LOGO_JA}', 'aa/ja.png', 5, {now}, {now}),
                    ('{LOGO_EN}', 'aa/en.png', 5, {now}, {now});
                 INSERT INTO logo_checks (url, verdict, checked_at) VALUES
                    ('{LOGO_JA}', 0, {now}), ('{LOGO_EN}', 1, {now});"
            ))?;
            Ok(())
        })
        .unwrap();
    assert!(logo_is(&core, series, LOGO_EN));
    // Without TheTVDB's names, ani.zip's own order passes over it too.
    core.store()
        .write(|c| {
            c.execute_batch("DELETE FROM tvdb_logo_asks;")?;
            Ok(())
        })
        .unwrap();
    assert!(logo_is(&core, series, LOGO_EN));
    // Neither is a logo, and no franchise season lends one: the title.
    core.store()
        .write(|c| {
            c.execute_batch("UPDATE logo_checks SET verdict = 0;")?;
            Ok(())
        })
        .unwrap();
    assert_eq!(detail(&core, series).logo, None);

    core.shutdown();
}

/// A show matched to `SHOW` whose ani.zip answer lists `logos` as
/// (url, lang), with TheTVDB series `TVDB`.
fn matched_with(core: &Core, logos: &[(&str, &str)]) -> u64 {
    let src = fixtures::insert_source(core, "/lib");
    let series = fixtures::insert_series(core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    fixtures::media(SHOW, "Toudai").insert(core);
    fixtures::match_series(core, series, Some(SHOW), None);
    let now = time::now_secs();
    let rows: Vec<String> = logos
        .iter()
        .enumerate()
        .map(|(rank, (url, lang))| format!("({SHOW}, 'Clearlogo', '{url}', '{lang}', {rank})"))
        .collect();
    let mut sql = format!(
        "INSERT INTO anizip_shows (anilist_id, found, tvdb_id, fetched_at) VALUES ({SHOW}, 1, {TVDB}, {now});"
    );
    if !rows.is_empty() {
        sql += &format!(
            "INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES {};",
            rows.join(", ")
        );
    }
    core.store()
        .write(move |c| {
            c.execute_batch(&sql)?;
            Ok(())
        })
        .unwrap();
    series
}

fn count(core: &Core, sql: &'static str) -> i64 {
    core.store()
        .read(move |c| Ok(c.query_row(sql, [], |r| r.get(0))?))
        .unwrap()
}

/// TheTVDB lists the logos but names no language for any: each takes the
/// language ani.zip gives the same file, and with none named anywhere
/// ani.zip's own order stands over TheTVDB's page order.
#[test]
fn a_logo_tvdb_names_no_language_for_takes_ani_zips() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    // ani.zip lists the English logo first, TheTVDB's page the Japanese one.
    let series = matched_with(&core, &[(LOGO_EN, "en"), (LOGO_JA, "ja")]);
    http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
    http.push_for("thetvdb.com/artwork/7001", 404, "gone");
    http.push_for("thetvdb.com/artwork/7002", 404, "gone");
    http.push_for(LOGO_JA, 200, b"image".to_vec());
    http.push_for(LOGO_EN, 200, b"image".to_vec());

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(
        count(&core, "SELECT count(*) FROM tvdb_logos WHERE lang IS NULL"),
        2
    );
    // Romaji titles want the Japanese logo, which ani.zip names.
    assert!(logo_is(&core, series, LOGO_JA));
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, LOGO_EN));
    // Nobody names a language: ani.zip's order, not TheTVDB's page order.
    core.store()
        .write(|c| {
            c.execute_batch("UPDATE anizip_images SET lang = NULL;")?;
            Ok(())
        })
        .unwrap();
    set_logo_language(&core, LogoLanguage::Japanese);
    assert!(logo_is(&core, series, LOGO_EN));

    core.shutdown();
}

/// A series page TheTVDB refuses for good (410) is not asked again before
/// long; one it hides behind a bot check (403) writes nothing and leaves
/// TheTVDB alone for a while.
#[test]
fn a_refusal_is_not_asked_again_and_a_bot_check_pauses_the_asks() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    matched_with(&core, &[(LOGO_EN, "en")]);
    http.push_for("thetvdb.com/dereferrer", 410, "gone");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logo_asks"), 1);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logos"), 0);
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    core.shutdown();

    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    matched_with(&core, &[(LOGO_EN, "en")]);
    http.push_for("thetvdb.com/dereferrer", 403, "a bot check");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logo_asks"), 0);
    let asked = http.requests().len();
    // Still owed, but TheTVDB is left alone inside the outage window.
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("still owed");
    common::wait_job(&c, job);
    assert_eq!(http.requests().len(), asked);
    core.shutdown();
}

/// ani.zip lists no logo for a new season, and TheTVDB has two (#1571): the
/// show asks all the same and draws TheTVDB's, by the page's order where the
/// page names no language, and by the logo language setting where it does.
#[test]
fn a_show_ani_zip_has_no_logo_for_draws_tvdbs() {
    for named in [false, true] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        let series = matched_with(&core, &[]);
        http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
        if named {
            http.push_for("thetvdb.com/artwork/7001", 200, artwork_page("Japanese"));
            http.push_for("thetvdb.com/artwork/7002", 200, artwork_page("English"));
        } else {
            http.push_for("thetvdb.com/artwork/7001", 404, "gone");
            http.push_for("thetvdb.com/artwork/7002", 404, "gone");
        }
        http.push_for(LOGO_JA, 200, b"image".to_vec());
        http.push_for(LOGO_EN, 200, b"image".to_vec());
        set_logo_language(&core, LogoLanguage::English);

        let job =
            anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
        common::wait_job(&c, job);
        assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logos"), 2);
        // Named: the English one the setting wants. Unnamed: the page's first.
        assert!(logo_is(
            &core,
            series,
            if named { LOGO_EN } else { LOGO_JA }
        ));
        // Answered: no walk starts again.
        assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
        core.shutdown();
    }
}

/// Neither ani.zip nor TheTVDB has a logo yet: the show asks again after
/// `BARE_KEEP`, not the long `KEEP`, so a logo uploaded weeks in still comes.
#[test]
fn a_show_with_no_logo_anywhere_asks_again_soon() {
    use anibeam_core::metadata::logos::{BARE_KEEP, KEEP};
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    matched_with(&core, &[]);
    http.push_for(
        "thetvdb.com/dereferrer/series/9000020",
        200,
        r#"<div id="artwork-clearlogo"></div>"#,
    );
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logo_asks"), 1);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logos"), 0);
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);

    // Past `BARE_KEEP` and well inside `KEEP`: owed again.
    let back = BARE_KEEP + 86_400;
    assert!(back < KEEP);
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE tvdb_logo_asks SET fetched_at = fetched_at - ?1",
                [back],
            )?;
            Ok(())
        })
        .unwrap();
    http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
    http.push_for("thetvdb.com/artwork/7001", 404, "gone");
    http.push_for("thetvdb.com/artwork/7002", 404, "gone");
    http.push_for(LOGO_JA, 200, b"image".to_vec());
    http.push_for(LOGO_EN, 200, b"image".to_vec());
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("owed again");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM tvdb_logos"), 2);
    core.shutdown();
}

/// A show with no logo anywhere that TheTVDB refuses for good (410) waits
/// the long `KEEP`, not `BARE_KEEP`, before it asks again.
#[test]
fn a_refused_show_with_no_logo_waits_the_long_keep() {
    use anibeam_core::metadata::logos::BARE_KEEP;
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    matched_with(&core, &[]);
    http.push_for("thetvdb.com/dereferrer", 410, "gone");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    let back = BARE_KEEP + 86_400;
    core.store()
        .write(move |c| {
            c.execute(
                "UPDATE tvdb_logo_asks SET fetched_at = fetched_at - ?1",
                [back],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    core.shutdown();
}
