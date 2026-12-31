//! Deleting episodes (#158): the files of chosen episodes, with their subtitle sidecars, out
//! of the library. On a desktop they go to the trash, where they can be put back; a phone has
//! no trash and deletes them (`library::trash`). The series is scanned again at once, so its
//! page and cubes follow without waiting on the watcher. A torrent that held one of the files
//! leaves the client with them (#266), and Delete watched does the same across the whole
//! library at once.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{OptionalExtension, params};

use crate::Incoming;
use crate::Library;
use crate::inner_drives::{self, Away};
use crate::mounts::Table;
use crate::walk;
use anibeam_contract::i18n::tr;
use anibeam_contract::*;
use anibeam_foundation::paths::under;
use anibeam_foundation::services::Services;

/// One file row as the delete needs it.
struct Row {
    series: u64,
    path: String,
    /// The history key, for counting episodes rather than files: it tells two seasons
    /// apart, and two releases of one episode share it.
    episode_key: String,
    is_episode: bool,
    sidecars: Vec<Sidecar>,
}

/// How many episodes `rows`, all of one series, are.
fn count<'a>(rows: impl Iterator<Item = &'a Row>) -> usize {
    rows.map(|r| r.episode_key.as_str())
        .collect::<HashSet<_>>()
        .len()
}

