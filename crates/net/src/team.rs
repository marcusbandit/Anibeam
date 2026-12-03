//! The net team (#854): one client per provider, each behind the shared
//! limiter, and the image cache.

use std::sync::Arc;
use std::time::Duration;

use crate::Upstream;
use crate::anilist::AnilistClient;
use crate::aniskip::AniSkipClient;
use crate::anizip::AniZipClient;
use crate::fanart::FanartClient;
use crate::images::{CardsFor, ImageCache};
use crate::jikan::JikanClient;
use crate::limiter::ProviderClient;
use crate::mal::MalClient;
use crate::tmdb::TmdbClient;
use crate::tvdb::TvdbSiteClient;
use crate::tvmaze::TvmazeClient;
use anibeam_foundation::services::Services;

/// The gap each upstream is paced to, from its published limit.
const ANILIST_GAP: Duration = Duration::from_millis(800);
/// The window AniList's `X-RateLimit-Limit` counts over.
const ANILIST_WINDOW: Duration = Duration::from_secs(60);
const JIKAN_GAP: Duration = Duration::from_millis(1100);
const ANISKIP_GAP: Duration = Duration::from_millis(250);
const MAL_GAP: Duration = Duration::from_millis(500);
/// TVmaze allows 20 calls in any 10 seconds per IP, which is one every
/// 500 ms; the extra 50 keeps a run from sitting right on the line.
const TVMAZE_GAP: Duration = Duration::from_millis(550);
/// ani.zip publishes no limit. One request a series, spaced like Jikan's
/// pages, keeps a library walk polite.
const ANIZIP_GAP: Duration = Duration::from_millis(1000);
/// TheTVDB's site publishes no limit for its pages. A series costs its page
/// and one per logo, so these are spaced wider than any API's.
const TVDB_SITE_GAP: Duration = Duration::from_millis(1500);
/// fanart.tv publishes no limit. One request a series, spaced like ani.zip's.
const FANART_GAP: Duration = Duration::from_millis(1000);
/// TMDB allows about forty requests a second per IP; a match costs two, so
/// a quarter of a second between them is far inside it and still quick.
const TMDB_GAP: Duration = Duration::from_millis(250);

pub struct Net {
    pub(crate) services: Arc<Services>,
    /// The provider clients, built once so every job shares one limiter
    /// per upstream.
    pub anilist: Arc<AnilistClient>,
    pub jikan: Arc<JikanClient>,
    pub aniskip: Arc<AniSkipClient>,
    pub mal: Arc<MalClient>,
    pub tvmaze: Arc<TvmazeClient>,
    pub anizip: Arc<AniZipClient>,
    pub tvdb: Arc<TvdbSiteClient>,
    pub fanart: Arc<FanartClient>,
    /// None of its requests is made in a build without the project key.
    pub tmdb: Arc<TmdbClient>,
    /// The poster, banner and portrait files under `<cache_dir>/images`,
    /// and the row per file that says what is there. Reads consult it,
    /// jobs fill it, and the sweep keeps it from growing without end.
    pub images: Arc<ImageCache>,
    /// The library's card read, for the `SeriesChanged` that follows a
    /// change to the images.
    pub(crate) cards_for: CardsFor,
}

impl Net {
    /// The clients over the services' one transport, and the image cache
    /// over the directory `Core::open` created, which also hands in the
    /// library's card read. Nothing here touches the network.
    pub fn new(services: Arc<Services>, cards_for: CardsFor) -> Net {
        let http = &services.http;
        let images = ImageCache::new(
            services.store.clone(),
            services.paths.images_dir(),
            http.clone(),
        );
        // AniList reports its live limit on every reply, and it moves: 90 a
        // minute normally, 30 while degraded. The gap is the floor; the
        // replies widen it (#732).
        let anilist = Arc::new(AnilistClient::new(
            ProviderClient::new(Upstream::Anilist, http.clone(), ANILIST_GAP)
                .with_live_limit(ANILIST_WINDOW),
        ));
        // A match waits on Jikan, so its requests are capped the same way:
        // a Jikan that has stopped answering costs one timeout, not a hang.
        let jikan = Arc::new(JikanClient::new(
            ProviderClient::new(Upstream::Jikan, http.clone(), JIKAN_GAP)
                .with_attempt_timeout(crate::jikan::JIKAN_TIMEOUT),
        ));
        let aniskip = Arc::new(AniSkipClient::new(ProviderClient::new(
            Upstream::AniSkip,
            http.clone(),
            ANISKIP_GAP,
        )));
        // Every MAL call is a tracker call with a user waiting on it, so
        // this client caps each request rather than each call site doing
        // it; AniList is shared with the metadata jobs and takes its cap
        // per call instead.
        let mal = Arc::new(MalClient::new(
            ProviderClient::new(Upstream::Mal, http.clone(), MAL_GAP)
                .with_attempt_timeout(super::TRACKER_TIMEOUT),
        ));
        let tvmaze = Arc::new(TvmazeClient::new(ProviderClient::new(
            Upstream::Tvmaze,
            http.clone(),
            TVMAZE_GAP,
        )));
        // A side-fetch a match waits on, like Jikan: each request capped, and
        // a rate limit never waited out. A 429 reads as an outage, which the
        // metadata team then skips for a while instead of retrying.
        let anizip = Arc::new(AniZipClient::new(
            ProviderClient::new(Upstream::AniZip, http.clone(), ANIZIP_GAP)
                .with_attempt_timeout(crate::anizip::ANIZIP_TIMEOUT)
                .with_max_attempts(0),
        ));
        // A side-fetch nothing waits on: capped, never retried, and a rate
        // limit reads as an outage the metadata team leaves alone for a while.
        let tvdb = Arc::new(TvdbSiteClient::new(
            ProviderClient::new(Upstream::TvdbSite, http.clone(), TVDB_SITE_GAP)
                .with_attempt_timeout(crate::tvdb::TVDB_TIMEOUT)
                .with_max_attempts(0),
        ));
        // The same for fanart.tv.
        let fanart = Arc::new(FanartClient::new(
            ProviderClient::new(Upstream::Fanart, http.clone(), FANART_GAP)
                .with_attempt_timeout(crate::fanart::FANART_TIMEOUT)
                .with_max_attempts(0),
        ));
        let tmdb = Arc::new(TmdbClient::new(ProviderClient::new(
            Upstream::Tmdb,
            http.clone(),
            TMDB_GAP,
        )));
        Net {
            services,
            anilist,
            jikan,
            aniskip,
            mal,
            tvmaze,
            anizip,
            tvdb,
            fanart,
            tmdb,
            images,
            cards_for,
        }
    }
}
