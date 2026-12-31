mod files;
pub mod migrations;
mod one_file;
pub mod origins;
pub mod packed;
pub mod settings;
pub mod sql;
#[doc(hidden)]
pub mod testing;
mod tidy;

use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use tokio::sync::oneshot;

use self::files::{Files, Turn};
use crate::sync::recover;
use anibeam_contract::CoreError;

type Task = Box<dyn FnOnce(&mut Connection) + Send + 'static>;

/// The device's three SQLite files (`files`) behind one writer connection on its own thread. Every
/// call's reads and writes go through `write` (`write_async` from a tokio
/// job); `reader` opens a fresh connection for a long read inside a job;
/// `read` runs a short read on the calling thread against one shared
/// read-only connection, so it never waits behind a long write transaction.
/// `Connection` is `Send` and not `Sync`, so only one thread at a time ever
/// touches a given connection; the `Mutex` around each one is what makes
/// that safe to share.
pub struct Store {
    files: Files,
    tx: Mutex<Option<Sender<Task>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    reader_conn: Mutex<Connection>,
}

/// Waits on the writer's reply from whatever thread called. A plain thread
/// blocks on the receiver. Inside a runtime `blocking_recv` panics, and a
/// shell listener runs inline on the tokio thread that emitted the event,
/// so a listener that turns around and calls a writing call would take a
/// worker down: there the wait goes through `block_in_place`, which hands
/// the worker's other tasks to a sibling before it blocks.
fn recv_blocking<T>(rrx: oneshot::Receiver<T>) -> Result<T, CoreError> {
    // `block_in_place` itself panics on a current-thread runtime, so it is
    // only for the multi-thread one the core builds.
    let on_a_worker = matches!(
        tokio::runtime::Handle::try_current().map(|h| h.runtime_flavor()),
        Ok(tokio::runtime::RuntimeFlavor::MultiThread)
    );
    let received = if on_a_worker {
        tokio::task::block_in_place(|| rrx.blocking_recv())
    } else {
        rrx.blocking_recv()
    };
    received.map_err(|_| CoreError::internal("store thread dropped the reply"))
}

