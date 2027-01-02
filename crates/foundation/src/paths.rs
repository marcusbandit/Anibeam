use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use anibeam_contract::CoreError;

/// Where the core keeps its files. Every field is a directory path as a
/// String, per the contract's closed type set; the accessors return PathBuf
/// for the code inside the crate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorePaths {
    pub data_dir: String,
    pub config_dir: String,
    pub cache_dir: String,
    pub state_dir: String,
}

impl CorePaths {
    /// The XDG directories named `anibeam`, which on Linux are
    /// ~/.local/share/anibeam, ~/.config/anibeam, ~/.cache/anibeam and
    /// ~/.local/state/anibeam.
    pub fn xdg() -> Result<CorePaths, CoreError> {
        let dirs = ProjectDirs::from("", "", "anibeam").ok_or_else(|| CoreError::Io {
            path: None,
            message: anibeam_contract::i18n::tr("core-paths-no-home", &[]),
        })?;
        let state = dirs
            .state_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| dirs.data_local_dir().join("state"));
        Ok(CorePaths {
            data_dir: dirs.data_local_dir().to_string_lossy().into_owned(),
            config_dir: dirs.config_dir().to_string_lossy().into_owned(),
            cache_dir: dirs.cache_dir().to_string_lossy().into_owned(),
            state_dir: state.to_string_lossy().into_owned(),
        })
    }

    /// Every directory under one root: data/, config/, cache/, state/. Tests
    /// and the CLI's --root flag use it.
    pub fn under(root: &Path) -> CorePaths {
        CorePaths {
            data_dir: root.join("data").to_string_lossy().into_owned(),
            config_dir: root.join("config").to_string_lossy().into_owned(),
            cache_dir: root.join("cache").to_string_lossy().into_owned(),
            state_dir: root.join("state").to_string_lossy().into_owned(),
        }
    }

    /// The library's database. The stats' and the settings' are beside it (#2026).
    pub fn db_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("library.db")
    }

    pub fn stats_db_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("stats.db")
    }

    pub fn settings_db_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("settings.db")
    }

    /// One note per episode on its way here from another device, naming what it has
    /// written so far, so the next start clears what a crash left behind (#1779).
    pub fn receiving_dir(&self) -> PathBuf {
        Path::new(&self.data_dir).join("receiving")
    }

    /// The calendar feed's iCal file, kept current while the switch is on.
    pub fn calendar_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("anibeam.ics")
    }

    /// This Anibeam's own key (`host::keys`), owner-only.
    pub fn device_key_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("device-key")
    }

    /// The computers this device reads, added by hand (#2353), in the config folder: the
    /// desktop, the CLI and the host service read the same list for the same root.
    pub fn computers_path(&self) -> PathBuf {
        Path::new(&self.config_dir).join("computers.json")
    }

    /// The folder of the key this device signs its requests to those computers with.
    pub fn computers_key_dir(&self) -> PathBuf {
        Path::new(&self.config_dir).join("computers")
    }

    pub fn secrets_path(&self) -> PathBuf {
        Path::new(&self.data_dir).join("secrets.json")
    }

    /// The `.torrent` of each file the library holds (#1615), named by its info
    /// hash, so a room can offer the host's own torrent after the client let it go.
    pub fn torrents_dir(&self) -> PathBuf {
        Path::new(&self.data_dir).join("torrents")
    }

    pub fn images_dir(&self) -> PathBuf {
        Path::new(&self.cache_dir).join("images")
    }

    /// The episode frames (#1469): beside the image cache and outside it, so
    /// its sweep of stray files never takes them. Clear images empties both.
    pub fn frames_dir(&self) -> PathBuf {
        Path::new(&self.cache_dir).join("frames")
    }

    /// The copies of the pictures other Anibeams' pages name (#2008). Clear images empties
    /// it with the rest.
    pub fn host_pictures_dir(&self) -> PathBuf {
        Path::new(&self.cache_dir).join("host-pictures")
    }

    /// What the black bar scan (#1632) found in each file played: one small
    /// file per video, named like its frame, so a scan runs once per file.
    pub fn crops_dir(&self) -> PathBuf {
        Path::new(&self.cache_dir).join("crops")
    }

    /// Which languages each library file carries, as the last language scan read
    /// them (`anibeam_playback::languages`).
    pub fn languages_file(&self) -> PathBuf {
        Path::new(&self.cache_dir).join("languages.json")
    }
}

/// The person's own Downloads folder: the desktop's download directory (XDG
/// `user-dirs.dirs` on Linux), else `Downloads` in the home folder. None with no
/// home folder at all.
pub fn user_downloads() -> Option<PathBuf> {
    directories::UserDirs::new()
        .and_then(|u| u.download_dir().map(Path::to_path_buf))
        .or_else(|| std::env::home_dir().map(|h| h.join("Downloads")))
}

/// `path` without its trailing separators, except that a Windows drive root keeps its
/// own: `D:\` alone is the drive, `D:` is that drive's current directory.
pub fn trim_separators(path: &str) -> &str {
    let trimmed = path.trim_end_matches(std::path::is_separator);
    let b = trimmed.as_bytes();
    if cfg!(windows) && b.len() == 2 && b[1] == b':' && b[0].is_ascii_alphabetic() && path.len() > 2
    {
        &path[..3]
    } else {
        trimmed
    }
}

/// Path containment: a path is under a root when it is the root or sits
/// below it. String prefixes are not enough, or `/lib2` would count as
/// inside `/lib`. The rule the scan reconciles with and the import
/// attaches a series with.
pub fn under(path: &str, root: &str) -> bool {
    if path == root {
        return true;
    }
    // Windows takes `\` and `/` alike, and one path can carry both.
    let root = root.trim_end_matches(std::path::is_separator);
    path.strip_prefix(root)
        .and_then(|rest| rest.chars().next())
        .is_some_and(std::path::is_separator)
}

/// A trailing separator is not part of a path's identity, so it never
/// reaches a column: `/lib/` and `/lib` are one path, not two. A bare root
/// stays itself. Every path a source or an import writes goes through
/// this, so the two always agree about what one path is.
pub fn normalise(path: &str) -> String {
    let trimmed = trim_separators(path.trim());
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn under_is_a_path_prefix_not_a_string_prefix() {
        assert!(under("/lib/Show", "/lib"));
        assert!(under("/lib", "/lib"));
        assert!(!under("/lib2/Show", "/lib"));
        assert!(under("/lib/Show", "/lib/"));
    }

    #[test]
    #[cfg(windows)]
    fn a_drive_root_keeps_its_separator() {
        assert_eq!(normalise("D:\\"), "D:\\");
        assert_eq!(normalise("D:/"), "D:/");
        assert_eq!(normalise("D:\\Anime\\"), "D:\\Anime");
        assert!(under("D:\\Anime\\Show", "D:\\"));
    }

    #[test]
    fn a_trailing_separator_is_not_part_of_a_path() {
        assert_eq!(normalise("/lib/"), "/lib");
        assert_eq!(normalise("/lib"), "/lib");
        assert_eq!(normalise("/"), "/");
        assert_eq!(normalise("  /lib/anime/  "), "/lib/anime");
    }
}
