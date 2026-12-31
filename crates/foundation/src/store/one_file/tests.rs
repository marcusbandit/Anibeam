//! Every version there has been, moved to three databases with nothing lost.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, params_from_iter};

use super::super::Store;
use super::super::migrations::{MIGRATIONS, ONE_FILE, SCHEMA_VERSION};
use super::*;

const ROWS: i64 = 3;

/// The schema each stable release shipped with. Every nightly between them is a version in
/// between, and the test goes through them all.
const RELEASES: [(&str, usize); 10] = [
    ("2.0.0", 2),
    ("2.1.0", 6),
    ("Android 2.0.0", 7),
    ("2.2.0", 8),
    ("2.3.1", 10),
    ("Android 2.4.0", 12),
    ("2.4.0", 22),
    ("2.5.0", 25),
    ("2.5.1", 25),
    ("2.6.0", 32),
];

fn tables(c: &Connection, schema: &str) -> Vec<String> {
    c.prepare(&format!(
        "SELECT name FROM {schema}.sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    ))
    .unwrap()
    .query_map([], |r| r.get(0))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

/// Three rows in every table the version has, every column filled, ids 1 to 3 wherever one
/// row names another.
fn fill(c: &Connection) {
    c.pragma_update(None, "foreign_keys", "OFF").unwrap();
    for table in tables(c, "main") {
        let points_at: HashMap<String, String> = c
            .prepare("SELECT \"from\", \"table\" FROM pragma_foreign_key_list(?1)")
            .unwrap()
            .query_map([&table], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let columns: Vec<(String, String)> = c
            .prepare("SELECT name, type FROM pragma_table_info(?1)")
            .unwrap()
            .query_map([&table], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for n in 1..=ROWS {
            let values = columns.iter().map(|(name, kind)| {
                match (table.as_str(), name.as_str()) {
                    // The owner's rows are in a table of their own.
                    ("profile_local_entries", "profile_id") => return Value::Integer(2),
                    (_, "profile_id") => return Value::Integer(1),
                    ("series", "kind") => return Value::Text("show".into()),
                    ("series", "provider") => return Value::Text("anilist".into()),
                    ("files", "kind") => return Value::Text("episode".into()),
                    ("watch_log", "how") => return Value::Text("played".into()),
                    ("anilist_media", "media_type") => return Value::Text("ANIME".into()),
                    ("anilist_media", "duration") => return Value::Integer(24),
                    (_, "episode_key") => return Value::Text(n.to_string()),
                    (_, "at" | "removed_at") => return Value::Integer(1_700_000_000 + n),
                    _ => {}
                }
                if points_at.contains_key(name) {
                    return Value::Integer(n);
                }
                match kind.as_str() {
                    "INTEGER" => Value::Integer(n),
                    "REAL" => Value::Real(n as f64 + 0.5),
                    "BLOB" => Value::Blob(vec![0, 255, n as u8]),
                    _ if [
                        "genres",
                        "studios",
                        "tags",
                        "characters",
                        "synonyms",
                        "sidecars",
                    ]
                    .contains(&name.as_str()) =>
                    {
                        Value::Text("[]".into())
                    }
                    _ => Value::Text(format!("{table}.{name} {n}, 'æ' \u{1F3AC}")),
                }
            });
            let names: Vec<&str> = columns.iter().map(|(n, _)| n.as_str()).collect();
            let marks = vec!["?"; names.len()].join(", ");
            c.execute(
                &format!(
                    "INSERT OR IGNORE INTO \"{table}\" ({}) VALUES ({marks})",
                    names.join(", ")
                ),
                params_from_iter(values),
            )
            .unwrap_or_else(|e| panic!("{table}: {e}"));
        }
    }
}

/// `anibeam.db` as a build at `version` left it.
fn old(dir: &Path, version: usize) {
    let mut c = Connection::open(dir.join("anibeam.db")).unwrap();
    c.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .unwrap();
    MIGRATIONS.to_version(&mut c, version).unwrap();
    fill(&c);
}

type Rows = BTreeMap<String, Vec<String>>;

/// What the old one database never had.
const NEW_TABLES: [&str; 4] = ["gone_shows", "imdb_unrated", "rec_media", "rec_lists"];

/// Every reply that is kept compressed since #2137, as text again: where it is, whose, and
/// what it says.
fn replies(c: &Connection, packed: bool) -> Vec<(String, i64, Option<String>)> {
    let places = if packed {
        [
            ("rec_media", "anilist_id", "media"),
            ("rec_media", "anilist_id", "page"),
            ("rec_lists", "user_id", "entries"),
            ("anilist_media", "id", "raw_packed"),
        ]
    } else {
        [
            ("rec_shows", "anilist_id", "media"),
            ("rec_shows", "anilist_id", "page"),
            ("rec_users", "user_id", "entries"),
            ("anilist_media", "id", "raw"),
        ]
    };
    let mut out = Vec::new();
    for (place, (table, id, column)) in places.into_iter().enumerate() {
        let mut stmt = c
            .prepare(&format!("SELECT {id}, {column} FROM {table} ORDER BY {id}"))
            .unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let text = if packed {
                r.get::<_, Option<Vec<u8>>>(1)
                    .unwrap()
                    .map(|b| super::super::packed::unpack(&b).unwrap())
            } else {
                r.get(1).unwrap()
            };
            out.push((place.to_string(), r.get(0).unwrap(), text));
        }
    }
    out
}

/// Every row of every table, as text. What the new schema adds to a table is left out.
fn rows(c: &Connection, schemas: &[&str], expected: Option<&Connection>) -> Rows {
    let mut out = Rows::new();
    for schema in schemas {
        for table in tables(c, schema) {
            if NEW_TABLES.contains(&table.as_str()) {
                continue;
            }
            let columns: Vec<String> = expected
                .unwrap_or(c)
                .prepare("SELECT name FROM pragma_table_info(?1)")
                .unwrap()
                .query_map([&table], |r| r.get(0))
                .unwrap()
                .collect::<Result<Vec<String>, _>>()
                .unwrap()
                .into_iter()
                .filter(|n| !(table == "anilist_media" && n == "raw"))
                .collect();
            let line = columns
                .iter()
                .map(|n| format!("quote({n})"))
                .collect::<Vec<_>>()
                .join(" || '|' || ");
            let mut all: Vec<String> = c
                .prepare(&format!("SELECT {line} FROM {schema}.\"{table}\""))
                .unwrap_or_else(|e| panic!("{table}: {e}"))
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            all.sort();
            assert!(
                out.insert(table.clone(), all).is_none(),
                "{table} is in two databases"
            );
        }
    }
    out
}

/// What the migrations as they always were make of the same file, all in one.
fn as_one_file(dir: &Path) -> Connection {
    let copy = dir.join("reference.db");
    let _ = fs::remove_file(&copy);
    {
        let from = Connection::open(dir.join("anibeam.db")).unwrap();
        from.execute("VACUUM INTO ?1", [copy.to_str().unwrap()])
            .unwrap();
    }
    let mut c = Connection::open(&copy).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    migrations::apply_one_file(&mut c).unwrap();
    c
}

fn check_moved(dir: &Path, name: &str) {
    let expected = as_one_file(dir);
    let had_profiles = tables(&Connection::open(dir.join("anibeam.db")).unwrap(), "main")
        .iter()
        .any(|t| t == "profiles");
    let store = Store::open(&dir.join("library.db")).unwrap();
    let got = store
        .read(|c| Ok(rows(c, &["main", "stats", "settings"], Some(&expected))))
        .unwrap();
    let wanted = rows(&expected, &["main"], None);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{name}"
    );
    for (table, rows) in &wanted {
        // The owner's profile is made by a migration and says when.
        if table == "profiles" && !had_profiles {
            assert_eq!(got[table].len(), rows.len(), "{name}: {table}");
            continue;
        }
        // Emptied into the compressed tables, which `replies` compares.
        if ["rec_shows", "rec_users"].contains(&table.as_str()) {
            assert!(got[table].is_empty(), "{name}: {table}");
            continue;
        }
        // Only the wanted titles stay, each as it was, and none of those is missing.
        if table == "imdb_ratings" {
            for row in &got[table] {
                assert!(rows.contains(row), "{name}: {table}: {row}");
            }
            let count = |sql: &str| -> usize {
                store
                    .read(|c| Ok(c.query_row(sql, [], |r| r.get::<_, i64>(0))?))
                    .unwrap() as usize
            };
            let wanted = count("SELECT count(*) FROM imdb_wanted");
            let unrated = count("SELECT count(*) FROM imdb_unrated");
            let known = got[table].len() + unrated;
            assert!(
                rows.is_empty() || known == wanted,
                "{name}: {table}: {known} of {wanted}"
            );
            continue;
        }
        assert_eq!(&got[table], rows, "{name}: {table}");
    }
    store
        .read(|c| {
            assert_eq!(replies(c, true), replies(&expected, false), "{name}");
            for schema in ["main", "stats", "settings"] {
                let said: String =
                    c.pragma_query_value(Some(schema), "integrity_check", |r| r.get(0))?;
                assert_eq!(said, "ok", "{name}: {schema}");
            }
            assert_eq!(migrations::user_version(c, "main")?, SCHEMA_VERSION as i64);
            Ok(())
        })
        .unwrap();
    store.close();
}

/// Everything a person made themselves is still there, whatever the migrations between do
/// to the caches.
fn check_nothing_personal_lost(dir: &Path, version: usize, name: &str) {
    let old = Connection::open(dir.join("anibeam.db")).unwrap();
    let store = Store::open(&dir.join("library.db")).unwrap();
    for table in [
        "sources",
        "series",
        "files",
        "completed",
        "resume_points",
        "views",
        "settings",
        "tracker_accounts",
        "tracker_entries",
        "watch_log",
        "file_fixes",
        "follows",
        "endpoint_repos",
        "installed_endpoints",
        "local_entries",
        "profile_local_entries",
        "schedule_notes",
        "rewatches",
        "history_removed",
    ] {
        if !tables(&old, "main").iter().any(|t| t == table) {
            continue;
        }
        let count = format!("SELECT count(*) FROM {table}");
        let before: i64 = old.query_row(&count, [], |r| r.get(0)).unwrap();
        let after: i64 = store
            .read(|c| Ok(c.query_row(&count, [], |r| r.get(0))?))
            .unwrap();
        assert!(before > 0, "{name}: {table} was not filled");
        assert!(
            after >= before,
            "{name}, schema {version}: {table} {before} to {after}"
        );
    }
    store.close();
}

#[test]
fn every_version_since_the_first_moves_with_every_row() {
    for version in 1..=ONE_FILE {
        let dir = tempfile::tempdir().unwrap();
        old(dir.path(), version);
        let name = RELEASES
            .iter()
            .filter(|(_, v)| *v == version)
            .map(|(n, _)| *n)
            .collect::<Vec<_>>()
            .join(" and ");
        let name = format!("schema {version} ({name})");
        check_moved(dir.path(), &name);
        check_nothing_personal_lost(dir.path(), version, &name);
    }
}

#[test]
fn the_old_file_is_left_exactly_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 32);
    let path = dir.path().join("anibeam.db");
    let before = fs::read(&path).unwrap();
    Store::open(&dir.path().join("library.db")).unwrap().close();
    assert!(before == fs::read(&path).unwrap(), "the backup changed");
    // An older build opens it at its own version, with its own tables.
    let c = Connection::open(&path).unwrap();
    assert_eq!(migrations::user_version(&c, "main").unwrap(), 32);
    let log: i64 = c
        .query_row("SELECT count(*) FROM watch_log", [], |r| r.get(0))
        .unwrap();
    assert_eq!(log, ROWS);
}

/// A build that was killed leaves its last writes in the WAL alone.
#[test]
fn what_is_only_in_the_wal_moves_too() {
    let from = tempfile::tempdir().unwrap();
    old(from.path(), ONE_FILE);
    let c = Connection::open(from.path().join("anibeam.db")).unwrap();
    c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    c.execute(
        "INSERT INTO completed (series_id, episode_key, at) VALUES (1, 'last', 1800000000)",
        [],
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    for end in ["", "-wal"] {
        let name = format!("anibeam.db{end}");
        fs::copy(from.path().join(&name), dir.path().join(&name)).unwrap();
    }
    let wal = fs::read(dir.path().join("anibeam.db-wal")).unwrap();
    assert!(!wal.is_empty());
    let store = Store::open(&dir.path().join("library.db")).unwrap();
    let there: i64 = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT count(*) FROM completed WHERE episode_key = 'last'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(there, 1);
    assert!(
        wal == fs::read(dir.path().join("anibeam.db-wal")).unwrap(),
        "the WAL changed"
    );
}

#[test]
fn a_move_cut_short_is_made_again() {
    // While the files were being made.
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 25);
    for name in [
        "library.db.new",
        "stats.db.new",
        "stats.db.new-journal",
        "settings.db.new",
    ] {
        fs::write(dir.path().join(name), b"half a database").unwrap();
    }
    check_moved(dir.path(), "half made");

    // Between taking their names: the library is last, so it is not there yet.
    fs::remove_file(dir.path().join("library.db")).unwrap();
    check_moved(dir.path(), "half named");
    let left: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".new"))
        .collect();
    assert_eq!(left, Vec::<String>::new());
}

