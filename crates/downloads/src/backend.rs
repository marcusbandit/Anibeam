//! Where the desktop's search, refine, subscriptions and downloads run:
//! anirss, over HTTP, or the core's own port of it, as the downloads
//! settings' `engine` says. The port searches through `releases::native`
//! and writes rules and torrents to qBittorrent itself (`native`). Both
//! answer in the shapes the handlers already read from anirss, so the
//! facts, the library link and the dating that follow are the same for
//! either. The endpoint list is anirss's on anirss and the core's own sources
//! on the native engine, which never starts anirss (#549).

use std::sync::Arc;

use crate::Downloads;
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_releases::BestfitConfig;
use anibeam_releases::deepen::{self, Deeper};
use anibeam_releases::endpoints::{ALL_UPLOADS, found_unfiltered};
use anibeam_releases::kinds::{FILTERED_RSS, shape_of};
use anibeam_releases::native::Native;

use super::anirss::{Analysis, AnirssClient, SearchRaw};
use super::{endpoint_http, ensure_client, native as on_qbt, settings};

/// Native carries the core so its torrent client is fetched only when a
/// call needs it: search, refine and preview never touch qBittorrent.
#[derive(Clone)]
pub enum DownloadsBackend {
    Anirss(AnirssClient),
    Native(Native, Arc<Downloads>),
}

/// The engine the settings pick. A store that cannot be read is an error,
/// not a quiet fall back to one or the other.
pub fn engine(services: &Services) -> Result<DownloadsEngine, CoreError> {
    Ok(settings::read(services)?.engine)
}

