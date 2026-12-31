//! What a torrent wrote, as the paths a removal may take. A torrent's folder is not always
//! its own: one saved straight into a show's folder, or named as that folder is, lies among
//! episodes from elsewhere. Its files then go one by one, and the rest of the folder stays
//! (#2252).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anibeam_contract::*;
use anibeam_library::trash::Candidate;

use crate::qbt::QbtClient;

/// qBittorrent's name for a file it has not finished, when it is set to say so.
const UNFINISHED: &str = ".!qB";

/// The paths `t` wrote: its file, its folder when nothing else is in it, else its own files.
/// Only for a client that keeps its files on this machine. A client that cannot say which
/// files are the torrent's fails, since the folder may hold somebody else's.
pub async fn candidates(client: &QbtClient, t: &Torrent) -> Result<Vec<Candidate>, CoreError> {
    let content = PathBuf::from(&t.content_path);
    let unread = unread(&t.state, t.completion_on);
    let folder = {
        let content = content.clone();
        blocking(move || content.is_dir()).await?
    };
    let paths = if folder {
        let files = client.files(&t.hash).await?;
        blocking(move || in_folder(content, &files, unread)).await?
    } else {
        let begun = unread || t.progress > 0.0;
        blocking(move || on_disk(content, begun).into_iter().collect()).await?
    };
    Ok(paths
        .iter()
        .map(|p| Candidate::Torrent {
            content: p.to_string_lossy().into_owned(),
            save_path: t.save_path.clone(),
        })
        .collect())
}

/// `content`, the folder the client says the torrent is in, when all in it is the torrent's,
/// else the torrent's files in it. The client lists its `files` from the torrent's own folder
/// down, or straight in `content` when it has none and shares that folder. `content` is not
/// always under the save path, since a client can keep what is not finished in a folder of
/// its own.
fn in_folder(content: PathBuf, files: &[TorrentFile], unread: bool) -> Vec<PathBuf> {
    // Told by every file, the skipped ones too: a shared folder can hold one of its own name
    let has_own = !files.is_empty()
        && content
            .file_name()
            .is_some_and(|root| files.iter().all(|f| Path::new(&f.name).starts_with(root)));
    let base = match content.parent() {
        Some(parent) if has_own => parent,
        _ => &content,
    };
    let own: HashSet<PathBuf> = files
        .iter()
        // What it skips and has nothing of can be another download's, unfinished name and all
        .filter(|f| f.priority != 0 || f.progress > 0.0)
        .filter_map(|f| on_disk(base.join(&f.name), begun(f, unread)))
        .collect();
    if has_own && holds_only(&content, &own) {
        return vec![content];
    }
    own.into_iter().collect()
}

/// Whether the client wrote `f`. A skipped file shows progress for the pieces it shares with
/// the files beside it, and those lie in the client's `.parts`, so only a whole one counts.
/// With the progress `unread`, every file that was asked for is taken for the client's.
fn begun(f: &TorrentFile, unread: bool) -> bool {
    f.progress >= 1.0 || (f.priority != 0 && (unread || f.progress > 0.0))
}

/// Whether the progress of `t` says nothing yet: while it checks its files, or after it found
/// one of them missing, the client puts them all at zero, the finished ones too. One that never
/// finished may as well be new, its files there from before it.
pub(crate) fn unread(state: &str, completed_on: i64) -> bool {
    matches!(state, "missingFiles" | "checkingUP")
        || (state.starts_with("checking") && completed_on > 0)
}

/// A torrent's file as it is now: under its unfinished name while there is one, with a file by
/// the finished name beside it from elsewhere. None when nothing was fetched of it, skipped or
/// not begun: a file there by its name was there before.
fn on_disk(finished: PathBuf, begun: bool) -> Option<PathBuf> {
    let mut unfinished = finished.clone().into_os_string();
    unfinished.push(UNFINISHED);
    let unfinished = PathBuf::from(unfinished);
    if unfinished.exists() {
        Some(unfinished)
    } else {
        begun.then_some(finished)
    }
}

/// `paths` as they lie once the torrents are out of the client. One that finished after it was
/// listed has lost its unfinished name, and one that is gone would keep the rest out of the
/// trash.
pub async fn as_they_lie(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>, CoreError> {
    blocking(move || paths.into_iter().filter_map(as_it_lies).collect()).await
}

fn as_it_lies(path: PathBuf) -> Option<PathBuf> {
    let gone = |p: &Path| matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    if !gone(&path) {
        return Some(path);
    }
    let finished = PathBuf::from(path.to_str()?.strip_suffix(UNFINISHED)?);
    (!gone(&finished)).then_some(finished)
}

/// Whether every file under `dir` is one of `own`, what the client keeps beside them, or what
/// the system does. A folder that cannot be read may hold anything.
fn holds_only(dir: &Path, own: &HashSet<PathBuf>) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries {
        let Ok(entry) = entry else { return false };
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            return false;
        };
        let fits = if kind.is_dir() {
            holds_only(&path, own)
        } else {
            own.contains(&path) || is_parts(&path) || is_systems(&path)
        };
        if !fits {
            return false;
        }
    }
    true
}

/// The `.<hash>.parts` the client keeps pieces of skipped files in.
fn is_parts(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with('.') && n.ends_with(".parts"))
}

