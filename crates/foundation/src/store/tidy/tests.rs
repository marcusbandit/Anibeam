use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use super::super::packed::unpack;
use super::super::{Store, migrations};
use super::*;

/// A library as the build before #2137 left it, with `sql` run on it.
fn before(path: &Path, sql: &str) {
    let mut c = Connection::open(path).unwrap();
    migrations::MIGRATIONS.to_version(&mut c, 38).unwrap();
    c.execute_batch(sql).unwrap();
}

const DUMP: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 600000)
     INSERT INTO imdb_ratings (id, rating, votes) SELECT i, 70, i FROM n;
     INSERT INTO imdb_links (provider, provider_id, imdb) VALUES
       ('anilist', 1, 100), ('mal', 1, 100), ('mal', 2, 200), ('mal', 3, 9000000), ('mal', 4, 'odd');
     INSERT INTO tvmaze_shows (id, imdb, fetched_at) VALUES
       (1, 'tt0000300', 0), (2, NULL, 0), (3, 'nonsense', 0);
     INSERT INTO tmdb_titles (kind, id, imdb, fetched_at) VALUES ('movie', 1, 'tt400', 0);
     INSERT INTO sources (id, path, added_at) VALUES (1, '/a', 0);
     INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
       (1, 1, 'show', '/a/One', 'One', 0);";

fn ids(store: &Store, sql: &str) -> Vec<i64> {
    store
        .read(|c| {
            let mut stmt = c.prepare(sql)?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap()
}

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().len()
}

/// The ratings a match can lead to stay, a wanted title without one is known to have none,
/// and the file gives back what the rest took.
#[test]
fn all_of_imdb_is_cut_to_what_a_match_can_lead_to_and_the_file_shrinks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(&path, DUMP);
    let large = size(&path);
    assert!(large > 5_000_000, "{large}");

    let store = Store::open(&path).unwrap();
    assert_eq!(
        ids(
            &store,
            "SELECT id FROM imdb_ratings WHERE votes = id ORDER BY id"
        ),
        [100, 200, 300, 400]
    );
    assert_eq!(ids(&store, "SELECT count(*) FROM imdb_ratings"), [4]);
    assert_eq!(ids(&store, "SELECT id FROM imdb_unrated"), [9_000_000]);
    let small = size(&path);
    assert!(small < 1_000_000, "{large} to {small}");
    store.close();
}

/// A title nothing is known of yet must not read as one IMDb has no rating for.
#[test]
fn a_wanted_title_is_only_unrated_when_the_whole_dump_was_there() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(
        &path,
        "INSERT INTO imdb_links (provider, provider_id, imdb) VALUES ('mal', 1, 100), ('mal', 2, 200);
         INSERT INTO imdb_ratings (id, rating, votes) VALUES (100, 70, 1), (5, 70, 1);",
    );
    let store = Store::open(&path).unwrap();
    assert_eq!(ids(&store, "SELECT id FROM imdb_ratings"), [100]);
    assert!(ids(&store, "SELECT id FROM imdb_unrated").is_empty());
    store.close();
}

/// Whatever a cache holds, the library opens: a row that does not read is left behind and
/// the ones beside it are kept.
#[test]
fn a_row_that_does_not_read_costs_only_itself() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(
        &path,
        "INSERT INTO rec_shows (anilist_id, media, fetched_at, page, page_fetched_at) VALUES
           (1, '{\"idMal\":10}', 5, '{}', 6), (2, CAST(x'ff80' AS TEXT), 5, NULL, NULL),
           (3, x'00ff', 5, NULL, NULL), (4, '{\"idMal\":\"x\"}', 5, CAST(x'ff' AS TEXT), 6),
           (5, '{\"idMal\":1.5}', 5, NULL, NULL), (6, NULL, 5, NULL, NULL), (7, 'not json', 5, NULL, NULL),
           (8, '{}', 'soon', NULL, NULL);
         INSERT INTO rec_users (user_id, entries, fetched_at) VALUES
           (1, '[]', 5), (2, CAST(x'ff' AS TEXT), 5), (3, NULL, 5), (4, '[]', 'soon');
         INSERT INTO anilist_media (id, raw) VALUES
           (1, '{\"a\":1}'), (2, CAST(x'ff' AS TEXT)), (3, x'00ff'), (4, NULL);",
    );
    let store = Store::open(&path).unwrap();
    assert_eq!(
        ids(&store, "SELECT anilist_id FROM rec_media ORDER BY 1"),
        [1, 4, 5, 6, 7]
    );
    assert_eq!(
        ids(&store, "SELECT anilist_id FROM rec_media WHERE mal_id = 10"),
        [1]
    );
    assert_eq!(
        ids(
            &store,
            "SELECT anilist_id FROM rec_media WHERE page IS NOT NULL"
        ),
        [1]
    );
    assert_eq!(
        ids(&store, "SELECT user_id FROM rec_lists ORDER BY 1"),
        [1, 3]
    );
    assert_eq!(
        ids(
            &store,
            "SELECT id FROM anilist_media WHERE raw_packed IS NOT NULL"
        ),
        [1]
    );
    for table in [
        "rec_shows",
        "rec_users",
        "anilist_media WHERE raw IS NOT NULL",
    ] {
        assert_eq!(
            ids(&store, &format!("SELECT count(*) FROM {table}")),
            [0],
            "{table}"
        );
    }
    store.close();
}