#[test]
fn a_move_that_fails_keeps_the_old_file_and_works_the_next_time() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 32);
    let before = fs::read(dir.path().join("anibeam.db")).unwrap();
    let in_the_way = dir.path().join("settings.db.new");
    fs::create_dir(&in_the_way).unwrap();
    assert!(Store::open(&dir.path().join("library.db")).is_err());
    assert!(!dir.path().join("library.db").exists());
    assert!(before == fs::read(dir.path().join("anibeam.db")).unwrap());
    fs::remove_dir(&in_the_way).unwrap();
    check_moved(dir.path(), "after a failure");
}

#[test]
fn an_empty_file_with_the_librarys_name_hides_nothing() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 32);
    for name in ["library.db", "stats.db", "settings.db"] {
        fs::write(dir.path().join(name), b"").unwrap();
    }
    check_moved(dir.path(), "empty files in the way");
}

#[test]
fn a_library_that_cannot_be_read_is_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 32);
    let library = dir.path().join("library.db");
    let broken = vec![7u8; 8192];
    fs::write(&library, &broken).unwrap();
    assert!(Store::open(&library).is_err());
    assert!(broken == fs::read(&library).unwrap());
}

/// `sqlite3` on the command line does not hold references together.
#[test]
fn a_row_that_names_nothing_does_not_stop_the_move() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 25);
    let c = Connection::open(dir.path().join("anibeam.db")).unwrap();
    c.pragma_update(None, "foreign_keys", "OFF").unwrap();
    c.execute("DELETE FROM sources WHERE id = 3", []).unwrap();
    drop(c);
    let store = Store::open(&dir.path().join("library.db")).unwrap();
    let left: i64 = store
        .read(|c| Ok(c.query_row("SELECT count(*) FROM series", [], |r| r.get(0))?))
        .unwrap();
    assert_eq!(left, ROWS - 1);
}

