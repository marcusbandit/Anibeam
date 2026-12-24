package com.marcusrosado.anibeam.show

import androidx.compose.runtime.Immutable
import com.marcusrosado.anibeam.core.Card
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What the Show page asks for (`rust/src/views/show.rs`). */
@Serializable
data class ShowAsk(val series: Long)

@Serializable
data class RowsAsk(val series: Long, val from: Int, val count: Int)

@Serializable
data class ListingAsk(val anilist: Long)

/** A series of the library, as the Show page draws it: the head, and the first window of rows. */
@Immutable
@Serializable
data class Show(
    val id: Long,
    val title: String,
    val also: List<String> = emptyList(),
    val poster: String? = null,
    val backdrop: String? = null,
    val logo: String? = null,
    /** It has a logo, shown or not. */
    val logos: Boolean = false,
    /** Where progress stands for a mark to move from, when every mark counts in one season. */
    val before: Int? = null,
    val film: Boolean = false,
    val facts: List<String> = emptyList(),
    val scores: List<String> = emptyList(),
    val genres: List<String> = emptyList(),
    val tags: List<TagChip> = emptyList(),
    val synopsis: String = "",
    val next: Card.Next? = null,
    val track: Track,
    val play: Play? = null,
    val cubes: String = "",
    val jumps: List<Jump> = emptyList(),
    val count: Int = 0,
    val rows: List<Row> = emptyList(),
    val rev: Long = 0,
    val at: Int? = null,
    val people: List<Person> = emptyList(),
    val recs: List<Pick> = emptyList(),
    val family: Boolean = false,
    val fix: Fix? = null,
    val matched: Boolean = false,
    /** What this build matches on, in the match sheet's order: `Anilist`, `Tvmaze`, `Tmdb`. */
    val providers: List<String> = emptyList(),
    /** The provider of the match there is. */
    val provider: String? = null,
    @kotlinx.serialization.SerialName("matched_on") val matchedOn: String = "",
    val hidden: Boolean = false,
    val missing: Boolean = false,
    val far: Boolean = false,
    val files: List<Long> = emptyList(),
    val anilist: Long? = null,
    val site: String? = null,
    @kotlinx.serialization.SerialName("count_line") val countLine: String? = null,
    val query: String = "",
)

@Immutable
@Serializable
data class Track(
    val status: Status? = null,
    val score: Double? = null,
    val progress: String = "",
    val watched: Int? = null,
    val total: Int? = null,
    val rewatching: Boolean = false,
    val notes: String = "",
    val home: String = "",
    val sites: String = "",
)

/** The core's `ListStatus`, by its own names, with its word on the show page. */
enum class Status(val word: String) {
    Watching("show-status-watching"),
    Repeating("show-status-repeating"),
    Planning("show-status-planning"),
    Completed("show-status-completed"),
    Paused("show-status-paused"),
    Dropped("show-status-dropped"),
}

@Immutable
@Serializable
data class Play(
    val file: Long = 0,
    val series: Long? = null,
    val label: String,
    val at: Float = 0f,
    val waits: Boolean = false,
)

@Immutable
@Serializable
data class Jump(val label: String, val row: Int)

/** One line of the episode list. [k] is `e` an episode with a file, `a` aired with none, `u` to come, `x` an extra, `h` a head. */
@Immutable
@Serializable
data class Row(
    val k: String,
    val file: Long = 0,
    val n: String = "",
    val mark: List<Int>? = null,
    val title: String = "",
    val at: Long = 0,
    val guess: Boolean = false,
    val cube: String? = null,
    val seen: Boolean = false,
    val resume: Float = 0f,
    val still: String? = null,
    val next: Boolean = false,
    val note: String = "",
    val warn: Boolean = false,
    val on: String = "",
    val far: Boolean = false,
    val versions: List<Version> = emptyList(),
    val about: String? = null,
) {
    val head get() = k == "h"
    val playable get() = file > 0
}

@Immutable
@Serializable
data class Version(val file: Long, val label: String)

@Immutable
@Serializable
data class Rows(val rev: Long, val rows: List<Row>)

@Immutable
@Serializable
data class Person(val name: String, val role: String, val anilist: Long? = null, val image: String? = null, val actor: String? = null)

/** A show beside this one, related or recommended. */
@Immutable
@Serializable
data class Pick(
    val anilist: Long,
    val title: String,
    val poster: String? = null,
    val owned: Long? = null,
    val line: String = "",
    val status: Status? = null,
)

