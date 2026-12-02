//! A show's clear logo (#1470, #1576): fanart.tv's, TheTVDB's pages' and
//! ani.zip's, each naming its logos' languages, and the series page draws
//! the one the logo language setting wants, following the title language
//! unless the person picked one; between two that fit as well, fanart.tv's,
//! then TheTVDB's, then ani.zip's. Every id, title, page, key
//! and address here is invented.

mod common;
mod fixtures;

use anibeam_core::net::FakeHttp;
use anibeam_core::*;

const SHOW: u64 = 900_020;
const TVDB: u64 = 9_000_020;
const LOGO_JA: &str = "https://artworks.thetvdb.com/banners/v4/series/9000020/clearlogo/ja.png";
const LOGO_EN: &str = "https://artworks.thetvdb.com/banners/v4/series/9000020/clearlogo/en.png";
const FANART_JA: &str = "https://images.example.com/fanart/toudai-ja.png";
const FANART_EN: &str = "https://images.example.com/fanart/toudai-en.png";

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

/// fanart.tv's answer for `TVDB`: its HD logos, the English one liked
/// less, so the language setting and not the likes decides.
fn fanart_reply() -> String {
    format!(
        r#"{{"name": "Toudai", "thetvdb_id": "{TVDB}",
             "hdtvlogo": [
               {{"id": "8001", "url": "{FANART_JA}", "lang": "ja", "likes": "5"}},
               {{"id": "8002", "url": "{FANART_EN}", "lang": "en", "likes": "1"}}
             ],
             "showbackground": [{{"id": "8003", "url": "https://images.example.com/fanart/bg.jpg", "lang": "", "likes": "9"}}]}}"#
    )
}

/// Gives the core `key` as fanart.tv's project key, or none, whatever this
/// build was compiled with.
fn fanart_key(core: &Core, key: Option<&str>) {
    core.metadata().net.fanart.set_project_key(key);
}

/// The requests made to fanart.tv so far.
fn fanart_asks(http: &FakeHttp) -> Vec<String> {
    http.requests()
        .into_iter()
        .map(|r| r.url)
        .filter(|u| u.contains("fanart.tv"))
        .collect()
}

/// fanart.tv's logos come first, over ani.zip's, and the logo language
/// setting picks among them, following the title language unless the person
/// picked one. One ask a show; TheTVDB's pages are never asked.
#[test]
fn fanart_tv_comes_first_and_the_setting_picks_its_language() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, Some("project"));
    let series = matched_with(&core, &[(LOGO_EN, "en")]);
    http.push_for("webservice.fanart.tv/v3/tv/9000020", 200, fanart_reply());
    for url in [FANART_JA, FANART_EN, LOGO_EN] {
        http.push_for(url, 200, b"image".to_vec());
    }

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(
        fanart_asks(&http),
        ["https://webservice.fanart.tv/v3/tv/9000020?api_key=project"]
    );
    assert_eq!(
        count(
            &core,
            "SELECT count(*) FROM show_logos WHERE source = 'fanart'"
        ),
        2
    );
    // Judged as they landed, as TheTVDB's are: a card is no logo.
    assert_eq!(
        count(
            &core,
            "SELECT count(*) FROM logo_checks WHERE url LIKE '%/fanart/%'"
        ),
        2
    );

    // Romaji titles, the default, want the Japanese logo.
    assert!(logo_is(&core, series, FANART_JA));
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, FANART_EN));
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
    assert!(logo_is(&core, series, FANART_EN));

    // One ask: no walk starts again, and TheTVDB was never asked.
    let asked = http.requests().len();
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    assert_eq!(http.requests().len(), asked);
    assert!(
        !http
            .requests()
            .iter()
            .any(|r| r.url.starts_with("https://thetvdb.com/"))
    );

    core.shutdown();
}

