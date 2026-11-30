//! TMDB, the third match provider (#1625): the films and the series TVmaze
//! does not carry. A pasted IMDb link asks TVmaze first and comes here when
//! TVmaze has no show behind it, which is every film.
//!
//! The project key is compiled in from `ANIBEAM_TMDB_KEY`, the way fanart.tv's
//! is; a build without one never asks, and matches exactly as it did before.
//!
//! Four kinds of request. A search is one `/search/multi` for films and series
//! together. An IMDb title is one `/find`. A film is one details request with
//! its external ids appended. A series is its details, then its seasons, up to
//! twenty appended to one request, so a match costs two requests for most.

use std::sync::Mutex;

use serde::Deserialize;

use super::limiter::ProviderClient;
use super::{HttpRequest, HttpResponse, null_to_default};
use anibeam_contract::{AiringStatus, CoreError, Provider, TmdbKind};
use anibeam_foundation::percent;
use anibeam_foundation::sync::recover;

pub const TMDB_API: &str = "https://api.themoviedb.org/3";
/// Where TMDB serves its pictures; the size goes between this and the path.
pub const TMDB_IMAGES: &str = "https://image.tmdb.org/t/p";

/// TMDB answers `append_to_response` with at most twenty parts.
const SEASONS_PER_REQUEST: usize = 20;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Named {
    name: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct ExternalIds {
    imdb_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct SeasonStub {
    season_number: Option<i64>,
}

/// A series' or a film's details, both shapes read into one: a series names
/// itself `name` and dates its first episode, a film names itself `title`
/// and dates its release.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct RawTitle {
    id: u64,
    name: Option<String>,
    title: Option<String>,
    original_name: Option<String>,
    original_title: Option<String>,
    original_language: Option<String>,
    overview: Option<String>,
    status: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    first_air_date: Option<String>,
    last_air_date: Option<String>,
    release_date: Option<String>,
    runtime: Option<u32>,
    #[serde(deserialize_with = "null_to_default")]
    episode_run_time: Vec<u32>,
    vote_average: Option<f64>,
    #[serde(deserialize_with = "null_to_default")]
    genres: Vec<Named>,
    #[serde(deserialize_with = "null_to_default")]
    networks: Vec<Named>,
    imdb_id: Option<String>,
    #[serde(deserialize_with = "null_to_default")]
    external_ids: ExternalIds,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    #[serde(deserialize_with = "null_to_default")]
    seasons: Vec<SeasonStub>,
}

/// One episode of a season reply.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct RawEpisode {
    season_number: Option<i64>,
    episode_number: Option<i64>,
    name: Option<String>,
    air_date: Option<String>,
    runtime: Option<u32>,
    overview: Option<String>,
    still_path: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct RawSeason {
    #[serde(deserialize_with = "null_to_default")]
    episodes: Vec<RawEpisode>,
}

/// One numbered episode of a series, the shape `tmdb_episodes` holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TmdbEpisode {
    pub season: u32,
    pub number: u32,
    pub name: Option<String>,
    /// The air date's noon in UTC: TMDB dates an episode, never times it,
    /// and noon keeps the same calendar day from UTC-11 to UTC+11, the
    /// store's convention for a date with no time.
    pub airstamp: Option<i64>,
    pub runtime: Option<u32>,
    pub summary: Option<String>,
    /// The episode's still, the original size.
    pub image: Option<String>,
}

/// A film or a series as TMDB answers for it, in the shape a match stores.
#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub kind: TmdbKind,
    pub id: u64,
    pub name: Option<String>,
    /// The name in the original language, when it differs from `name`.
    pub original_name: Option<String>,
    pub language: Option<String>,
    /// TMDB's own status: `Returning Series`, `Ended`, `Released` and so on.
    pub status: Option<String>,
    /// TMDB's type of series (`Scripted`, `Miniseries`); None for a film.
    pub series_type: Option<String>,
    /// The first air date of a series, the release date of a film.
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    /// Minutes: a film's runtime, a series' usual episode length.
    pub runtime: Option<u32>,
    /// Already 0 to 10.
    pub rating: Option<f64>,
    pub genres: Vec<String>,
    /// The first network of a series; None for a film.
    pub network: Option<String>,
    pub summary: Option<String>,
    pub imdb: Option<String>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    /// The numbered episodes of a series, in season and episode order;
    /// empty for a film. Season 0, the specials, is left out the way
    /// TVmaze's unnumbered specials are: no running order is built on it.
    pub episodes: Vec<TmdbEpisode>,
}

