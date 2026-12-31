//! The three databases of a device (#2026) and how one connection holds them.
//!
//! - `library.db`, the main one: the shows, their files, what was watched, scores, notes,
//!   the trackers' lists and the metadata.
//! - `stats.db`, attached as `stats`: the watch log and the activity log.
//! - `settings.db`, attached as `settings`: preferences, endpoint repos and endpoints.
//!
//! No two of them name a table alike, so a statement names a table as it always did and
//! SQLite finds it. A foreign key cannot reach from one file into another: a row of the
//! stats that names a series is kept right by `sql/gone_shows.sql`.
//!
//! A transaction is all or nothing in each file. A power cut in the middle of a commit
//! can leave one file with it and another without, which SQLite says of every attached
//! database in WAL mode. The one place where that shows is a series that went without its
//! finishes, and `settle` puts it right at the next start.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use super::migrations::{self, Attached, SETTINGS, STATS};
use anibeam_contract::CoreError;

const GONE_SHOWS: &str = include_str!("sql/gone_shows.sql");

/// The bytes a write-ahead log is cut back to once its pages are in the database.
const WAL_KEPT: i64 = 4 * 1024 * 1024;

/// The fewest empty bytes worth writing the library out again for.
const WORTH_SHRINKING: i64 = 4 * 1024 * 1024;

/// Where the three are, and the one file they came from.
#[derive(Clone, Debug)]
pub(crate) struct Files {
    pub library: PathBuf,
    pub stats: PathBuf,
    pub settings: PathBuf,
    /// Everything in one file, up to #2026. Read once, never written.
    pub one_file: PathBuf,
}

impl Files {
    /// The set `library` belongs to: the others lie beside it.
    pub fn beside(library: &Path) -> Files {
        Files {
            library: library.to_path_buf(),
            stats: library.with_file_name("stats.db"),
            settings: library.with_file_name("settings.db"),
            one_file: library.with_file_name("anibeam.db"),
        }
    }

    fn attached(&self) -> [(&Path, Attached); 2] {
        [(&self.stats, STATS), (&self.settings, SETTINGS)]
    }

    /// The writing connection: all three open, in WAL mode and up to date.
    pub fn open(&self) -> Result<Connection, CoreError> {
        let mut conn = Connection::open(&self.library)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        wal(&conn, "main")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        if let Some(found) = migrations::apply(&mut conn)? {
            newer(&conn, "main", &self.library, found);
        }
        shrink(&conn);
        for (path, database) in self.attached() {
            attach(&conn, path, database.schema)?;
            wal(&conn, database.schema)?;
            if let Some(found) = database.apply(&mut conn)? {
                newer(&conn, database.schema, path, found);
            }
        }
        conn.execute_batch(GONE_SHOWS)?;
        settle(&mut conn)?;
        Ok(conn)
    }

