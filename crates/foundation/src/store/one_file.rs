//! From one database to three (#2026).
//!
//! Up to schema 37 everything was in `anibeam.db`. The first start of a build that keeps
//! three databases makes them out of it, whatever version it stopped at: the old file is
//! copied, the copy is brought up to 37 by the same migrations as ever, and the stats and
//! the settings move out of the copy into files of their own.
//!
//! The old file is only read. It stays where it was as the backup, and an older build
//! started again finds it as it left it.
//!
//! The three are made under other names and take their own once every row is checked,
//! the library last. So a `library.db` with a schema in it is what says the move is done: a
//! move cut short anywhere before that is thrown away and made again from the old file.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use super::files::{Files, attach};
use super::migrations::{self, Attached, SETTINGS, STATS};
use anibeam_contract::CoreError;

/// What leaves the library, and for where.
const MOVES: [(Attached, &[&str]); 2] = [
    (STATS, &["watch_log", "events"]),
    (
        SETTINGS,
        &["settings", "endpoint_repos", "installed_endpoints"],
    ),
];

/// Makes the three databases out of the old one when there is one and it was not done
/// before. Does nothing on a new device.
pub(crate) fn split(files: &Files) -> Result<(), CoreError> {
    if !files.one_file.exists() || done(&files.library) {
        return Ok(());
    }
    // A window and a command line can start together. The second waits, and then finds the
    // library there.
    let turn_path = files.library.with_extension("db.lock");
    let turn = File::create(&turn_path).map_err(|e| io(&turn_path, e))?;
    turn.lock().map_err(|e| io(&turn_path, e))?;
    if done(&files.library) {
        return Ok(());
    }
    let making = Files {
        library: made(&files.library),
        stats: made(&files.stats),
        settings: made(&files.settings),
        one_file: files.one_file.clone(),
    };
    let all = [&making.stats, &making.settings, &making.library];
    for path in all {
        remove(path)?;
    }
    if let Err(e) = make(&making).and_then(|()| take_their_names(&making, files)) {
        for path in all {
            let _ = remove(path);
        }
        return Err(e);
    }
    let _ = fs::remove_file(&turn_path);
    Ok(())
}

