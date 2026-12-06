//! Which of a series' titles a shell shows. Carried from
//! src/renderer/contexts/TitleLanguageContext.tsx, plus Native: three
//! languages, three orders, the folder name as the title of last resort. The
//! native title is only ever first, for Native, and never a fallback.

use anibeam_contract::enums::TitleLanguage;

/// The title of last resort, for a show the store knows only by its AniList
/// id: an id reads better than an empty card. Airing now, Watching and Plan
/// to watch all fall back to it.
pub fn fallback_title(anilist_id: u64) -> String {
    format!("AniList {anilist_id}")
}

/// An empty or blank string counts as absent, the way JavaScript's `||`
/// treated `""`.
fn present(s: Option<&str>) -> Option<&str> {
    s.filter(|v| !v.trim().is_empty())
}

/// Romaji: romaji, english, folder. English: english, romaji, folder.
/// Native: native, romaji, english, folder.
pub fn resolve(
    lang: TitleLanguage,
    romaji: Option<&str>,
    english: Option<&str>,
    native: Option<&str>,
    folder: &str,
) -> String {
    let (first, second) = match lang {
        TitleLanguage::Romaji => (romaji, english),
        TitleLanguage::English => (english, romaji),
        TitleLanguage::Native => match present(native) {
            Some(n) => return n.to_string(),
            None => (romaji, english),
        },
    };
    present(first)
        .or(present(second))
        .unwrap_or(folder)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_has_its_own_order() {
        let (r, e) = (
            Some("Sousou no Frieren"),
            Some("Frieren: Beyond Journey's End"),
        );
        assert_eq!(
            resolve(TitleLanguage::Romaji, r, e, None, "folder"),
            "Sousou no Frieren"
        );
        assert_eq!(
            resolve(TitleLanguage::English, r, e, None, "folder"),
            "Frieren: Beyond Journey's End"
        );
        assert_eq!(
            resolve(TitleLanguage::English, r, None, None, "folder"),
            "Sousou no Frieren"
        );
        assert_eq!(
            resolve(TitleLanguage::Romaji, None, e, None, "folder"),
            "Frieren: Beyond Journey's End"
        );
        // Native goes first and falls back to romaji, then english; blank is absent.
        assert_eq!(
            resolve(TitleLanguage::Native, r, e, Some("フリーレン"), "folder"),
            "フリーレン"
        );
        assert_eq!(
            resolve(TitleLanguage::Native, r, e, None, "folder"),
            "Sousou no Frieren"
        );
        assert_eq!(
            resolve(TitleLanguage::Native, None, e, Some(" "), "folder"),
            "Frieren: Beyond Journey's End"
        );
        // The folder name is the title of last resort.
        assert_eq!(
            resolve(TitleLanguage::English, Some(""), Some("  "), None, "folder"),
            "folder"
        );
    }
}