    /// A connection that only reads. The files it attaches are read-only too.
    pub fn reader(&self) -> Result<Connection, CoreError> {
        let conn = Connection::open_with_flags(
            &self.library,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(Duration::from_secs(5))?;
        for (path, database) in self.attached() {
            attach(&conn, path, database.schema)?;
        }
        Ok(conn)
    }
}

/// One process at a time makes, moves and migrates the databases: a window and a command
/// line can start together, and SQLite does not wait its turn for a switch to WAL mode.
pub(crate) struct Turn {
    path: PathBuf,
    _held: File,
}

impl Turn {
    pub fn wait(files: &Files) -> Result<Turn, CoreError> {
        let path = files.library.with_extension("db.lock");
        let io = |e| CoreError::io_at(path.to_string_lossy(), e);
        let held = File::create(&path).map_err(io)?;
        match held.lock() {
            // A file system with no locks has no second process waiting on one either.
            Err(e) if e.kind() != std::io::ErrorKind::Unsupported => return Err(io(e)),
            _ => {}
        }
        Ok(Turn { path, _held: held })
    }
}

impl Drop for Turn {
    /// Whoever still waits on the removed file finds everything made, and so does whoever
    /// comes after with a new one.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub(crate) fn attach(conn: &Connection, path: &Path, schema: &str) -> Result<(), CoreError> {
    let path = path.to_str().ok_or_else(|| CoreError::Storage {
        message: format!("{} is not a name SQLite can open", path.display()),
    })?;
    conn.execute(&format!("ATTACH DATABASE ?1 AS {schema}"), [path])?;
    Ok(())
}

/// The stats and the settings of a library in memory, for tests.
pub(crate) fn attach_in_memory(conn: &mut Connection) -> Result<(), CoreError> {
    for database in [STATS, SETTINGS] {
        attach(conn, Path::new(":memory:"), database.schema)?;
        database.apply(conn)?;
    }
    conn.execute_batch(GONE_SHOWS)?;
    Ok(())
}

/// Finishes of a series the library does not have: a power cut took one half of a commit,
/// or somebody put another `library.db` there. The library hands a free id out again, so
/// left alone they would become the next new show's. Their hours stay, without a name.
fn settle(conn: &mut Connection) -> Result<(), CoreError> {
    let tx = conn.transaction()?;
    let lost: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT series_id FROM watch_log
             WHERE series_id IS NOT NULL AND series_id NOT IN (SELECT id FROM series)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for series in lost {
        tx.execute(
            "INSERT INTO gone_shows (kind, name, gone_at) VALUES ('show', '', CAST(strftime('%s', 'now') AS INTEGER))",
            [],
        )?;
        tx.execute(
            "UPDATE watch_log SET show_id = ?1, series_id = NULL WHERE series_id = ?2",
            [tx.last_insert_rowid(), series],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn wal(conn: &Connection, schema: &str) -> Result<(), CoreError> {
    let mode: String =
        conn.pragma_update_and_check(Some(schema), "journal_mode", "WAL", |r| r.get(0))?;
    if mode.to_lowercase() != "wal" {
        return Err(CoreError::Storage {
            message: format!(
                "journal_mode is {mode}, not wal; is the data directory on a network filesystem?"
            ),
        });
    }
    conn.pragma_update(Some(schema), "synchronous", "NORMAL")?;
    // One large write leaves the log at its size for good otherwise.
    conn.pragma_update_and_check(Some(schema), "journal_size_limit", WAL_KEPT, |_| Ok(()))?;
    Ok(())
}

/// Gives the disk back what a migration or an older build's leftovers freed, which SQLite
/// keeps inside the file otherwise. Only when most of the file is empty, so an ordinary
/// start does nothing. It is not worth a failed start: a full disk leaves the file large.
fn shrink(conn: &Connection) {
    let pages = |name: &str| conn.pragma_query_value(Some("main"), name, |r| r.get::<_, i64>(0));
    let (Ok(free), Ok(all), Ok(size)) = (
        pages("freelist_count"),
        pages("page_count"),
        pages("page_size"),
    ) else {
        return;
    };
    if free * size < WORTH_SHRINKING || free * 2 < all {
        return;
    }
    if let Err(e) = conn.execute_batch("VACUUM main; PRAGMA main.wal_checkpoint(TRUNCATE);") {
        eprintln!("store: the library keeps its size: {e}");
    }
}

/// A database a newer build wrote is opened as it is. It is copied once per newer version,
/// so the file as that build left it survives whatever this one writes into it.
fn newer(conn: &Connection, schema: &str, path: &Path, found: i64) {
    let backup = path.with_extension(format!("db.schema-{found}.bak"));
    if !backup.exists() {
        let _ = conn.execute(
            &format!("VACUUM {schema} INTO ?1"),
            [backup.to_string_lossy()],
        );
    }
    eprintln!(
        "store: {} has schema {found}, newer than this build's; opened as is, backup at {}",
        path.display(),
        backup.display()
    );
}
