//! One series as its page shows it (#1919), for a client that shows a computer's series as
//! fully as one of its own.
//!
//! [`series_path`] answers [`SeriesPage`]: what the snapshot leaves out of a series, its
//! story, studio, genres and tags, the characters, the episodes' own stories and stills,
//! the shows around it, and its art. The body is JSON, gzipped past a few hundred bytes
//! as [`crate::LIBRARY`] is ([`crate::is_gzip`]).
//!
//! [`SeriesPage::tag`] changes whenever anything in the page does, and goes in the `ETag`
//! header too. A client that names the tag it holds in `If-None-Match` gets an empty 304
//! while nothing changed; one whose client reads only a 200 names it as `?have=` instead,
//! and gets an empty 200 for the same.
//!
//! Images are named by a tag, never a path: [`series_image_path`] serves one, scaled to
//! a width as posters are (`?w=`). Nothing in the page is a file path, and nothing of a
//! tracker account goes in it.

use serde::{Deserialize, Serialize};

/// In [`crate::Hello::features`] when the host answers [`series_path`]. An older host has
/// only what the snapshot carries.
pub const FEATURE_SERIES: &str = "series-v1";
/// What a gzipped [`series_path`] answer says it is.
pub const SERIES_GZIP: &str = "application/gzip";

/// `GET`: [`SeriesPage`] of the host's series `id`, with [`FEATURE_SERIES`]. `have` is
/// the [`SeriesPage::tag`] the client holds: an unchanged page answers with no body.
pub fn series_path(id: u64, have: Option<&str>) -> String {
    match have.filter(|t| is_tag(t)) {
        Some(tag) => format!("/api/v1/series/{id}?have={tag}"),
        None => format!("/api/v1/series/{id}"),
    }
}

/// `GET`: one of the images a [`SeriesPage`] names, by its tag, `width` pixels across at
/// most (0 for as the host keeps it).
pub fn series_image_path(id: u64, image: &str, width: u32) -> String {
    match width {
        0 => format!("/api/v1/series/{id}/images/{image}"),
        w => format!("/api/v1/series/{id}/images/{image}?w={w}"),
    }
}

/// Whether text can be a tag: lowercase hex, short.
pub fn is_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 32
        && tag.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `GET` [`series_path`]. Every field may be missing, and unknown ones are ignored, as in
/// the rest of the API.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeriesPage {
    /// Changes with anything else here. Opaque to the client.
    pub tag: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synopsis: String,
    /// AniList's season word: WINTER, SPRING, SUMMER, FALL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio: Option<String>,
    /// How many minutes an episode runs, a film's runtime for a film.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<SeriesTag>,
    /// The wide art, by image tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<Character>,
    /// What each episode the host holds, or will air, is about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub episodes: Vec<EpisodeAbout>,
    /// The franchise around it, the series itself among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<Related>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recommended: Vec<Recommended>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeriesTag {
    pub name: String,
    /// 0 to 100.
    #[serde(default)]
    pub rank: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoiler: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub adult: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    /// MAIN, SUPPORTING, BACKGROUND, or a cast's own word.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    /// By image tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// One episode's own words and still, by its season and number: the snapshot's
/// [`crate::Episode`] of the same season and number, or one still to air.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EpisodeAbout {
    pub number: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synopsis: Option<String>,
    /// By image tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<String>,
}

/// A show of the franchise, as the host's graph has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Related {
    pub anilist_id: u64,
    pub title: String,
    /// AniList's relation to the series: SEQUEL, PREQUEL, SIDE_STORY...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    /// Out of 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub released: bool,
    /// The series this page is of.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub current: bool,
    /// One of the seasons, in watch order by `chain_position`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub main_line: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_position: Option<u32>,
    /// The season it hangs off, by AniList id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<u64>,
    /// The host's series that holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<u64>,
    /// By image tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Recommended {
    pub anilist_id: u64,
    pub title: String,
    /// The host's series that holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owned: Option<u64>,
    /// By image tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<String>,
}

impl SeriesPage {
    /// Every image tag the page names, the art first.
    pub fn images(&self) -> impl Iterator<Item = &str> {
        [&self.banner, &self.backdrop, &self.logo]
            .into_iter()
            .flatten()
            .chain(self.characters.iter().filter_map(|c| c.image.as_ref()))
            .chain(self.related.iter().filter_map(|r| r.poster.as_ref()))
            .chain(self.recommended.iter().filter_map(|r| r.poster.as_ref()))
            .chain(self.episodes.iter().filter_map(|e| e.still.as_ref()))
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_only_named_when_it_can_be_one() {
        assert_eq!(series_path(7, None), "/api/v1/series/7");
        assert_eq!(series_path(7, Some("0a1b")), "/api/v1/series/7?have=0a1b");
        assert_eq!(series_path(7, Some("../x")), "/api/v1/series/7");
        assert_eq!(
            series_image_path(7, "0a1b", 360),
            "/api/v1/series/7/images/0a1b?w=360"
        );
    }

    #[test]
    fn a_page_with_nothing_but_its_tag_reads_back() {
        let page: SeriesPage = serde_json::from_str(r#"{"tag":"ab","later":1}"#).unwrap();
        assert_eq!(page.tag, "ab");
        assert_eq!(serde_json::to_string(&page).unwrap(), r#"{"tag":"ab"}"#);
    }
}
