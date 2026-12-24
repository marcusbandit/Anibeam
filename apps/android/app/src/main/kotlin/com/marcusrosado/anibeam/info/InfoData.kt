package com.marcusrosado.anibeam.info

import androidx.compose.runtime.Immutable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The core's `MetadataFilter`, with its word. */
@Serializable
enum class Filter(val word: String) {
    All("metadata-filter-all"),
    Series("metadata-filter-series"),
    Movies("metadata-filter-films"),
    MissingFiles("metadata-filter-missing"),
}

/** How Complete is ordered (`views::info::Order`), with its word. */
@Serializable
enum class Order(val word: String) {
    Added("metadata-sort-added"),
    Season("metadata-sort-season"),
    Title("metadata-sort-a-to-z"),
}

@Serializable
data class InfoAsk(val filter: Filter = Filter.All, val query: String = "", val complete: Order = Order.Added)

/** What `views::info` answers. */
@Immutable
@Serializable
data class Info(
    val counts: Counts = Counts(),
    val figures: Figures = Figures(),
    val sections: List<Section> = emptyList(),
    val folders: Boolean = false,
) {
    @Immutable
    @Serializable
    data class Counts(val all: Long = 0, val series: Long = 0, val movies: Long = 0, val missing: Long = 0) {
        fun of(f: Filter) = when (f) {
            Filter.All -> all
            Filter.Series -> series
            Filter.Movies -> movies
            Filter.MissingFiles -> missing
        }
    }

    @Immutable
    @Serializable
    data class Figures(
        val unmatched: Long = 0,
        val incomplete: Long = 0,
        val empty: Long = 0,
        val airing: Long = 0,
        val complete: Long = 0,
        val missing: Long = 0,
        val have: Long = 0,
        val expected: Long = 0,
    ) {
        fun of(k: Key) = when (k) {
            Key.Unmatched -> unmatched
            Key.Incomplete -> incomplete
            Key.Empty -> empty
            Key.Airing -> airing
            Key.Complete -> complete
            Key.Missing -> missing
        }
    }

    @Immutable
    @Serializable
    data class Section(val key: Key, val rows: List<Row>)

    @Immutable
    @Serializable
    data class Row(
        val id: Long,
        val title: String,
        val poster: String? = null,
        val film: Boolean = false,
        val have: Long = 0,
        val of: Long = 0,
        val extra: Long = 0,
        val next: Long? = null,
        val season: String? = null,
        val year: Int? = null,
    )
}

/** A section, in the order a person works them, with its title. */
@Serializable
enum class Key(val word: String) {
    @SerialName("unmatched") Unmatched("metadata-section-unmatched"),
    @SerialName("incomplete") Incomplete("metadata-section-incomplete"),
    @SerialName("empty") Empty("metadata-section-empty"),
    @SerialName("airing") Airing("metadata-section-airing"),
    @SerialName("complete") Complete("metadata-section-complete"),
    @SerialName("missing") Missing("metadata-section-missing"),
}