#[test]
fn the_move_happens_once() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), ONE_FILE);
    let library = dir.path().join("library.db");
    let store = Store::open(&library).unwrap();
    store
        .write(|c| Ok(c.execute("UPDATE settings SET value = 'mine' WHERE rowid = 1", [])?))
        .unwrap();
    store.close();
    let store = Store::open(&library).unwrap();
    let value: String = store
        .read(|c| {
            Ok(
                c.query_row("SELECT value FROM settings WHERE rowid = 1", [], |r| {
                    r.get(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(value, "mine");
}

#[test]
fn a_new_device_starts_with_three_and_no_old_file() {
    let dir = tempfile::tempdir().unwrap();
    Store::open(&dir.path().join("library.db")).unwrap().close();
    let mut names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| !n.ends_with("-wal") && !n.ends_with("-shm"))
        .collect();
    names.sort();
    assert_eq!(names, ["library.db", "settings.db", "stats.db"]);
}

/// Schema past the last one-file version: a test build someone ran before this landed.
#[test]
fn an_old_file_from_a_later_build_moves_as_it_is() {
    // 38 was a branch's own number before it was the split's, and every migration after the
    // split runs on such a file while the tables that move out are still in it.
    for version in [ONE_FILE + 1, SCHEMA_VERSION, 60] {
        later(version);
    }
}

fn later(version: usize) {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), ONE_FILE);
    let c = Connection::open(dir.path().join("anibeam.db")).unwrap();
    c.execute_batch(&format!(
        "CREATE TABLE later (x); INSERT INTO later VALUES (1); PRAGMA user_version = {version};"
    ))
    .unwrap();
    drop(c);
    let store = Store::open(&dir.path().join("library.db")).unwrap();
    store
        .read(|c| {
            let main = tables(c, "main");
            assert!(main.iter().any(|t| t == "later"));
            for (_, moved) in MOVES {
                for table in moved {
                    assert!(
                        !main.iter().any(|t| t == table),
                        "{table} is still in the library"
                    );
                }
            }
            let settings: i64 = c.query_row("SELECT count(*) FROM settings", [], |r| r.get(0))?;
            assert_eq!(settings, ROWS);
            // Brought up to this build's version, or left at its own when it is past that.
            assert_eq!(
                migrations::user_version(c, "main")?,
                version.max(SCHEMA_VERSION) as i64
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn two_starting_at_once_move_it_once() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), 32);
    let library = dir.path().join("library.db");
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| Store::open(&library).unwrap().close());
        }
    });
    check_moved(dir.path(), "four at once");
}