/// The paths to remove for `files`, every one checked: each must be a row of `series`, an
/// absolute plain path, and sit strictly inside a library source. One that fails refuses the
/// whole request, as the trash does for a show. What a drive that is `away` took with it is
/// not looked for.
fn paths(
    rows: &[(u64, Option<Row>)],
    series: u64,
    sources: &[String],
    away: &Away,
) -> Result<Vec<PathBuf>, CoreError> {
    let sources: Vec<PathBuf> = sources
        .iter()
        .map(|s| PathBuf::from(s.trim_end_matches('/')))
        .collect();
    let mut out = Vec::new();
    for (id, row) in rows {
        let row = row.as_ref().ok_or_else(|| {
            CoreError::invalid(
                "files",
                tr(
                    "core-library-no-such-file",
                    &[("id", id.to_string().into())],
                ),
            )
        })?;
        if row.series != series {
            return Err(CoreError::invalid(
                "files",
                tr(
                    "core-library-file-elsewhere-not-removed",
                    &[("id", id.to_string().into())],
                ),
            ));
        }
        let main = PathBuf::from(&row.path);
        for p in
            std::iter::once(main.clone()).chain(row.sidecars.iter().map(|s| PathBuf::from(&s.path)))
        {
            let plain = p.is_absolute()
                && !p
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir));
            let inside = sources.iter().any(|s| p.starts_with(s) && p != *s);
            if !plain || !inside {
                return Err(CoreError::invalid(
                    "files",
                    tr(
                        "core-library-file-outside",
                        &[("path", p.display().to_string().into())],
                    ),
                ));
            }
            if away.took(&p.to_string_lossy()) {
                continue;
            }
            match walk::is_there(&p) {
                Ok(true) => out.push(p),
                // It may well be there, as in a folder that may not be entered (#2142).
                Err(e) if p == main => return Err(CoreError::io_at(&row.path, e)),
                // Already gone (a sidecar, or a file removed by hand that the library
                // still lists): nothing to move, and the rescan below drops its row.
                _ => {}
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// The downloads team, which a delete asks what is still being written and hands the
/// torrents of the trashed files. Missing only while the core goes away, and then nothing
/// is deleted: a file is never trashed without asking.
fn downloads_of(library: &Library) -> Result<Arc<dyn Incoming>, CoreError> {
    library
        .incoming
        .get()
        .ok_or_else(|| CoreError::internal("core is shutting down"))
}

pub fn delete_episodes(
    library: &Arc<Library>,
    series: u64,
    files: Vec<u64>,
    stop_following: bool,
    stop_downloading: Vec<u32>,
) -> Result<Reply, CoreError> {
    if files.is_empty() && stop_downloading.is_empty() {
        return Ok(Reply::Ok);
    }
    let downloads = downloads_of(library)?;
    let (rows, sources, title) = library.services.store.read(|c| {
        let mut rows = Vec::new();
        for id in &files {
            let row = c
                .query_row(
                    "SELECT series_id, path, sidecars, episode_key, kind = 'episode' FROM files WHERE id = ?1",
                    params![*id as i64],
                    |r| {
                        Ok(Row {
                            series: r.get::<_, i64>(0)? as u64,
                            path: r.get(1)?,
                            sidecars: serde_json::from_str(&r.get::<_, String>(2)?)
                                .unwrap_or_default(),
                            episode_key: r.get(3)?,
                            is_episode: r.get(4)?,
                        })
                    },
                )
                .ok();
            rows.push((*id, row));
        }
        let mut stmt = c.prepare("SELECT path FROM sources")?;
        let sources = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        let title: String = c
            .query_row(
                "SELECT folder_name FROM series WHERE id = ?1",
                params![series as i64],
                |r| r.get(0),
            )
            .unwrap_or_default();
        Ok((rows, sources, title))
    })?;
    let away = look_for(library, rows.iter().filter_map(|(_, r)| r.as_ref()))?;
    let targets = paths(&rows, series, &sources, &away)?;
    let went = |r: &&Row| targets.iter().any(|t| *t == Path::new(&r.path));
    let n = count(rows.iter().filter_map(|(_, r)| r.as_ref()).filter(went));
    // A trash that fails part way has still moved what it moved: the library is read again
    // either way, and the failure is reported after.
    let moved = super::trash::move_to_trash(&targets);
    downloads.clone().files_gone(gone(&targets));
    // Asked only once the files went: a delete refused or failed keeps the follow and the
    // downloads
    if moved.is_ok() && !stop_downloading.is_empty() {
        downloads
            .clone()
            .stop_downloading(series, stop_downloading, title.clone());
    }
    if stop_following && moved.is_ok() {
        downloads.stop_following(series, title.clone());
    }
    if moved.is_ok() && n > 0 {
        let line = format!(
            "{} {} of {title} {}",
            n,
            anibeam_foundation::words::pick(n, "episode", "episodes"),
            if super::trash::WHERE == "deleted" {
                "deleted"
            } else {
                "moved to the trash"
            }
        );
        library.services.bus.say(
            Level::Info,
            Stage::Library,
            anibeam_contract::words!(
                "core-library-episodes-removed",
                count = n,
                title = &title,
                place = trash_where()
            ),
            line,
            EventBody::Notice,
        );
    }
    let dropped = if moved.is_ok() {
        let left = |(_, row): &(u64, Option<Row>)| !row.as_ref().is_some_and(|r| went(&r));
        let rows = rows.into_iter().filter(left).collect();
        drop_out_of_reach(library, series, &title, rows, &away)
    } else {
        Ok(())
    };
    let scan = super::scan::rescan_series(library, series);
    moved?;
    dropped?;
    scan
}

/// The drives that are not there of those these files are on record on.
fn look_for<'a>(library: &Library, rows: impl Iterator<Item = &'a Row>) -> Result<Away, CoreError> {
    let paths: Vec<&str> = rows.map(|r| r.path.as_str()).collect();
    let drives = library
        .services
        .store
        .read(|c| inner_drives::holding(c, &paths))?;
    Ok(Away::look(&drives, Table::read))
}

/// The folder at or above `path` whose drive is not there, for one inside a source.
pub fn drive_away(services: &Services, path: &str) -> Result<Option<String>, CoreError> {
    let drives = services.store.read(|c| inner_drives::holding(c, &[path]))?;
    Ok(Away::look(&drives, Table::read).out.into_iter().next())
}

/// Refuses a delete of everything at `path` when it would leave files behind that the
/// library goes on listing (#2142): a drive at it, above it or in it is not there, the folder
/// it is in may not be entered, or it is behind a link that leads nowhere.
pub fn within_reach(services: &Services, path: &str) -> Result<(), CoreError> {
    let drives = services.store.read(|c| inner_drives::around(c, path))?;
    if let Some(path) = Away::look(&drives, Table::read).out.into_iter().next() {
        return Err(CoreError::Unavailable { path });
    }
    let at = Path::new(path);
    // First, since it says why.
    if let Err(e) = walk::is_there(at) {
        return Err(CoreError::io_at(path, e));
    }
    if walk::out_of_sight(at, &mut walk::Sight::new()) {
        return Err(CoreError::Unavailable { path: path.into() });
    }
    Ok(())
}

/// Takes the deleted files that no scan can look for off the record, as on a drive that is
/// out (#2142). A scan leaves those as they were, so this is the way to let go of the shows of
/// a drive that never comes back.
fn drop_out_of_reach(
    library: &Library,
    series: u64,
    title: &str,
    rows: Vec<(u64, Option<Row>)>,
    away: &Away,
) -> Result<(), CoreError> {
    let source = library.services.store.read(move |c| {
        let source: Option<i64> = c
            .query_row(
                "SELECT src.id FROM series s JOIN sources src ON src.id = s.source_id
                 WHERE s.id = ?1 AND src.available = 1",
                params![series as i64],
                |r| r.get(0),
            )
            .optional()?;
        Ok(source)
    })?;
    let Some(source) = source else {
        return Ok(());
    };
    // One may have gone since the last scan, which an unmount does not start, and the scan
    // that follows would keep what is behind a link that leads nowhere by now.
    let mut sight = walk::Sight::new();
    let mut hidden = |path: &str| {
        library.state.is_hidden(source as u64, path)
            || away.out.iter().any(|at| under(path, at))
            || walk::out_of_sight(Path::new(path), &mut sight)
    };
    // One in a folder that may not be read is still there.
    let gone = |path: &str| away.took(path) || matches!(walk::is_there(Path::new(path)), Ok(false));
    let rows: Vec<(u64, Row)> = rows
        .into_iter()
        .filter_map(|(id, row)| Some((id, row?)))
        .filter(|(_, row)| gone(&row.path) && hidden(&row.path))
        .collect();
    if rows.is_empty() {
        return Ok(());
    }
    let n = count(rows.iter().map(|(_, row)| row));
    let ids: Vec<u64> = rows.iter().map(|(id, _)| *id).collect();
    let dir = library.services.paths.images_dir();
    let cards = library.services.store.tx(move |tx| {
        for id in &ids {
            tx.execute("DELETE FROM files WHERE id = ?1", params![*id as i64])?;
        }
        super::cards::cards_for(tx, &dir, &[series])
    })?;
    library.services.bus.say(
        Level::Info,
        Stage::Library,
        anibeam_contract::words!(
            "core-library-episodes-removed",
            count = n,
            title = title,
            place = "library"
        ),
        format!(
            "{n} {} of {title} out of reach, taken out of the library",
            anibeam_foundation::words::pick(n, "episode", "episodes")
        ),
        EventBody::Notice,
    );
    // The scan that follows sees no change in it.
    library.services.bus.debug(
        Stage::Library,
        format!("series {series} let go of files out of reach"),
        EventBody::SeriesChanged { series: cards },
    );
    Ok(())
}

/// Where removed files went, as the catalog's `$place` names it: `deleted` where the
/// system has no trash, `trash` otherwise.
fn trash_where() -> &'static str {
    if super::trash::WHERE == "deleted" {
        "deleted"
    } else {
        "trash"
    }
}

