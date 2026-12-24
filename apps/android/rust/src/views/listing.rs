//! The Show page for a show the library does not hold, by its AniList id: the same head,
//! no episodes, and the list status and score that reach the trackers all the same.

use anibeam_core::i18n::tr;
use anibeam_core::{AiringStatus, Call, Core, CoreError, ListStatus, Reply, ShowPage};
use serde::{Deserialize, Serialize};

use super::show::{Facts, Pick, format_label, relation_label, score};

fn no(b: &bool) -> bool {
    !b
}

#[derive(Debug, Deserialize)]
pub struct Ask {
    anilist: u64,
}

#[derive(Debug, Serialize)]
pub struct Listing {
    anilist: u64,
    title: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    also: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    poster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backdrop: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<String>,
    #[serde(skip_serializing_if = "no")]
    film: bool,
    facts: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scores: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    genres: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<super::show::TagChip>,
    #[serde(skip_serializing_if = "String::is_empty")]
    synopsis: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<ListStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    related: Vec<Pick>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recs: Vec<Pick>,
    /// "84% for you": the share of the user's rated shows the recommender thinks it beats.
    #[serde(skip_serializing_if = "Option::is_none")]
    forecast: Option<String>,
    /// The user's own shows it is most like, each with the score they gave it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    because: Vec<Pick>,
    /// How many hidden tags the user tends to like it carries, as a sentence.
    #[serde(skip_serializing_if = "Option::is_none")]
    hidden: Option<String>,
    /// The library series that has it: the page is that series' own page.
    #[serde(skip_serializing_if = "Option::is_none")]
    owned: Option<u64>,
    /// Nothing is known yet, and the read the core started will tell.
    #[serde(skip_serializing_if = "no")]
    reading: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    site: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trailer: Option<String>,
    /// The search a download of it starts from.
    query: String,
}

pub fn read(core: &Core, ask: Ask) -> Result<Listing, CoreError> {
    let page = match core.call(Call::GetShowPage {
        anilist_id: ask.anilist,
    })? {
        Reply::ShowPage { page, .. } => page,
        _ => return Err(CoreError::internal("GetShowPage answered something else")),
    };
    let logos = match core.call(Call::GetPreferences) {
        Ok(Reply::Preferences { preferences }) => preferences.series_logos,
        _ => true,
    };
    Ok(shape(*page, logos))
}

pub(crate) fn shape(page: ShowPage, logos: bool) -> Listing {
    let film = page.format.as_deref() == Some("MOVIE");
    let also = [&page.english, &page.romaji, &page.native]
        .into_iter()
        .flatten()
        .filter(|t| **t != page.title && !t.is_empty())
        .fold(Vec::new(), |mut all: Vec<String>, t| {
            if !all.contains(t) {
                all.push(t.clone());
            }
            all
        });
    let status = page.status.as_deref().and_then(airing);
    let year = page.year.and_then(|y| u32::try_from(y).ok());
    let facts = Facts {
        movie: film,
        film,
        format: page.format.as_deref(),
        season: None,
        year,
        studio: page.studios.first().map(String::as_str),
        minutes: page.duration,
        total: page.episodes,
        estimate: false,
        status,
    }
    .words();
    let scores = page
        .average_score
        .map(|a| {
            vec![tr(
                "series-average-score",
                &[("score", score(f64::from(a) / 10.0).into())],
            )]
        })
        .unwrap_or_default();
    let related = page
        .relations
        .iter()
        .map(|r| {
            let line: Vec<String> = [
                Some(relation_label(Some(&r.relation))).filter(|s| !s.is_empty()),
                r.format.as_deref().map(|f| format_label(Some(f))),
            ]
            .into_iter()
            .flatten()
            .collect();
            Pick {
                anilist: r.anilist_id,
                title: r.title.clone(),
                poster: r.poster.clone(),
                owned: r.owned,
                line: line.join(", "),
                status: None,
            }
        })
        .collect();
    let recs = page
        .recommendations
        .iter()
        .map(|r| Pick {
            anilist: r.anilist_id,
            title: r.title.clone(),
            poster: r.poster.clone(),
            owned: r.owned,
            line: String::new(),
            status: r.list_status,
        })
        .collect();
    let tags = super::show::tag_chips(&page.tags);
    let because = page
        .because
        .iter()
        .map(|b| Pick {
            anilist: b.anilist_id,
            title: b.title.clone(),
            poster: b.poster.clone(),
            owned: b.owned,
            line: b
                .score
                .filter(|s| *s > 0.0)
                .map(|s| tr("show-you-gave-it", &[("score", score(s).into())]))
                .unwrap_or_default(),
            status: None,
        })
        .collect();
    let forecast = page
        .forecast
        .map(|f| tr("show-forecast", &[("percent", f.to_string().into())]));
    let hidden = (page.hidden_loved > 0)
        .then(|| tr("show-hidden-loved", &[("count", page.hidden_loved.into())]));
    Listing {
        anilist: page.anilist_id,
        query: page.romaji.clone().unwrap_or_else(|| page.title.clone()),
        title: page.title,
        also,
        poster: page.poster,
        backdrop: page.backdrop.or(page.banner),
        logo: page.logo.filter(|_| logos),
        film,
        facts: if page.known { facts } else { Vec::new() },
        scores,
        genres: page.genres,
        tags,
        synopsis: page.synopsis.unwrap_or_default(),
        status: page.list_status,
        score: page.score.filter(|s| *s > 0.0),
        related,
        recs,
        forecast,
        because,
        hidden,
        owned: page.owned,
        reading: !page.known,
        site: page.site_url,
        trailer: page.trailer,
    }
}

/// AniList's airing word as the core's own.
fn airing(word: &str) -> Option<AiringStatus> {
    Some(match word {
        "RELEASING" => AiringStatus::Releasing,
        "FINISHED" => AiringStatus::Finished,
        "NOT_YET_RELEASED" => AiringStatus::NotYetReleased,
        "CANCELLED" => AiringStatus::Cancelled,
        "HIATUS" => AiringStatus::Hiatus,
        _ => return None,
    })
}