/// A page gone bad under the largest table is no reason to keep anybody out: the library
/// opens at every start, and the other caches are still put right.
#[test]
fn a_damaged_page_in_a_cache_does_not_stop_the_library_from_opening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(&path, DUMP);
    let (page, page_size): (u64, u64) = {
        let c = Connection::open(&path).unwrap();
        c.execute_batch("INSERT INTO rec_users (user_id, entries, fetched_at) VALUES (1, '[]', 5)")
            .unwrap();
        c.query_row(
            "SELECT pageno, pgsize FROM dbstat
              WHERE name = 'imdb_ratings' AND pagetype = 'internal' AND path <> '/'
              ORDER BY path LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )
        .unwrap()
    };
    let mut file = std::fs::File::options().write(true).open(&path).unwrap();
    file.seek(SeekFrom::Start((page - 1) * page_size)).unwrap();
    file.write_all(&vec![0xff; page_size as usize]).unwrap();
    drop(file);

    for _ in 0..2 {
        let store = Store::open(&path).unwrap();
        assert_eq!(ids(&store, "SELECT id FROM series"), [1]);
        assert_eq!(ids(&store, "SELECT user_id FROM rec_lists"), [1]);
        assert_eq!(
            ids(&store, "SELECT votes FROM imdb_ratings WHERE id = 600000"),
            [600_000],
            "the ratings step fails and leaves them as they were"
        );
        store.close();
    }
}

/// An older build fills its own tables again, and what it wrote comes along next time
/// unless this one has newer.
#[test]
fn what_an_older_build_wrote_in_between_is_taken_in() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    let store = Store::open(&path).unwrap();
    store
        .write(|c| {
            let old = pack("old");
            for id in [1, 2] {
                c.execute(
                    "INSERT INTO rec_media (anilist_id, media, fetched_at) VALUES (?1, ?2, 50)",
                    params![id, old],
                )?;
            }
            c.execute_batch(
                "INSERT INTO rec_shows (anilist_id, media, fetched_at) VALUES
                   (1, 'new', 60), (2, 'older', 40), (3, 'new', 60);",
            )?;
            Ok(())
        })
        .unwrap();
    store.close();
    let store = Store::open(&path).unwrap();
    let texts: Vec<String> = store
        .read(|c| {
            let mut stmt = c.prepare("SELECT media FROM rec_media ORDER BY anilist_id")?;
            let rows = stmt.query_map([], |r| r.get::<_, Vec<u8>>(0))?;
            Ok(rows.map(|b| unpack(&b.unwrap()).unwrap()).collect())
        })
        .unwrap();
    assert_eq!(texts, ["new", "old", "new"]);
    store.close();
}

/// The host or a window may be writing at the same moment. It is waited for.
#[test]
fn another_process_that_writes_is_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(&path, DUMP);
    let mut own = Connection::open(&path).unwrap();
    own.busy_timeout(BUSY_WAIT).unwrap();
    let other = Connection::open(&path).unwrap();
    other
        .pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .unwrap();
    migrations::apply(&mut own).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        other.execute_batch("COMMIT").unwrap();
    });
    tidy(&mut own);
    writer.join().unwrap();
    let held: i64 = own
        .query_row("SELECT count(*) FROM imdb_ratings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(held, 4);
}

/// One that only reads costs the start no wait, and the library is put right all the same.
#[test]
fn a_reader_in_another_process_does_not_hold_up_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.db");
    before(&path, DUMP);
    let mut own = Connection::open(&path).unwrap();
    own.busy_timeout(Duration::from_secs(60)).unwrap();
    let reader = Connection::open(&path).unwrap();
    reader
        .pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .unwrap();
    migrations::apply(&mut own).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM series;")
        .unwrap();
    let started = std::time::Instant::now();
    tidy(&mut own);
    assert!(started.elapsed() < Duration::from_secs(50));
    let held: i64 = own
        .query_row("SELECT count(*) FROM imdb_ratings", [], |r| r.get(0))
        .unwrap();
    assert_eq!(held, 4);
}