/// What of `targets` is really gone: a trash that failed part way leaves the rest, and a
/// torrent of a file still here stays in the client.
fn gone(targets: &[PathBuf]) -> Vec<PathBuf> {
    targets.iter().filter(|p| !p.exists()).cloned().collect()
}

/// One series' share of a Delete watched: its id, its file rows, and their bytes.
type Picked = (u64, Vec<(u64, Option<Row>)>, u64);

/// Deletes across the whole library (#266): every watched episode's file, or with
/// `finished_shows` every file of each show confirmed done with
/// (`SeriesCard::finished_watched`), its extras too. To the trash, as `delete_episodes`
/// does, and a file a torrent is still writing stays. Every path is checked first and one
/// that fails refuses the lot. Each series it touched is scanned again.
pub fn delete_watched(library: &Arc<Library>, finished_shows: bool) -> Result<Reply, CoreError> {
    let images_dir = library.services.paths.images_dir();
    let now = anibeam_foundation::time::now();
    let downloads = downloads_of(library)?;
    let (picked, sources) = library.services.store.read(|c| {
        let snap = super::snapshot::Snapshot::load(c, &images_dir, now, None)?;
        let mut picked: Vec<Picked> = Vec::new();
        for row in &snap.series {
            // A series whose folder is gone has nothing left to delete
            let w = snap.watched_of(row);
            if row.missing || (finished_shows && !snap.finished_watched(row, &w)) {
                continue;
            }
            let mut rows = Vec::new();
            let mut bytes = 0;
            for f in snap.files_of(row.id) {
                // A finished show takes its extras too; a file of another season or past the
                // count, which nothing says was watched, stays either way
                let take = w.file(f) || (finished_shows && !f.is_episode);
                // Gone already (an earlier delete the rescan has not caught up with) is not
                // counted as going now
                if !take || downloads.is_writing(&f.path) || !Path::new(&f.path).exists() {
                    continue;
                }
                bytes += f.size;
                rows.push((
                    f.id,
                    Some(Row {
                        series: row.id,
                        path: f.path.clone(),
                        episode_key: f.episode_key.clone(),
                        is_episode: f.is_episode,
                        sidecars: f.sidecars.clone(),
                    }),
                ));
            }
            if !rows.is_empty() {
                picked.push((row.id, rows, bytes));
            }
        }
        let mut stmt = c.prepare("SELECT path FROM sources")?;
        let sources = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((picked, sources))
    })?;
    let mut targets = Vec::new();
    let mut episodes = 0u64;
    let mut bytes = 0u64;
    for (series, rows, b) in &picked {
        targets.extend(paths(rows, *series, &sources, &Away::default())?);
        let watched = rows.iter().filter_map(|(_, r)| r.as_ref());
        episodes += count(watched.filter(|r| r.is_episode)) as u64;
        bytes += b;
    }
    if targets.is_empty() {
        return Ok(Reply::Deleted {
            series: 0,
            episodes: 0,
            bytes: 0,
        });
    }
    let moved = super::trash::move_to_trash(&targets);
    downloads.files_gone(gone(&targets));
    if moved.is_ok() {
        let what = if finished_shows {
            format!(
                "{} finished {}",
                picked.len(),
                anibeam_foundation::words::pick(picked.len(), "show", "shows")
            )
        } else {
            format!(
                "{} watched {} of {} {}",
                episodes,
                anibeam_foundation::words::pick(episodes, "episode", "episodes"),
                picked.len(),
                "series"
            )
        };
        let line = format!(
            "{what} {}",
            if super::trash::WHERE == "deleted" {
                "deleted"
            } else {
                "moved to the trash"
            }
        );
        let plain = if finished_shows {
            anibeam_contract::words!(
                "core-library-finished-removed",
                count = picked.len(),
                place = trash_where()
            )
        } else {
            anibeam_contract::words!(
                "core-library-watched-removed",
                count = episodes,
                series = picked.len(),
                place = trash_where()
            )
        };
        library
            .services
            .bus
            .say(Level::Info, Stage::Library, plain, line, EventBody::Notice);
    }
    // A trash that fails part way has still moved what it moved: every series is read again
    for (series, _, _) in &picked {
        let _ = super::scan::rescan_series(library, *series);
    }
    moved?;
    Ok(Reply::Deleted {
        series: picked.len() as u64,
        episodes,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(series: u64, path: &str) -> Option<Row> {
        Some(Row {
            series,
            path: path.into(),
            episode_key: "1".into(),
            is_episode: true,
            sidecars: Vec::new(),
        })
    }

    /// It may well be there, so a delete that did nothing would say it worked.
    #[cfg(unix)]
    #[test]
    fn a_file_in_a_folder_that_may_not_be_entered_refuses_the_delete() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let show = dir.path().join("Closed");
        std::fs::create_dir(&show).unwrap();
        let file = show.join("01.mkv").to_string_lossy().into_owned();
        let sources = [dir.path().to_string_lossy().into_owned()];
        let targets = |away| paths(&[(1, row(7, &file))], 7, &sources, away);
        let here = &Away::default();
        assert!(targets(here).unwrap().is_empty(), "gone already");
        let may = |mode| {
            std::fs::set_permissions(&show, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        may(0o000);
        // Nothing refuses root.
        if std::fs::read_dir(&show).is_err() {
            assert!(matches!(targets(here), Err(CoreError::Io { path: Some(p), .. }) if p == file));
            // Nor is an automount whose drive is gone, and there the file went with it.
            let at = show.to_string_lossy().into_owned();
            let mount = show.canonicalize().unwrap().to_string_lossy().into_owned();
            let drives = inner_drives::Drives::from([(at, mount)]);
            let away = Away::look(&drives, Table::read);
            assert!(targets(&away).unwrap().is_empty(), "on a drive that is out");
        }
        may(0o755);
    }

    /// The show would stay in the library after a removal that says it worked.
    #[cfg(unix)]
    #[test]
    fn what_cannot_be_looked_at_or_has_a_drive_out_is_not_within_reach() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let http = anibeam_net::FakeHttp::new();
        let running = anibeam_foundation::testing::Running::open(dir.path(), http);
        let lib = dir.path().canonicalize().unwrap().join("lib");
        for show in ["Closed/Moon Garden", "Show/Season 1", "Whole"] {
            std::fs::create_dir_all(lib.join(show)).unwrap();
        }
        symlink("off", lib.join("Linked")).unwrap();
        symlink("Round", lib.join("Round")).unwrap();
        let text = |at: &str| lib.join(at).to_string_lossy().into_owned();
        let season = text("Show/Season 1");
        let drives = inner_drives::Drives::from([(season.clone(), season.clone())]);
        let source = text("");
        running
            .services
            .store
            .tx(move |tx| inner_drives::keep(tx, &source, drives))
            .unwrap();
        let ask = |at: &str| within_reach(&running.services, &text(at));
        let out = |path: String| Err(CoreError::Unavailable { path });
        for at in ["Show", "Show/Season 1", "Show/Season 1/01.mkv"] {
            assert_eq!(ask(at), out(season.clone()), "{at}");
        }
        for at in ["Linked", "Linked/Rain City", "Round/Rain City"] {
            assert_eq!(ask(at), out(text(at)), "{at}");
        }
        // The other files of the show, one that is gone and one that is whole
        for at in [
            "Show/Season 2",
            "Gone/01.mkv",
            "Whole",
            "Closed/Moon Garden",
        ] {
            assert_eq!(ask(at), Ok(()), "{at}");
        }
        let may = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(lib.join("Closed"), mode).unwrap();
        };
        may(0o000);
        // Nothing refuses root.
        if std::fs::read_dir(lib.join("Closed")).is_err() {
            let refused = ask("Closed/Moon Garden");
            assert!(matches!(refused, Err(CoreError::Io { .. })), "{refused:?}");
        }
        may(0o755);
        running.shutdown();
    }

    #[test]
    fn only_files_of_the_series_inside_a_library_folder() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("lib");
        std::fs::create_dir_all(lib.join("Show")).unwrap();
        let ep = lib.join("Show/01.mkv");
        std::fs::write(&ep, b"x").unwrap();
        let outside = dir.path().join("01.mkv");
        std::fs::write(&outside, b"x").unwrap();
        let here = &Away::default();
        let sources = vec![lib.to_string_lossy().into_owned()];
        let p = |s: &std::path::Path| s.to_string_lossy().into_owned();
        assert_eq!(
            paths(&[(1, row(7, &p(&ep)))], 7, &sources, here).unwrap(),
            vec![ep.clone()]
        );
        assert!(paths(&[(1, row(8, &p(&ep)))], 7, &sources, here).is_err());
        assert!(paths(&[(1, row(7, &p(&outside)))], 7, &sources, here).is_err());
        assert!(paths(&[(1, row(7, &p(&lib)))], 7, &sources, here).is_err());
        assert!(
            paths(
                &[(1, row(7, &format!("{}/Show/../../01.mkv", p(&lib))))],
                7,
                &sources,
                here
            )
            .is_err()
        );
        assert!(paths(&[(1, None)], 7, &sources, here).is_err());
        // A file the library still lists but that is already gone is left to the rescan.
        let gone = lib.join("Show/02.mkv");
        assert!(
            paths(&[(2, row(7, &p(&gone)))], 7, &sources, here)
                .unwrap()
                .is_empty()
        );
    }
}