impl Title {
    /// The title's page on themoviedb.org.
    pub fn url(&self) -> String {
        page_url(self.kind, self.id)
    }

    /// The first date's year, the one a page prints.
    pub fn year(&self) -> Option<u32> {
        crate::tvmaze::year_of(self.first_date.as_deref())
    }

    /// The two pictures a match draws: the poster and the backdrop.
    pub fn image_urls(&self) -> Vec<String> {
        [self.poster_url.clone(), self.backdrop_url.clone()]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// The page of a title on themoviedb.org.
pub fn page_url(kind: TmdbKind, id: u64) -> String {
    format!("https://www.themoviedb.org/{}/{id}", kind.as_str())
}

/// A search hit: a film or a series, with what a result row draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: TmdbKind,
    pub id: u64,
    pub name: String,
    pub original_name: Option<String>,
    pub year: Option<u32>,
    /// The small poster, for a row of results.
    pub thumbnail_url: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct RawHit {
    id: u64,
    media_type: Option<String>,
    adult: Option<bool>,
    name: Option<String>,
    title: Option<String>,
    original_name: Option<String>,
    original_title: Option<String>,
    first_air_date: Option<String>,
    release_date: Option<String>,
    poster_path: Option<String>,
}

impl RawHit {
    /// A hit of the kind `kind` when the reply names none (a `/find` list).
    fn hit(self, kind: Option<TmdbKind>) -> Option<Hit> {
        let kind = match self.media_type.as_deref() {
            Some("tv") => TmdbKind::Tv,
            Some("movie") => TmdbKind::Movie,
            Some(_) => return None,
            None => kind?,
        };
        if self.adult == Some(true) || self.id == 0 {
            return None;
        }
        let name = clean(self.name.or(self.title))?;
        let original_name =
            clean(self.original_name.or(self.original_title)).filter(|o| *o != name);
        let date = self.first_air_date.or(self.release_date);
        Some(Hit {
            kind,
            id: self.id,
            name,
            original_name,
            year: crate::tvmaze::year_of(date.as_deref()),
            thumbnail_url: image(self.poster_path.as_deref(), "w185"),
        })
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct SearchReply {
    #[serde(deserialize_with = "null_to_default")]
    results: Vec<RawHit>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct FindReply {
    #[serde(deserialize_with = "null_to_default")]
    movie_results: Vec<RawHit>,
    #[serde(deserialize_with = "null_to_default")]
    tv_results: Vec<RawHit>,
}

/// A string with something in it, trimmed.
fn clean(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// TMDB's name for an episode it has no title for, "Episode 3": a
/// placeholder, not a title, the way TVmaze's "TBA" is one.
fn placeholder_name(name: &str) -> bool {
    name.strip_prefix("Episode ")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A picture's address at `size`, from the path TMDB names it by.
fn image(path: Option<&str>, size: &str) -> Option<String> {
    let path = path?.trim();
    path.starts_with('/')
        .then(|| format!("{TMDB_IMAGES}/{size}{path}"))
}

/// A `YYYY-MM-DD` as the Unix seconds of its noon in UTC.
fn midday(date: &str) -> Option<i64> {
    let mut parts = date.trim().splitn(3, '-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let month = time::Month::try_from(month).ok()?;
    time::Date::from_calendar_date(year, month, day)
        .ok()
        .and_then(|d| d.with_hms(12, 0, 0).ok())
        .map(|d| d.assume_utc().unix_timestamp())
}

fn episodes_of(seasons: &[RawSeason]) -> Vec<TmdbEpisode> {
    let mut out: Vec<TmdbEpisode> = seasons
        .iter()
        .flat_map(|s| s.episodes.iter())
        .filter_map(|e| {
            let season = u32::try_from(e.season_number?).ok().filter(|s| *s > 0)?;
            let number = u32::try_from(e.episode_number?).ok().filter(|n| *n > 0)?;
            Some(TmdbEpisode {
                season,
                number,
                name: clean(e.name.clone()).filter(|n| !placeholder_name(n)),
                airstamp: e.air_date.as_deref().and_then(midday),
                runtime: e.runtime.filter(|r| *r > 0),
                summary: clean(e.overview.clone()),
                image: image(e.still_path.as_deref(), "original"),
            })
        })
        .collect();
    out.sort_by_key(|e| (e.season, e.number));
    out.dedup_by_key(|e| (e.season, e.number));
    out
}

impl RawTitle {
    fn into_title(self, kind: TmdbKind, episodes: Vec<TmdbEpisode>) -> Title {
        let name = clean(self.name.clone().or(self.title.clone()));
        let original_name =
            clean(self.original_name.or(self.original_title)).filter(|o| Some(o) != name.as_ref());
        let (first_date, last_date) = match kind {
            TmdbKind::Tv => (self.first_air_date, self.last_air_date),
            TmdbKind::Movie => (self.release_date, None),
        };
        let runtime = match kind {
            TmdbKind::Movie => self.runtime,
            // TMDB has stopped filling `episode_run_time` for most series,
            // so the episodes' own lengths stand in: the most common one.
            TmdbKind::Tv => self
                .episode_run_time
                .first()
                .copied()
                .or_else(|| usual_runtime(&episodes)),
        }
        .filter(|r| *r > 0);
        Title {
            kind,
            id: self.id,
            name,
            original_name,
            language: clean(self.original_language),
            status: clean(self.status),
            series_type: clean(self.kind),
            first_date: clean(first_date),
            last_date: clean(last_date),
            runtime,
            rating: self.vote_average.filter(|v| v.is_finite() && *v > 0.0),
            genres: self
                .genres
                .into_iter()
                .filter_map(|g| clean(g.name))
                .collect(),
            network: self.networks.into_iter().find_map(|n| clean(n.name)),
            summary: clean(self.overview),
            imdb: clean(self.external_ids.imdb_id.or(self.imdb_id)),
            poster_url: image(self.poster_path.as_deref(), "w780"),
            backdrop_url: image(self.backdrop_path.as_deref(), "w1280"),
            episodes,
        }
    }
}

/// The runtime most episodes have, the shortest on a tie.
fn usual_runtime(episodes: &[TmdbEpisode]) -> Option<u32> {
    let mut counts: std::collections::BTreeMap<u32, usize> = Default::default();
    for r in episodes.iter().filter_map(|e| e.runtime) {
        *counts.entry(r).or_default() += 1;
    }
    let most = counts.values().copied().max()?;
    counts.into_iter().find(|(_, n)| *n == most).map(|(r, _)| r)
}

/// TMDB's status in the card's vocabulary. A series still making episodes
/// is releasing, one that ended is finished, and one cancelled says so; a
/// film is finished once released and not yet released before that.
pub fn airing_status(status: &str) -> Option<AiringStatus> {
    match status.trim() {
        "Returning Series" => Some(AiringStatus::Releasing),
        "Ended" | "Released" => Some(AiringStatus::Finished),
        "Canceled" | "Cancelled" => Some(AiringStatus::Cancelled),
        "In Production" | "Planned" | "Pilot" | "Post Production" | "Rumored" => {
            Some(AiringStatus::NotYetReleased)
        }
        _ => None,
    }
}

pub struct TmdbClient {
    client: ProviderClient,
    /// The project key, the one compiled in unless a test set another.
    key: Mutex<Option<String>>,
}

impl TmdbClient {
    pub fn new(client: ProviderClient) -> TmdbClient {
        TmdbClient {
            client,
            key: Mutex::new(
                option_env!("ANIBEAM_TMDB_KEY")
                    .map(str::trim)
                    .filter(|k| !k.is_empty())
                    .map(str::to_string),
            ),
        }
    }

    /// Whether this build has a project key, without which TMDB is never asked.
    pub fn enabled(&self) -> bool {
        recover(&self.key).is_some()
    }

    /// Puts another project key in place of the compiled one, or none. For tests.
    pub fn set_project_key(&self, key: Option<&str>) {
        *recover(&self.key) = key.map(str::to_string);
    }

    /// `path` with its query, the key added last. A build without a key
    /// has nothing to ask with, which is TMDB being off rather than down.
    async fn get(&self, path_and_query: &str) -> Result<HttpResponse, CoreError> {
        let key = recover(&self.key)
            .clone()
            .ok_or_else(|| CoreError::Unsupported {
                what: "TMDB".to_string(), // i18n: none
            })?;
        let glue = if path_and_query.contains('?') {
            '&'
        } else {
            '?'
        };
        let url = format!(
            "{TMDB_API}{path_and_query}{glue}api_key={}",
            percent::encode(&key)
        );
        self.client
            .send(HttpRequest::get(url).header("Accept", "application/json"))
            .await
    }

    /// The films and series TMDB finds for the query, in its own relevance
    /// order. People and anything marked adult are left out.
    pub async fn search(&self, query: &str) -> Result<Vec<Hit>, CoreError> {
        let response = self
            .get(&format!(
                "/search/multi?query={}&include_adult=false",
                percent::encode(query)
            ))
            .await?;
        check(&response)?;
        let reply: Option<SearchReply> = response.json()?;
        Ok(reply
            .unwrap_or_default()
            .results
            .into_iter()
            .filter_map(|h| h.hit(None))
            .collect())
    }

    /// The film or series behind an IMDb title id, None when TMDB has
    /// neither. A title is one or the other; a film is asked about first.
    pub async fn find_imdb(&self, imdb: &str) -> Result<Option<(TmdbKind, u64)>, CoreError> {
        let response = self
            .get(&format!(
                "/find/{}?external_source=imdb_id",
                percent::encode(imdb)
            ))
            .await?;
        if response.status == 404 {
            return Ok(None);
        }
        check(&response)?;
        let reply: FindReply = response.json::<Option<FindReply>>()?.unwrap_or_default();
        let movie = reply
            .movie_results
            .into_iter()
            .find_map(|h| h.hit(Some(TmdbKind::Movie)));
        let tv = || {
            reply
                .tv_results
                .into_iter()
                .find_map(|h| h.hit(Some(TmdbKind::Tv)))
        };
        Ok(movie.or_else(tv).map(|h| (h.kind, h.id)))
    }

    /// A film, or a series with its episodes. A 404 is a title TMDB does
    /// not have, which is an answer rather than a failure.
    pub async fn title(&self, kind: TmdbKind, id: u64) -> Result<Option<Title>, CoreError> {
        let response = self
            .get(&format!(
                "/{}/{id}?append_to_response=external_ids",
                kind.as_str()
            ))
            .await?;
        if response.status == 404 {
            return Ok(None);
        }
        check(&response)?;
        let Some(raw) = response.json::<Option<RawTitle>>()? else {
            return Ok(None);
        };
        let episodes = match kind {
            TmdbKind::Movie => Vec::new(),
            TmdbKind::Tv => {
                let numbers: Vec<i64> = raw
                    .seasons
                    .iter()
                    .filter_map(|s| s.season_number)
                    .filter(|n| *n > 0)
                    .collect();
                episodes_of(&self.seasons(id, &numbers).await?)
            }
        };
        Ok(Some(raw.into_title(kind, episodes)))
    }

    /// The seasons `numbers` of series `id`, twenty to a request.
    async fn seasons(&self, id: u64, numbers: &[i64]) -> Result<Vec<RawSeason>, CoreError> {
        let mut out = Vec::new();
        for chunk in numbers.chunks(SEASONS_PER_REQUEST) {
            let parts: Vec<String> = chunk.iter().map(|n| format!("season/{n}")).collect();
            let response = self
                .get(&format!("/tv/{id}?append_to_response={}", parts.join(",")))
                .await?;
            check(&response)?;
            let Some(reply) =
                response.json::<Option<serde_json::Map<String, serde_json::Value>>>()?
            else {
                continue;
            };
            for part in &parts {
                if let Some(season) = reply.get(part) {
                    out.push(serde_json::from_value(season.clone())?);
                }
            }
        }
        Ok(out)
    }
}

/// Anything but a success is TMDB's own answer, carried with its status so
/// the jobs can tell it from a transport failure. TMDB's body names the
/// problem in `status_message`; the key is never in it.
fn check(response: &HttpResponse) -> Result<(), CoreError> {
    if response.is_success() {
        return Ok(());
    }
    Err(CoreError::provider(
        Provider::Tmdb,
        Some(u32::from(response.status)),
        format!("TMDB {}: {}", response.status, response.text()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FakeHttp, Upstream};
    use std::sync::Arc;
    use std::time::Duration;

    const FIND_FILM: &str = include_str!("../tests/fixtures/tmdb/find-tt0111161.json");
    const FIND_SERIES: &str = include_str!("../tests/fixtures/tmdb/find-tt11126994.json");
    const FILM: &str = include_str!("../tests/fixtures/tmdb/movie-278.json");
    const SERIES: &str = include_str!("../tests/fixtures/tmdb/tv-94605.json");
    const SEASONS: &str = include_str!("../tests/fixtures/tmdb/tv-94605-seasons.json");
    const SEARCH: &str = include_str!("../tests/fixtures/tmdb/search-multi-arcane.json");

    fn client(http: Arc<FakeHttp>) -> TmdbClient {
        let c = TmdbClient::new(ProviderClient::new(
            Upstream::Tmdb,
            http,
            Duration::from_millis(1),
        ));
        c.set_project_key(Some("test-key"));
        c
    }

    /// The real replies, captured with curl and the key taken out.
    #[tokio::test]
    async fn an_imdb_film_finds_the_film_and_an_imdb_series_the_series() {
        let http = FakeHttp::new();
        http.push_for("find/tt0111161", 200, FIND_FILM);
        http.push_for("find/tt11126994", 200, FIND_SERIES);
        http.push_for(
            "find/tt0000002",
            200,
            r#"{"movie_results":[],"tv_results":[]}"#,
        );
        let c = client(http.clone());
        assert_eq!(
            c.find_imdb("tt0111161").await.unwrap(),
            Some((TmdbKind::Movie, 278))
        );
        assert_eq!(
            http.requests()[0].url,
            "https://api.themoviedb.org/3/find/tt0111161?external_source=imdb_id&api_key=test-key"
        );
        assert_eq!(
            c.find_imdb("tt11126994").await.unwrap(),
            Some((TmdbKind::Tv, 94605))
        );
        assert_eq!(c.find_imdb("tt0000002").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_film_reads_its_details_with_no_episodes() {
        let http = FakeHttp::new();
        http.push(200, FILM);
        let film = client(http.clone())
            .title(TmdbKind::Movie, 278)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(http.requests().len(), 1);
        assert_eq!(
            http.requests()[0].url,
            "https://api.themoviedb.org/3/movie/278?append_to_response=external_ids&api_key=test-key"
        );
        assert_eq!(film.kind, TmdbKind::Movie);
        assert_eq!(film.name.as_deref(), Some("The Shawshank Redemption"));
        assert_eq!(film.original_name, None);
        assert_eq!(film.status.as_deref(), Some("Released"));
        assert_eq!(film.first_date.as_deref(), Some("1994-09-23"));
        assert_eq!(film.year(), Some(1994));
        assert_eq!(film.runtime, Some(142));
        assert_eq!(film.imdb.as_deref(), Some("tt0111161"));
        assert_eq!(film.genres, vec!["Drama", "Crime"]);
        assert_eq!(
            film.poster_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w780/9cqNxx0GxF0bflZmeSMuL5tnGzr.jpg")
        );
        assert_eq!(
            film.backdrop_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w1280/v8xVDqt8uCul3c3mgx4VpGCwxJC.jpg")
        );
        assert_eq!(film.url(), "https://www.themoviedb.org/movie/278");
        assert!(film.summary.is_some());
        assert!(film.episodes.is_empty());
    }

    /// A series takes its details, then every numbered season in one more
    /// request; the specials of season 0 are never asked for.
    #[tokio::test]
    async fn a_series_reads_its_details_then_its_seasons_in_one_request() {
        let http = FakeHttp::new();
        http.push(200, SERIES);
        http.push(200, SEASONS);
        let series = client(http.clone())
            .title(TmdbKind::Tv, 94605)
            .await
            .unwrap()
            .unwrap();
        let urls: Vec<String> = http.requests().into_iter().map(|r| r.url).collect();
        assert_eq!(
            urls,
            vec![
                "https://api.themoviedb.org/3/tv/94605?append_to_response=external_ids&api_key=test-key",
                "https://api.themoviedb.org/3/tv/94605?append_to_response=season/1,season/2&api_key=test-key",
            ]
        );
        assert_eq!(series.name.as_deref(), Some("Arcane"));
        assert_eq!(series.status.as_deref(), Some("Ended"));
        assert_eq!(series.network.as_deref(), Some("Netflix"));
        assert_eq!(series.imdb.as_deref(), Some("tt11126994"));
        assert_eq!(series.year(), Some(2021));
        assert_eq!(series.episodes.len(), 18);
        assert_eq!(
            (series.episodes[0].season, series.episodes[0].number),
            (1, 1)
        );
        assert_eq!(
            (series.episodes[17].season, series.episodes[17].number),
            (2, 9)
        );
        assert!(series.episodes.iter().all(|e| e.name.is_some()));
        // 2021-11-06, noon UTC.
        assert_eq!(series.episodes[0].airstamp, Some(1_636_200_000));
        assert!(series.runtime.is_some());
    }

    #[tokio::test]
    async fn a_search_keeps_films_and_series_in_order_and_drops_people() {
        let http = FakeHttp::new();
        http.push(200, SEARCH);
        let hits = client(http.clone()).search("arcane").await.unwrap();
        assert_eq!(
            http.requests()[0].url,
            "https://api.themoviedb.org/3/search/multi?query=arcane&include_adult=false&api_key=test-key"
        );
        assert_eq!(hits[0].kind, TmdbKind::Tv);
        assert_eq!(hits[0].id, 94605);
        assert_eq!(hits[0].name, "Arcane");
        assert_eq!(hits[0].year, Some(2021));
        assert!(
            hits[0]
                .thumbnail_url
                .as_deref()
                .unwrap()
                .starts_with("https://image.tmdb.org/t/p/w185/")
        );
        assert!(hits.iter().any(|h| h.kind == TmdbKind::Movie));
        assert!(hits.iter().all(|h| !h.name.starts_with("J. ")));
    }

    #[tokio::test]
    async fn a_404_is_no_title_and_an_error_names_tmdb() {
        let http = FakeHttp::new();
        http.push(404, r#"{"status_code":34}"#);
        http.push(401, r#"{"status_code":7}"#);
        let c = client(http);
        assert!(c.title(TmdbKind::Movie, 1).await.unwrap().is_none());
        let err = c.search("x").await.err().unwrap();
        assert!(
            matches!(
                err,
                CoreError::Provider {
                    provider: Provider::Tmdb,
                    status: Some(401),
                    ..
                }
            ),
            "{err:?}"
        );
    }

    /// A build without a key never sends a request at all.
    #[tokio::test]
    async fn without_a_key_nothing_is_asked() {
        let http = FakeHttp::new();
        let c = client(http.clone());
        c.set_project_key(None);
        assert!(!c.enabled());
        assert!(c.search("arcane").await.is_err());
        assert!(http.requests().is_empty());
    }

    /// An episode TMDB has no title for is named "Episode N", which is
    /// stored as no title; a real title that starts the same way is kept.
    #[test]
    fn placeholder_episode_names_are_no_title() {
        let raw: Vec<RawSeason> = serde_json::from_str(
            r#"[{"episodes": [
                {"season_number": 1, "episode_number": 1, "name": "Episode 1"},
                {"season_number": 1, "episode_number": 2, "name": " Episode 2 "},
                {"season_number": 1, "episode_number": 3, "name": "Episode 3: The Return"},
                {"season_number": 1, "episode_number": 4, "name": "Episode"},
                {"season_number": 1, "episode_number": 5, "name": "Real Title"}
            ]}]"#,
        )
        .unwrap();
        let names: Vec<Option<String>> = episodes_of(&raw).into_iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            vec![
                None,
                None,
                Some("Episode 3: The Return".to_string()),
                Some("Episode".to_string()),
                Some("Real Title".to_string()),
            ]
        );
    }

    #[test]
    fn the_statuses_map_onto_the_cards_vocabulary() {
        assert_eq!(
            airing_status("Returning Series"),
            Some(AiringStatus::Releasing)
        );
        assert_eq!(airing_status("Ended"), Some(AiringStatus::Finished));
        assert_eq!(airing_status("Released"), Some(AiringStatus::Finished));
        assert_eq!(airing_status("Canceled"), Some(AiringStatus::Cancelled));
        assert_eq!(
            airing_status("Post Production"),
            Some(AiringStatus::NotYetReleased)
        );
        assert_eq!(airing_status("Something Else"), None);
    }
}