/// fanart.tv has nothing for the show: TheTVDB's pages are asked, whether
/// ani.zip has a logo or not, and the setting picks across both: TheTVDB's
/// Japanese logo over ani.zip's English one when Japanese is wanted (#1470).
#[test]
fn without_fanart_tv_tvdb_is_asked_and_the_setting_picks_across_sources() {
    for anizip in [true, false] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        fanart_key(&core, Some("project"));
        let logos: &[(&str, &str)] = if anizip { &[(LOGO_EN, "en")] } else { &[] };
        let series = matched_with(&core, logos);
        http.push_for("webservice.fanart.tv/v3/tv/9000020", 404, "not found");
        http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
        http.push_for("thetvdb.com/artwork/7001", 200, artwork_page("Japanese"));
        http.push_for("thetvdb.com/artwork/7002", 200, artwork_page("English"));
        for url in [LOGO_JA, LOGO_EN] {
            http.push_for(url, 200, b"image".to_vec());
        }
        set_logo_language(&core, LogoLanguage::Japanese);

        let job =
            anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
        common::wait_job(&c, job);
        assert_eq!(fanart_asks(&http).len(), 1);
        assert_eq!(
            count(
                &core,
                "SELECT count(*) FROM show_logos WHERE source = 'tvdb'"
            ),
            2
        );
        assert!(logo_is(&core, series, LOGO_JA));
        // Both answered: no walk starts again.
        assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
        core.shutdown();
    }
}

/// The wanted language wins over the source order: fanart.tv has only an
/// English logo, ani.zip a Japanese one, and Japanese is wanted.
#[test]
fn the_wanted_language_wins_over_fanart_tvs_place() {
    let http = FakeHttp::new();
    let (_dir, core, _c) = common::open_core_with_http(http);
    let series = matched_with(&core, &[(LOGO_JA, "ja")]);
    let now = time::now_secs();
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO show_logos (tvdb_id, source, url, lang, rank) VALUES
                    ({TVDB}, 'fanart', '{FANART_EN}', 'en', 0);
                 INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES
                    ('{LOGO_JA}', 'aa/ja.png', 5, {now}, {now}),
                    ('{FANART_EN}', 'bb/en.png', 5, {now}, {now});"
            ))?;
            Ok(())
        })
        .unwrap();
    set_logo_language(&core, LogoLanguage::Japanese);
    assert!(logo_is(&core, series, LOGO_JA));
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, FANART_EN));
    core.shutdown();
}

/// A build without fanart.tv's project key never asks it: the show goes
/// straight to TheTVDB.
#[test]
fn without_a_project_key_fanart_tv_is_never_asked() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, None);
    // Settings hides the personal key there: it would do nothing.
    assert!(matches!(
        core.call(Call::GetFanartKey).unwrap(),
        Reply::FanartKey { enabled: false, .. }
    ));
    core.call(Call::SetFanartKey {
        key: "personal".into(),
    })
    .unwrap();
    matched_with(&core, &[]);
    http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
    http.push_for("thetvdb.com/artwork/7001", 404, "gone");
    http.push_for("thetvdb.com/artwork/7002", 404, "gone");

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert!(fanart_asks(&http).is_empty());
    assert_eq!(
        count(
            &core,
            "SELECT count(*) FROM logo_asks WHERE source = 'fanart'"
        ),
        0
    );
    assert_eq!(
        count(
            &core,
            "SELECT count(*) FROM show_logos WHERE source = 'tvdb'"
        ),
        2
    );
    core.shutdown();
}

/// The person's own fanart.tv key, saved in Settings, rides along with every
/// ask as `client_key`; an empty one takes it out again.
#[test]
fn a_personal_key_is_sent_as_client_key() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, Some("project"));
    let saved = |reply: Reply| match reply {
        Reply::FanartKey { saved, enabled } => {
            assert!(enabled);
            saved
        }
        other => panic!("{other:?}"),
    };
    assert!(!saved(core.call(Call::GetFanartKey).unwrap()));
    assert!(saved(
        core.call(Call::SetFanartKey {
            key: " personal ".into()
        })
        .unwrap()
    ));
    assert!(saved(core.call(Call::GetFanartKey).unwrap()));
    matched_with(&core, &[(LOGO_EN, "en")]);
    http.push_for("webservice.fanart.tv/v3/tv/9000020", 200, fanart_reply());

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(
        fanart_asks(&http),
        ["https://webservice.fanart.tv/v3/tv/9000020?api_key=project&client_key=personal"]
    );

    assert!(!saved(
        core.call(Call::SetFanartKey { key: "".into() }).unwrap()
    ));
    assert!(!saved(core.call(Call::GetFanartKey).unwrap()));
    core.shutdown();
}