@Immutable
@Serializable
data class Family(
    /** The main line in watch order, the page's own among them. */
    val seasons: List<Pick> = emptyList(),
    /** Where the page's own season sits in [seasons]. */
    val here: Int? = null,
    /** The rest, grouped by the season each hangs off. */
    val picks: List<Pick> = emptyList(),
    val filling: Boolean = false,
)

/** A misreading of the files, each file's reading now and after, and the fixes handed back as they came. */
@Immutable
@Serializable
data class Fix(val text: String)

/** A tag by rank, "Found family, 92%"; a [covered] one is a spoiler, shown when asked. */
@Immutable
@Serializable
data class TagChip(val text: String, val covered: Boolean = false)

@Serializable
data class FilesAsk(val series: Long)

/** Every file of the series for the quick fix editor (`show-files`), and the suggestion as values. */
@Immutable
@Serializable
data class Files(val rows: List<FileRow> = emptyList(), val suggested: List<Edit> = emptyList())

/** One file: its name, how it reads now, the controls' first values and whether it was fixed by hand. */
@Immutable
@Serializable
data class FileRow(
    val file: Long,
    val name: String,
    val reads: String,
    val kind: Int = 0,
    val number: String = "",
    val season: Int? = null,
    val fixed: Boolean = false,
) {
    val now get() = Edit(file, kind, number, season)
}

/** A row's controls: `kind` 0 an episode, 1 opening, 2 ending, 3 preview, 4 special, 5 other. */
@Immutable
@Serializable
data class Edit(val file: Long, val kind: Int = 0, val number: String = "", val season: Int? = null)

@Serializable
data class DatesAsk(val series: Long, val act: String, val ep: Int? = null, val text: String? = null)

/** The episodes and dates sheet as the draft in Rust stands (`show-dates`). */
@Immutable
@Serializable
data class Dates(
    val line: String = "",
    val tiles: List<Tile> = emptyList(),
    val picked: Int = 0,
    @SerialName("picked_word") val pickedWord: String = "",
    @SerialName("typed_ok") val typedOk: Boolean = false,
    val weekly: Boolean = false,
    val run: Boolean = false,
    @SerialName("is_last") val isLast: Boolean = false,
    @SerialName("can_clear") val canClear: Boolean = false,
    val summary: String = "",
    val dirty: Boolean = false,
    val more: Boolean = false,
    val saved: String? = null,
    val error: String? = null,
)

/** One episode's tile: `kind` 0 none, 1 a day, 2 a month, 3 a year, 4 no date yet. */
@Immutable
@Serializable
data class Tile(
    val ep: Int,
    val date: String = "",
    val kind: Int = 0,
    val picked: Boolean = false,
    val out: Boolean = false,
    val end: Boolean = false,
    val past: Boolean = false,
    val record: Boolean = false,
)

/** A show the library does not hold (`rust/src/views/listing.rs`). */
@Immutable
@Serializable
data class Listing(
    val anilist: Long,
    val title: String,
    val also: List<String> = emptyList(),
    val poster: String? = null,
    val backdrop: String? = null,
    val logo: String? = null,
    val film: Boolean = false,
    val facts: List<String> = emptyList(),
    val scores: List<String> = emptyList(),
    val genres: List<String> = emptyList(),
    val tags: List<TagChip> = emptyList(),
    val synopsis: String = "",
    val status: Status? = null,
    val score: Double? = null,
    val related: List<Pick> = emptyList(),
    val recs: List<Pick> = emptyList(),
    /** "84% for you", when the recommender ranked it. */
    val forecast: String? = null,
    /** The user's own shows it is most like, each with the score they gave it. */
    val because: List<Pick> = emptyList(),
    /** The hidden tags the user tends to like it carries, as a sentence. */
    val hidden: String? = null,
    val owned: Long? = null,
    val reading: Boolean = false,
    val site: String? = null,
    val trailer: String? = null,
    val query: String = "",
)

/** A hit of a match search (`SearchResult`). */
@Immutable
@Serializable
data class Hit(
    val provider: String,
    val id: Long,
    val title: String,
    @kotlinx.serialization.SerialName("alt_title") val alt: String? = null,
    val format: String? = null,
    val year: Int? = null,
    val episodes: Int? = null,
)
