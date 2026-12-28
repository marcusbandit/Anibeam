package com.marcusrosado.anibeam.discover

import androidx.compose.runtime.Immutable
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

/** The reads behind Discover (`rust/src/views/discover.rs`). */

/** Airing now and the next season, as the core names them; a named season is an object. */
val NOW: JsonElement = JsonPrimitive("Now") // i18n: none
val NEXT: JsonElement = JsonPrimitive("Next") // i18n: none

@Immutable
@Serializable
data class Tile(
    val anilist: Long,
    /** The library series that holds it, or 0. */
    val series: Long = 0,
    val title: String,
    val poster: String? = null,
    val score: Int? = null,
    val next: Next? = null,
    val episodes: Int? = null,
    val format: String? = null,
    val year: Int? = null,
    val listed: Boolean = false,
    val forecast: Int? = null,
    val url: String? = null,
)

@Immutable
@Serializable
data class Next(val episode: Int, val at: Long)

@Serializable
enum class Filter(val word: String) {
    @SerialName("all") All("airing-filter-all"),
    @SerialName("lists") Lists("airing-filter-lists"),
    @SerialName("library") Library("airing-filter-library"),
}

/** The desktop's sorts, their words, and the words of each way they run: rising, then falling. */
@Serializable
enum class Order(val word: String, val up: String, val down: String) {
    @SerialName("popular") Popular("airing-sort-popular", "airing-dir-most-popular", "airing-dir-least-popular"),
    @SerialName("score") Score("airing-sort-score", "airing-dir-lowest", "airing-dir-highest"),
    @SerialName("trending") Trending("airing-sort-trending", "airing-dir-least-trending", "airing-dir-most-trending"),
    @SerialName("favourites") Favourites("airing-sort-favourites", "airing-dir-fewest", "airing-dir-most"),
    @SerialName("soonest") Soonest("airing-sort-soonest", "airing-dir-soonest", "airing-dir-latest"),
    @SerialName("aired") Aired("airing-sort-aired", "airing-dir-fewest", "airing-dir-most"),
    @SerialName("episodes") Episodes("airing-sort-episodes", "airing-dir-fewest", "airing-dir-most"),
    @SerialName("start") Start("airing-sort-start", "airing-dir-oldest", "airing-dir-newest"),
    @SerialName("duration") Duration("airing-sort-duration", "airing-dir-shortest", "airing-dir-longest"),
    @SerialName("title") Title("airing-sort-title", "airing-dir-a-to-z", "airing-dir-z-to-a"),
}

@OptIn(ExperimentalSerializationApi::class)
@Immutable
@Serializable
data class AiringAsk(
    @EncodeDefault val season: JsonElement = NOW,
    val filter: Filter = Filter.All,
    @SerialName("hide_listed") val hideListed: Boolean = false,
    @SerialName("hide_owned") val hideOwned: Boolean = false,
    val sort: Order = Order.Popular,
    val rising: Boolean? = null,
)

@Immutable
@Serializable
data class Counts(val all: Int = 0, val lists: Int = 0, val library: Int = 0)

@Immutable
@Serializable
data class Airing(
    val season: JsonElement,
    val label: String,
    val earlier: JsonElement? = null,
    val later: JsonElement? = null,
    val counts: Counts = Counts(),
    val unhidden: Int = 0,
    val shows: List<Tile> = emptyList(),
    val out: List<Out> = emptyList(),
    val hidden: Int = 0,
    val sort: Order = Order.Popular,
    val rising: Boolean = true,
    /** When AniList was last read for the season, 0 for never. */
    val read: Long = 0,
    val reading: Boolean = false,
)

@Immutable
@Serializable
data class Out(
    val anilist: Long,
    val title: String,
    val poster: String? = null,
    val series: Long = 0,
    val episode: Int,
    val at: Long,
)

@Serializable
enum class Scope(val word: String) {
    All("recommended-scope-all"),
    InLibrary("recommended-scope-library"),
    OnList("recommended-scope-list"),
}

@Serializable
data class RecommendedAsk(val scope: Scope? = null)

@Immutable
@Serializable
data class Recommended(
    val scope: Scope = Scope.All,
    /** NeverFitted, Ready, NoList or NoScores. */
    val state: String = "NeverFitted", // i18n: none
    val counts: Counts = Counts(),
    val shows: List<Tile> = emptyList(),
    val ranked: Long = 0,
    val ranking: Boolean = false,
)

@Serializable
data class SearchAsk(val query: String)

@Immutable
@Serializable
data class Found(val shows: List<Tile> = emptyList())

// Your lists

@Serializable
class ListsAsk

/** The parts the desktop cuts the lists into, in its order, each under its title. */
@Serializable
enum class Part(val word: String) {
    @SerialName("airing") Airing("watching-airing"), // i18n: none
    @SerialName("waiting") Waiting("watching-episodes-waiting"), // i18n: none
    @SerialName("done") Done("watching-up-to-date"), // i18n: none
    @SerialName("away") Away("watching-not-in-library"), // i18n: none
    @SerialName("planning") Planning("status-planning"), // i18n: none
}

@Immutable
@Serializable
data class Entry(
    val anilist: Long,
    val series: Long = 0,
    val title: String,
    val poster: String? = null,
    val progress: Int = 0,
    val total: Int? = null,
    val next: Next? = null,
    val url: String? = null,
    /** The latin title Get episodes searches by, when the page shows another. */
    val search: String? = null,
)

@Immutable
@Serializable
data class Shelf(val part: Part, val shows: List<Entry> = emptyList())

@Immutable
@Serializable
data class Lists(
    val connected: Boolean = false,
    val shelves: List<Shelf> = emptyList(),
    val failed: Boolean = false,
    @SerialName("planning_failed") val planningFailed: Boolean = false,
    val read: Long = 0,
    val reading: Boolean = false,
)

@Serializable
data class NextAsk(val series: Long)

@Serializable
data class NextFile(val file: Long? = null)

// Stats

@Serializable
data class StatsAsk(
    val year: Int,
    @SerialName("utc_offset") val utcOffset: Int,
    @SerialName("month_starts") val monthStarts: List<Long>,
)

@Immutable
@Serializable
data class StatMonth(
    val month: Int,
    val episodes: Int = 0,
    val minutes: Long = 0,
)

@Immutable
@Serializable
data class StatCount(val name: String, val episodes: Int = 0, val series: Int = 0)

@Immutable
@Serializable
data class StatSeries(
    val series: Long,
    /** The library no longer holds it: there is no page to open. */
    val gone: Boolean = false,
    val title: String,
    val poster: String? = null,
    val episodes: Int = 0,
    val minutes: Long = 0,
)

@Immutable
@Serializable
data class StatScore(val score: Int, val series: Int)

@Immutable
@Serializable
data class Year(
    val year: Int,
    val years: List<Int> = emptyList(),
    val minutes: Long = 0,
    val episodes: Int = 0,
    @SerialName("series_completed") val seriesCompleted: Int = 0,
    val months: List<StatMonth> = emptyList(),
    val genres: List<StatCount> = emptyList(),
    val studios: List<StatCount> = emptyList(),
    val seasons: List<StatCount> = emptyList(),
    @SerialName("top_series") val topSeries: List<StatSeries> = emptyList(),
    val scores: List<StatScore> = emptyList(),
    @SerialName("average_score") val averageScore: Double? = null,
    /** The years to pick from, newest first. */
    val choices: List<Int> = emptyList(),
    /** The month with the most minutes, 0 for January. */
    val busiest: Int? = null,
)
