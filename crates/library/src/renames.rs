//! A show whose folder was renamed, or a film whose file was, keeps its row
//! (#2146). A series is found by its path, so under a new name it would be a
//! new one, with no match and no history. A rename leaves the size and the
//! modified time of every file as they were, and that is what tells it here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use rusqlite::{Transaction, params};

use crate::scan::{Existing, folder_with_all, is_blank};
use crate::walk::{ScannedSeries, is_ignored_name};
use anibeam_contract::CoreError;
use anibeam_foundation::paths::under;

/// A file's size and modified time.
type Stamp = (u64, i64);

/// A series' kind and the stamps of all its files, in order.
type Print = (String, Vec<Stamp>);

/// A row whose path the walk did not find.
struct Gone {
    path: String,
    id: u64,
    files: Vec<(String, Stamp)>,
}

/// Which rows took a new path, and which blank ones went to free it.
#[derive(Default)]
pub(crate) struct Renamed {
    pub moved: Vec<u64>,
    pub deleted: Vec<u64>,
}

/// Moves each row that went to the walked series that has its files, with
/// its file rows, quick fixes and file origins. Only when that is certain:
/// one row and one series for the same files, none of the files still where
/// it was or on a drive that may be off, and no doubt which file is which.
/// `scanned` is the whole source's walk, so a scan of the new path alone finds
/// the row at the old one. It could not look for the files in `unseen`.
pub(crate) fn follow(
    tx: &Transaction,
    source: u64,
    scanned: &[ScannedSeries],
    unseen: &HashSet<&str>,
    in_scope: &dyn Fn(&str) -> bool,
    existing: &mut HashMap<(String, String), Existing>,
) -> Result<Renamed, CoreError> {
    let mut out = Renamed::default();
    let walked: HashSet<(&str, &str)> = scanned
        .iter()
        .map(|s| (s.kind.as_str(), s.path.as_str()))
        .collect();
    let missed: Vec<(&(String, String), &Existing)> = existing
        .iter()
        .filter(|((kind, path), e)| !e.missing && !walked.contains(&(kind, path)))
        .collect();
    if missed.is_empty() {
        return Ok(out);
    }
    let paths: HashSet<&str> = scanned
        .iter()
        .flat_map(|s| s.files.iter().map(|f| f.path.as_str()))
        .collect();
    let mut gone: BTreeMap<Print, Vec<Gone>> = BTreeMap::new();
    for ((kind, path), e) in missed {
        let files = files_of(tx, e.id)?;
        // A file where it was means another reading of the folder, not a rename.
        // One the walk could not look for may be where it was.
        if files
            .iter()
            .any(|(p, _)| paths.contains(p.as_str()) || unseen.contains(p.as_str()))
        {
            continue;
        }
        if let Some(stamps) = print(files.iter().map(|(_, stamp)| *stamp)) {
            gone.entry((kind.clone(), stamps)).or_default().push(Gone {
                path: path.clone(),
                id: e.id,
                files,
            });
        }
    }
    if gone.is_empty() {
        return Ok(out);
    }
    let root: String = tx.query_row(
        "SELECT path FROM sources WHERE id = ?1",
        params![source as i64],
        |r| r.get(0),
    )?;
    let mut came: HashMap<Print, Vec<&ScannedSeries>> = HashMap::new();
    for s in scanned {
        let Some(stamps) = print(s.files.iter().map(|f| (f.size, f.mtime))) else {
            continue;
        };
        let print = (s.kind.as_str().to_string(), stamps);
        // With something in it that could not be read, it may have more files.
        let all_read = || !unseen.iter().any(|u| under(u, &s.path));
        if gone.contains_key(&print) && all_read() && is_free(tx, existing, s)? {
            came.entry(print).or_default().push(s);
        }
    }
    for (print, rows) in gone {
        let ([row], Some([s])) = (&rows[..], came.get(&print).map(Vec::as_slice)) else {
            continue;
        };
        if !in_scope(&row.path) && !in_scope(&s.path) {
            continue;
        }
        let Some(pairs) = pair(row, s) else {
            continue;
        };
        if on_record(tx, s)? || !left(&root, &pairs) {
            continue;
        }
        let key = (print.0.clone(), s.path.clone());
        if let Some(blank) = existing.remove(&key) {
            tx.execute("DELETE FROM series WHERE id = ?1", params![blank.id as i64])?;
            out.deleted.push(blank.id);
        }
        tx.execute(
            "UPDATE series SET path = ?2 WHERE id = ?1",
            params![row.id as i64, s.path],
        )?;
        let folders = [
            folder_with_all(pairs.iter().map(|(from, _)| from.as_str()), &row.path),
            folder_with_all(pairs.iter().map(|(_, to)| to.as_str()), &s.path),
        ];
        for (from, to) in pairs {
            tx.execute(
                "UPDATE files SET path = ?2 WHERE path = ?1",
                params![from, to],
            )?;
            // Keyed by path alone, so a stale row already at the new path gives way.
            for table in ["file_fixes", "file_origins"] {
                tx.execute(
                    &format!("UPDATE OR REPLACE {table} SET path = ?2 WHERE path = ?1"),
                    params![from, to],
                )?;
            }
        }
        if let Some(mut e) = existing.remove(&(print.0, row.path.clone())) {
            // The folder its match was made with has its new name too (#2238)
            let [was, now] = folders;
            e.files_folder = e.files_folder.map(|folder| {
                if folder == was {
                    return now;
                }
                let below = folder.strip_prefix(&row.path);
                below.map_or_else(|| s.path.clone(), |below| format!("{}{below}", s.path))
            });
            existing.insert(key, e);
        }
        out.moved.push(row.id);
    }
    Ok(out)
}