/// fanart.tv down, or turning this client away (a revoked key), writes
/// nothing for fanart.tv and hands the show to TheTVDB, whose logo is drawn.
#[test]
fn a_fanart_tv_that_turns_us_away_hands_the_show_to_tvdb() {
    for status in [503, 401] {
        let http = FakeHttp::new();
        let (_dir, core, c) = common::open_core_with_http(http.clone());
        fanart_key(&core, Some("project"));
        let series = matched_with(&core, &[(LOGO_EN, "en")]);
        http.push_for("webservice.fanart.tv", status, "no");
        http.push_for("thetvdb.com/dereferrer/series/9000020", 200, series_page());
        http.push_for("thetvdb.com/artwork/7001", 200, artwork_page("Japanese"));
        http.push_for("thetvdb.com/artwork/7002", 200, artwork_page("English"));
        for url in [LOGO_JA, LOGO_EN] {
            http.push_for(url, 200, b"image".to_vec());
        }
        set_logo_language(&core, LogoLanguage::Japanese);

        let job =
            anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
        common::wait_job(&c, job);
        assert_eq!(
            count(
                &core,
                "SELECT count(*) FROM logo_asks WHERE source = 'fanart'"
            ),
            0,
            "an outage writes nothing for fanart.tv"
        );
        assert_eq!(
            count(
                &core,
                "SELECT count(*) FROM show_logos WHERE source = 'tvdb'"
            ),
            2
        );
        assert!(logo_is(&core, series, LOGO_JA));
        core.shutdown();
    }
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
    // fanart.tv and ani.zip each have both; the Japanese ones, which romaji
    // titles want, turned out to be pictures when they were cached.
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO anizip_shows (anilist_id, found, tvdb_id, fetched_at) VALUES ({SHOW}, 1, {TVDB}, {now});
                 INSERT INTO anizip_images (anilist_id, kind, url, lang, rank) VALUES
                    ({SHOW}, 'Clearlogo', '{LOGO_JA}', 'ja', 0), ({SHOW}, 'Clearlogo', '{LOGO_EN}', 'en', 1);
                 INSERT INTO show_logos (tvdb_id, source, url, lang, rank) VALUES
                    ({TVDB}, 'fanart', '{FANART_JA}', 'ja', 0), ({TVDB}, 'fanart', '{FANART_EN}', 'en', 1);
                 INSERT INTO images (url, path, bytes, fetched_at, used_at) VALUES
                    ('{LOGO_JA}', 'aa/ja.png', 5, {now}, {now}),
                    ('{LOGO_EN}', 'aa/en.png', 5, {now}, {now}),
                    ('{FANART_JA}', 'bb/ja.png', 5, {now}, {now}),
                    ('{FANART_EN}', 'bb/en.png', 5, {now}, {now});
                 INSERT INTO logo_checks (url, verdict, checked_at) VALUES
                    ('{LOGO_JA}', 0, {now}), ('{LOGO_EN}', 1, {now}),
                    ('{FANART_JA}', 0, {now}), ('{FANART_EN}', 1, {now});"
            ))?;
            Ok(())
        })
        .unwrap();
    assert!(logo_is(&core, series, FANART_EN));
    // Without fanart.tv's, ani.zip's pick passes over it too.
    core.store()
        .write(|c| {
            c.execute_batch("DELETE FROM show_logos;")?;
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

/// A TVmaze show names its own TheTVDB series (#1651), so the launch's walk
/// asks fanart.tv about it with no ani.zip in between, and the series page
/// draws the logo it answered with.
#[test]
fn a_tvmaze_show_asks_by_its_own_thetvdb_id_and_draws_the_logo() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, Some("project"));
    let src = fixtures::insert_source(&core, "/lib");
    let series = fixtures::insert_series(&core, src, SeriesKind::Show, "/lib/Toudai", "Toudai");
    let now = time::now_secs();
    core.store()
        .write(move |c| {
            c.execute_batch(&format!(
                "INSERT INTO tvmaze_shows (id, name, thetvdb, fetched_at, characters) VALUES (77, 'Toudai', {TVDB}, {now}, '[]');
                 UPDATE series SET provider = 'tvmaze', tvmaze_id = 77, confirmed = 1, matched_at = {now} WHERE id = {series};"
            ))?;
            Ok(())
        })
        .unwrap();
    http.push_for("webservice.fanart.tv/v3/tv/9000020", 200, fanart_reply());
    for url in [FANART_JA, FANART_EN] {
        http.push_for(url, 200, b"image".to_vec());
    }

    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(
        fanart_asks(&http),
        ["https://webservice.fanart.tv/v3/tv/9000020?api_key=project"]
    );
    set_logo_language(&core, LogoLanguage::English);
    assert!(logo_is(&core, series, FANART_EN));
    // Asked once: nothing is owed any more.
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    core.shutdown();
}