impl Store {
    /// Opens the library at `db_path` with the stats and the settings beside it, making
    /// the three out of an `anibeam.db` there when this is the first start since (#2026).
    pub fn open(db_path: &Path) -> Result<Arc<Store>, CoreError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CoreError::io_at(parent.to_string_lossy(), e))?;
        }
        let files = Files::beside(db_path);
        let conn = {
            let _turn = Turn::wait(&files)?;
            one_file::split(&files)?;
            files.open()?
        };

        // Kept open for the life of the store behind a mutex, so `read` never opens
        // fresh file handles per call.
        let reader_conn = files.reader()?;

        let (tx, rx) = mpsc::channel::<Task>();
        let thread = std::thread::Builder::new()
            .name("anibeam-store".into())
            .spawn(move || {
                let mut conn = conn;
                while let Ok(task) = rx.recv() {
                    task(&mut conn);
                }
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
            })
            .map_err(|e| CoreError::internal(format!("store thread: {e}")))?;

        Ok(Arc::new(Store {
            files,
            tx: Mutex::new(Some(tx)),
            thread: Mutex::new(Some(thread)),
            reader_conn: Mutex::new(reader_conn),
        }))
    }

    fn send_task(&self, task: Task) -> Result<(), CoreError> {
        let sender = recover(&self.tx)
            .clone()
            .ok_or_else(|| CoreError::internal("store is closed"))?;
        sender
            .send(task)
            .map_err(|_| CoreError::internal("store thread is gone"))
    }

    /// Runs `f` on the writer thread and blocks the calling thread for the
    /// result. For a plain thread: a shell's calling thread, the event bus,
    /// a test. A job body on the runtime uses `write_async` instead, but
    /// this stays safe on a runtime thread all the same: see
    /// `recv_blocking`.
    pub fn write<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, CoreError> + Send + 'static,
    {
        let (rtx, rrx) = oneshot::channel::<Result<T, CoreError>>();
        self.send_task(Box::new(move |conn| {
            let _ = rtx.send(f(conn));
        }))?;
        recv_blocking(rrx)?
    }

    /// The `write` a job body on the tokio runtime calls instead: same
    /// task, awaited rather than blocked on.
    pub async fn write_async<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, CoreError> + Send + 'static,
    {
        let (rtx, rrx) = oneshot::channel::<Result<T, CoreError>>();
        self.send_task(Box::new(move |conn| {
            let _ = rtx.send(f(conn));
        }))?;
        rrx.await
            .map_err(|_| CoreError::internal("store thread dropped the reply"))?
    }

    pub fn tx<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction) -> Result<T, CoreError> + Send + 'static,
    {
        self.write(move |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let out = f(&tx)?;
            tx.commit()?;
            Ok(out)
        })
    }

    /// The `tx` a job body on the tokio runtime calls instead.
    pub async fn tx_async<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        T: Send + 'static,
        F: FnOnce(&Transaction) -> Result<T, CoreError> + Send + 'static,
    {
        self.write_async(move |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let out = f(&tx)?;
            tx.commit()?;
            Ok(out)
        })
        .await
    }

    /// Queues `f` on the writer thread with no reply, for a fire-and-forget
    /// write: the event bus's log line, the image cache's bookkeeping.
    /// There is no reply channel to report failure through, so `f` is
    /// responsible for logging its own failure with `tracing::warn!`. If
    /// the store is closed, `f` is dropped silently.
    pub fn post<F>(&self, f: F)
    where
        F: FnOnce(&mut Connection) + Send + 'static,
    {
        let _ = self.send_task(Box::new(f));
    }

    /// Runs `f` on the calling thread against one shared read-only
    /// connection, the lock held only for the duration of `f`. For a call
    /// that only reads, so it never waits behind a long transaction on the
    /// writer thread.
    pub fn read<T, F>(&self, f: F) -> Result<T, CoreError>
    where
        F: FnOnce(&Connection) -> Result<T, CoreError>,
    {
        // A panic inside `f` would otherwise poison the mutex for the rest
        // of the process. Recover it: a closure that only reads leaves the
        // connection itself perfectly usable, poisoned or not.
        let conn = recover(&self.reader_conn);
        f(&conn)
    }

    pub fn reader(&self) -> Result<Connection, CoreError> {
        self.files.reader()
    }

    pub fn checkpoint(&self) {
        let _ = self.write(|c| {
            c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
            Ok(())
        });
    }

    /// Drops the sender so the thread drains and exits, then joins it.
    pub fn close(&self) {
        recover(&self.tx).take();
        // Taken out first, so a second close never waits on the lock for this join.
        let thread = recover(&self.thread).take();
        if let Some(t) = thread {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_temp() -> (tempfile::TempDir, Arc<Store>) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data").join("library.db")).unwrap();
        (dir, store)
    }

    /// One large write leaves a log as large behind, which used to stay for as long as
    /// Anibeam ran.
    #[test]
    fn the_log_is_cut_back_after_a_large_write() {
        let (dir, store) = open_temp();
        let log = dir.path().join("data").join("library.db-wal");
        store
            .tx(|tx| {
                Ok(tx.execute_batch(
                    "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 600000)
                     INSERT INTO imdb_ratings (id, rating, votes) SELECT i, 70, i FROM n;",
                )?)
            })
            .unwrap();
        let large = std::fs::metadata(&log).unwrap().len();
        for id in 1..=2 {
            store
                .tx(move |tx| {
                    tx.execute("DELETE FROM imdb_ratings WHERE id = ?1", [id])?;
                    Ok(())
                })
                .unwrap();
        }
        let after = std::fs::metadata(&log).unwrap().len();
        assert!(
            large > 5_000_000 && after <= 4 * 1024 * 1024,
            "{large} to {after}"
        );
        store.close();
    }

    /// A version 2 database keys every episode by its bare number. 0003
    /// moves a later season's files to `S02E01` keys and takes the history
    /// rows that can only have been theirs along: a folder holding season
    /// 2 alone keeps its watched episodes. Where season 1 carries the same
    /// number the row is ambiguous and stays season 1's.
    #[test]
    fn a_version_2_database_migrates_its_season_keys_keeping_unambiguous_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            rusqlite_migration::Migrations::new(vec![
                rusqlite_migration::M::up(include_str!("sql/0001_initial.sql")),
                rusqlite_migration::M::up(include_str!("sql/0002_tvmaze.sql")),
            ])
            .to_latest(&mut c)
            .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
                   (1, 1, 'show', '/tv/Only S2', 'Only S2', 0),
                   (2, 1, 'show', '/tv/Both', 'Both', 0);
                 INSERT INTO files (id, series_id, path, size, mtime, kind, number, season, label, episode_key, sidecars, seen_at) VALUES
                   (10, 1, '/tv/Only S2/S02E01.mkv', 0, 0, 'episode', 1, 2, 'S02E01', '1', '[]', 0),
                   (11, 1, '/tv/Only S2/S02E02.mkv', 0, 0, 'episode', 2, 2, 'S02E02', '2', '[]', 0),
                   (20, 2, '/tv/Both/S01E01.mkv', 0, 0, 'episode', 1, 1, 'S01E01', '1', '[]', 0),
                   (21, 2, '/tv/Both/S02E01.mkv', 0, 0, 'episode', 1, 2, 'S02E01', '1', '[]', 0),
                   (22, 2, '/tv/Both/S02E02.mkv', 0, 0, 'episode', 2, 2, 'S02E02', '2', '[]', 0),
                   (23, 2, '/tv/Both/OP1.mkv', 0, 0, 'extra', 0, NULL, 'OP1', 'OP1.mkv', '[]', 0);
                 INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 5), (2, '1', 6), (2, '2', 7), (2, 'OP1.mkv', 8);
                 INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (1, '2', 10, 100, 5);
                 INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 5), (2, '1', 6);",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let read = |sql: &str| -> Vec<(i64, String)> {
            let sql = sql.to_string();
            store
                .write(move |c| {
                    let mut stmt = c.prepare(&sql)?;
                    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        assert_eq!(
            read("SELECT id, episode_key FROM files ORDER BY id"),
            vec![
                (10, "S02E01".to_string()),
                (11, "S02E02".to_string()),
                (20, "1".to_string()),
                (21, "S02E01".to_string()),
                (22, "S02E02".to_string()),
                (23, "OP1.mkv".to_string()),
            ]
        );
        assert_eq!(
            read("SELECT series_id, episode_key FROM completed ORDER BY series_id, at"),
            vec![
                (1, "S02E01".to_string()),
                (2, "1".to_string()),
                (2, "S02E02".to_string()),
                (2, "OP1.mkv".to_string()),
            ]
        );
        assert_eq!(
            read("SELECT series_id, episode_key FROM resume_points"),
            vec![(1, "S02E02".to_string())]
        );
        assert_eq!(
            read("SELECT series_id, episode_key FROM views ORDER BY series_id"),
            vec![(1, "S02E02".to_string()), (2, "1".to_string())]
        );
    }

    /// Version 5 drops the stored events that carry an indexer API key,
    /// written while transport errors still quoted the request URL, and
    /// keeps every other event.
    #[test]
    fn a_version_4_database_loses_only_the_events_with_an_api_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            rusqlite_migration::Migrations::new(vec![
                rusqlite_migration::M::up(include_str!("sql/0001_initial.sql")),
                rusqlite_migration::M::up(include_str!("sql/0002_tvmaze.sql")),
                rusqlite_migration::M::up(include_str!("sql/0003_season_keys.sql")),
                rusqlite_migration::M::up(include_str!("sql/0004_imdb.sql")),
            ])
            .to_latest(&mut c)
            .unwrap();
            c.execute_batch(
                "INSERT INTO events (seq, at, level, stage, message, body) VALUES
                   (1, 0, 'Warn', 'Downloads', 'feed failed: error sending request for url (https://x/api?t=tvsearch&apikey=abc)', '{}'),
                   (2, 0, 'Warn', 'Downloads', 'feed failed', '{\"message\":\"https://x/api?apikey=abc\"}'),
                   (3, 0, 'Info', 'Library', 'Every folder: nothing changed', '{}');",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let left: Vec<i64> = store
            .write(|c| {
                let mut stmt = c.prepare("SELECT seq FROM events ORDER BY seq")?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .unwrap();
        assert_eq!(left, vec![3]);
    }

    /// Version 6 clears a match to a short (under five minutes, or MUSIC)
    /// with no attempt left behind, so the auto-match takes the series
    /// again, and leaves every other match, confirmed or not, as it was.
    #[test]
    fn a_version_5_database_unmatches_its_shorts_for_the_auto_match() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            rusqlite_migration::Migrations::new(vec![
                rusqlite_migration::M::up(include_str!("sql/0001_initial.sql")),
                rusqlite_migration::M::up(include_str!("sql/0002_tvmaze.sql")),
                rusqlite_migration::M::up(include_str!("sql/0003_season_keys.sql")),
                rusqlite_migration::M::up(include_str!("sql/0004_imdb.sql")),
                rusqlite_migration::M::up(include_str!("sql/0005_events_without_keys.sql")),
            ])
            .to_latest(&mut c)
            .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/a', 0);
                 INSERT INTO anilist_media (id, format, duration, fetched_at, raw) VALUES
                   (97962, 'SPECIAL', 1, 0, '{}'),
                   (21519, 'MOVIE', 106, 0, '{}'),
                   (500, 'MUSIC', NULL, 0, '{}'),
                   (600, 'SPECIAL', 24, 0, '{}');
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at,
                                     provider, anilist_id, mal_id, confirmed, matched_at) VALUES
                   (1, 1, 'movie', '/a/Kimi no Na Wa.mkv', 'Kimi no Na Wa', 0, 'anilist', 97962, 33902, 1, 5),
                   (2, 1, 'movie', '/a/Koe no Katachi.mkv', 'Koe no Katachi', 0, 'anilist', 21519, 28851, 1, 5),
                   (3, 1, 'show', '/a/OP', 'OP', 0, 'anilist', 500, NULL, 1, 5),
                   (4, 1, 'show', '/a/Specials', 'Specials', 0, 'anilist', 600, NULL, 0, 5);",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let rows: Vec<(i64, Option<i64>, i64, Option<i64>)> = store
            .write(|c| {
                let mut stmt = c.prepare(
                    "SELECT id, anilist_id, confirmed, attempted_at FROM series
                     WHERE provider IS NULL OR anilist_id IS NOT NULL ORDER BY id",
                )?;
                let rows =
                    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .unwrap();
        assert_eq!(
            rows,
            vec![
                (1, None, 0, None),
                (2, Some(21519), 1, None),
                (3, None, 0, None),
                (4, Some(600), 0, None),
            ]
        );
    }

    #[test]
    fn a_newer_database_opens_as_is_and_is_backed_up_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        Store::open(&path).unwrap();
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.pragma_update(None, "user_version", 99).unwrap();
        }
        let store = Store::open(&path).unwrap();
        let version: i64 = store
            .read(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(version, 99);
        let backup = dir.path().join("library.db.schema-99.bak");
        assert!(backup.is_file());
        let c = rusqlite::Connection::open(&backup).unwrap();
        let v: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 99);
    }

    #[test]
    fn tx_rolls_back_on_error_and_commits_on_ok() {
        let (_dir, store) = open_temp();
        let err = store.tx(|t| {
            t.execute("INSERT INTO sources (path, added_at) VALUES ('/a', 1)", [])?;
            Err::<(), _>(CoreError::internal("boom"))
        });
        assert!(err.is_err());
        let n: i64 = store
            .write(|c| Ok(c.query_row("SELECT count(*) FROM sources", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(n, 0);
        store
            .tx(|t| {
                t.execute("INSERT INTO sources (path, added_at) VALUES ('/a', 1)", [])?;
                Ok(())
            })
            .unwrap();
        let n: i64 = store
            .write(|c| Ok(c.query_row("SELECT count(*) FROM sources", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn read_recovers_from_a_panic_in_the_closure() {
        let (_dir, store) = open_temp();
        let store_for_panic = Arc::clone(&store);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            store_for_panic.read(|_conn| -> Result<(), CoreError> {
                panic!("boom, mid read");
            })
        }));
        assert!(result.is_err());

        // The mutex would be poisoned here without the recovery in `read`;
        // this must not panic at the lock.
        let n: i64 = store
            .read(|c| Ok(c.query_row("SELECT count(*) FROM sources", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(n, 0);
    }

    /// A shell listener runs inline on the tokio thread that emitted the
    /// event, and a listener is free to call back into the core, so the
    /// blocking `write` has to survive a runtime worker. Without
    /// `block_in_place` the spawned task panics on `blocking_recv` and the
    /// join below fails.
    #[test]
    fn write_survives_a_call_from_a_runtime_worker() {
        let (_dir, store) = open_temp();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let inner = Arc::clone(&store);
        let n: i64 = rt
            .block_on(async move {
                tokio::spawn(async move {
                    inner.write(|c| {
                        c.execute("INSERT INTO sources (path, added_at) VALUES ('/e', 1)", [])?;
                        Ok(c.query_row("SELECT count(*) FROM sources", [], |r| r.get(0))?)
                    })
                })
                .await
                .expect("the task must not panic on the writer round trip")
            })
            .unwrap();
        assert_eq!(n, 1);
    }

    /// MyAnimeList's scores (#1654) stay at the version they shipped at. A
    /// migration put before them in the list moves them up one, and a
    /// database already at that version then skips the newcomer and runs
    /// the scores again; this is what stops that merge.
    #[test]
    fn the_mal_scores_keep_their_version() {
        migrations::MIGRATIONS.validate().unwrap();
        let has = |c: &rusqlite::Connection| -> bool {
            c.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'mal_scores'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
                == 1
        };
        let mut c = rusqlite::Connection::open_in_memory().unwrap();
        migrations::MIGRATIONS
            .to_version(&mut c, migrations::MAL_SCORES - 1)
            .unwrap();
        assert!(!has(&c));
        migrations::MIGRATIONS
            .to_version(&mut c, migrations::MAL_SCORES)
            .unwrap();
        assert!(has(&c));
    }

    /// #632: the list kept here gains a profile. A database at the version before
    /// keeps every row as the owner's, a second person's row for the same series
    /// sits beside it instead of replacing it, and the owner's table keeps its shape,
    /// so the write an older build makes still lands.
    #[test]
    fn the_version_before_local_entries_profiles_keeps_every_row_as_the_owners() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::LOCAL_ENTRIES_PROFILES - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
                   (1, 1, 'show', '/tv/A', 'A', 0), (2, 1, 'show', '/tv/B', 'B', 0);
                 INSERT INTO local_entries (series_id, status, score, updated_at) VALUES
                   (1, 'watching', 8.5, 10), (2, 'planning', NULL, 11);",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let rows = |sql: &str| -> Vec<(i64, i64, Option<String>, Option<f64>)> {
            let sql = sql.to_string();
            store
                .read(move |c| {
                    let mut stmt = c.prepare(&sql)?;
                    let rows =
                        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        let all = "SELECT profile_id, series_id, status, score FROM local_lists ORDER BY series_id, profile_id";
        assert_eq!(
            rows(all),
            vec![
                (1, 1, Some("watching".into()), Some(8.5)),
                (1, 2, Some("planning".into()), None)
            ]
        );
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO profiles (id, tailnet_user, created_at) VALUES (2, 'u2', 0);
                     INSERT INTO profile_local_entries (profile_id, series_id, status, updated_at) VALUES (2, 1, 'dropped', 20);
                     INSERT INTO local_entries (series_id, status, score, updated_at) VALUES (1, 'paused', NULL, 30)
                       ON CONFLICT(series_id) DO UPDATE SET status = excluded.status, updated_at = excluded.updated_at;
                     DELETE FROM series WHERE id = 2;",
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            rows(all),
            vec![
                (1, 1, Some("paused".into()), Some(8.5)),
                (2, 1, Some("dropped".into()), None)
            ]
        );
        // The owner's rows never go in the other people's table.
        assert!(
            store
                .write(|c| {
                    c.execute(
                        "INSERT INTO profile_local_entries (profile_id, series_id, updated_at) VALUES (1, 1, 0)",
                        [],
                    )?;
                    Ok(())
                })
                .is_err()
        );
    }

    /// #1683: a TMDB match that carries an AniList id becomes the AniList match its page
    /// draws, keeping its ids and what the person set on it, its schedule notes included.
    /// Every other match stays as it was.
    #[test]
    fn a_tmdb_match_with_an_anilist_id_becomes_the_anilist_match() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::TMDB_WITH_ANILIST - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO anilist_media (id, fetched_at, raw) VALUES (10, 0, '{}'), (11, 0, '{}');
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at, provider, anilist_id, mal_id,
                                     tmdb_id, tmdb_kind, tvmaze_id, confirmed, matched_at, episodes_set) VALUES
                   (1, 1, 'show', '/tv/A', 'A', 0, 'tmdb', 10, 100, 20, 'tv', NULL, 1, 5, 12),
                   (2, 1, 'show', '/tv/B', 'B', 0, 'tmdb', NULL, NULL, 21, 'tv', NULL, 1, 5, NULL),
                   (3, 1, 'show', '/tv/C', 'C', 0, 'anilist', 11, NULL, NULL, NULL, NULL, 0, 5, NULL),
                   (4, 1, 'show', '/tv/D', 'D', 0, 'tvmaze', NULL, NULL, NULL, NULL, 30, 0, 5, NULL);
                 INSERT INTO schedule_notes (series_id, season, first, last, at, set_at) VALUES
                   (1, NULL, 3, 4, 900, 1), (2, 1, 3, 3, 900, 2), (3, NULL, 3, 3, 900, 3), (4, 2, 3, 3, 900, 4);",
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        let read = |sql: &str| -> Vec<String> {
            let sql = sql.to_string();
            store
                .read(move |c| {
                    let mut stmt = c.prepare(&sql)?;
                    let rows = stmt.query_map([], |r| r.get(0))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        assert_eq!(
            read(
                "SELECT concat_ws(' ', id, provider, 'al', anilist_id, 'mal', mal_id, 'tmdb', tmdb_id, tmdb_kind,
                                  'tvmaze', tvmaze_id, 'set', confirmed, matched_at, episodes_set)
                 FROM series ORDER BY id"
            ),
            [
                "1 anilist al 10 mal 100 tmdb 20 tv tvmaze set 1 5 12",
                "2 tmdb al mal tmdb 21 tv tvmaze set 1 5",
                "3 anilist al 11 mal tmdb tvmaze set 0 5",
                "4 tvmaze al mal tmdb tvmaze 30 set 0 5",
            ]
        );
        assert_eq!(
            read(
                "SELECT concat_ws(' ', series_id, season, first, last, at, set_at)
                 FROM schedule_notes ORDER BY series_id"
            ),
            [
                "1 3 4 900 1",
                "2 1 3 3 900 2",
                "3 3 3 900 3",
                "4 2 3 3 900 4"
            ]
        );
    }

    /// #2238: a show an earlier restore left without its files waits for them, and one a
    /// scan found gone does not.
    #[test]
    fn a_show_an_earlier_restore_left_missing_waits_for_its_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::AWAITS_FILES - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at, missing_since) VALUES
                   (1, 1, 'show', '/tv/Restored', 'Restored', 100, 100),
                   (2, 1, 'show', '/tv/Deleted', 'Deleted', 100, 200),
                   (3, 1, 'show', '/tv/There', 'There', 100, NULL);",
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        let waiting: Vec<i64> = store
            .read(|c| {
                let mut stmt = c.prepare("SELECT id FROM series WHERE awaits_files ORDER BY id")?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                Ok(rows.collect::<Result<_, _>>()?)
            })
            .unwrap();
        assert_eq!(waiting, [1]);
    }

    /// #651: a database at the version before finishes taken back keeps all its
    /// history, and the new table starts empty. A finish taken back is cleared by
    /// a later finish of the same episode, never by an earlier one, and the series
    /// going takes it with it.
    #[test]
    fn the_version_before_finishes_taken_back_keeps_its_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::HISTORY_REMOVED - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
                   (1, 1, 'show', '/tv/A', 'A', 0), (2, 1, 'show', '/tv/B', 'B', 0);
                 INSERT INTO profiles (id, tailnet_user, created_at) VALUES (2, 'u2', 0);
                 INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 6);
                 INSERT INTO completed (profile_id, series_id, episode_key, at) VALUES
                   (1, 1, '1', 5), (1, 1, '2', 6), (2, 1, '1', 7);
                 INSERT INTO watch_log (series_id, episode_key, at, how) VALUES (1, '1', 5, 'played');
                 INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (1, '3', 10, 100, 8);",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let count = |sql: &str| -> i64 {
            let sql = sql.to_string();
            store
                .read(move |c| Ok(c.query_row(&sql, [], |r| r.get(0))?))
                .unwrap()
        };
        for (table, rows) in [
            ("views", 1),
            ("completed", 3),
            ("watch_log", 1),
            ("resume_points", 1),
            ("history_removed", 0),
        ] {
            assert_eq!(
                count(&format!("SELECT count(*) FROM {table}")),
                rows,
                "{table}"
            );
        }
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO history_removed (series_id, episode_key, at) VALUES (1, '3', 20), (1, '4', 20), (2, '1', 20);
                     INSERT INTO history_removed (profile_id, series_id, episode_key, at) VALUES (2, 1, '3', 20);
                     INSERT INTO completed (series_id, episode_key, at) VALUES (1, '3', 10), (1, '4', 30);",
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            count(
                "SELECT count(*) FROM history_removed WHERE profile_id = 1 AND series_id = 1 AND episode_key = '3'"
            ),
            1,
            "an earlier finish leaves the take-back"
        );
        assert_eq!(
            count("SELECT count(*) FROM history_removed WHERE episode_key = '4'"),
            0,
            "a later finish clears it"
        );
        store
            .write(|c| {
                c.execute("UPDATE completed SET at = 40 WHERE profile_id = 1 AND series_id = 1 AND episode_key = '3'", [])?;
                c.execute("DELETE FROM series WHERE id = 2", [])?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            count("SELECT count(*) FROM history_removed"),
            1,
            "only the other profile's take-back is left"
        );
        assert_eq!(count("SELECT profile_id FROM history_removed"), 2);
    }

    /// The watch log (#593) starts from the history already there: every
    /// completion a database at the version before it holds becomes one
    /// finish, copied once, and `completed` keeps every row it had.
    #[test]
    fn the_version_before_the_watch_log_copies_its_history_in_keeping_every_row() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::WATCH_LOG - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES
                   (1, 1, 'show', '/tv/A', 'A', 0),
                   (2, 1, 'show', '/tv/B', 'B', 0);
                 INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 5), (1, '2', 6), (2, 'S02E01', 7);
                 INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 6);
                 INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (2, 'S02E02', 10, 100, 8);",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let read = |sql: &str| -> Vec<(i64, String, i64)> {
            let sql = sql.to_string();
            store
                .read(move |c| {
                    let mut stmt = c.prepare(&sql)?;
                    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                    Ok(rows.collect::<Result<Vec<_>, _>>()?)
                })
                .unwrap()
        };
        let history = vec![
            (1, "1".to_string(), 5),
            (1, "2".to_string(), 6),
            (2, "S02E01".to_string(), 7),
        ];
        assert_eq!(
            read("SELECT series_id, episode_key, at FROM completed ORDER BY at"),
            history
        );
        assert_eq!(
            read(
                "SELECT series_id, episode_key, at FROM watch_log WHERE how = 'copied' ORDER BY at"
            ),
            history
        );
        assert_eq!(
            read("SELECT count(*), '', 0 FROM watch_log"),
            vec![(3, String::new(), 0)]
        );
        assert_eq!(
            read("SELECT series_id, episode_key, at FROM views"),
            vec![(1, "2".to_string(), 6)]
        );
        assert_eq!(
            read("SELECT series_id, episode_key, at FROM resume_points"),
            vec![(2, "S02E02".to_string(), 8)]
        );
    }

    /// #630: history, resume points and tracker accounts gain a profile. A database at
    /// the version before keeps every row, each now the owner's (profile 1); a write that
    /// names no profile is the owner's; and a second person's row for the same episode
    /// sits beside the owner's instead of replacing it.
    #[test]
    fn the_version_before_profiles_keeps_every_row_as_the_owners() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anibeam.db");
        {
            let mut c = rusqlite::Connection::open(&path).unwrap();
            migrations::MIGRATIONS
                .to_version(&mut c, migrations::PROFILES - 1)
                .unwrap();
            c.execute_batch(
                "INSERT INTO sources (id, path, added_at) VALUES (1, '/tv', 0);
                 INSERT INTO series (id, source_id, kind, path, folder_name, added_at) VALUES (1, 1, 'show', '/tv/A', 'A', 0);
                 INSERT INTO views (series_id, episode_key, at) VALUES (1, '2', 6);
                 INSERT INTO completed (series_id, episode_key, at) VALUES (1, '1', 5), (1, '2', 6);
                 INSERT INTO watch_log (series_id, episode_key, at, how) VALUES (1, '1', 4, 'played'), (1, '1', 5, 'played');
                 INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (1, '3', 10, 100, 8);
                 INSERT INTO tracker_accounts (tracker, user_id, username, connected_at, secret_store) VALUES ('anilist', 42, 'owner', 1, 'file');
                 INSERT INTO tracker_entries (tracker, media_id, status, progress, fetched_at, notes) VALUES ('anilist', 7, 'CURRENT', 2, 9, 'good');",
            )
            .unwrap();
        }
        let store = Store::open(&path.with_file_name("library.db")).unwrap();
        let count = |sql: &str| -> i64 {
            let sql = sql.to_string();
            store
                .read(move |c| Ok(c.query_row(&sql, [], |r| r.get(0))?))
                .unwrap()
        };
        for (table, rows) in [
            ("views", 1),
            ("completed", 2),
            ("watch_log", 2),
            ("resume_points", 1),
            ("tracker_accounts", 1),
            ("tracker_entries", 1),
        ] {
            assert_eq!(
                count(&format!("SELECT count(*) FROM {table}")),
                rows,
                "{table}"
            );
            assert_eq!(
                count(&format!(
                    "SELECT count(*) FROM {table} WHERE profile_id = 1"
                )),
                rows,
                "{table} is the owner's"
            );
        }
        assert_eq!(count("SELECT count(*) FROM profiles"), 1);
        assert_eq!(
            count("SELECT count(*) FROM tracker_entries WHERE notes = 'good' AND progress = 2"),
            1
        );
        assert_eq!(
            count(
                "SELECT count(*) FROM tracker_accounts WHERE username = 'owner' AND secret_store = 'file'"
            ),
            1
        );
        store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO profiles (id, tailnet_user, created_at) VALUES (2, 'u2', 0);
                     INSERT INTO completed (profile_id, series_id, episode_key, at) VALUES (2, 1, '1', 50);
                     INSERT INTO completed (series_id, episode_key, at) VALUES (1, '3', 7);
                     INSERT INTO tracker_accounts (profile_id, tracker, username) VALUES (2, 'anilist', 'friend');",
                )?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            count("SELECT count(*) FROM completed WHERE episode_key = '1'"),
            2
        );
        assert_eq!(
            count("SELECT profile_id FROM completed WHERE episode_key = '3'"),
            1,
            "a write naming no profile is the owner's"
        );
        assert_eq!(
            count("SELECT at FROM completed WHERE profile_id = 1 AND episode_key = '1'"),
            5
        );
        assert_eq!(count("SELECT count(*) FROM tracker_accounts"), 2);
    }
}
