//! Which season an episode belongs to, by the name it goes under. Replacing an episode
//! compares old files, new files and releases by this one reading (#2197), so two names of
//! one episode agree and two seasons with an episode 3 are never taken for each other.
//!
//! A name's own season comes first, then its folder's, then the show's. A show that names
//! none is numbered as season 1, as the scan has it.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::walk::derive_subfolder_series_name;

/// `S02E03`, `S2 - 03`, `Show.S02.1080p`. Unlike the scan's patterns it reads past `_` and a
/// revision (`S02E03v2`).
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^a-z0-9])S([0-9]{1,2})(?:[\s._-]?E[0-9]|[^a-z0-9]|$)")
        .expect("season code compiles")
});
/// `Season 2`. A number past a dash is the episode's.
static WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^a-z0-9])Season[\s._]*([0-9]{1,2})(?:[^0-9]|$)")
        .expect("season word compiles")
});
/// `2nd Season`.
static ORDINAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^a-z0-9])([0-9]{1,2})(?:st|nd|rd|th)[\s._]+Season(?:[^a-z]|$)")
        .expect("ordinal season compiles")
});
/// The release group a name opens with, whose own digits name no season.
static LEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\[[^\]]*\]").expect("lead compiles"));

/// The season one name states, a file's, a folder's or a release's; None when it states none.
pub fn stated(name: &str) -> Option<u32> {
    let name = LEAD.replace(name, "");
    [&*CODE, &*ORDINAL, &*WORD]
        .iter()
        .find_map(|re| re.captures(&name)?[1].parse().ok())
}

/// The season a path inside a torrent states: its file name's, else its nearest folder's.
pub fn stated_in_path(path: &str) -> Option<u32> {
    path.rsplit(['/', '\\']).find_map(stated)
}

/// The season of a file in the show's folder whose name states none.
pub fn unnamed_in(show_folder: &str) -> u32 {
    let folder = Path::new(show_folder);
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let own = name(folder);
    stated(&own)
        .or_else(|| {
            // `Show/Show 2`: the walk numbers that folder after the one it sits in
            let above = folder.parent().map(name).filter(|n| !n.is_empty())?;
            derive_subfolder_series_name(&own, &above).1
        })
        .unwrap_or(1)
}

/// The season of a file in the library: the one the scan or a quick fix stored, else the one
/// its name states, else `unnamed` ([`unnamed_in`]).
pub fn on_disk(path: &str, stored: Option<u32>, unnamed: u32) -> u32 {
    stored
        .or_else(|| stated(path.rsplit(['/', '\\']).next().unwrap_or(path)))
        .unwrap_or(unnamed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_states_its_season_as_a_code_or_in_words() {
        for (name, season) in [
            ("Example.Show.S02E03.1080p.mkv", Some(2)),
            ("[Lumen] Example Show S2 - 03 (1080p).mkv", Some(2)),
            ("[Lumen]_Example_Show_S02E03v2.mkv", Some(2)),
            ("Example Show S00E01.mkv", Some(0)),
            ("Example Show Season 3 - 03.mkv", Some(3)),
            ("Example Show 2nd Season - 03.mkv", Some(2)),
            ("Example Show 2nd Season 03.mkv", Some(2)),
            ("Example Show Final Season - 03.mkv", None),
            ("Mr. Example S02E03 / Mister Example", Some(2)),
            ("[Lumen] Example Show - 03 (1080p).mkv", None),
            // The group's own name says nothing of the show
            ("[S9 Subs] Example Show - 03.mkv", None),
            ("Example Shows2 - 03.mkv", None),
        ] {
            assert_eq!(stated(name), season, "{name}");
        }
    }

    #[test]
    fn a_file_that_states_none_takes_its_nearest_folders_season() {
        let at = |p: &str| stated_in_path(p);
        assert_eq!(at("Example Show/Season 2/Example Show - 03.mkv"), Some(2));
        assert_eq!(at("Example Show S01/Season 2/03.mkv"), Some(2));
        assert_eq!(at("Example Show S01/Example Show S02E03.mkv"), Some(2));
        assert_eq!(at("Example Show/Example Show - 03.mkv"), None);
    }

    #[test]
    fn a_show_that_names_no_season_is_season_one() {
        assert_eq!(unnamed_in("/lib/Example Show"), 1);
        assert_eq!(unnamed_in("/lib/Example Show Season 2"), 2);
        assert_eq!(unnamed_in("/lib/Example Show 2nd Season"), 2);
        assert_eq!(unnamed_in("/lib/Example Show/Season 3"), 3);
        assert_eq!(unnamed_in("/lib/Example Show/Example Show 2"), 2);
    }

    #[test]
    fn a_library_file_keeps_the_season_the_scan_stored() {
        assert_eq!(on_disk("/lib/Show/Show S02E03.mkv", Some(4), 1), 4);
        assert_eq!(on_disk("/lib/Show/Show S2 - 03.mkv", None, 1), 2);
        assert_eq!(on_disk("/lib/Show/Show - 03.mkv", None, 1), 1);
        assert_eq!(on_disk("/lib/Show/Show - 03.mkv", None, 2), 2);
    }
}