#[test]
fn many_starting_at_once_on_a_new_device_all_open() {
    for _ in 0..10 {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("library.db");
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| Store::open(&library).unwrap().close());
            }
        });
        assert!(!dir.path().join("library.db.lock").exists());
    }
}

/// What is set aside can be opened, its last writes included.
#[test]
fn a_database_set_aside_keeps_its_wal() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), ONE_FILE);
    let library = dir.path().join("library.db");
    Store::open(&library).unwrap().close();
    let stats = dir.path().join("stats.db");
    let c = Connection::open(&stats).unwrap();
    c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    c.execute("DELETE FROM watch_log WHERE id = 1", []).unwrap();
    // As a killed process leaves it: the write in the WAL alone.
    let left = fs::read(dir.path().join("stats.db-wal")).unwrap();
    let whole = fs::read(&stats).unwrap();
    drop(c);
    fs::write(&stats, whole).unwrap();
    fs::write(dir.path().join("stats.db-wal"), left).unwrap();
    fs::remove_file(&library).unwrap();
    Store::open(&library).unwrap().close();
    let old = Connection::open(dir.path().join("stats.db.old")).unwrap();
    let rows: i64 = old
        .query_row("SELECT count(*) FROM watch_log", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, ROWS - 1);
}

#[test]
fn a_show_that_goes_leaves_its_finishes_whichever_way_it_goes() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), ONE_FILE);
    let store = Store::open(&dir.path().join("library.db")).unwrap();
    let left = |store: &Store| -> Vec<(Option<i64>, Option<String>, Option<i64>)> {
        store
            .read(|c| {
                Ok(c.prepare(
                    "SELECT w.series_id, g.title_romaji, g.duration FROM watch_log w
                     LEFT JOIN gone_shows g ON g.id = w.show_id ORDER BY w.id",
                )?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?)
            })
            .unwrap()
    };
    // On its own, and with the source it was in.
    store
        .write(|c| Ok(c.execute("DELETE FROM series WHERE id = 1", [])?))
        .unwrap();
    store
        .write(|c| Ok(c.execute("DELETE FROM sources WHERE id = 2", [])?))
        .unwrap();
    let title = |n| Some(format!("anilist_media.title_romaji {n}, 'æ' \u{1F3AC}"));
    assert_eq!(
        left(&store),
        [
            (None, title(1), Some(24)),
            (None, title(2), Some(24)),
            (Some(3), None, None)
        ]
    );
}

