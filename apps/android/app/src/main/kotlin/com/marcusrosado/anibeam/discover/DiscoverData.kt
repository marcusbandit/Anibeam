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
