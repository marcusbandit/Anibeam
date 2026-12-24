//! One series as its page shows it, for a client that shows this machine's series (#1919):
//! the page built here from the same reads a shell's series page makes, and on the client,
//! the page read back and kept.
//!
//! The page names images by a tag made from the file's path, size and time; the table of
//! tags to files stays here ([`Built::images`]), so a request names a tag and never a path.
//! Nothing of a tracker account goes in, and no path: an episode a host of this machine's
//! own holds is left out, as its ids mean nothing to the client.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;

use anibeam_contract::*;
use anibeam_host_api as wire;
use sha2::{Digest, Sha256};

use crate::Front;
use crate::build::tag_of;

/// Under this many bytes the page goes as plain JSON.
const PLAIN_UNDER: usize = 512;

/// A page built, and the files its image tags stand for.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub page: wire::SeriesPage,
    pub images: HashMap<String, PathBuf>,
}

/// The page of this machine's series `id`, read as `profile`. None for a series it does not
/// hold itself: one of another computer's, or none at all.
pub fn build(front: &dyn Front, profile: u64, id: u64) -> Result<Option<Built>, CoreError> {
    if anibeam_library::overlay::split(id).is_some() {
        return Ok(None);
    }
    let detail = match front.answer(profile, Call::GetSeries { series: id }) {
        Ok(Reply::SeriesDetail { detail }) => *detail,
        Ok(_) => return Err(CoreError::internal("GetSeries answered something else")),
        Err(CoreError::NotFound { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    // The graph is the crawl's: a series it never reached has none, which is no failure
    let graph = match front.answer(profile, Call::GetFranchiseGraph { series: id }) {
        Ok(Reply::Graph { layout }) => layout,
        _ => None,
    };
    Ok(Some(shape(&detail, graph.as_ref())))
}

/// The page out of a series' detail and its graph.
pub fn shape(detail: &SeriesDetail, graph: Option<&FranchiseLayout>) -> Built {
    let mut images = HashMap::new();
    let mut image = |path: Option<&String>| -> Option<String> {
        let path = path.filter(|p| !p.is_empty())?;
        let tag = tag_of(path)?;
        images.insert(tag.clone(), PathBuf::from(path));
        Some(tag)
    };
    let mine =
        |places: &[Place]| places.is_empty() || places.iter().any(|p| p.holder == Holder::Here);
    let mut episodes: Vec<wire::EpisodeAbout> = detail
        .episodes
        .iter()
        .filter(|e| mine(&e.places))
        .map(|e| wire::EpisodeAbout {
            number: e.number,
            season: e.season,
            title: Some(e.title.clone()).filter(|t| !t.is_empty()),
            synopsis: e.synopsis.clone().filter(|s| !s.is_empty()),
            still: image(e.still.as_ref().or(e.frame.as_ref())),
        })
        .collect();
    episodes.extend(detail.absent.iter().map(|a| wire::EpisodeAbout {
        number: f64::from(a.number),
        season: a.season,
        title: a.title.clone().filter(|t| !t.is_empty()),
        synopsis: a.synopsis.clone().filter(|s| !s.is_empty()),
        still: image(a.still.as_ref()),
    }));
    episodes.extend(detail.upcoming.iter().map(|u| wire::EpisodeAbout {
        number: f64::from(u.number),
        season: u.season,
        title: u.title.clone().filter(|t| !t.is_empty()),
        synopsis: u.synopsis.clone().filter(|s| !s.is_empty()),
        still: image(u.still.as_ref()),
    }));
    // Only what tells something the snapshot does not
    episodes.retain(|e| e.title.is_some() || e.synopsis.is_some() || e.still.is_some());
    let mut page = wire::SeriesPage {
        tag: String::new(),
        synopsis: detail.synopsis.clone(),
        season: detail.season.clone(),
        studio: detail.studio.clone(),
        minutes: detail.episode_minutes,
        genres: detail.genres.clone(),
        tags: detail
            .tags
            .iter()
            .map(|t| wire::SeriesTag {
                name: t.name.clone(),
                rank: t.rank,
                spoiler: t.spoiler,
                adult: t.adult,
            })
            .collect(),
        banner: image(detail.banner.as_ref()),
        backdrop: image(detail.backdrop.as_ref()),
        logo: image(detail.logo.as_ref()),
        characters: detail
            .characters
            .iter()
            .map(|c| wire::Character {
                name: c.name.clone(),
                role: c.role.clone(),
                anilist_id: c.anilist_id,
                actor: c.actor.clone(),
                image: image(c.image.as_ref()),
            })
            .collect(),
        episodes,
        related: graph
            .map(|g| {
                g.nodes
                    .iter()
                    .map(|n| wire::Related {
                        anilist_id: n.anilist_id,
                        title: n.title.clone(),
                        relation: n.relation.clone(),
                        format: n.format.clone(),
                        year: n.year,
                        score: n.score,
                        released: n.released,
                        current: n.current,
                        main_line: n.main_line,
                        chain_position: n.chain_position,
                        anchor: n.anchor,
                        owned: n
                            .owned
                            .filter(|o| anibeam_library::overlay::split(*o).is_none()),
                        poster: image(n.poster.as_ref()),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        recommended: detail
            .recommendations
            .iter()
            .map(|r| wire::Recommended {
                anilist_id: r.anilist_id,
                title: r.title.clone(),
                owned: r
                    .owned
                    .filter(|o| anibeam_library::overlay::split(*o).is_none()),
                poster: image(r.poster.as_ref()),
            })
            .collect(),
    };
    page.tag = tag(&page);
    Built { page, images }
}

/// What the page's tag is: a short hash of everything else in it.
fn tag(page: &wire::SeriesPage) -> String {
    let json = serde_json::to_vec(page).unwrap_or_default();
    let digest = Sha256::digest(&json);
    let mut out = String::with_capacity(16);
    for byte in &digest.as_slice()[..8] {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The page as JSON, gzipped past [`PLAIN_UNDER`]; and whether it is.
pub fn encode(page: &wire::SeriesPage) -> Result<(Vec<u8>, bool), CoreError> {
    let json = serde_json::to_vec(page)?;
    if json.len() < PLAIN_UNDER {
        return Ok((json, false));
    }
    let mut z = flate2::write::GzEncoder::new(
        Vec::with_capacity(json.len() / 4),
        flate2::Compression::best(),
    );
    z.write_all(&json)
        .and_then(|_| z.finish())
        .map(|body| (body, true))
        .map_err(|e| CoreError::internal(format!("gzip: {e}")))
}

/// A page's body, unpacked if it came gzipped; None when it reads as neither, or unpacks
/// past `max` bytes.
pub fn decode(body: &[u8], max: usize) -> Option<wire::SeriesPage> {
    if !wire::is_gzip(body) {
        return serde_json::from_slice(body).ok();
    }
    let mut out = Vec::new();
    let z = flate2::read::GzDecoder::new(body);
    std::io::Read::read_to_end(&mut std::io::Read::take(z, max as u64 + 1), &mut out).ok()?;
    if out.len() > max {
        return None;
    }
    serde_json::from_slice(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_reads_back_through_gzip_and_its_tag_follows_it() {
        let mut page = wire::SeriesPage {
            synopsis: "A keeper climbs the stairs. ".repeat(40),
            genres: vec!["Drama".into()],
            ..Default::default()
        };
        page.tag = tag(&page);
        let (body, gzip) = encode(&page).unwrap();
        assert!(gzip && body.len() < page.synopsis.len());
        assert_eq!(decode(&body, 1 << 20).as_ref(), Some(&page));
        assert_eq!(decode(&body, 100), None);
        let before = page.tag.clone();
        page.genres.push("Mystery".into());
        page.tag = String::new();
        assert_ne!(tag(&page), before);
    }
}
