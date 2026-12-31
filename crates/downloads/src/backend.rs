//! Where the desktop's search, refine, subscriptions and downloads run: the
//! core's own engine. The search goes through `releases::native`, and rules
//! and torrents go to qBittorrent itself (`native`). The endpoint list is the
//! core's own sources (#549). The anirss engine that once sat beside it is
//! gone (#1418).

use std::sync::Arc;

use crate::Downloads;
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_releases::BestfitConfig;
use anibeam_releases::deepen::Deeper;
use anibeam_releases::native::Native;

use super::{native as on_qbt, settings};

/// One search before the analysis is folded in.
#[derive(Debug)]
pub struct SearchRaw {
    pub query: String,
    pub endpoint: String,
    pub items: Vec<Release>,
    pub tried: Vec<EndpointTry>,
    pub fell_back: bool,
    /// The narrower searches that added to `items` (`DownloadsBackend::search_all`).
    pub searches: Vec<String>,
}

/// The groups and the best fit of one result set.
#[derive(Debug)]
pub struct Analysis {
    pub query: String,
    pub items: Vec<Release>,
    pub groups: Vec<ReleaseGroup>,
    pub best_fit: BestFit,
    pub client_side: bool,
    pub auto_resolution: Option<String>,
}

/// The engine with the core, so its torrent client is fetched only when a
/// call needs it: search, refine and preview never touch qBittorrent.
#[derive(Clone)]
pub struct DownloadsBackend {
    native: Native,
    downloads: Arc<Downloads>,
}

/// What best fit ranks by: the preferences saved in an existing anirss config, as anirss
/// itself ranked (#545). A missing file leaves the core's own ranking: None.
fn saved_bestfit(services: &Services) -> Option<BestfitConfig> {
    settings::anirss_config_path(services).and_then(|p| settings::anirss_bestfit(&p))
}

/// Who a deepened search is for.
#[derive(Clone, Copy, PartialEq)]
pub enum Reader {
    /// The downloads page, which lists one resolution. With one endpoint `named` it leaves out
    /// another's answer, and searches that one on its own at the same pace.
    Page { named: bool },
    /// A room after the host's releases, in whatever resolution they are.
    Room,
}

impl DownloadsBackend {
    /// The engine over the sources installed now. Reading them and the saved best fit
    /// touches the store and the disk, so it runs on a blocking thread.
    pub async fn open(downloads: &Arc<Downloads>) -> Result<DownloadsBackend, CoreError> {
        let services = downloads.services.clone();
        let native = tokio::task::spawn_blocking(move || {
            let bestfit = saved_bestfit(&services);
            Native::for_core(&services, Vec::new(), bestfit)
        })
        .await
        .map_err(|e| CoreError::internal(e.to_string()))?;
        tracing::debug!(
            "searching on the core's engine: {} endpoints",
            native.endpoints.len()
        );
        Ok(DownloadsBackend {
            native,
            downloads: downloads.clone(),
        })
    }

    /// The endpoint a search with none named lands on.
    pub fn first_endpoint(&self) -> Option<String> {
        self.native.endpoints.first().map(|e| e.name.clone())
    }

    /// Whether the feed a search on `endpoint` read is RSS a second read can parse.
    pub fn feed_is_rss(&self, endpoint: &str) -> bool {
        self.native.feed_is_rss(endpoint)
    }

    /// Whether a search here has nowhere to look: every source switched off.
    pub fn has_no_sources(&self) -> bool {
        self.native.endpoints.is_empty()
    }

    /// One search with fallback, with the seeders a feed left out filled in.
    pub async fn search(
        &self,
        query: &str,
        endpoint: Option<&str>,
        fallback: bool,
    ) -> Result<SearchRaw, CoreError> {
        let raw = self.first_page(query, endpoint, fallback).await?;
        Ok(self.counted(raw).await)
    }

    /// `search`, with the rest of each group's releases when the answer is a full page
    /// (#1714). It takes several searches, so a caller after one release that is there
    /// already uses `search`.
    pub async fn search_all(
        &self,
        query: &str,
        endpoint: Option<&str>,
        fallback: bool,
        reader: Reader,
    ) -> Result<SearchRaw, CoreError> {
        let mut raw = self.first_page(query, endpoint, fallback).await?;
        let first = raw.items.len();
        if !(raw.fell_back && reader == Reader::Page { named: true }) {
            let one = reader != Reader::Room;
            let found = self
                .native
                .deepen(&raw.query, &raw.endpoint, raw.items, one)
                .await;
            raw.items = found.items;
            raw.searches = found.searches;
        }
        // After the searches, since the `.torrent` files the counts come from may share their
        // host and its pace. On the page they cover the first page, as long a list as their
        // time is for. A room picks one release per episode by its seeders, so it counts all.
        let added = if reader == Reader::Room {
            Vec::new()
        } else {
            raw.items.split_off(first)
        };
        let mut raw = self.counted(raw).await;
        raw.items.extend(added);
        Ok(raw)
    }

