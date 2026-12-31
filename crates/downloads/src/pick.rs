//! Which file of a torrent is an episode's new one (#2199). The old file goes to the trash
//! once that one is in the library here, so a file is taken only when its name and the old
//! one's surely say the same part of the show. In doubt none is: a second download costs
//! less than another season's file.

use std::sync::LazyLock;

use regex::Regex;

use crate::replace::{Replacement, episode_of};
use anibeam_contract::{ExtraKind, TorrentFile};
use anibeam_foundation::names::{is_video, title_key};
use anibeam_library::classifier::{classify, strip_brackets_and_ext};
use anibeam_library::walk::{Part, is_part_folder, is_sample_dir, is_sample_video, part_named};
use anibeam_releases::facts;

/// How a name says its season. A code (`S02`) counts as the TV listings do and words
/// (`Season 2`) as AniList's names do, and past the first season the two can differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Code,
    Words,
    /// A folder that is only `Season 2`, which goes with both.
    Folder,
}

/// What a path says of the part of its show it is.
#[derive(Clone, Debug, Default, PartialEq)]
struct Label {
    part: Option<(Part, How)>,
    /// The show's name, where that says it is a later part and leaves its season unclear:
    /// `Show II`, `Show 2`, `Show Final Season`.
    sequel: Option<String>,
}

/// Where an episode's number starts in a name.
static EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bS\d{1,2}\s?E\d|\s-\s\d|\b(?:ep|episode|e)\s?\d|\s\d{1,4}(?:v\d)?$").unwrap()
});
/// Where a show's name ends for something else than an episode.
static TAGS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bS\d{1,2}\b|\bseason\s*\d|\b\d{1,2}(?:st|nd|rd|th)\s+season|\b(?:ova|oad|oav|sp|specials?)\b|\b\d{3,4}[pi]\b|\b(?:bd|web|batch|complete)\b",
    )
    .unwrap()
});
static SEQUEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:II|III|IV|VI|VII|VIII|IX|(?i:final|part|cour))\b|\S\s+(?:[2-9]|1\d|20)$")
        .unwrap()
});

fn cut<'a>(name: &'a str, at: &Regex) -> &'a str {
    let end = at.find(name).map_or(name.len(), |m| m.start());
    name[..end].trim_end_matches([' ', '-', '~', '+', '&'])
}

/// The show's name in a file's or a folder's, when it says it is a sequel without a season.
fn sequel_in(name: &str, file: bool) -> Option<String> {
    if !file && (is_part_folder(name, "") || facts::spans_seasons(name)) {
        return None;
    }
    // A folder's dots are no extension, and in both they stand for spaces
    let name = if file {
        strip_brackets_and_ext(name)
    } else {
        strip_brackets_and_ext(&format!("{name}.x"))
    };
    let name = name.replace(['_', '.'], " ");
    let name = if file { cut(&name, &EPISODE) } else { &name };
    // `Final` and `Part 2` can stand past the season, a number there is something else
    let show = cut(name, &TAGS);
    let said = SEQUEL.is_match(show)
        || SEQUEL
            .find_iter(name)
            .any(|m| !m.as_str().ends_with(|c: char| c.is_ascii_digit()));
    said.then(|| title_key(name))
}

fn how(name: &str) -> How {
    if facts::season_in_words(name) {
        How::Words
    } else {
        How::Code
    }
}

/// The label of a path, by its name and the `above` nearest folders over it. None for a video
/// the library takes for no episode at all.
fn label(path: &str, above: usize) -> Option<Label> {
    let mut levels = path.rsplit(['/', '\\']);
    let name = levels.next().unwrap_or_default();
    let folders: Vec<&str> = levels.take(above).collect();
    let extras = |f: &&str| is_sample_dir(f) || (is_part_folder(f, "") && part_named(f).is_none());
    if is_sample_video(name) || folders.iter().any(extras) {
        return None;
    }
    let read = classify(name);
    let special = match read.extra {
        None => None,
        Some(ExtraKind::Sp) => {
            let said = read.raw_label.unwrap_or_default().to_lowercase();
            let ova = ["ova", "oad", "oav"].iter().any(|o| said.starts_with(o));
            Some(if ova { Part::Ova } else { Part::Special })
        }
        Some(_) => return None,
    };
    let said = facts::read_name(name)
        .season
        .or_else(|| facts::season_word(name));
    let part = special
        .or(said.map(Part::of_season))
        .map(|p| (p, how(name)))
        .or_else(|| {
            folders.iter().find_map(|f| {
                let part = part_named(f).filter(|_| !facts::spans_seasons(f))?;
                let only = is_part_folder(f, "");
                Some((part, if only { How::Folder } else { how(f) }))
            })
        });
    let sequel = sequel_in(name, true).or_else(|| folders.iter().find_map(|f| sequel_in(f, false)));
    Some(Label { part, sequel })
}

