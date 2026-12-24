package com.marcusrosado.anibeam.library

import androidx.compose.runtime.Immutable
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The core's `Tab`, by its own names, with its word and what `library-none-here` calls it. */
enum class LibraryTab(val word: String, val holds: String, val always: Boolean = true) {
    All("library-tab-all", "shows"),
    Series("library-tab-series", "series"),
    Movies("library-tab-movies", "films"),
    Watched("library-tab-watched", "watched", always = false),
    Hidden("library-tab-hidden", "hidden", always = false),
}

enum class Direction { Asc, Desc }

/** The core's `Sort`: its name, the words for it and its two ways, and the way it starts. */
enum class Sort(val word: String, private val up: String, private val down: String, val first: Direction) {
    LastViewed("library-sort-last-viewed", "library-dir-oldest", "library-dir-newest", Direction.Desc),
    Downloaded("library-sort-downloaded", "library-dir-oldest", "library-dir-newest", Direction.Desc),
    Alpha("library-sort-title", "library-dir-a-to-z", "library-dir-z-to-a", Direction.Asc),
    Progress("library-sort-progress", "library-dir-least-watched", "library-dir-most-watched", Direction.Desc),
    CommunityScore("library-sort-average-score", "library-dir-lowest", "library-dir-highest", Direction.Desc),
    MyScore("library-sort-my-score", "library-dir-lowest", "library-dir-highest", Direction.Desc);

    fun way(d: Direction) = if (d == Direction.Asc) up else down
}

/** The core's `Arrange`: how the grid is cut into sections. */
@Serializable
enum class Arrange(val word: String) {
    @SerialName("None") Flat("library-group-none"),
    Season("library-group-season"),
    Type("library-group-type"),
    Genre("library-group-genre"),
    WatchState("library-group-watch-state"),
    // What an old install kept; read as Season
    Related("library-group-season"),
}

/**
 * What the Library page asks for (`rust/src/views/library.rs`). A choice left null is the one
 * the core keeps; one made is kept from then on.
 */
@OptIn(ExperimentalSerializationApi::class)
@Immutable
@Serializable
data class LibraryAsk(
    val tab: LibraryTab? = null,
    @EncodeDefault val query: String = "",
    val sort: Sort? = null,
    val direction: Direction? = null,
    val arrange: Arrange? = null,
    val group: Boolean? = null,
    val watched: Boolean? = null,
    @EncodeDefault val genre: String = "",
)

@Immutable
@Serializable
data class Library(
    val tab: LibraryTab = LibraryTab.All,
    val sort: Sort = Sort.Alpha,
    val direction: Direction = Direction.Asc,
    val arrange: Arrange = Arrange.Flat,
    val group: Boolean = true,
    val watched: Boolean = false,
    val counts: Counts = Counts(),
    val genres: List<String> = emptyList(),
    val genre: String = "",
    val tracked: Boolean = false,
    val sections: List<Section> = emptyList(),
    val stacks: List<Stack> = emptyList(),
    val marks: List<Mark> = emptyList(),
    val cards: Columns = Columns(),
) {
    @Immutable
    @Serializable
    data class Counts(
        val all: Long = 0,
        val series: Long = 0,
        val movies: Long = 0,
        val watched: Long = 0,
        val hidden: Long = 0,
    ) {
        fun of(tab: LibraryTab) = when (tab) {
            LibraryTab.All -> all
            LibraryTab.Series -> series
            LibraryTab.Movies -> movies
            LibraryTab.Watched -> watched
            LibraryTab.Hidden -> hidden
        }

        /** Nothing anywhere, hidden or watched included. */
        val none get() = all == 0L && watched == 0L && hidden == 0L
    }

    /** A section: an item at or over 0 is a card's place in [cards], `-1 - n` is stack n. */
    @Immutable
    @Serializable
    class Section(
        @SerialName("box") val key: String = "",
        val airing: Boolean = false,
        val count: Int = 0,
        val fact: Fact? = null,
        val items: IntArray = IntArray(0),
    )

    @Immutable
    @Serializable
    class Fact(val k: String, val at: Long = 0, val n: Long = 0)

    @Immutable
    @Serializable
    class Stack(val id: String, val title: String, val members: IntArray)

    @Immutable
    @Serializable
    class Mark(val at: Int, val text: String? = null, val time: Long? = null)

    val empty get() = sections.isEmpty()

    /** Every card's id, in the order the page shows them. */
    fun shownIds(): List<Long> = sections.flatMap { s ->
        s.items.flatMap { i -> if (i >= 0) listOf(cards.id[i]) else stacks[-1 - i].members.map { cards.id[it] } }
    }
}

/** Every card the page shows, one array a field (`views::library::Columns`). */
@Immutable
@Serializable
class Columns(
    val dir: String = "",
    val id: LongArray = LongArray(0),
    val title: List<String> = emptyList(),
    val poster: List<String> = emptyList(),
    val cubes: List<String> = emptyList(),
    val flags: IntArray = IntArray(0),
    val watched: IntArray = IntArray(0),
    val total: IntArray = IntArray(0),
    val have: IntArray = IntArray(0),
    val score: IntArray = IntArray(0),
    val list: IntArray = IntArray(0),
    val next: IntArray = IntArray(0),
    @SerialName("next_at") val nextAt: LongArray = LongArray(0),
    val hosts: IntArray = IntArray(0),
    val on: IntArray = IntArray(0),
    val devices: List<String> = emptyList(),
    /** What each place tag says (`views::library::place`): only where it differs from the usual. */
    val place: IntArray = IntArray(0),
) {
    val size get() = id.size

    fun poster(i: Int): String? = poster[i].takeIf { it.isNotEmpty() }?.let { if (it.startsWith("/")) it else dir + it }

    fun has(i: Int, bit: Int) = flags[i] and bit != 0

    /** What a tile draws of card [i]. */
    fun face(i: Int) = Face(
        id = id[i],
        title = title[i],
        poster = poster(i),
        cubes = cubes[i],
        film = has(i, FILM),
        watched = watched[i].takeIf { it >= 0 },
        total = total[i].takeIf { it >= 0 },
        estimate = has(i, ESTIMATE),
        have = have[i],
        score = score[i].takeIf { it >= 0 }?.let { it / 10.0 },
        list = LISTS.getOrNull(list[i]),
        next = next[i].takeIf { it > 0 },
        nextAt = nextAt[i],
        guess = has(i, GUESS),
        new = has(i, NEW),
        downloading = has(i, DOWNLOADING),
        hidden = has(i, HIDDEN),
        matched = has(i, MATCHED),
        here = has(i, HERE),
        hosts = hosts.getOrElse(i) { 0 },
        device = on.getOrElse(i) { -1 }.let(devices::getOrNull),
        place = place.getOrElse(i) { 0 },
    )

    companion object {
        const val FILM = 1
        const val HERE = 1 shl 1
        const val NEW = 1 shl 2
        const val DOWNLOADING = 1 shl 3
        const val HIDDEN = 1 shl 4
        const val MISSING = 1 shl 5
        const val MATCHED = 1 shl 6
        const val GUESS = 1 shl 7
        const val MINE = 1 shl 8
        const val ESTIMATE = 1 shl 9

        /** The core's `ListStatus` by its number in the columns. */
        val LISTS = listOf(null, "Watching", "Planning", "Completed", "Paused", "Dropped", "Repeating")
    }
}