/// Another library put beside the stats, or a power cut between the two.
#[test]
fn finishes_never_pass_to_the_next_show_with_the_id() {
    let dir = tempfile::tempdir().unwrap();
    old(dir.path(), ONE_FILE);
    let library = dir.path().join("library.db");
    Store::open(&library).unwrap().close();
    let c = Connection::open(&library).unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    c.execute("DELETE FROM series WHERE id = 3", []).unwrap();
    drop(c);
    let store = Store::open(&library).unwrap();
    let (kept, dangling): (i64, i64) = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT count(*), count(*) FILTER (WHERE series_id = 3) FROM watch_log",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap();
    assert_eq!((kept, dangling), (ROWS, 0));
}

/// Any database there is, by hand: `ANIBEAM_OLD_DBS=/a/one.db:/a/two.db cargo test -p
/// anibeam-foundation -- --ignored real_databases --nocapture`. It works on copies.
#[test]
#[ignore = "needs databases of your own"]
fn real_databases_move_with_every_row() {
    for from in std::env::split_paths(&std::env::var_os("ANIBEAM_OLD_DBS").unwrap()) {
        let dir = tempfile::tempdir().unwrap();
        fs::copy(&from, dir.path().join("anibeam.db")).unwrap();
        let begun = std::time::Instant::now();
        Store::open(&dir.path().join("library.db")).unwrap().close();
        let took = begun.elapsed();
        check_moved(dir.path(), &from.display().to_string());
        let size = |p: &Path| fs::metadata(p).unwrap().len();
        println!(
            "{} moved in {took:?}, {} to {} bytes",
            from.display(),
            size(&from),
            size(&dir.path().join("library.db"))
        );
    }
}
