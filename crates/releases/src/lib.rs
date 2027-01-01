//! anirss's release logic, ported from Python into the core so every shell (the desktop
//! and the phone) runs one implementation: endpoints and their search URLs, what a
//! definition's quirks change, reading a feed into releases, the seeders a feed leaves out,
//! title parsing, best fit, and the refine steps. Each module names the anirss file it came
//! from; the behaviour, and the tests, follow anirss's.
//!
//! The core's contract types are anirss's wire types already: `Release` is anirss's
//! `Item`, `ReleaseGroup` its `Group`, `BestFit` and `Refinement` its answers.
//!
//! The releases team (#854) is this crate: that logic, what a release title says
//! (`facts`), the endpoint repos the definitions come from (`repos`), and the Feed
//! page's reads (`feed`). The core hands it on as `anibeam_core::releases`, with
//! `repos` and `feed` at the core's root where they were.

pub mod bestfit;
pub mod deepen;
pub mod endpoints;
pub mod episode_season;
pub mod facts;
pub mod feed;
pub mod fetch;
pub mod grid;
pub mod json;
pub mod json_feed;
pub mod kinds;
pub mod native;
pub mod quirks;
pub mod refinement;
pub mod repos;
pub mod rules;
pub mod stats;
mod team;
pub mod titles;

pub use team::Releases;
pub use team::Searcher;

/// A search endpoint (anirss `endpoints.Endpoint`, without the on-demand start and stop
/// commands, which the core keeps elsewhere).
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    pub name: String,
    /// One of `endpoints::VALID_KINDS`.
    pub kind: String,
    pub url: String,
    /// filtered-rss only.
    pub category: String,
    /// filtered-rss only.
    pub filter: String,
    /// Seconds a fetch may take.
    pub timeout: f64,
    /// `json` only: where its replies keep each field, from the repo definition.
    pub json: Option<crate::repos::index::JsonMap>,
    /// `rss` only: how the source's search and feed differ from a plain feed, from the repo
    /// definition.
    pub quirks: quirks::Quirks,
}

impl Endpoint {
    pub fn new(name: &str, kind: &str, url: &str) -> Endpoint {
        Endpoint {
            name: name.to_string(),
            kind: kind.to_string(),
            url: url.to_string(),
            category: "1_0".to_string(),
            filter: "0".to_string(),
            timeout: 10.0,
            json: None,
            quirks: quirks::Quirks::default(),
        }
    }

    /// True when `url` points at this endpoint's feed (everything in the template before
    /// `{query}` matches).
    pub fn owns_url(&self, url: &str) -> bool {
        let base = self.url.split("{query}").next().unwrap_or("");
        !base.is_empty() && url.starts_with(base)
    }

    /// Whether a subscription's feed was made from this endpoint: its search or a show's own
    /// feed (`quirks.show_feed`). The whole address and every parameter's name have to fit;
    /// the values do not, since a token may have changed after the rule was written.
    pub fn made_feed(&self, url: &str) -> bool {
        // Each parameter's name, and whether it has a value: a search may be the bare word
        let names = |qs: &str| -> Vec<(String, bool)> {
            qs.split('&')
                .filter(|p| !p.is_empty())
                .map(|p| {
                    let name = p.split_once('=').map(|(name, _)| name);
                    (endpoints::unquote_plus(name.unwrap_or(p)), name.is_some())
                })
                .collect()
        };
        let halves = |url: &str| -> (String, Vec<(String, bool)>) {
            let (address, qs) = url.split_once('?').unwrap_or((url, ""));
            (address.to_string(), names(qs))
        };
        let (address, given) = halves(url);
        let fits = |template: &str, slot: &str| {
            let (path, wanted) = halves(template);
            let there = match path.split_once(slot) {
                Some((before, after)) => address
                    .strip_prefix(before)
                    .and_then(|rest| rest.strip_suffix(after))
                    .is_some_and(|word| !word.is_empty() && !word.contains('/')),
                None => address == path,
            };
            there
                && wanted.iter().all(|(name, valued)| {
                    given
                        .iter()
                        .any(|(n, v)| n == name || name.contains(slot) && v == valued)
                })
        };
        fits(&self.url, "{query}")
            || self
                .quirks
                .show_feed
                .as_ref()
                .is_some_and(|f| fits(&quirks::per_show_feed_url(self, f, "{slug}"), "{slug}"))
    }
}

/// anirss `config.BestfitConfig`, with anirss's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct BestfitConfig {
    pub preferred_groups: Vec<String>,
    pub source_order: Vec<String>,
    /// `highest`, or a target like `1080`.
    pub preferred_resolution: String,
    pub target_mib_per_episode: f64,
    pub max_size_ratio: f64,
    pub assumed_source: String,
}

impl Default for BestfitConfig {
    fn default() -> Self {
        BestfitConfig {
            preferred_groups: Vec::new(),
            source_order: ["BluRay", "WEB-DL", "WEB", "WEBRip", "HDTV"]
                .map(String::from)
                .to_vec(),
            preferred_resolution: "highest".to_string(),
            target_mib_per_episode: 1000.0,
            max_size_ratio: 3.0,
            assumed_source: "WEB".to_string(),
        }
    }
}