/// Whether the two are surely one part of a show. `seasons` is whether the torrent has more
/// than one season: a name that says none is of the first otherwise.
fn same(old: &Label, new: &Label, seasons: bool) -> bool {
    if old.sequel != new.sequel {
        return false;
    }
    let first = (Part::Season(1), How::Folder);
    let ((a, by_a), (b, by_b)) = match (old.part, new.part) {
        (Some(a), Some(b)) => (a, b),
        // Two that say the same of a sequel need no more
        (None, None) if old.sequel.is_some() => return true,
        _ if seasons => return false,
        (a, b) => (a.unwrap_or(first), b.unwrap_or(first)),
    };
    let counted_alike = by_a == by_b || by_a == How::Folder || by_b == How::Folder;
    let later = matches!(a, Part::Season(2..));
    a == b && (counted_alike || !later || !seasons)
}

/// The one file of a torrent that is the entry's episode, done or not. None when that is in
/// doubt.
pub(crate) fn file_of<'a>(
    entry: &Replacement,
    torrent: &str,
    files: &'a [TorrentFile],
) -> Option<&'a TorrentFile> {
    if let [one] = files {
        return Some(one);
    }
    let videos: Vec<(Label, &TorrentFile)> = files
        .iter()
        .filter(|f| is_video(&f.name))
        .filter_map(|f| Some((label(&format!("{torrent}/{}", f.name), 3)?, f)))
        .collect();
    // One episode, with its subtitles or a sample beside it
    if let [(_, one)] = videos.as_slice() {
        let said = episode_of(&one.name);
        return said.is_none_or(|n| n == entry.episode).then_some(*one);
    }
    let side = |l: &Label| matches!(l.part, Some((Part::Ova | Part::Special, _)));
    let mut seasons = videos.iter().map(|(l, _)| l).filter(|l| !side(l));
    let one = seasons.next();
    let part = |l: &Label| (l.part.map(|(p, _)| p), l.sequel.clone());
    let several = seasons.any(|l| Some(part(l)) != one.map(part));
    let old: Option<Vec<Label>> = entry.old.iter().map(|p| label(p, 2)).collect();
    let old = old.filter(|old| !old.is_empty())?;
    let mut mine = videos.iter().filter(|(l, f)| {
        f.priority > 0
            && episode_of(&f.name) == Some(entry.episode)
            && old.iter().all(|o| same(o, l, several))
    });
    match (mine.next(), mine.next()) {
        (Some((_, one)), None) => Some(one),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(old: &[&str], names: &[&str]) -> Option<String> {
        let file = |n: &&str| TorrentFile {
            name: n.to_string(),
            size: 100,
            progress: 1.0,
            priority: 1,
            episode: None,
        };
        let files: Vec<TorrentFile> = names.iter().map(file).collect();
        let entry = Replacement {
            episode: 2,
            old: old.iter().map(|p| format!("/lib/{p}")).collect(),
            ..Default::default()
        };
        file_of(&entry, "Show", &files).map(|f| f.name.clone())
    }

    #[track_caller]
    fn takes(old: &str, names: &[&str], want: &str) {
        assert_eq!(of(&[old], names).as_deref(), Some(want), "{old}");
    }

    #[track_caller]
    fn doubts(old: &str, names: &[&str]) {
        assert_eq!(of(&[old], names), None, "{old}");
    }

    const PLAIN: &str = "Show/Show - 02.mkv";
    const NEXT: &str = "Show/Show - 03.mkv";
    const FIRST: &str = "Show/Season 1/Show S01E02.mkv";
    const SECOND: &str = "Show/Season 2/Show - 02.mkv";
    const OVA: &str = "Show/OVA/Show - 02.mkv";

    #[test]
    fn samples_extras_and_subtitles_are_no_episode() {
        let beside = [
            "Show/Sample/show.s01e02.sample.mkv",
            "Show/show.s01e02-sample.mkv",
            "Show/Show NCOP2.mkv",
            "Show/Extras/Show - 02.mkv",
            "Show/Show - 02.ass",
            NEXT,
            PLAIN,
        ];
        takes(PLAIN, &beside, PLAIN);
        takes("Show/Show S01E02.mkv", &beside, PLAIN);
        let alone = ["Any/Any 02.mkv", "Any/Any 02.ass"];
        takes(PLAIN, &alone, alone[0]);
        doubts(PLAIN, &["Show/show.s01e02-sample.mkv", NEXT]);
    }

    #[test]
    fn an_ova_is_replaced_by_an_ova() {
        let named = "Show/Show OVA - 02.mkv";
        takes(PLAIN, &[OVA, PLAIN], PLAIN);
        takes(PLAIN, &[named, PLAIN], PLAIN);
        takes("Show OVA/Show - 02.mkv", &[OVA, PLAIN], OVA);
        takes("Show OVA/Show OVA - 02.mkv", &[named, PLAIN], named);
        takes(
            "Show OVA/Show OVA - 02.mkv",
            &[named, "Show/Show OVA - 01.mkv"],
            named,
        );
        doubts(PLAIN, &[OVA, NEXT]);
        doubts("Show OVA/Show OVA - 02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn the_season_has_to_be_the_old_files() {
        takes(FIRST, &[FIRST, SECOND, OVA], FIRST);
        takes("Show/Season 2/02.mkv", &[FIRST, SECOND], SECOND);
        doubts("Show/Season 3/02.mkv", &[FIRST, SECOND]);
        doubts(PLAIN, &[FIRST, SECOND]);
        assert_eq!(of(&[FIRST, SECOND], &[FIRST, SECOND]), None);
        // The second season is numbered on from the first
        let on = ["Show/Show S01E02.mkv", "Show/Show S02E13.mkv"];
        doubts("Show/Season 2/02.mkv", &on);
        doubts("Show/Season 2/02.mkv", &[PLAIN, NEXT]);
    }

    #[test]
    fn a_season_in_words_is_no_code_among_several() {
        let words = "Show Season 2/Show Season 2 - 02.mkv";
        let coded = ["Show/Show S02E02.mkv", "Show/Show S03E02.mkv"];
        doubts(words, &coded);
        takes("Show/Show S02E02.mkv", &coded, coded[0]);
        takes("Show/Season 2/02.mkv", &coded, coded[0]);
        let one = ["Show/Show S02E02.mkv", "Show/Show S02E03.mkv"];
        takes(words, &one, one[0]);
    }

    #[test]
    fn a_sequel_that_names_no_season_goes_with_its_own_name_only() {
        let coded = ["Show/Show S01E02.mkv", "Show/Show S02E02.mkv"];
        for old in [
            "Show II/Show II - 02.mkv",
            "Show II/Show II S01E02.mkv",
            "Show II/Show S01E02.mkv",
            "Show 2/Show 2 S01E02.mkv",
            "Show 2/S01E02.mkv",
            "Show.2.S01E02.1080p.mkv",
            "Show Final Season/Show - 02.mkv",
            "Show/Show Season 2 Part 2 - 02.mkv",
        ] {
            doubts(old, &coded);
            doubts(old, &[FIRST, SECOND]);
            doubts(old, &[PLAIN, NEXT]);
        }
        let sequel = ["Show/Show II - 02.mkv", "Show/Show II - 03.mkv", PLAIN];
        takes(
            "Show II/[Kumo] Show II - 02 [1080p].mkv",
            &sequel,
            sequel[0],
        );
        doubts(PLAIN, &sequel);
        takes(PLAIN, &[PLAIN, NEXT, "Show/Show - 04 - Part 2.mkv"], PLAIN);
        takes("Show (2019) [1080p]/Show - 02.mkv", &[PLAIN, NEXT], PLAIN);
    }
}
