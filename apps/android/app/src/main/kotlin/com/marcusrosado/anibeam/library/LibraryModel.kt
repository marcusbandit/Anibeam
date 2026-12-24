package com.marcusrosado.anibeam.library

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Card
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.loads
import com.marcusrosado.anibeam.core.view
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.stateIn
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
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

/** What the Library page asks for (`rust/src/views/library.rs`). */
@OptIn(ExperimentalSerializationApi::class)
@Immutable
@Serializable
data class LibraryAsk(
    @EncodeDefault val tab: LibraryTab = LibraryTab.All,
    @EncodeDefault val query: String = "",
    @EncodeDefault val sort: Sort = Sort.LastViewed,
    @EncodeDefault val direction: Direction = Direction.Desc,
)

@Immutable
@Serializable
data class Library(val series: List<Card>, val counts: Counts) {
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
    }
}

class LibraryModel(core: Core) : ViewModel() {
    var ask by mutableStateOf(LibraryAsk())

    @OptIn(ExperimentalCoroutinesApi::class)
    val page: StateFlow<Load<Library>> = snapshotFlow { ask }
        .flatMapLatest { ask -> core.loads { core.view<_, Library>("library", ask) } }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)
}
