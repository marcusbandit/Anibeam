mod common;
use common::started;

use std::fs;
use std::path::Path;

use anibeam_core::events::Collector;
use anibeam_core::transfer::format;
use anibeam_core::*;

/// The spec's own example document, version 1 as Electron wrote it.
const FIXTURE: &str = include_str!("../../host/fixtures/anibeam-export-v1.json");

fn summary_of(event: Event) -> ImportSummary {
    match event.body {
        EventBody::ImportFinished { summary } => summary,
        other => panic!("{other:?}"),
    }
}

/// The fixture with its paths moved into the test's own directory, and the
/// library it describes half on disk: Frieren has a file and the film is
/// there, `Some Unmatched Folder` never existed.
fn stage(dir: &Path) -> String {
    let lib = dir.join("anime");
    fs::create_dir_all(lib.join("Sousou no Frieren")).unwrap();
    fs::write(
        lib.join("Sousou no Frieren")
            .join("Sousou no Frieren - 01.mkv"),
        b"x",
    )
    .unwrap();
    fs::create_dir_all(lib.join("Movies")).unwrap();
    fs::write(lib.join("Movies").join("Perfect Blue (1997).mkv"), b"x").unwrap();
    // The paths as this platform writes them, escaped for JSON: on Windows a backslash
    // between every element, as an export made there would carry.
    let quoted = serde_json::to_string(lib.to_str().unwrap()).unwrap();
    let root = &quoted[1..quoted.len() - 1];
    let sep = if cfg!(windows) { "\\\\" } else { "/" };
    FIXTURE
        .replace(
            "/mnt/media/anime/Movies/",
            &format!("{root}{sep}Movies{sep}"),
        )
        .replace("/mnt/media/anime/", &format!("{root}{sep}"))
        .replace("/mnt/media/anime", root)
}