fn count(core: &Core, sql: &'static str) -> i64 {
    core.store()
        .read(move |c| Ok(c.query_row(sql, [], |r| r.get(0))?))
        .unwrap()
}

/// A series page TheTVDB refuses for good (410) is not asked again before
/// long; one it hides behind a bot check (403) writes nothing and leaves
/// TheTVDB alone for a while.
#[test]
fn a_refusal_is_not_asked_again_and_a_bot_check_pauses_the_asks() {
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, None);
    matched_with(&core, &[]);
    http.push_for("thetvdb.com/dereferrer", 410, "gone");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM logo_asks"), 1);
    assert_eq!(count(&core, "SELECT count(*) FROM show_logos"), 0);
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    core.shutdown();

    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, None);
    matched_with(&core, &[]);
    http.push_for("thetvdb.com/dereferrer", 403, "a bot check");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM logo_asks"), 0);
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
        fanart_key(&core, None);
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
        assert_eq!(count(&core, "SELECT count(*) FROM show_logos"), 2);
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
    fanart_key(&core, None);
    matched_with(&core, &[]);
    http.push_for(
        "thetvdb.com/dereferrer/series/9000020",
        200,
        r#"<div id="artwork-clearlogo"></div>"#,
    );
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    assert_eq!(count(&core, "SELECT count(*) FROM logo_asks"), 1);
    assert_eq!(count(&core, "SELECT count(*) FROM show_logos"), 0);
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);

    // Past `BARE_KEEP` and well inside `KEEP`: owed again.
    let back = BARE_KEEP + 86_400;
    assert!(back < KEEP);
    core.store()
        .write(move |c| {
            c.execute("UPDATE logo_asks SET fetched_at = fetched_at - ?1", [back])?;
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
    assert_eq!(count(&core, "SELECT count(*) FROM show_logos"), 2);
    core.shutdown();
}

/// A show with no logo anywhere that TheTVDB refuses for good (410) waits
/// the long `KEEP`, not `BARE_KEEP`, before it asks again.
#[test]
fn a_refused_show_with_no_logo_waits_the_long_keep() {
    use anibeam_core::metadata::logos::BARE_KEEP;
    let http = FakeHttp::new();
    let (_dir, core, c) = common::open_core_with_http(http.clone());
    fanart_key(&core, None);
    matched_with(&core, &[]);
    http.push_for("thetvdb.com/dereferrer", 410, "gone");
    let job = anibeam_core::metadata::logos::start(core.metadata()).expect("a show owed an ask");
    common::wait_job(&c, job);
    let back = BARE_KEEP + 86_400;
    core.store()
        .write(move |c| {
            c.execute("UPDATE logo_asks SET fetched_at = fetched_at - ?1", [back])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(anibeam_core::metadata::logos::start(core.metadata()), None);
    core.shutdown();
}