/// What a file manager leaves in a folder it has shown.
fn is_systems(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| matches!(n, ".DS_Store" | "Thumbs.db" | "desktop.ini"))
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CoreError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| CoreError::Internal {
            message: format!("blocking task: {e}"),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        path
    }

    fn files(list: &[(&str, f64)]) -> Vec<TorrentFile> {
        list.iter()
            .map(|(name, progress)| TorrentFile {
                name: name.to_string(),
                size: 1,
                progress: *progress,
                priority: 1,
                episode: None,
            })
            .collect()
    }

    #[test]
    fn a_folder_is_the_torrents_only_while_nothing_else_is_in_it() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        let first = write(show.join("12.mkv"));
        let second = write(show.join("13.mkv.!qB"));
        let extra = write(show.join("Extras/01.mkv"));
        write(show.join(".abc.parts"));
        let own = files(&[
            ("Example Show/12.mkv", 1.0),
            ("Example Show/13.mkv", 0.5),
            ("Example Show/Extras/01.mkv", 1.0),
        ]);
        assert_eq!(
            in_folder(show.clone(), &own, false),
            std::slice::from_ref(&show)
        );
        write(show.join("Extras/note.txt"));
        let mut left = in_folder(show, &own, false);
        left.sort();
        assert_eq!(left, [first, second, extra], "somebody else's file, deep");
    }

    #[test]
    fn a_shared_folder_stays_whatever_is_in_it() {
        let d = tempfile::tempdir().unwrap();
        let folder = d.path().join("unfinished");
        let part = write(folder.join("12.mkv.!qB"));
        assert_eq!(in_folder(folder, &files(&[("12.mkv", 0.5)]), false), [part]);
        let empty = d.path().join("Example Show");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(in_folder(empty.clone(), &files(&[("12.mkv", 0.0)]), false).is_empty());
        assert!(in_folder(empty, &[], false).is_empty());
    }

    #[test]
    fn a_skipped_file_with_a_shared_pieces_progress_is_not_the_torrents() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        write(show.join("02.mkv"));
        let own = write(show.join("03.mkv"));
        let mut listed = files(&[("Example Show/02.mkv", 0.003), ("Example Show/03.mkv", 0.5)]);
        listed[0].priority = 0;
        assert_eq!(in_folder(show.clone(), &listed, false), [own]);
        listed[0].progress = 1.0;
        assert_eq!(
            in_folder(show.clone(), &listed, false),
            [show],
            "skipped once whole"
        );
    }

    #[test]
    fn a_folder_a_file_manager_has_shown_still_goes_whole() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        write(show.join("01.mkv"));
        write(show.join(".DS_Store"));
        let listed = files(&[("Example Show/01.mkv", 1.0)]);
        assert_eq!(in_folder(show.clone(), &listed, false), [show]);
    }

    #[test]
    fn a_file_that_finished_since_goes_by_its_new_name_and_one_that_is_gone_is_left_out() {
        let d = tempfile::tempdir().unwrap();
        let begun = write(d.path().join("01.mkv.!qB"));
        let finished = write(d.path().join("02.mkv"));
        let lie = |p: &Path| as_it_lies(p.to_path_buf());
        assert_eq!(lie(&begun), Some(begun.clone()));
        assert_eq!(lie(&finished), Some(finished.clone()));
        assert_eq!(lie(&d.path().join("02.mkv.!qB")), Some(finished));
        assert_eq!(lie(&d.path().join("03.mkv.!qB")), None);
        assert_eq!(lie(&d.path().join("04.mkv")), None);
    }

    #[test]
    fn a_file_the_client_has_not_read_again_is_still_the_torrents() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        write(show.join("01.mkv"));
        let own = write(show.join("02.mkv"));
        let mut listed = files(&[("Example Show/01.mkv", 0.0), ("Example Show/02.mkv", 0.0)]);
        listed[0].priority = 0;
        assert_eq!(in_folder(show.clone(), &listed, true), [own]);
        assert!(in_folder(show, &listed, false).is_empty());
    }

    #[test]
    fn a_torrent_just_added_has_nothing_unread_while_it_is_checked() {
        assert!(!unread("checkingDL", -1) && !unread("checkingDL", 0));
        assert!(!unread("checkingResumeData", -1) && !unread("downloading", 1700000000));
        assert!(unread("checkingDL", 1700000000) && unread("checkingUP", -1));
        assert!(unread("missingFiles", -1));
    }

    #[test]
    fn a_skipped_files_unfinished_name_is_another_downloads() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        let own = write(show.join("04.mkv.!qB"));
        write(show.join("05.mkv.!qB"));
        let mut listed = files(&[("04.mkv", 0.5), ("05.mkv", 0.0)]);
        listed[1].priority = 0;
        assert_eq!(
            in_folder(show.clone(), &listed, false),
            std::slice::from_ref(&own)
        );
        assert_eq!(in_folder(show, &listed, true), [own]);
    }

    #[test]
    fn a_folder_of_the_shared_folders_name_in_it_is_not_taken_for_it() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Show");
        write(show.join("01.mkv"));
        let own = write(show.join("Show/01.mkv"));
        let listed = files(&[("Show/01.mkv", 1.0), ("Extras/x.mkv", 0.0)]);
        assert_eq!(in_folder(show, &listed, false), [own]);
    }

    #[test]
    fn an_unfinished_file_goes_and_the_finished_one_beside_it_stays() {
        let d = tempfile::tempdir().unwrap();
        let finished = write(d.path().join("12.mkv"));
        assert_eq!(on_disk(finished.clone(), true), Some(finished.clone()));
        assert_eq!(
            on_disk(finished.clone(), false),
            None,
            "it was there before"
        );
        let part = write(d.path().join("12.mkv.!qB"));
        assert_eq!(on_disk(finished, false), Some(part));
    }
}