fn write_document(dir: &Path, name: &str, text: &str) -> String {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

fn metadata(core: &Core) -> Vec<MetadataRow> {
    match core
        .call(Call::ListMetadata {
            filter: MetadataFilter::All,
            query: String::new(),
            reveal_hidden: true,
        })
        .unwrap()
    {
        Reply::Metadata { rows, .. } => rows,
        other => panic!("{other:?}"),
    }
}

/// One column of the history tables, joined back to the path that owns it,
/// which is the only identity the document has.
fn rows(core: &Core, sql: &str) -> Vec<(String, String)> {
    core.store()
        .read(|c| {
            let mut stmt = c.prepare(sql)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap()
}

fn views(core: &Core) -> Vec<(String, String)> {
    rows(
        core,
        "SELECT s.path, v.episode_key FROM views v JOIN series s ON s.id = v.series_id ORDER BY s.path",
    )
}

fn completed(core: &Core) -> Vec<(String, String)> {
    rows(
        core,
        "SELECT s.path, c.episode_key FROM completed c JOIN series s ON s.id = c.series_id ORDER BY c.episode_key",
    )
}

fn resume_points(core: &Core) -> Vec<(String, String)> {
    rows(
        core,
        "SELECT s.path, r.episode_key FROM resume_points r JOIN series s ON s.id = r.series_id ORDER BY r.episode_key",
    )
}

#[test]
fn the_spec_document_imports_and_a_second_import_changes_nothing() {
    let (dir, core, c) = common::open_core();
    let path = write_document(dir.path(), "anibeam-export.json", &stage(dir.path()));

    let job = started(&core, Call::Import { path: path.clone() });
    let done = common::wait_job(&c, job);
    assert_eq!(done.level, Level::Info);
    assert_eq!(
        done.message,
        "imported: 1 sources, 3 series, 2 matches, 1 views, 1 completed, 0 taken back, 2 resume points, 1 accounts, 0 fixes, 1 fields ignored"
    );
    let summary = summary_of(done);
    assert_eq!(summary.sources_added, 1);
    assert_eq!(summary.sources_unavailable, 0);
    assert_eq!(summary.series_created, 3);
    assert_eq!(summary.matches_applied, 2);
    assert_eq!(summary.views_merged, 1);
    assert_eq!(summary.completed_merged, 1);
    assert_eq!(summary.resume_points_merged, 2);
    assert_eq!(summary.accounts_imported, 1);
    // There is no TMDB in the native line: the key is read, ignored and
    // named, rather than dropped in silence.
    assert_eq!(summary.fields_ignored, vec!["keys.tmdb".to_string()]);

    // The import speaks for what it touched, so a shell redraws without a
    // call of its own.
    assert!(c.bodies().iter().any(
        |b| matches!(b, EventBody::SourceChanged { source } if source.path.ends_with("anime"))
    ));
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::SeriesChanged { series } if series.len() == 3))
    );
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::TrackersChanged { .. }))
    );
    assert!(
        c.bodies()
            .iter()
            .any(|b| matches!(b, EventBody::PreferencesChanged { .. }))
    );

    let rows = metadata(&core);
    assert_eq!(rows.len(), 3);
    let frieren = rows
        .iter()
        .find(|r| r.series.path.ends_with("Sousou no Frieren"))
        .unwrap();
    assert_eq!(
        frieren.series.match_info,
        Some(MatchInfo {
            provider: Provider::Anilist,
            anilist_id: Some(154587),
            mal_id: Some(52991),
            tmdb_id: None,
            tmdb_kind: None,
            tvmaze_id: None,
            confirmed: true
        })
    );
    assert!(!frieren.series.missing && !frieren.series.hidden);

    let film = rows
        .iter()
        .find(|r| r.series.kind == SeriesKind::Movie)
        .unwrap();
    assert!(film.series.path.ends_with("Perfect Blue (1997).mkv"));
    assert_eq!(
        film.series.match_info,
        Some(MatchInfo {
            provider: Provider::Tmdb,
            anilist_id: None,
            mal_id: None,
            tmdb_id: Some(10494),
            tmdb_kind: Some(TmdbKind::Movie),
            tvmaze_id: None,
            confirmed: true
        })
    );

    // A path that was never there is the same missing state a scan leaves,
    // and it waits for the scan that finds its files.
    let unmatched = rows
        .iter()
        .find(|r| r.series.path.ends_with("Some Unmatched Folder"))
        .unwrap();
    assert!(
        unmatched.series.hidden
            && unmatched.series.missing
            && unmatched.series.match_info.is_none()
    );

    match core.call(Call::GetTrackers).unwrap() {
        Reply::Trackers { state } => {
            assert!(state.anilist.connected);
            assert_eq!(state.anilist.username.as_deref(), Some("bandit"));
            assert_eq!(state.anilist.client_id, "12345");
            assert_eq!(state.main, Tracker::Anilist);
            assert!(!state.mal.connected);
        }
        other => panic!("{other:?}"),
    }

    assert_eq!(views(&core).len(), 1);
    assert_eq!(views(&core)[0].1, "12");
    assert_eq!(completed(&core)[0].1, "12");
    // One resume point by series and episode, one by the file it belongs
    // to, which lands on the series that owns the file under its own name.
    let points = resume_points(&core);
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].1, "13");
    assert!(points[0].0.ends_with("Sousou no Frieren"));
    assert_eq!(points[1].1, "NCOP1.mkv");
    assert!(points[1].0.ends_with("Sousou no Frieren"));

    match core.call(Call::GetPreferences).unwrap() {
        Reply::Preferences { preferences } => assert_eq!(
            preferences,
            Preferences {
                title_language: TitleLanguage::Romaji,
                library_tab: Tab::All,
                library_sort: Sort::Alpha,
                library_direction: Direction::Asc,
                feed_sort: FeedSort::Recent,
                library_show_watched: false,
                library_arrange: Arrange::Flat,
                library_group_franchises: true,
                share_over_tailscale: false,
                share_on_home_network: false,
                stream_over_tailscale: true,
                tailnet_switched_off: Vec::new(),
                tailnet_owner: String::new(),
                on_hold_auto: true,
                on_hold_days: ON_HOLD_DAYS,
                discord_presence: false,
                calendar_feed: false,
                episode_notifications: true,
                home_hide_empty_days: false,
                home_recommended: RecommendedScope::All,
                room_name: String::new(),
                room_relay: ROOM_RELAY.to_string(),
                series_logos: true,
                logo_language: LogoLanguage::Titles,
                usage_log: true,
                track_update_after_watching: true,
                track_open_menu_on_add: true,
                track_show_airing_time: true,
                browse_show_recommended: true,
            }
        ),
        other => panic!("{other:?}"),
    }

    // Merge, file wins, nothing deleted: the same file again is no change
    // at all, and it says so.
    let job = started(&core, Call::Import { path });
    let again = summary_of(common::wait_job(&c, job));
    assert_eq!(again.sources_added, 0);
    assert_eq!(again.sources_unavailable, 0);
    assert_eq!(again.series_created, 0);
    assert_eq!(again.matches_applied, 0);
    assert_eq!(again.views_merged, 0);
    assert_eq!(again.completed_merged, 0);
    assert_eq!(again.resume_points_merged, 0);
    assert_eq!(again.accounts_imported, 0);
    assert_eq!(again.fields_ignored, vec!["keys.tmdb".to_string()]);
    // The watch log holds the imported finish once, however often the file comes in.
    assert_eq!(
        crate::rows(
            &core,
            "SELECT c.episode_key, w.how FROM watch_log w JOIN completed c
               ON c.series_id = w.series_id AND c.episode_key = w.episode_key AND c.at = w.at"
        ),
        vec![(completed(&core)[0].1.clone(), "imported".to_string())]
    );
    assert_eq!(metadata(&core).len(), 3);
}