/// What best fit ranks by on the desktop's native engine: the preferences saved in the
/// config of the anirss Anibeam runs, as anirss itself ranks (#545). A remote anirss keeps
/// its config on its own machine, and a missing file leaves the core's own ranking: None.
fn saved_bestfit(services: &Services) -> Result<Option<BestfitConfig>, CoreError> {
    let mode = settings::read(services)?.anirss_mode;
    if mode == AnirssMode::Remote {
        return Ok(None);
    }
    Ok(settings::anirss_config_path(services).and_then(|p| settings::anirss_bestfit(&p)))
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

/// `deepen` through anirss. anirss sends the requests, so each waits its turn at the source's
/// pace here. An endpoint started on demand is slow enough to ask once.
async fn deepen_anirss(
    owner: &Arc<Downloads>,
    client: &AnirssClient,
    query: &str,
    endpoint: &str,
    items: Vec<Release>,
    one_resolution: bool,
) -> Deeper {
    let none = |items| Deeper {
        items,
        ..Deeper::default()
    };
    let listed = owner.state().endpoints.clone();
    let on = listed
        .iter()
        .find(|e| e.name == endpoint && e.on_demand.is_none());
    let Some(on) = on else {
        return none(items);
    };
    let page = deepen::full_page(query, shape_of(&on.kind));
    if items.len() < page {
        return none(items);
    }
    let Ok(http) = &endpoint_http(&owner.services).await else {
        return none(items);
    };
    let all_uploads = found_unfiltered(&items);
    // A filter that finds nothing has anirss ask a second time with it off.
    let filtered = shape_of(&on.kind) == FILTERED_RSS;
    let sent = |found: &[Release]| {
        if filtered && (found.is_empty() || found_unfiltered(found)) {
            http.passed(&on.url);
        }
    };
    http.passed(&on.url);
    sent(&items);
    let sent = &sent;
    let mut deeper = deepen::deepen(query, items, page, one_resolution, |q| async move {
        http.turn(&on.url).await;
        let mut found = client.search(&q, Some(&on.name), false).await?.items;
        sent(&found);
        // The filter was on for the first page, so what only came without it stays out.
        if !all_uploads {
            found.retain(|it| !it.source.ends_with(ALL_UPLOADS));
        }
        Ok(found)
    })
    .await;
    deeper.booked = true;
    deeper
}

impl DownloadsBackend {
    /// The backend the settings pick.
    pub async fn open(downloads: &Arc<Downloads>) -> Result<DownloadsBackend, CoreError> {
        DownloadsBackend::with(downloads, engine(&downloads.services)?).await
    }

    /// The backend for `engine`. Native never starts the sidecar; anirss is
    /// `ensure_client`, the sidecar started when it is not up.
    pub async fn with(
        downloads: &Arc<Downloads>,
        engine: DownloadsEngine,
    ) -> Result<DownloadsBackend, CoreError> {
        match engine {
            DownloadsEngine::Anirss => ensure_client(downloads).await.map(DownloadsBackend::Anirss),
            DownloadsEngine::Native => {
                let services = downloads.services.clone();
                let native = tokio::task::spawn_blocking(move || {
                    let bestfit = saved_bestfit(&services)?;
                    Ok::<_, CoreError>(Native::for_core(&services, Vec::new(), bestfit))
                })
                .await
                .map_err(|e| CoreError::internal(e.to_string()))??;
                tracing::debug!(
                    "searching on the core's engine: {} endpoints",
                    native.endpoints.len()
                );
                Ok(DownloadsBackend::Native(native, downloads.clone()))
            }
        }
    }

    /// The endpoint a search with none named lands on, when this side
    /// knows it without asking: anirss's comes from its own list.
    pub fn first_endpoint(&self) -> Option<String> {
        match self {
            DownloadsBackend::Anirss(_) => None,
            DownloadsBackend::Native(native, _) => native.endpoints.first().map(|e| e.name.clone()),
        }
    }

    /// Whether a search here has nowhere to look: the native engine with every
    /// source switched off. anirss keeps its own list, so it always has one.
    pub fn has_no_sources(&self) -> bool {
        matches!(self, DownloadsBackend::Native(native, _) if native.endpoints.is_empty())
    }

    /// One search with fallback. Native fills in the seeders a feed left
    /// out, as anirss's own search does before it answers.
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
        owner: &Arc<Downloads>,
        query: &str,
        endpoint: Option<&str>,
        fallback: bool,
        reader: Reader,
    ) -> Result<SearchRaw, CoreError> {
        let mut raw = self.first_page(query, endpoint, fallback).await?;
        let first = raw.items.len();
        if !(raw.fell_back && reader == Reader::Page { named: true }) {
            let one = reader != Reader::Room;
            let found = match self {
                DownloadsBackend::Anirss(client) => {
                    deepen_anirss(owner, client, &raw.query, &raw.endpoint, raw.items, one).await
                }
                DownloadsBackend::Native(native, _) => {
                    native
                        .deepen(&raw.query, &raw.endpoint, raw.items, one)
                        .await
                }
            };
            raw.items = found.items;
            raw.searches = found.searches;
            raw.booked = found.booked;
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
        match self {
            DownloadsBackend::Anirss(client) => client.search(query, endpoint, fallback).await,
            DownloadsBackend::Native(native, _) => {
                let found = native.search(query, endpoint, fallback).await?;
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
                    booked: false,
                })
            }
        }
    }

    /// `raw` with the seeders its feed left out, on the native engine. anirss's
    /// own are shown as its answer has them.
    async fn counted(&self, mut raw: SearchRaw) -> SearchRaw {
        if let DownloadsBackend::Native(native, _) = self
            && raw.items.iter().any(|i| i.seeders.is_none())
        {
            raw.items = native.enrich(raw.items).await;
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
        match self {
            DownloadsBackend::Anirss(client) => client.analyze(query, endpoint, items, true).await,
            DownloadsBackend::Native(native, _) => {
                let a = native.analyze(query, endpoint, items, true)?;
                Ok(Analysis {
                    query: a.query,
                    items: a.items,
                    groups: a.groups,
                    best_fit: a.best_fit,
                    client_side: a.client_side,
                    auto_resolution: a.auto_resolution,
                })
            }
        }
    }

    /// One refine step, and the narrower searches that added to it, each with a feed that
    /// dates what it added. The facts and the show are left for the caller.
    pub async fn apply(
        &self,
        owner: &Arc<Downloads>,
        query: &str,
        endpoint: &str,
        items: &[Release],
        op: &RefineOp,
    ) -> Result<(Refinement, Deeper), CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => {
                let mut r = client.apply(query, endpoint, items, op).await?;
                let mut deeper = Deeper::default();
                // A refetch reads one page again, as the search did
                if r.applied && r.mode == "refetch" {
                    let first = r.items.len();
                    let page = std::mem::take(&mut r.items);
                    let found =
                        deepen_anirss(owner, client, &r.query, &r.endpoint, page, false).await;
                    r.items = found.items;
                    r.delta += (r.items.len() - first) as i64;
                    // anirss ranks by its own config, which a remote one keeps to itself
                    if !found.searches.is_empty() {
                        match client.analyze(&r.query, &r.endpoint, &r.items, false).await {
                            Ok(a) => {
                                r.groups = a.groups;
                                r.best_fit = a.best_fit;
                            }
                            // The groups count what the list shows, the best fit stays the page's
                            Err(e) => {
                                tracing::debug!("refine not ranked again: {e}");
                                r.groups = anibeam_releases::refinement::compute_groups(&r.items);
                            }
                        }
                    }
                    deeper = Deeper {
                        items: Vec::new(),
                        ..found
                    };
                }
                Ok((r, deeper))
            }
            DownloadsBackend::Native(native, _) => {
                let stop = std::future::pending();
                let (r, searches) = native.apply(query, endpoint, items, op, stop).await?;
                Ok((
                    r,
                    Deeper {
                        searches,
                        ..Deeper::default()
                    },
                ))
            }
        }
    }

    /// What subscribing to (query, items) would register.
    pub async fn preview(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
    ) -> Result<SubscriptionSpec, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => client.preview(query, endpoint, items).await,
            DownloadsBackend::Native(native, _) => native.preview(query, endpoint, items).await,
        }
    }

    /// Subscribes to (query, items): a feed and a rule saving into the
    /// show's folder. `save_path` is a library show's own folder. An anirss
    /// with `subscription_save_path` writes the rule there; an older one
    /// saves under its own root, and the caller moves the rule after.
    pub async fn subscribe(
        &self,
        query: &str,
        endpoint: &str,
        items: &[Release],
        name: Option<&str>,
        save_path: Option<&str>,
    ) -> Result<Subscribed, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => {
                client
                    .subscribe(query, endpoint, items, name, save_path)
                    .await
            }
            DownloadsBackend::Native(native, downloads) => {
                on_qbt::subscribe(downloads, native, query, endpoint, items, name, save_path).await
            }
        }
    }

    /// Every subscription rule qBittorrent holds.
    pub async fn subscriptions(&self) -> Result<Vec<SubscriptionRule>, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => client.subscriptions().await,
            DownloadsBackend::Native(_, downloads) => on_qbt::subscriptions(downloads).await,
        }
    }

    /// Removes subscriptions, or with `dry_run` only says what would go.
    pub async fn remove(
        &self,
        names: &[String],
        torrents: bool,
        files: bool,
        dry_run: bool,
    ) -> Result<Vec<RemovePlan>, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => {
                client.remove(names, torrents, files, dry_run).await
            }
            DownloadsBackend::Native(_, downloads) => {
                on_qbt::remove(downloads, names, torrents, files, dry_run).await
            }
        }
    }

    /// Adds the releases now, into the show's folder: `save_path` when
    /// given, the folder of a show already in the library.
    pub async fn download(
        &self,
        items: &[Release],
        name: Option<&str>,
        save_path: Option<&str>,
    ) -> Result<AddedTorrents, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => client.download(items, name, save_path).await,
            DownloadsBackend::Native(_, downloads) => {
                on_qbt::download(downloads, items, name, save_path).await
            }
        }
    }

    /// Adds one film into the films' folder.
    pub async fn movie(&self, link: &str) -> Result<AddedTorrents, CoreError> {
        match self {
            DownloadsBackend::Anirss(client) => client.movie(link).await,
            DownloadsBackend::Native(_, downloads) => on_qbt::movie(downloads, link).await,
        }
    }

    /// An endpoint whose subscription is narrowed on this side, where a
    /// refined query is no query the endpoint can answer: a generic RSS
    /// endpoint that does not already narrow its subscription in the rule,
    /// as its definition says (`Quirks::narrows_in_rule`). anirss's endpoints
    /// are the list the last connect read from it, each narrowing as the
    /// installed endpoint of its name does, and one written into anirss by
    /// hand as a plain feed; the core's are its own.
    pub fn narrows_locally(&self, downloads: &Downloads, endpoint: &str) -> bool {
        let plain =
            |kind: &str, narrows: bool| kind != anibeam_releases::kinds::FILTERED_RSS && !narrows;
        match self {
            DownloadsBackend::Anirss(_) => {
                let Some(kind) = downloads
                    .state()
                    .endpoints
                    .iter()
                    .find(|e| e.name == endpoint)
                    .map(|e| e.kind.clone())
                else {
                    return false;
                };
                kind != anibeam_releases::kinds::FILTERED_RSS
                    && !anibeam_releases::repos::installed_narrows(&downloads.services, endpoint)
            }
            DownloadsBackend::Native(native, _) => native
                .endpoints
                .iter()
                .find(|e| e.name == endpoint)
                .is_some_and(|e| plain(&e.kind, e.quirks.narrows_in_rule())),
        }
    }
}
