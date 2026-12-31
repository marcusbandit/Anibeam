//! What a torrent wrote, as the paths a removal may take. A torrent's folder is not always
//! its own: one saved straight into a show's folder, or named as that folder is, lies among
//! episodes from elsewhere. Its files then go one by one, and the rest of the folder stays
//! (#2252).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anibeam_contract::*;
use anibeam_foundation::names::is_video;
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
        let mut files = client.files(&t.hash).await?;
        let was_whole = was_whole(&t.state, t.completion_on);
        // One it skipped was not wanted when it had all it wanted
        for f in files.iter_mut().filter(|f| !was_whole || f.priority != 0) {
            f.progress = fetched(f.progress, &t.state, t.completion_on);
        }
        blocking(move || in_folder(content, &files, unread)).await?
    } else {
        let progress = fetched(t.progress, &t.state, t.completion_on);
        blocking(move || on_disk(content, progress, unread).into_iter().collect()).await?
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
        // A skipped file shows progress for the pieces it shares with the files beside it, and
        // those lie in the client's `.parts`: until it is whole, what has its name can be
        // another download's
        .filter(|f| f.priority != 0 || f.progress >= 1.0)
        .filter_map(|f| on_disk(base.join(&f.name), f.progress, unread).filter(|p| could_be(p, f)))
        .collect();
    if has_own && holds_only(&content, &own) {
        return vec![content];
    }
    own.into_iter().collect()
}

/// Whether the progress of `t` says nothing yet: while it checks its files, or after it found
/// one of them missing, the client puts them all at zero, the finished ones too. One that never
/// finished may as well be new, its files there from before it.
pub(crate) fn unread(state: &str, completed_on: i64) -> bool {
    matches!(state, "missingFiles" | "checkingUP")
        || (state.starts_with("checking") && completed_on > 0)
}

/// Whether the client is still checking what lay by the names of a torrent that never finished.
/// It may have been there before it, and a client deletes by name.
pub(crate) fn first_check(state: &str, completed_on: i64) -> bool {
    state.starts_with("checking") && !unread(state, completed_on)
}

/// Whether a torrent whose progress is unread had all it wants. `checkingUP` says so itself.
fn was_whole(state: &str, completed_on: i64) -> bool {
    state == "checkingUP" || (state == "missingFiles" && completed_on > 0)
}

/// How much was fetched of a torrent, or of a file it was asked for. While the client checks it,
/// `progress` is how far the check is, whatever lay there before.
fn fetched(progress: f64, state: &str, completed_on: i64) -> f64 {
    if was_whole(state, completed_on) {
        1.0
    } else if first_check(state, completed_on) {
        0.0
    } else {
        progress
    }
}

/// What the client wrote of a file it calls `finished`, or None. A whole one has that name, so
/// an unfinished one beside it is another download's. One still going has its unfinished name
/// while there is one, and with nothing fetched a file by the finished name was there before.
/// With the progress `unread`, that one is taken for the client's.
fn on_disk(finished: PathBuf, progress: f64, unread: bool) -> Option<PathBuf> {
    if progress >= 1.0 {
        return Some(finished);
    }
    let mut unfinished = finished.clone().into_os_string();
    unfinished.push(UNFINISHED);
    let unfinished = PathBuf::from(unfinished);
    if unfinished.exists() {
        Some(unfinished)
    } else {
        (unread || progress > 0.0).then_some(finished)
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

/// Whether what lies at `path` can be the torrent's file `f`. An empty one reads as whole at once,
/// and the client leaves a folder or a fuller file of its name as it is. So does a small one it
/// skips, once the piece it shares is there, though its bytes are only in the client's `.parts`.
fn could_be(path: &Path, f: &TorrentFile) -> bool {
    let sure = f.size > 0 && (f.priority != 0 || is_video(&f.name));
    match std::fs::symlink_metadata(path) {
        Ok(there) => !there.is_dir() && (sure || there.len() == f.size),
        Err(_) => true,
    }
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
        assert!(first_check("checkingDL", -1) && first_check("checkingResumeData", 0));
        assert!(!first_check("checkingDL", 1700000000) && !first_check("checkingUP", -1));
        assert!(!first_check("missingFiles", -1) && !first_check("downloading", -1));
        assert!(was_whole("missingFiles", 1700000000) && was_whole("checkingUP", -1));
        assert!(!was_whole("missingFiles", -1) && !was_whole("checkingDL", 1700000000));
    }

    #[test]
    fn how_far_a_check_is_says_nothing_of_what_was_fetched() {
        assert_eq!(fetched(0.4, "checkingDL", -1), 0.0);
        assert_eq!(fetched(1.0, "checkingDL", -1), 0.0);
        assert_eq!(fetched(0.4, "checkingDL", 1700000000), 0.4);
        assert_eq!(fetched(0.4, "checkingUP", -1), 1.0);
        assert_eq!(fetched(0.4, "downloading", -1), 0.4);
    }

    #[test]
    fn an_empty_file_listed_by_the_name_of_something_there_takes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        write(show.join("Season 1/01.mkv"));
        write(show.join("02.mkv"));
        let own = write(show.join("03.mkv"));
        let empty = show.join("04.txt");
        std::fs::write(&empty, b"").unwrap();
        let mut listed = files(&[
            ("Season 1", 1.0),
            ("02.mkv", 1.0),
            ("03.mkv", 1.0),
            ("04.txt", 1.0),
        ]);
        for i in [0, 1, 3] {
            listed[i].size = 0;
        }
        let mut goes = in_folder(show, &listed, false);
        goes.sort();
        assert_eq!(goes, [own, empty]);
    }

    #[test]
    fn a_small_skipped_file_is_the_torrents_only_at_its_size() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        let own = write(show.join("01.mkv"));
        let subtitle = write(show.join("01.srt"));
        let mut listed = files(&[("01.mkv", 1.0), ("01.srt", 1.0)]);
        listed[1].priority = 0;
        listed[1].size = 40;
        assert_eq!(
            in_folder(show.clone(), &listed, false),
            std::slice::from_ref(&own),
            "one put there by hand"
        );
        listed[1].size = 1;
        let mut goes = in_folder(show, &listed, false);
        goes.sort();
        assert_eq!(goes, [own, subtitle]);
    }

    #[test]
    fn a_skipped_files_unfinished_name_is_another_downloads() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        let own = write(show.join("04.mkv.!qB"));
        write(show.join("05.mkv.!qB"));
        let mut listed = files(&[("04.mkv", 0.5), ("05.mkv", 0.0)]);
        listed[1].priority = 0;
        // 0.003 is what it shows for a piece it shares with 4
        for progress in [0.0, 0.003] {
            listed[1].progress = progress;
            for unread in [false, true] {
                assert_eq!(
                    in_folder(show.clone(), &listed, unread),
                    std::slice::from_ref(&own)
                );
            }
        }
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
        assert_eq!(
            on_disk(finished.clone(), 0.5, false),
            Some(finished.clone())
        );
        assert_eq!(
            on_disk(finished.clone(), 0.0, false),
            None,
            "it was there before"
        );
        let part = write(d.path().join("12.mkv.!qB"));
        assert_eq!(on_disk(finished.clone(), 0.0, false), Some(part));
        assert_eq!(
            on_disk(finished.clone(), 1.0, false),
            Some(finished),
            "the unfinished one is another download's"
        );
    }
}
