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
    let folder = {
        let content = content.clone();
        blocking(move || content.is_dir()).await?
    };
    let names: Vec<String> = if folder {
        let files = client.files(&t.hash).await?;
        files
            .into_iter()
            // A skipped file nothing was fetched of: one there by that name is not the torrent's
            .filter(|f| f.priority != 0 || f.progress > 0.0)
            .map(|f| f.name)
            .collect()
    } else {
        Vec::new()
    };
    let paths = blocking(move || {
        if folder {
            in_folder(content, &names)
        } else {
            vec![on_disk(content)]
        }
    })
    .await?;
    Ok(paths
        .iter()
        .map(|p| Candidate::Torrent {
            content: p.to_string_lossy().into_owned(),
            save_path: t.save_path.clone(),
        })
        .collect())
}

/// `content`, the folder the client says the torrent is in, when all in it is the torrent's,
/// else the torrent's files in it. The files are `names`, as the client lists them: from the
/// torrent's own folder down, or straight in `content` when it has none and shares that
/// folder. `content` is not always under the save path, since a client can keep what is not
/// finished in a folder of its own.
fn in_folder(content: PathBuf, names: &[String]) -> Vec<PathBuf> {
    let has_own = !names.is_empty()
        && content
            .file_name()
            .is_some_and(|root| names.iter().all(|n| Path::new(n).starts_with(root)));
    let base = match content.parent() {
        Some(parent) if has_own => parent,
        _ => &content,
    };
    let own: HashSet<PathBuf> = names.iter().map(|n| on_disk(base.join(n))).collect();
    if has_own && holds_only(&content, &own) {
        return vec![content];
    }
    own.into_iter().collect()
}

/// The file as it is now: under its unfinished name while there is one. A file by the
/// finished name beside that came from elsewhere.
fn on_disk(finished: PathBuf) -> PathBuf {
    let mut unfinished = finished.clone().into_os_string();
    unfinished.push(UNFINISHED);
    let unfinished = PathBuf::from(unfinished);
    if unfinished.exists() {
        unfinished
    } else {
        finished
    }
}

/// Whether every file under `dir` is one of `own`, or what the client keeps beside them. A
/// folder that cannot be read may hold anything.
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
            own.contains(&path) || is_parts(&path)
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

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_folder_is_the_torrents_only_while_nothing_else_is_in_it() {
        let d = tempfile::tempdir().unwrap();
        let show = d.path().join("Example Show");
        let first = write(show.join("12.mkv"));
        let second = write(show.join("13.mkv.!qB"));
        let extra = write(show.join("Extras/01.mkv"));
        write(show.join(".abc.parts"));
        let own = names(&[
            "Example Show/12.mkv",
            "Example Show/13.mkv",
            "Example Show/Extras/01.mkv",
        ]);
        assert_eq!(in_folder(show.clone(), &own), std::slice::from_ref(&show));
        write(show.join("Extras/note.txt"));
        let mut left = in_folder(show, &own);
        left.sort();
        assert_eq!(left, [first, second, extra], "somebody else's file, deep");
    }

    #[test]
    fn a_shared_folder_stays_whatever_is_in_it() {
        let d = tempfile::tempdir().unwrap();
        let folder = d.path().join("unfinished");
        let part = write(folder.join("12.mkv.!qB"));
        assert_eq!(in_folder(folder, &names(&["12.mkv"])), [part]);
        let empty = d.path().join("Example Show");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(in_folder(empty, &names(&["12.mkv"])).len() == 1);
    }

    #[test]
    fn an_unfinished_file_goes_and_the_finished_one_beside_it_stays() {
        let d = tempfile::tempdir().unwrap();
        let finished = write(d.path().join("12.mkv"));
        assert_eq!(on_disk(finished.clone()), finished);
        let part = write(d.path().join("12.mkv.!qB"));
        assert_eq!(on_disk(finished), part);
    }
}