fn files_of(tx: &Transaction, series: u64) -> Result<Vec<(String, Stamp)>, CoreError> {
    let mut stmt = tx.prepare_cached("SELECT path, size, mtime FROM files WHERE series_id = ?1")?;
    let rows = stmt.query_map(params![series as i64], |r| {
        Ok((r.get(0)?, (r.get::<_, i64>(1)? as u64, r.get(2)?)))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The stamps in order, or None when they say nothing: there are no files, or
/// one is empty, which is also how a file that could not be read is walked.
fn print(stamps: impl Iterator<Item = Stamp>) -> Option<Vec<Stamp>> {
    let mut stamps: Vec<Stamp> = stamps.collect();
    stamps.sort_unstable();
    stamps
        .first()
        .is_some_and(|(size, _)| *size > 0)
        .then_some(stamps)
}

/// Whether a walked series has no row yet, or one that holds nothing. A quick
/// fix is something: the row's own would replace it.
fn is_free(
    tx: &Transaction,
    existing: &HashMap<(String, String), Existing>,
    s: &ScannedSeries,
) -> Result<bool, CoreError> {
    let Some(e) = existing.get(&(s.kind.as_str().to_string(), s.path.clone())) else {
        return Ok(true);
    };
    let fixed: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM files f JOIN file_fixes x ON x.path = f.path
                         WHERE f.series_id = ?1)",
        params![e.id as i64],
        |r| r.get(0),
    )?;
    Ok(!fixed && is_blank(tx, e.id)?)
}

/// Each file of the row with the one it is now, or None when two of them could
/// be the same one: first the file at the same place in the folder, then the
/// only one left with its stamp.
fn pair(row: &Gone, s: &ScannedSeries) -> Option<Vec<(String, String)>> {
    let mut now: Vec<(&str, Stamp)> = s
        .files
        .iter()
        .map(|f| (f.path.as_str(), (f.size, f.mtime)))
        .collect();
    let mut pairs = Vec::with_capacity(row.files.len());
    let mut renamed = Vec::new();
    for (from, stamp) in &row.files {
        let same = from.strip_prefix(&row.path).and_then(|below| {
            now.iter()
                .position(|(to, at)| at == stamp && to.strip_prefix(&s.path) == Some(below))
        });
        match same {
            Some(i) => pairs.push((from.clone(), now.swap_remove(i).0.to_string())),
            None => renamed.push((from, stamp)),
        }
    }
    for (from, stamp) in renamed {
        let mut fits = now.iter().filter(|(_, at)| at == stamp);
        let (Some((to, _)), None) = (fits.next(), fits.next()) else {
            return None;
        };
        pairs.push((from.clone(), (*to).to_string()));
    }
    Some(pairs)
}

/// Whether every file has left its old path. A name that only changed case is
/// still found on a Mac and on Windows.
fn left(root: &str, files: &[(String, String)]) -> bool {
    let mut folders: HashMap<&Path, Option<bool>> = HashMap::new();
    files.iter().all(|(from, to)| {
        let folder = Path::new(from).parent().unwrap_or(Path::new(root));
        let there = *folders
            .entry(folder)
            .or_insert_with(|| is_there(Path::new(root), folder));
        match there {
            Some(true) => {
                from.to_lowercase() == to.to_lowercase()
                    || fs::symlink_metadata(from).is_err_and(|e| is_gone(&e))
            }
            Some(false) => true,
            None => false,
        }
    })
}

/// Whether a folder in the source is still there. None when nobody can tell:
/// what is left of its path is a link that leads nowhere or an empty folder,
/// and a drive that is off looks the same.
fn is_there(root: &Path, folder: &Path) -> Option<bool> {
    let below = folder
        .ancestors()
        .take_while(|p| p.starts_with(root) && *p != root);
    for at in below {
        match fs::symlink_metadata(at) {
            Err(e) if is_gone(&e) => continue,
            Err(_) => return None,
            Ok(_) => {}
        }
        if fs::metadata(at).ok()?.is_dir() {
            let kept = |e: fs::DirEntry| !is_ignored_name(&e.file_name().to_string_lossy());
            if !fs::read_dir(at).ok()?.flatten().any(kept) {
                return None;
            }
        }
        return Some(at == folder);
    }
    Some(folder == root)
}

fn is_gone(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Whether another series holds one of the files a walked series has now.
pub(crate) fn on_record(tx: &Transaction, s: &ScannedSeries) -> Result<bool, CoreError> {
    let mut stmt = tx.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM files f JOIN series s ON s.id = f.series_id
                         WHERE f.path = ?1 AND NOT (s.kind = ?2 AND s.path = ?3))",
    )?;
    for f in &s.files {
        if stmt.query_row(params![f.path, s.kind.as_str(), s.path], |r| r.get(0))? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::classifier::{classify, episode_key};
    use crate::scan::{Reconciled, reconcile_source};
    use crate::walk::ScannedFile;
    use anibeam_contract::SeriesKind;
    use anibeam_foundation::store::Store;

    /// A walked series whose files are `(name below it, size)`, or a film for no name.
    fn walked(path: &str, files: &[(&str, u64)]) -> ScannedSeries {
        let film = files[0].0.is_empty();
        let files = files.iter().map(|(name, size)| {
            let path = if film {
                path.to_string()
            } else {
                format!("{path}/{name}")
            };
            let name = path.rsplit('/').next().unwrap().to_string();
            let classified = classify(&name);
            ScannedFile {
                size: *size,
                mtime: 7,
                label: String::new(),
                episode_key: if film {
                    name.clone()
                } else {
                    episode_key(&classified, &name)
                },
                sidecars: Vec::new(),
                path,
                classified,
            }
        });
        ScannedSeries {
            kind: if film {
                SeriesKind::Movie
            } else {
                SeriesKind::Show
            },
            path: path.to_string(),
            name: path.rsplit('/').next().unwrap().to_string(),
            season_hint: None,
            files: files.collect(),
        }
    }

    fn store() -> (tempfile::TempDir, Arc<Store>) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("library.db")).unwrap();
        sql(
            &store,
            "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
        );
        (dir, store)
    }

    fn sql(store: &Store, sql: &'static str) {
        store.tx(move |tx| Ok(tx.execute_batch(sql)?)).unwrap();
    }

    fn scan(store: &Store, found: Vec<ScannedSeries>, only: Option<&str>) -> Reconciled {
        let only = only.map(|p| vec![p.to_string()]);
        store
            .tx(move |tx| reconcile_source(tx, 1, &found, &[], only.as_deref(), 20))
            .unwrap()
    }

    /// Every row a query gives, its columns as text.
    fn rows(store: &Store, sql: &'static str) -> Vec<String> {
        store
            .read(move |c| {
                let mut stmt = c.prepare(sql)?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                Ok(rows.collect::<Result<_, _>>()?)
            })
            .unwrap()
    }

    const SERIES: &str =
        "SELECT id || ' ' || path || CASE WHEN missing_since IS NULL THEN '' ELSE ' gone' END
                          FROM series ORDER BY id";
    const EPISODES: [(&str, u64); 3] = [
        ("Rain - 01.mkv", 10),
        ("Rain - 02.mkv", 20),
        ("NCOP1.mkv", 30),
    ];

    /// A matched show with a view, a resume point, a fix and an origin.
    fn with_show() -> (tempfile::TempDir, Arc<Store>) {
        let (dir, store) = store();
        scan(&store, vec![walked("/lib/Rain [BD]", &EPISODES)], None);
        sql(
            &store,
            "UPDATE series SET provider = 'mal', mal_id = 5, confirmed = 1, episodes_set = 12;
             INSERT INTO resume_points (series_id, episode_key, position, duration, at) VALUES (1, 'NCOP1.mkv', 5, 9, 1);
             INSERT INTO file_fixes (path, reading, was, fixed_at) VALUES
                 ('/lib/Rain [BD]/Rain - 02.mkv', '{}', '{}', 1);
             INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at) VALUES
                 ('/lib/Rain [BD]/Rain - 01.mkv', 'aa', 'Rain', 1);",
        );
        (dir, store)
    }

    #[test]
    fn a_renamed_folder_takes_the_row_and_all_that_goes_by_path() {
        // The watcher names the new folder alone; a folder that moved out from under
        // the scanned one is found all the same.
        for only in [None, Some("/lib/Rain"), Some("/lib/Rain [BD]")] {
            let (_dir, store) = with_show();
            let ids = rows(&store, "SELECT id || '' FROM files ORDER BY id");
            let r = scan(&store, vec![walked("/lib/Rain", &EPISODES)], only);
            assert_eq!((r.changed, r.added.len()), (vec![1], 0), "{only:?}");
            assert!(r.removed.is_empty() && r.forgotten.is_empty() && r.deleted.is_empty());
            assert_eq!(rows(&store, SERIES), ["1 /lib/Rain"]);
            assert_eq!(rows(&store, "SELECT folder_name FROM series"), ["Rain"]);
            assert_eq!(
                rows(&store, "SELECT mal_id || ' ' || episodes_set FROM series"),
                ["5 12"]
            );
            assert_eq!(rows(&store, "SELECT id || '' FROM files ORDER BY id"), ids);
            assert_eq!(
                rows(
                    &store,
                    "SELECT path FROM file_fixes UNION ALL SELECT path FROM file_origins"
                ),
                ["/lib/Rain/Rain - 02.mkv", "/lib/Rain/Rain - 01.mkv"]
            );
            assert_eq!(
                rows(&store, "SELECT episode_key FROM resume_points"),
                ["NCOP1.mkv"]
            );
            store.close();
        }
    }

    #[test]
    fn files_renamed_with_their_folder_keep_their_history() {
        let (_dir, store) = with_show();
        let now = [("01.mkv", 10), ("02.mkv", 20), ("Rain OP1.mkv", 30)];
        scan(&store, vec![walked("/lib/Rain", &now)], None);
        assert_eq!(rows(&store, SERIES), ["1 /lib/Rain"]);
        assert_eq!(
            rows(&store, "SELECT episode_key FROM resume_points"),
            ["Rain OP1.mkv"]
        );
        store.close();
    }

    #[test]
    fn a_renamed_film_keeps_its_history_under_its_new_name() {
        for only in [None, Some("/lib/Movies")] {
            let (_dir, store) = store();
            scan(&store, vec![walked("/lib/Movies/a.mkv", &[("", 40)])], None);
            sql(
                &store,
                "INSERT INTO completed (series_id, episode_key, at) VALUES (1, 'a.mkv', 3)",
            );
            scan(&store, vec![walked("/lib/Movies/b.mkv", &[("", 40)])], only);
            assert_eq!(rows(&store, SERIES), ["1 /lib/Movies/b.mkv"]);
            assert_eq!(rows(&store, "SELECT episode_key FROM completed"), ["b.mkv"]);
            store.close();
        }
    }

    #[test]
    fn a_row_moves_only_when_it_is_certain() {
        let mut other = EPISODES;
        other[1].1 = 21;
        let empty = EPISODES.map(|(name, _)| (name, 0));
        // Two folders with its files, a file that changed, one that is not there.
        for found in [
            vec![walked("/lib/A", &EPISODES), walked("/lib/B", &EPISODES)],
            vec![walked("/lib/A", &other)],
            vec![walked("/lib/A", &EPISODES[..2])],
            vec![walked("/lib/A", &empty)],
        ] {
            let (_dir, store) = with_show();
            let r = scan(&store, found, None);
            assert!(!r.added.is_empty() && r.changed.is_empty(), "{r:?}");
            assert_eq!(rows(&store, SERIES)[0], "1 /lib/Rain [BD] gone");
            store.close();
        }

        // Two rows went that had the same files.
        let (_dir, store) = with_show();
        let both = vec![
            walked("/lib/Rain [BD]", &EPISODES),
            walked("/lib/Rain [TV]", &EPISODES),
        ];
        scan(&store, both, None);
        let r = scan(&store, vec![walked("/lib/Rain", &EPISODES)], None);
        assert_eq!((r.added.len(), r.removed), (1, vec![1]));
        store.close();
    }

    /// Two files of one size and time, both under a new name: which is which
    /// is not known. In their old places below the folder it is.
    #[test]
    fn files_that_look_alike_go_by_their_place_or_not_at_all() {
        let old = [("a - 01.mkv", 10), ("a - 02.mkv", 10)];
        for (now, moves) in [
            (old, true),
            ([("b - 01.mkv", 10), ("b - 02.mkv", 10)], false),
        ] {
            let (_dir, store) = store();
            scan(&store, vec![walked("/lib/A", &old)], None);
            let r = scan(&store, vec![walked("/lib/B", &now)], None);
            assert_eq!(r.changed == [1], moves, "{r:?}");
            assert_eq!(r.added.is_empty(), moves, "{r:?}");
            store.close();
        }
    }

    /// A drive failed to give one of the files. Its row stays, and the series that
    /// has the same files is another one.
    #[test]
    fn a_file_that_could_not_be_looked_for_was_not_renamed() {
        let (_dir, store) = with_show();
        let r = store
            .tx(|tx| {
                let unseen = ["/lib/Rain [BD]/Rain - 01.mkv".to_string()];
                reconcile_source(tx, 1, &[walked("/lib/Rain", &EPISODES)], &unseen, None, 20)
            })
            .unwrap();
        assert_eq!((r.added.len(), r.changed.len()), (1, 0));
        assert_eq!(rows(&store, SERIES)[0], "1 /lib/Rain [BD]");
        store.close();
    }

    /// The walk passes over a folder it may not read. Its files elsewhere are a copy.
    #[test]
    fn a_folder_that_is_still_there_was_not_renamed() {
        let (_dir, store, lib) = on_disk("Rain");
        let (old, copy) = (lib.join("Rain"), lib.join("Copy"));
        let one = [("Rain - 01.mkv", 10)];
        scan(&store, vec![walked(&old.to_string_lossy(), &one)], None);
        let r = scan(&store, vec![walked(&copy.to_string_lossy(), &one)], None);
        assert_eq!((r.added.len(), r.changed.len()), (1, 0));
        store.close();
    }

    /// A library folder with one show in it, scanned as it is on disk.
    fn on_disk(show: &str) -> (tempfile::TempDir, Arc<Store>, std::path::PathBuf) {
        let (dir, store) = store();
        let lib = dir.path().join("lib");
        fs::create_dir_all(lib.join(show)).unwrap();
        for (name, size) in [("Rain - 01.mkv", 10), ("Rain - 02.mkv", 20)] {
            fs::write(lib.join(show).join(name), vec![0; size]).unwrap();
        }
        let root = lib.to_string_lossy().into_owned();
        store
            .tx(move |tx| Ok(tx.execute("UPDATE sources SET path = ?1", [root])?))
            .unwrap();
        (dir, store, lib)
    }

    fn walk(store: &Store, lib: &Path) -> Reconciled {
        scan(store, crate::walk::scan_source(lib).unwrap(), None)
    }

    #[test]
    fn a_show_in_a_recycle_bin_is_deleted_not_renamed() {
        for bin in ["#recycle", "@Recycle", "$RECYCLE.BIN"] {
            let (_dir, store, lib) = on_disk("Rain");
            assert_eq!(walk(&store, &lib).added, [1]);
            fs::create_dir(lib.join(bin)).unwrap();
            fs::rename(lib.join("Rain"), lib.join(bin).join("Rain")).unwrap();
            let r = walk(&store, &lib);
            assert_eq!((r.forgotten, r.added.len()), (vec![1], 0), "{bin}");
            store.close();
        }
    }

    /// A drive that is off leaves an empty mount point or a dead link. A show copied
    /// off it stays on the drive, and the copy is another one. The drive holds the
    /// show, two of them, or one season of it.
    #[test]
    #[cfg(unix)]
    fn a_show_on_a_drive_that_may_be_off_keeps_its_row_from_a_copy() {
        for (folder, on, copy, beside) in [
            ("drive/Rain", "drive", "Rain", false),
            ("drive/Rain", "drive", "Rain", true),
            (
                "Rain/Season 1",
                "Rain/Season 1",
                "Rain Copy/Season 1",
                false,
            ),
        ] {
            for linked in [false, true] {
                let (dir, store, lib) = on_disk(folder);
                if beside {
                    fs::create_dir(lib.join("drive/Snow")).unwrap();
                    fs::write(lib.join("drive/Snow/Snow - 01.mkv"), b"xxx").unwrap();
                }
                let (at, drive) = (lib.join(on), dir.path().join("drive"));
                if linked {
                    fs::rename(&at, &drive).unwrap();
                    std::os::unix::fs::symlink(&drive, &at).unwrap();
                }
                walk(&store, &lib);

                fs::create_dir_all(lib.join(copy)).unwrap();
                for name in ["Rain - 01.mkv", "Rain - 02.mkv"] {
                    let old = lib.join(folder).join(name);
                    fs::rename(old, lib.join(copy).join(name)).unwrap();
                }
                if linked {
                    fs::remove_dir_all(&drive).unwrap();
                } else {
                    fs::remove_dir_all(&at).unwrap();
                    fs::create_dir(&at).unwrap();
                }
                let r = walk(&store, &lib);
                let case = format!("{folder} beside {beside} linked {linked}: {r:?}");
                assert!(r.added.len() == 1 && r.changed.is_empty(), "{case}");
                store.close();
            }
        }
    }

    /// Moved to another folder, with something left beside it or in its own. Two
    /// shows in the folder, so that each has a path of its own below it.
    #[test]
    fn a_show_moved_out_of_a_folder_that_holds_more_is_followed() {
        for left in ["Shows/notes.txt", "Shows/Rain/cover.jpg"] {
            let (_dir, store, lib) = on_disk("Shows/Rain");
            fs::write(lib.join(left), b"x").unwrap();
            fs::create_dir(lib.join("Shows/Snow")).unwrap();
            fs::write(lib.join("Shows/Snow/Snow - 01.mkv"), b"xxx").unwrap();
            assert_eq!(walk(&store, &lib).added, [1, 2]);
            fs::create_dir(lib.join("Rain")).unwrap();
            for name in ["Rain - 01.mkv", "Rain - 02.mkv"] {
                let old = lib.join("Shows/Rain").join(name);
                fs::rename(old, lib.join("Rain").join(name)).unwrap();
            }
            if left.starts_with("Shows/notes") {
                fs::remove_dir(lib.join("Shows/Rain")).unwrap();
            }
            let r = walk(&store, &lib);
            // Snow is read one folder up now that it is alone there.
            assert_eq!((r.changed, r.added.len()), (vec![1, 2], 0), "{left}");
            store.close();
        }
    }

    #[test]
    fn a_row_already_at_the_new_path_gives_way_only_when_it_holds_nothing() {
        for (held, rows_after) in [
            ("", vec!["1 /lib/Rain"]),
            (
                "INSERT INTO local_entries (series_id, status, updated_at) VALUES (2, 'planning', 1)",
                vec!["1 /lib/Rain [BD] gone", "2 /lib/Rain"],
            ),
            (
                "INSERT INTO file_fixes (path, reading, was, fixed_at) VALUES ('/lib/Rain/Rain - 01.mkv', '{}', '{}', 9)",
                vec!["1 /lib/Rain [BD] gone", "2 /lib/Rain"],
            ),
        ] {
            let (_dir, store) = with_show();
            // Copied first, and the old folder deleted after.
            let both = vec![
                walked("/lib/Rain [BD]", &EPISODES),
                walked("/lib/Rain", &EPISODES),
            ];
            scan(&store, both, None);
            sql(&store, held);
            let r = scan(&store, vec![walked("/lib/Rain", &EPISODES)], None);
            assert_eq!(rows(&store, SERIES), rows_after);
            assert_eq!(r.deleted.is_empty(), !held.is_empty());
            store.close();
        }
    }

    /// Files read from another folder than before are not renamed. The row goes down to
    /// its first season by the rules for that (#2238).
    #[test]
    fn a_folder_read_another_way_is_no_rename() {
        let (_dir, store) = store();
        scan(
            &store,
            vec![walked("/lib/Rain", &[("Season 1/Rain - 01.mkv", 10)])],
            None,
        );
        let r = scan(
            &store,
            vec![walked("/lib/Rain/Season 1", &[("Rain - 01.mkv", 10)])],
            None,
        );
        assert_eq!((r.added.len(), r.changed), (0, vec![1]));
        assert_eq!(rows(&store, SERIES), ["1 /lib/Rain/Season 1"]);
        store.close();
    }

    /// #2238: a show read from its first season alone, whose folder gets a new name, still
    /// goes down to that season when the second is there, whatever that is called by now.
    #[test]
    fn a_renamed_show_still_goes_down_to_its_first_season() {
        for first in ["Season 1", "Rain S01"] {
            let (_dir, store) = store();
            let (old, new) = ("Season 1/Rain - 01.mkv", format!("{first}/Rain - 01.mkv"));
            scan(&store, vec![walked("/lib/Rain [BD]", &[(old, 10)])], None);
            sql(&store, "UPDATE series SET provider = 'mal', confirmed = 1");
            scan(&store, vec![walked("/lib/Rain", &[(&new, 10)])], None);
            assert_eq!(rows(&store, SERIES), ["1 /lib/Rain"]);
            let one = [("Rain - 01.mkv", 10)];
            let both = vec![
                walked(&format!("/lib/Rain/{first}"), &one),
                walked("/lib/Rain/Season 2", &[("Rain - 01.mkv", 20)]),
            ];
            scan(&store, both, None);
            assert_eq!(rows(&store, SERIES)[0], format!("1 /lib/Rain/{first}"));
            store.close();
        }
    }

    #[test]
    fn a_renamed_folder_of_shows_takes_every_one_along() {
        let (_dir, store) = store();
        let shows = |at: &str| {
            [("A", 10), ("B", 20), ("C", 30)]
                .map(|(name, size)| walked(&format!("/lib/{at}/{name}"), &[("01.mkv", size)]))
                .to_vec()
        };
        scan(&store, shows("Old"), None);
        let r = scan(&store, shows("New"), Some("/lib/New"));
        assert_eq!(r.changed, [1, 2, 3]);
        assert_eq!(
            rows(&store, SERIES),
            ["1 /lib/New/A", "2 /lib/New/B", "3 /lib/New/C"]
        );
        store.close();
    }
}