/// Whether there is a library already. An empty file of that name is none: `sqlite3` makes
/// one for whoever mistypes a path, and it must not hide the old database for good. One
/// that cannot be read is left for the opening to report, never replaced.
fn done(library: &Path) -> bool {
    library.exists()
        && Connection::open_with_flags(library, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(CoreError::from)
            .and_then(|c| migrations::user_version(&c, "main"))
            .map_or(true, |version| version > 0)
}

fn make(making: &Files) -> Result<(), CoreError> {
    {
        let old = open_old(&making.one_file)?;
        let mut copy = Connection::open(&making.library)?;
        Backup::new(&old, &mut copy)?.run_to_completion(1024, Duration::ZERO, None)?;
    }
    let mut conn = Connection::open(&making.library)?;
    // The copy carries the old file's WAL mode. One plain file each is what gets renamed.
    conn.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    drop_orphans(&conn)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::apply_one_file(&mut conn)?;
    for ((database, tables), path) in MOVES.iter().zip([&making.stats, &making.settings]) {
        attach(&conn, path, database.schema)?;
        conn.pragma_update(Some(database.schema), "synchronous", "FULL")?;
        database.apply(&mut conn)?;
        let tx = conn.transaction()?;
        for table in *tables {
            copy_table(&tx, database.schema, table)?;
        }
        tx.commit()?;
    }
    // A file from a build past the last one-file version keeps its version, so the list
    // does not run what takes the tables out.
    if migrations::apply(&mut conn)?.is_some() {
        conn.execute_batch(migrations::OWN_DATABASES_SQL)?;
    }
    for schema in ["main", STATS.schema, SETTINGS.schema] {
        let said: String = conn.pragma_query_value(Some(schema), "quick_check", |r| r.get(0))?;
        // Damage was in the old file and came along with the pages. The app ran on it
        // yesterday, so it is no reason to keep the person out today.
        if said != "ok" {
            eprintln!("store: {schema}: {said}");
        }
    }
    conn.close().map_err(|(_, e)| CoreError::from(e))
}

/// Takes out rows that name a row that is not there. Anibeam never writes one, but another
/// program editing the file can, and every migration refuses the whole database over it.
/// Nothing could reach these rows, and the old file still has them.
fn drop_orphans(conn: &Connection) -> Result<(), CoreError> {
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    // Taking one out can leave the rows that named it.
    loop {
        let orphans: Vec<(String, i64)> = conn
            .prepare("SELECT DISTINCT \"table\", rowid FROM pragma_foreign_key_check WHERE rowid IS NOT NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        if orphans.is_empty() {
            return Ok(());
        }
        eprintln!(
            "store: {} rows named a row that is gone and stay behind",
            orphans.len()
        );
        for (table, rowid) in orphans {
            conn.execute(
                &format!("DELETE FROM \"{table}\" WHERE rowid = ?1"),
                [rowid],
            )?;
        }
    }
}

/// Read-only, so that not even a leftover WAL is folded into the old file. A WAL whose index
/// cannot be made that way (a directory that was read-only) needs the writing kind.
fn open_old(path: &Path) -> Result<Connection, CoreError> {
    let read = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .and_then(|c| {
        c.busy_timeout(Duration::from_secs(5))?;
        c.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
        Ok(c)
    });
    match read {
        Ok(conn) => Ok(conn),
        Err(_) => {
            let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
            conn.busy_timeout(Duration::from_secs(5))?;
            Ok(conn)
        }
    }
}

/// Copies a table row by row, row ids included (the endpoints are listed by theirs), and
/// checks that what arrived is what was there.
fn copy_table(conn: &Connection, schema: &str, table: &str) -> Result<(), CoreError> {
    let columns: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info(?1, 'main')")?
        .query_map([table], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if columns.is_empty() {
        return Err(CoreError::Storage {
            message: format!("the old database has no {table}"),
        });
    }
    let columns = columns.join(", ");
    conn.execute_batch(&format!(
        "INSERT INTO {schema}.{table} (rowid, {columns}) SELECT rowid, {columns} FROM main.{table}"
    ))?;
    let lost: i64 = conn.query_row(
        &format!(
            "SELECT abs((SELECT count(*) FROM main.{table}) - (SELECT count(*) FROM {schema}.{table}))
                  + (SELECT count(*) FROM (SELECT rowid, {columns} FROM main.{table}
                                           EXCEPT SELECT rowid, {columns} FROM {schema}.{table}))"
        ),
        [],
        |r| r.get(0),
    )?;
    if lost > 0 {
        return Err(CoreError::Storage {
            message: format!("{lost} rows of {table} did not reach their own database"),
        });
    }
    Ok(())
}

fn take_their_names(making: &Files, files: &Files) -> Result<(), CoreError> {
    let pairs = [
        (&making.stats, &files.stats),
        (&making.settings, &files.settings),
        (&making.library, &files.library),
    ];
    for (from, _) in pairs {
        File::options()
            .write(true)
            .open(from)
            .and_then(|f| f.sync_all())
            .map_err(|e| io(from, e))?;
    }
    for (from, to) in pairs {
        // A library taken away by hand leaves the other two behind, and so does a move cut
        // short between these renames. An empty library can be in the way too. Kept either way, with the WAL that belongs to it.
        for side in sides(to) {
            if side.exists() {
                fs::rename(&side, aside(&side)).map_err(|e| io(&side, e))?;
            }
        }
        fs::rename(from, to).map_err(|e| io(to, e))?;
    }
    // The names are only sure to outlive a power cut once the directory is written too.
    // Windows has no such call.
    #[cfg(unix)]
    if let Some(dir) = files.library.parent() {
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    Ok(())
}

fn made(path: &Path) -> PathBuf {
    with_end(path, ".new")
}

fn aside(path: &Path) -> PathBuf {
    with_end(path, ".old")
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// A database and the files SQLite keeps beside it.
fn sides(path: &Path) -> [PathBuf; 4] {
    ["", "-wal", "-shm", "-journal"].map(|end| with_end(path, end))
}

fn remove(path: &Path) -> Result<(), CoreError> {
    for side in sides(path) {
        match fs::remove_file(&side) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(&side, e)),
            _ => {}
        }
    }
    Ok(())
}

fn io(path: &Path, e: std::io::Error) -> CoreError {
    CoreError::io_at(path.to_string_lossy(), e)
}

#[cfg(test)]
mod tests;
