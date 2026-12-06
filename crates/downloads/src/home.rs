//! The home the downloads read (#637). An installed Anibeam shares the person's own home, so
//! it reads an anirss config they set up and the qBittorrent password anirss saved, and
//! saves into their Downloads. Any other paths, a `--root` run, a test or the phone, get a
//! home of their own at `<state>/home`: the core reads those from there and Anibeam's own
//! qBittorrent saves into it, so a sandboxed run never reads, writes or logs in with the
//! person's own setup.

use std::path::{Path, PathBuf};

use anibeam_foundation::paths::CorePaths;

#[derive(Clone, Debug, PartialEq)]
pub enum AnirssHome {
    /// The person's own home: an installed Anibeam on its XDG paths.
    Shared,
    /// A home inside the run's own state directory.
    Sandbox(PathBuf),
}

impl AnirssHome {
    pub fn of(paths: &CorePaths) -> AnirssHome {
        if CorePaths::xdg().is_ok_and(|xdg| &xdg == paths) {
            AnirssHome::Shared
        } else {
            AnirssHome::Sandbox(Path::new(&paths.state_dir).join("home"))
        }
    }

    /// A sandboxed run's own home; `None` for the person's own.
    pub fn sandbox(&self) -> Option<&Path> {
        match self {
            AnirssHome::Shared => None,
            AnirssHome::Sandbox(dir) => Some(dir),
        }
    }

    /// The folder anirss expands `~` against: the person's own home, or the sandbox's.
    pub fn dir(&self) -> Option<PathBuf> {
        match self {
            AnirssHome::Shared => std::env::home_dir(),
            AnirssHome::Sandbox(dir) => Some(dir.clone()),
        }
    }

    /// `~/.config/anirss/config.toml`. anirss fixes its config there and never reads
    /// `XDG_CONFIG_HOME` (#610), so neither does this.
    pub fn config_path(&self) -> Option<PathBuf> {
        Some(
            self.dir()?
                .join(".config")
                .join("anirss")
                .join("config.toml"),
        )
    }

    /// `~/.local/state/anirss`, where anirss's CLI saves the qBittorrent password. Fixed
    /// under the home folder in anirss too, whatever `XDG_STATE_HOME` says.
    pub fn state_dir(&self) -> Option<PathBuf> {
        Some(self.dir()?.join(".local").join("state").join("anirss"))
    }

    /// Where Anibeam's own qBittorrent saves: `~/Downloads/Anime`.
    pub fn save_dir(&self) -> Option<PathBuf> {
        Some(self.dir()?.join("Downloads").join("Anime"))
    }

    /// The person's Downloads folder, where a download Anibeam cannot play goes (#1391):
    /// their own, or `Downloads` in the sandbox's home, so a sandboxed run never moves
    /// anything into theirs.
    pub fn downloads_dir(&self) -> Option<PathBuf> {
        match self {
            AnirssHome::Shared => anibeam_foundation::paths::user_downloads(),
            AnirssHome::Sandbox(dir) => Some(dir.join("Downloads")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_under_a_root_get_a_home_inside_it() {
        let dir = tempfile::tempdir().unwrap();
        let home = AnirssHome::of(&CorePaths::under(dir.path()));
        let inside = dir.path().join("state").join("home");
        assert_eq!(home.sandbox(), Some(inside.as_path()));
        assert_eq!(
            home.config_path().unwrap(),
            inside.join(".config/anirss/config.toml")
        );
        assert_eq!(
            home.state_dir().unwrap(),
            inside.join(".local/state/anirss")
        );
        assert_eq!(home.save_dir().unwrap(), inside.join("Downloads/Anime"));
        assert_eq!(home.downloads_dir().unwrap(), inside.join("Downloads"));
    }

    #[test]
    fn the_xdg_paths_share_the_persons_own_home() {
        let Ok(xdg) = CorePaths::xdg() else {
            return;
        };
        assert_eq!(AnirssHome::of(&xdg), AnirssHome::Shared);
    }
}