#[test]
fn a_private_export_round_trips_into_a_fresh_core() {
    let (dir, core, c) = common::open_core();
    let path = write_document(dir.path(), "anibeam-export.json", &stage(dir.path()));
    let job = started(&core, Call::Import { path });
    common::wait_job(&c, job);

    // The two things version 2 added: a track choice, which describes the
    // files rather than the match, and the auto-skip toggles.
    let frieren = metadata(&core)
        .into_iter()
        .find(|r| r.series.path.ends_with("Sousou no Frieren"))
        .unwrap()
        .series
        .id;
    let audio = TrackRef {
        kind: TrackKind::Embedded,
        language: Some("ja".to_string()),
        title: None,
        forced: false,
        nth: 0,
    };
    core.call(Call::SetTrackChoice {
        series: frieren,
        audio: Some(audio.clone()),
        subtitle: Some(SubtitleChoice::Off),
    })
    .unwrap();
    let preferences = Preferences {
        title_language: TitleLanguage::English,
        library_tab: Tab::Movies,
        library_sort: Sort::MyScore,
        library_direction: Direction::Desc,
        feed_sort: FeedSort::Upcoming,
        library_show_watched: false,
        // Neither toggle is in the export format, so both stay at the
        // fresh core's defaults for the round trip to compare equal.
        library_arrange: Arrange::Flat,
        library_group_franchises: true,
        share_over_tailscale: false,
        share_on_home_network: false,
        stream_over_tailscale: true,
        tailnet_switched_off: Vec::new(),
        tailnet_owner: String::new(),
        on_hold_auto: true,
        on_hold_days: ON_HOLD_DAYS,
        discord_presence: false,
        calendar_feed: false,
        episode_notifications: true,
        home_hide_empty_days: false,
        home_recommended: RecommendedScope::All,
        room_name: String::new(),
        room_relay: ROOM_RELAY.to_string(),
        series_logos: true,
        logo_language: LogoLanguage::Titles,
        usage_log: true,
        track_update_after_watching: true,
        track_open_menu_on_add: true,
        track_show_airing_time: true,
        browse_show_recommended: true,
    };
    core.call(Call::SetPreferences {
        preferences: preferences.clone(),
    })
    .unwrap();
    core.call(Call::SetAutoSkip {
        intro: true,
        outro: false,
    })
    .unwrap();

    let out = dir.path().join("anibeam-export-full.json");
    let out_path = out.to_string_lossy().into_owned();
    let job = started(
        &core,
        Call::Export {
            path: out_path.clone(),
            private: true,
        },
    );
    let done = common::wait_job(&c, job);
    assert_eq!(done.level, Level::Info);
    assert!(
        matches!(&done.body, EventBody::ExportFinished { path } if *path == out_path),
        "{done:?}"
    );
    assert!(!dir.path().join("anibeam-export-full.json.tmp").exists());

    let (doc, ignored) = format::parse(&fs::read(&out).unwrap()).unwrap();
    assert!(ignored.is_empty(), "{ignored:?}");
    assert_eq!((doc.format.as_str(), doc.version), (format::FORMAT, 2));
    assert_eq!(doc.exported_by.line, "native");
    assert_eq!(doc.exported_by.app, "anibeam");
    assert!(doc.private);
    assert!(doc.exported_at.ends_with('Z'), "{}", doc.exported_at);
    assert_eq!(doc.series.len(), 3);
    assert_eq!(
        doc.series[0].track_choice,
        Some(TrackChoice {
            audio: Some(audio),
            subtitle: Some(SubtitleChoice::Off)
        })
    );
    // No TMDB key to carry, so nothing here is ignored on the way back in.
    assert_eq!(doc.keys, Some(serde_json::json!({})));
    let prefs = doc.preferences.as_ref().unwrap();
    assert_eq!(prefs.title_language, "english");
    assert_eq!(
        prefs.auto_skip,
        Some(AutoSkip {
            intro: true,
            outro: false
        })
    );
    assert_eq!(
        doc.accounts
            .as_ref()
            .unwrap()
            .anilist
            .as_ref()
            .unwrap()
            .access_token,
        "eyJ..."
    );
    assert!(doc.accounts.as_ref().unwrap().mal.is_none());

    // The checkbox is the only guard there is, so the unticked export has
    // to carry none of it.
    let library = dir.path().join("anibeam-export-library.json");
    let job = started(
        &core,
        Call::Export {
            path: library.to_string_lossy().into_owned(),
            private: false,
        },
    );
    common::wait_job(&c, job);
    let (library, _) = format::parse(&fs::read(&library).unwrap()).unwrap();
    assert!(!library.private);
    assert_eq!(library.series.len(), 3);
    assert!(
        library.accounts.is_none()
            && library.keys.is_none()
            && library.history.is_none()
            && library.preferences.is_none()
    );

    let (_dir2, fresh, c2) = common::open_core();
    let job = started(&fresh, Call::Import { path: out_path });
    let summary = summary_of(common::wait_job(&c2, job));
    assert_eq!(summary.sources_added, 1);
    assert_eq!(summary.series_created, 3);
    assert_eq!(summary.matches_applied, 2);
    assert_eq!(summary.views_merged, 1);
    assert_eq!(summary.completed_merged, 1);
    assert_eq!(summary.resume_points_merged, 2);
    assert_eq!(summary.accounts_imported, 1);
    assert!(
        summary.fields_ignored.is_empty(),
        "{:?}",
        summary.fields_ignored
    );

    assert_eq!(
        metadata(&fresh)
            .iter()
            .map(|r| r.series.path.clone())
            .collect::<Vec<_>>(),
        metadata(&core)
            .iter()
            .map(|r| r.series.path.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(views(&fresh), views(&core));
    assert_eq!(completed(&fresh), completed(&core));
    assert_eq!(resume_points(&fresh), resume_points(&core));
    assert!(
        matches!(fresh.call(Call::GetPreferences).unwrap(), Reply::Preferences { preferences: p } if p == preferences)
    );
    assert!(
        matches!(fresh.call(Call::GetSettings).unwrap(), Reply::Settings { settings } if settings.auto_skip == AutoSkip { intro: true, outro: false })
    );
    assert!(
        matches!(fresh.call(Call::GetTrackers).unwrap(), Reply::Trackers { state } if state.anilist.connected)
    );
}

/// A view or a completed extra has no episode number to key by, so the
/// document keys it by its file, the way a resume point does; reading it
/// back as episode 0 would point "last watched" at an episode that is not
/// there, and merge every finished extra into one.
#[test]
fn an_extra_round_trips_by_its_file() {
    let (dir, core, c) = common::open_core();
    let path = write_document(dir.path(), "anibeam-export.json", &stage(dir.path()));
    let job = started(&core, Call::Import { path });
    common::wait_job(&c, job);
    core.store()
        .write(|c| {
            c.execute("UPDATE views SET episode_key = 'NCOP1.mkv'", [])?;
            // Two extras finished on the same show: as episode 0 both
            // would land on one key and merge.
            c.execute(
                "INSERT INTO completed (series_id, episode_key, at)
                 SELECT series_id, k, at FROM views, (SELECT 'NCOP1.mkv' AS k UNION SELECT 'NCED1.mkv')",
                [],
            )?;
            Ok(())
        })
        .unwrap();

    let out = dir.path().join("anibeam-export-full.json");
    let out_path = out.to_string_lossy().into_owned();
    let job = started(
        &core,
        Call::Export {
            path: out_path.clone(),
            private: true,
        },
    );
    common::wait_job(&c, job);

    let (_dir2, fresh, c2) = common::open_core();
    let job = started(&fresh, Call::Import { path: out_path });
    let summary = summary_of(common::wait_job(&c2, job));
    assert_eq!(summary.views_merged, 1);
    assert!(
        summary.fields_ignored.is_empty(),
        "{:?}",
        summary.fields_ignored
    );
    let viewed = views(&fresh);
    assert_eq!(viewed, views(&core));
    assert_eq!(viewed[0].1, "NCOP1.mkv");
    let done = completed(&fresh);
    assert_eq!(done, completed(&core));
    assert!(done.iter().any(|(_, k)| k == "NCED1.mkv"), "{done:?}");
    assert!(done.iter().all(|(_, k)| k != "0"), "{done:?}");
}

/// One column of `files` for the file whose path ends this way.
fn file_column(core: &Core, column: &str, tail: &str) -> Option<f64> {
    core.store()
        .read(|c| {
            Ok(c.query_row(
                &format!("SELECT {column} FROM files WHERE path LIKE ?1"),
                [format!("%{tail}")],
                |r| r.get::<_, Option<f64>>(0),
            )?)
        })
        .unwrap()
}

/// Completed history on Frieren under `key`, written straight to the table.
fn complete_frieren(core: &Core, key: &str) {
    let key = key.to_string();
    core.store()
        .write(move |c| {
            c.execute(
                "INSERT INTO completed (series_id, episode_key, at)
                 SELECT id, ?1, 1 FROM series WHERE path LIKE '%Sousou no Frieren'",
                [&key],
            )?;
            Ok(())
        })
        .unwrap();
}

/// A library that already holds the fixed file takes the fix in the import
/// itself, with no rescan behind it: the row reads the fix when the job
/// ends, the history on the old key moves before the document's history
/// lands on the new one, the summary counts it, and the same file twice
/// applies nothing (#434).
#[test]
fn an_import_applies_its_fixes_to_files_already_there() {
    let (dir, core, c) = common::open_core();
    let staged = write_document(dir.path(), "anibeam-export.json", &stage(dir.path()));
    let job = started(
        &core,
        Call::Import {
            path: staged.clone(),
        },
    );
    common::wait_job(&c, job);
    let job = started(&core, Call::Scan { source: None });
    common::wait_job(&c, job);
    let frieren = metadata(&core)
        .into_iter()
        .find(|r| r.series.path.ends_with("Sousou no Frieren"))
        .unwrap()
        .series
        .id;
    let file = file_column(&core, "id", "Sousou no Frieren - 01.mkv").unwrap() as u64;
    let thirteen = FileReading::Episode {
        number: 13.0,
        season: None,
    };
    core.call(Call::FixFiles {
        series: frieren,
        fixes: vec![FileFix {
            file,
            reading: Some(thirteen.clone()),
        }],
    })
    .unwrap();
    complete_frieren(&core, "13");
    let out = dir.path().join("anibeam-export-library.json");
    let out_path = out.to_string_lossy().into_owned();
    let job = started(
        &core,
        Call::Export {
            path: out_path.clone(),
            private: false,
        },
    );
    common::wait_job(&c, job);

    // The same files, read as episode 1, with history on that key.
    let (_dir2, target, c2) = common::open_core();
    let job = started(
        &target,
        Call::Import {
            path: staged.clone(),
        },
    );
    common::wait_job(&c2, job);
    let job = started(&target, Call::Scan { source: None });
    common::wait_job(&c2, job);
    assert_eq!(
        file_column(&target, "number", "Sousou no Frieren - 01.mkv"),
        Some(1.0)
    );
    complete_frieren(&target, "1");

    let job = started(
        &target,
        Call::Import {
            path: out_path.clone(),
        },
    );
    let done = common::wait_job(&c2, job);
    assert!(done.message.contains(", 1 fixes,"), "{}", done.message);
    assert_eq!(summary_of(done).fixes_applied, 1);
    assert_eq!(
        file_column(&target, "number", "Sousou no Frieren - 01.mkv"),
        Some(13.0)
    );
    let keys: Vec<String> = completed(&target)
        .into_iter()
        .filter(|(p, _)| p.ends_with("Sousou no Frieren"))
        .map(|(_, k)| k)
        .collect();
    assert!(keys.contains(&"13".to_string()), "{keys:?}");
    assert!(!keys.contains(&"1".to_string()), "{keys:?}");
    // No rescan was started for it.
    assert!(
        !c2.events()
            .iter()
            .skip_while(|e| e.job.as_ref().is_none_or(|j| j.id != job))
            .any(|e| e.job.as_ref().is_some_and(|j| j.kind == JobKind::Scan))
    );

    let job = started(
        &target,
        Call::Import {
            path: out_path.clone(),
        },
    );
    assert_eq!(summary_of(common::wait_job(&c2, job)).fixes_applied, 0);

    // A fix whose `was` did not come along keeps what this library's scan
    // read as its undo, not the fix itself.
    let bare = fs::read_to_string(&out).unwrap();
    let mut doc: serde_json::Value = serde_json::from_str(&bare).unwrap();
    for series in doc["series"].as_array_mut().unwrap() {
        // `get_mut`, since indexing would add a null `fixes` to every other show.
        let fixes = series.get_mut("fixes").and_then(|f| f.as_array_mut());
        for fix in fixes.into_iter().flatten() {
            fix.as_object_mut().unwrap().remove("was");
        }
    }
    let wasless = write_document(dir.path(), "wasless.json", &doc.to_string());
    let (_dir3, third, c3) = common::open_core();
    let job = started(&third, Call::Import { path: staged });
    common::wait_job(&c3, job);
    let job = started(&third, Call::Scan { source: None });
    common::wait_job(&c3, job);
    let job = started(&third, Call::Import { path: wasless });
    assert_eq!(summary_of(common::wait_job(&c3, job)).fixes_applied, 1);
    let stored = rows(&third, "SELECT reading, was FROM file_fixes");
    assert_eq!(stored.len(), 1, "{stored:?}");
    assert_eq!(
        serde_json::from_str::<FileReading>(&stored[0].0).unwrap(),
        thirteen
    );
    assert_eq!(
        serde_json::from_str::<FileReading>(&stored[0].1).unwrap(),
        FileReading::Episode {
            number: 1.0,
            season: None
        }
    );
}

#[test]
fn a_newer_document_and_an_unreadable_one_fail_at_once() {
    let (dir, core, _c) = common::open_core();
    let newer = write_document(
        dir.path(),
        "v3.json",
        &FIXTURE.replace("\"version\": 1", "\"version\": 3"),
    );
    assert!(matches!(
        core.call(Call::Import { path: newer }),
        Err(CoreError::Version {
            found: 3,
            supported: 2
        })
    ));

    let missing = dir
        .path()
        .join("not-here.json")
        .to_string_lossy()
        .into_owned();
    assert!(
        matches!(core.call(Call::Import { path: missing }), Err(CoreError::Invalid { field, .. }) if field == "path")
    );
}

/// An export of three shows in `lib`, made without the sign-ins switch: a match made by
/// hand, a hidden show with a track choice and a count set by hand, and a fixed file.
fn library_export(lib: &Path) -> String {
    let at = |name: &str| lib.join(name).to_string_lossy().into_owned();
    serde_json::json!({
        "format": "anibeam-export",
        "version": 2,
        "exportedAt": "2026-12-31T12:00:00Z",
        "exportedBy": { "app": "anibeam", "line": "native", "version": "2.7.0" },
        "private": false,
        "sources": [{ "path": lib.to_string_lossy() }],
        "series": [
            {
                "kind": "series", "path": at("Matched"), "title": "Matched", "hidden": false,
                "match": { "provider": "anilist", "anilistId": 154587, "malId": 52991 }
            },
            {
                "kind": "series", "path": at("Hidden"), "title": "Hidden", "hidden": true,
                "match": { "provider": "tvmaze", "tvmazeId": 7 },
                "trackChoice": { "audio": null, "subtitle": "Off" },
                "episodesSet": 24, "episodesSetSeason": 2
            },
            {
                "kind": "series", "path": at("Fixed"), "title": "Fixed", "hidden": true, "match": null,
                "fixes": [{
                    "path": "Fixed - 01.mkv",
                    "reading": { "Episode": { "number": 13.0, "season": null } }
                }]
            }
        ]
    })
    .to_string()
}

/// What the export said about each show, whether it is missing, and how many files it has.
fn imported(core: &Core) -> Vec<String> {
    core.store()
        .read(|c| {
            let mut stmt = c.prepare(
                "SELECT concat_ws(' ', folder_name, provider, anilist_id, mal_id, tvmaze_id, 'hidden', hidden,
                                  track_choice IS NOT NULL, episodes_set, episodes_set_season,
                                  'missing', missing_since IS NOT NULL,
                                  'files', (SELECT count(*) FROM files f WHERE f.series_id = s.id))
                 FROM series s ORDER BY folder_name",
            )?;
            let rows = stmt
                .query_map([], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap()
}

fn imported_shows(missing: u8, files: u8) -> [String; 3] {
    [
        format!("Fixed hidden 1 0 missing {missing} files {files}"),
        format!("Hidden tvmaze 7 hidden 1 1 24 2 missing {missing} files {files}"),
        format!("Matched anilist 154587 52991 hidden 0 0 missing {missing} files {files}"),
    ]
}

fn scan_all(core: &Core, c: &Collector) {
    let job = started(core, Call::Scan { source: None });
    common::wait_job(c, job);
}

/// Each show's file has a size of its own, as files do: one that goes while another show has
/// the same file would be that show under a new name (#2146).
fn put_episode(lib: &Path, show: &str) {
    fs::create_dir_all(lib.join(show)).unwrap();
    let size = show.bytes().map(usize::from).sum();
    let file = lib.join(show).join(format!("{show} - 01.mkv"));
    fs::write(file, vec![b'x'; size]).unwrap();
}

/// #2238: an import before the videos are in place. Until a show's folder has been found
/// once, no scan takes the show or anything the export said about it: not one that finds
/// another show, not one of an empty source, not one of the show alone, and not
/// one that finds its folder with no video in it yet.
#[test]
fn an_imported_show_waits_for_its_files_through_every_scan() {
    for beside in [Some("Another"), None] {
        let (dir, core, c) = common::open_core();
        let lib = dir.path().join("anime");
        fs::create_dir_all(&lib).unwrap();
        if let Some(other) = beside {
            put_episode(&lib, other);
        }
        let path = write_document(dir.path(), "export.json", &library_export(&lib));
        let job = started(&core, Call::Import { path });
        assert_eq!(summary_of(common::wait_job(&c, job)).series_created, 3);
        // The import scans the show with the fix by itself.
        common::wait_for(
            &c,
            |e| matches!(e.body, EventBody::ScanFinished { .. }),
            std::time::Duration::from_secs(30),
        );
        let shows = |core: &Core| {
            let mut rows = imported(core);
            rows.retain(|r| !r.starts_with("Another"));
            rows
        };
        assert_eq!(shows(&core), imported_shows(1, 0));

        for _ in 0..2 {
            scan_all(&core, &c);
            assert_eq!(shows(&core), imported_shows(1, 0));
        }
        for row in metadata(&core).iter().filter(|r| r.series.missing) {
            let series = row.series.id;
            let job = started(&core, Call::RescanSeries { series });
            common::wait_job(&c, job);
        }
        assert_eq!(shows(&core), imported_shows(1, 0));

        for show in ["Matched", "Hidden", "Fixed"] {
            fs::create_dir_all(lib.join(show)).unwrap();
        }
        scan_all(&core, &c);
        assert_eq!(shows(&core), imported_shows(1, 0));

        for show in ["Matched", "Hidden", "Fixed"] {
            put_episode(&lib, show);
        }
        scan_all(&core, &c);
        assert_eq!(shows(&core), imported_shows(0, 1));
        assert_eq!(file_column(&core, "number", "Fixed - 01.mkv"), Some(13.0));
    }
}

/// #2238: a folder that is there with no video in it when the export is imported, as in
/// the middle of a copy, is no found show either. In a source with nothing else it
/// does not pass for a show the source held, which would make the source unavailable.
#[test]
fn an_imported_show_waits_in_a_folder_with_no_video_yet() {
    for beside in [Some("Another"), None] {
        let (dir, core, c) = common::open_core();
        let lib = dir.path().join("anime");
        fs::create_dir_all(lib.join("Hidden")).unwrap();
        if let Some(other) = beside {
            put_episode(&lib, other);
        }
        let path = write_document(dir.path(), "export.json", &library_export(&lib));
        let job = started(&core, Call::Import { path });
        common::wait_job(&c, job);
        scan_all(&core, &c);
        assert!(imported(&core).contains(&imported_shows(1, 0)[1]));
        put_episode(&lib, "Hidden");
        scan_all(&core, &c);
        assert!(imported(&core).contains(&imported_shows(0, 1)[1]));
        assert!(
            !c.bodies()
                .iter()
                .any(|b| matches!(b, EventBody::SourceChanged { source } if !source.available))
        );
    }
}

/// #2238: a show in two season folders, each matched by hand. The first one alone reads as
/// the show itself, with its match, and takes the match along when the second one arrives.
#[test]
fn an_imported_season_keeps_its_match_while_the_next_is_on_its_way() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("anime");
    fs::create_dir_all(&lib).unwrap();
    let at = |name: &str| lib.join("Show").join(name).to_string_lossy().into_owned();
    let season = |n: u64| {
        serde_json::json!({
            "kind": "series", "title": format!("Show {n}"), "hidden": false,
            "path": at(&format!("Season {n}")),
            "match": { "provider": "anilist", "anilistId": 100 + n, "malId": null }
        })
    };
    let mut doc: serde_json::Value = serde_json::from_str(&library_export(&lib)).unwrap();
    doc["series"] = serde_json::json!([season(1), season(2)]);
    let path = write_document(dir.path(), "export.json", &doc.to_string());
    let job = started(&core, Call::Import { path });
    common::wait_job(&c, job);
    let put_season = |n: u64| {
        let folder = lib.join("Show").join(format!("Season {n}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(format!("Show S0{n}E01.mkv")), b"x").unwrap();
        for _ in 0..2 {
            scan_all(&core, &c);
        }
    };
    let present = || {
        rows(
            &core,
            "SELECT path, CAST(anilist_id AS TEXT) FROM series WHERE missing_since IS NULL ORDER BY path",
        )
    };
    put_season(1);
    let show = lib.join("Show").to_string_lossy().into_owned();
    assert_eq!(present(), [(show, "101".to_string())]);
    put_season(2);
    assert_eq!(
        present(),
        [
            (at("Season 1"), "101".to_string()),
            (at("Season 2"), "102".to_string())
        ]
    );
}

/// #2238: a library scanned before the import has another show in the folder than the export
/// was made of. The match and the history of the export's do not go with it at the split.
#[test]
fn an_imported_match_and_history_stay_off_another_shows_folder() {
    for (with_match, with_history) in [(true, true), (false, true), (false, false)] {
        let (dir, core, c) = common::open_core();
        let lib = dir.path().join("anime");
        let put = |show: &str| {
            let folder = lib.join("Gundam").join(show);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(format!("{show} - 01.mkv")), b"x").unwrap();
        };
        put("Seed");
        core.call(Call::AddSource {
            path: lib.to_string_lossy().into_owned(),
        })
        .unwrap();
        scan_all(&core, &c);

        let show = lib.join("Gundam").to_string_lossy().into_owned();
        let mut doc: serde_json::Value = serde_json::from_str(&library_export(&lib)).unwrap();
        doc["series"] = serde_json::json!([{
            "kind": "series", "title": "Gundam", "hidden": true, "path": show,
            "match": with_match.then(|| serde_json::json!({ "provider": "anilist", "anilistId": 101, "malId": null }))
        }]);
        if with_history {
            doc["history"] = serde_json::json!({
                "views": [{ "series": show, "lastEpisode": 1, "at": "2026-12-30T12:00:00Z" }]
            });
        }
        let viewed = Vec::from_iter(with_history.then(|| (show.clone(), "1".to_string())));
        let path = write_document(dir.path(), "export.json", &doc.to_string());
        let job = started(&core, Call::Import { path });
        common::wait_job(&c, job);
        assert_eq!(views(&core), viewed);

        scan_all(&core, &c);
        put("Zeta");
        scan_all(&core, &c);
        assert_eq!(views(&core), viewed);
        let matched = rows(
            &core,
            "SELECT path, CAST(anilist_id AS TEXT) FROM series WHERE anilist_id IS NOT NULL",
        );
        let hidden = rows(&core, "SELECT 'hidden', path FROM series WHERE hidden = 1");
        assert!(hidden.iter().all(|(_, path)| *path == show), "{hidden:?}");
        let expected = with_match.then(|| (show, "101".to_string()));
        assert_eq!(matched, Vec::from_iter(expected));
    }
}

/// #2238: an import into a library that lists the show already, on a drive that has not
/// got it any more, waits for it as well.
#[test]
fn an_import_keeps_a_listed_show_whose_folder_is_gone() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("anime");
    put_episode(&lib, "Another");
    put_episode(&lib, "Matched");
    let path = write_document(dir.path(), "export.json", &library_export(&lib));
    core.call(Call::AddSource {
        path: lib.to_string_lossy().into_owned(),
    })
    .unwrap();
    scan_all(&core, &c);
    fs::remove_dir_all(lib.join("Matched")).unwrap();
    let job = started(&core, Call::Import { path });
    common::wait_job(&c, job);
    scan_all(&core, &c);
    assert!(imported(&core).contains(&imported_shows(1, 0)[2]));
}

/// #2238: a match imported onto a show that is on disk under a release's folder stays in the
/// library when the show is split, and goes when the show is deleted before that.
#[test]
fn an_imported_match_on_a_listed_show_is_kept_at_a_split() {
    for is_split in [true, false] {
        let (dir, core, c) = common::open_core();
        let lib = dir.path().join("anime");
        let show = lib.join("Show");
        let put = |folder: &str, file: &str| {
            fs::create_dir_all(show.join(folder)).unwrap();
            fs::write(show.join(folder).join(file), file).unwrap();
        };
        put("Show S01 1080p", "Show S01E01.mkv");
        put_episode(&lib, "Another");
        core.call(Call::AddSource {
            path: lib.to_string_lossy().into_owned(),
        })
        .unwrap();
        scan_all(&core, &c);
        let mut doc: serde_json::Value = serde_json::from_str(&library_export(&lib)).unwrap();
        doc["series"] = serde_json::json!([{
            "kind": "series", "title": "Show", "hidden": false, "path": show.to_string_lossy(),
            "match": { "provider": "anilist", "anilistId": 101, "malId": null }
        }]);
        let path = write_document(dir.path(), "export.json", &doc.to_string());
        let job = started(&core, Call::Import { path });
        common::wait_job(&c, job);
        if is_split {
            put("Season 2", "Show S02E01 longer.mkv");
        } else {
            fs::remove_dir_all(&show).unwrap();
        }
        for _ in 0..2 {
            scan_all(&core, &c);
        }
        let matched = rows(
            &core,
            "SELECT path, CAST(missing_since IS NOT NULL AS TEXT) FROM series WHERE anilist_id = 101",
        );
        let expected = is_split.then(|| (show.to_string_lossy().into_owned(), "1".to_string()));
        assert_eq!(matched, Vec::from_iter(expected));
    }
}

/// #2238: the wait ends when the show is found: deleted after that, it goes as any show
/// nothing tracks does. Forget takes one that still waits, and a second import of the same
/// file starts the wait again.
#[test]
fn an_imported_show_found_once_goes_with_its_folder() {
    let (dir, core, c) = common::open_core();
    let lib = dir.path().join("anime");
    put_episode(&lib, "Another");
    put_episode(&lib, "Matched");
    let path = write_document(dir.path(), "export.json", &library_export(&lib));
    let job = started(&core, Call::Import { path: path.clone() });
    common::wait_job(&c, job);
    scan_all(&core, &c);
    assert!(imported(&core).contains(&imported_shows(0, 1)[2]));

    fs::remove_dir_all(lib.join("Matched")).unwrap();
    scan_all(&core, &c);
    let names = |core: &Core| -> Vec<String> {
        let first = |r: String| r.split(' ').next().unwrap().to_string();
        imported(core).into_iter().map(first).collect()
    };
    assert_eq!(names(&core), ["Another", "Fixed", "Hidden"]);

    let hidden = metadata(&core)
        .into_iter()
        .find(|r| r.series.path.ends_with("Hidden"))
        .unwrap();
    core.call(Call::ForgetSeries {
        series: hidden.series.id,
    })
    .unwrap();
    assert_eq!(names(&core), ["Another", "Fixed"]);

    let job = started(&core, Call::Import { path });
    common::wait_job(&c, job);
    scan_all(&core, &c);
    assert_eq!(names(&core), ["Another", "Fixed", "Hidden", "Matched"]);
}