    /// What one search answers, as the source gave it.
    async fn first_page(
        &self,
        query: &str,
        endpoint: Option<&str>,
        fallback: bool,
    ) -> Result<SearchRaw, CoreError> {
        let found = self.native.search(query, endpoint, fallback).await?;
        for t in &found.tried {
            tracing::debug!("{}: {} ({})", t.endpoint, t.status, t.count);
        }
        Ok(SearchRaw {
            fell_back: found.fell_back(),
            query: found.query,
            endpoint: found.endpoint,
            items: found.items,
            tried: found.tried,
            searches: Vec::new(),
        })
    }

    /// `raw` with the seeders its feed left out.
    async fn counted(&self, mut raw: SearchRaw) -> SearchRaw {
        if raw.items.iter().any(|i| i.seeders.is_none()) {
            raw.items = self.native.enrich(raw.items).await;
        }
        raw
    }

    /// The groups and the best fit after auto-resolution.
    pub async fn analyze(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
    ) -> Result<Analysis, CoreError> {
        let a = self.native.analyze(query, endpoint, items, true)?;
        Ok(Analysis {
            query: a.query,
            items: a.items,
            groups: a.groups,
            best_fit: a.best_fit,
            client_side: a.client_side,
            auto_resolution: a.auto_resolution,
        })
    }

    /// One refine step, and the narrower searches that added to it, each with a feed that
    /// dates what it added. The facts and the show are left for the caller.
    pub async fn apply(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
        op: &RefineOp,
    ) -> Result<(Refinement, Deeper), CoreError> {
        let stop = std::future::pending();
        let (r, searches) = self.native.apply(query, endpoint, items, op, stop).await?;
        Ok((
            r,
            Deeper {
                searches,
                ..Deeper::default()
            },
        ))
    }

    /// What subscribing to (query, items) would register.
    pub async fn preview(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
    ) -> Result<SubscriptionSpec, CoreError> {
        self.native.preview(query, endpoint, items).await
    }

    /// Subscribes to (query, items): a feed and a rule saving into the
    /// show's folder. `save_path` is a library show's own folder.
    pub async fn subscribe(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
        name: Option<&str>,
        save_path: Option<&str>,
    ) -> Result<Subscribed, CoreError> {
        on_qbt::subscribe(
            &self.downloads,
            &self.native,
            query,
            endpoint,
            items,
            name,
            save_path,
        )
        .await
    }

    /// Every subscription rule qBittorrent holds.
    pub async fn subscriptions(&self) -> Result<Vec<SubscriptionRule>, CoreError> {
        on_qbt::subscriptions(&self.downloads).await
    }

    /// Removes subscriptions, or with `dry_run` only says what would go.
    pub async fn remove(
        &self,
        names: &[String],
        torrents: bool,
        files: bool,
        dry_run: bool,
    ) -> Result<Vec<RemovePlan>, CoreError> {
        on_qbt::remove(&self.downloads, names, torrents, files, dry_run).await
    }

    /// Adds the releases now, into the show's folder: `save_path` when
    /// given, the folder of a show already in the library. `provider` is the
    /// source they were found on, empty for none.
    pub async fn download(
        &self,
        items: &[Release],
        name: Option<&str>,
        save_path: Option<&str>,
        provider: &str,
    ) -> Result<AddedTorrents, CoreError> {
        on_qbt::download(&self.downloads, items, name, save_path, provider).await
    }

    /// Adds one film into the films' folder.
    pub async fn movie(&self, link: &str, provider: &str) -> Result<AddedTorrents, CoreError> {
        on_qbt::movie(&self.downloads, link, provider).await
    }

    /// An endpoint whose subscription is narrowed on this side, where a
    /// refined query is no query the endpoint can answer: a generic RSS
    /// endpoint that does not already narrow its subscription in the rule,
    /// as its definition says (`Quirks::narrows_in_rule`).
    pub fn narrows_locally(&self, endpoint: &str) -> bool {
        self.native
            .endpoints
            .iter()
            .find(|e| e.name == endpoint)
            .is_some_and(|e| {
                e.kind != anibeam_releases::kinds::FILTERED_RSS && !e.quirks.narrows_in_rule()
            })
    }
}
