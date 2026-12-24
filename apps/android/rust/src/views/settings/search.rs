//! Settings' search: every setting a person might look for, the section that holds it and the
//! words they might type for it. As in the Slint app's More search, the words are read in the
//! language the app speaks and in English, so an English word still finds its setting.

use anibeam_core::i18n::{Lang, tr, tr_in};
use serde::{Deserialize, Serialize};

/// Each section by the key `Route.Settings` opens it with, and its name.
const SECTIONS: &[(&str, &str)] = &[
    ("computers", "settings-computers"),
    ("watching", "settings-watching"),
    ("trackers", "settings-tracking-title"),
    ("look", "settings-appearance-title"),
    ("notifications", "onb-notify-title"),
    ("downloads", "settings-downloads-title"),
    ("storage", "more-storage"),
    ("backup", "backup-title"),
    ("about", "settings-about-title"),
];

/// Every setting: its section, its row's name, and the words a person might type for it.
const SETTINGS: &[(&str, &str, &[&str])] = &[
    ("computers", "settings-computers", &["more-words-computer"]),
    (
        "watching",
        "more-set-stream-quality",
        &["more-words-stream-quality"],
    ),
    ("watching", "settings-playback-subtitle-languages", &[]),
    ("watching", "settings-playback-audio-languages", &[]),
    (
        "watching",
        "settings-subtitles-title",
        &["more-words-subs-size", "more-words-subs-style"],
    ),
    ("watching", "settings-playback-skip-intros", &[]),
    ("watching", "settings-playback-skip-outros", &[]),
    ("trackers", "tracker-anilist", &["more-words-anilist"]),
    ("trackers", "tracker-mal", &["more-words-mal"]),
    ("trackers", "settings-accounts-main-list", &[]),
    ("trackers", "settings-accounts-sync-now", &[]),
    ("trackers", "settings-tracking-update-after-watching", &[]),
    ("trackers", "settings-tracking-show-airing-time", &[]),
    ("trackers", "settings-accounts-move-on-hold", &[]),
    ("look", "settings-appearance-mode", &["more-words-colours"]),
    ("look", "look-accent", &["more-words-colours"]),
    ("look", "look-text-size", &["more-words-text-size"]),
    ("look", "settings-appearance-app-icon", &["more-words-icon"]),
    (
        "look",
        "settings-appearance-language",
        &["more-words-language"],
    ),
    (
        "notifications",
        "onb-notify-title",
        &["more-words-notifications"],
    ),
    ("downloads", "more-network", &["more-words-wifi"]),
    ("downloads", "more-set-check", &["more-words-check"]),
    (
        "downloads",
        "more-set-storage-cap",
        &["more-words-storage-cap"],
    ),
    ("downloads", "more-set-rolling", &["more-words-rolling"]),
    ("downloads", "settings-downloads-to-computer", &[]),
    ("storage", "disk-on-phone", &[]),
    ("storage", "backup-images-title", &["more-words-cache"]),
    ("backup", "backup-export", &["more-words-backup"]),
    ("backup", "backup-restore", &["more-words-restore"]),
    (
        "about",
        "settings-about-whats-new",
        &["more-words-whats-new"],
    ),
    (
        "about",
        "settings-about-run-setup",
        &["more-words-onboarding"],
    ),
    ("about", "settings-about-updates", &["more-words-updates"]),
    ("about", "settings-about-usage", &[]),
    ("about", "more-activity", &["more-words-activity"]),
    ("about", "settings-about-save-log", &[]),
    (
        "about",
        "settings-about-credits",
        &["more-words-ratings", "more-words-tmdb"],
    ),
    ("about", "settings-about-privacy-policy", &[]),
];

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    query: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Hit {
    section: &'static str,
    label: String,
}

#[derive(Debug, Serialize)]
pub struct Found {
    hits: Vec<Hit>,
}

/// The settings every word of the query is found in, those it names first.
pub fn find(ask: Ask) -> Found {
    let q = ask.query.trim().to_lowercase();
    if q.is_empty() {
        return Found { hits: Vec::new() };
    }
    let mut hits: Vec<(bool, Hit)> = SETTINGS
        .iter()
        .filter_map(|&(section, label_id, words)| {
            let place = SECTIONS
                .iter()
                .find(|(key, _)| *key == section)
                .map_or("", |(_, id)| id);
            let label = tr(label_id, &[]);
            let mut hay = label.clone();
            for id in std::iter::once(place).chain(words.iter().copied()) {
                hay.push(' ');
                hay.push_str(&tr(id, &[]));
            }
            for id in [label_id, place].into_iter().chain(words.iter().copied()) {
                hay.push(' ');
                hay.push_str(&tr_in(Lang::En, id, &[]));
            }
            let hay = hay.to_lowercase();
            q.split_whitespace()
                .all(|w| hay.contains(w))
                .then(|| (label.to_lowercase().contains(&q), Hit { section, label }))
        })
        .collect();
    hits.sort_by_key(|(named, _)| !named);
    Found {
        hits: hits.into_iter().map(|(_, hit)| hit).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections(query: &str) -> Vec<(&'static str, String)> {
        find(Ask {
            query: query.into(),
        })
        .hits
        .into_iter()
        .map(|h| (h.section, h.label))
        .collect()
    }

    #[test]
    fn a_word_finds_its_setting_and_its_section() {
        assert!(sections("wifi").iter().any(|(s, _)| *s == "downloads"));
        assert!(sections("tailscale").iter().any(|(s, _)| *s == "computers"));
        assert!(
            sections("myanimelist")
                .iter()
                .any(|(s, _)| *s == "trackers")
        );
    }

    #[test]
    fn every_word_must_match_and_a_named_setting_comes_first() {
        assert!(sections("wifi tailscale").is_empty());
        assert!(sections("   ").is_empty());
        let skips = sections("skip");
        assert!(skips.len() >= 2 && skips[0].1.to_lowercase().contains("skip"));
    }

    #[test]
    fn every_setting_names_a_section_and_has_words() {
        for (section, label, words) in SETTINGS {
            assert!(SECTIONS.iter().any(|(k, _)| k == section), "{section}");
            for id in std::iter::once(label).chain(words.iter()) {
                assert_ne!(tr_in(Lang::En, id, &[]), *id, "{id} has no words");
            }
        }
    }
}
