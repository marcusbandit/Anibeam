package com.marcusrosado.anibeam.home

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Card
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.disk
import com.marcusrosado.anibeam.core.json
import com.marcusrosado.anibeam.core.onCpu
import com.marcusrosado.anibeam.core.read
import com.marcusrosado.anibeam.core.Answer
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put
import java.io.File
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.cancellation.CancellationException

/** Home in one read (`rust/src/views/home.rs`). Rows name their series by id in [cards]. */
@Immutable
@Serializable
class Home(
    val cards: List<Card> = emptyList(),
    val go: List<Go> = emptyList(),
    val aired: List<Drop> = emptyList(),
    val soon: List<Drop> = emptyList(),
    val added: List<Long> = emptyList(),
    val recommended: List<Rec> = emptyList(),
    /** Recommended was read: its row stays, scope and all, when the scope has nothing. */
    val recs: Boolean = false,
    val scope: String = "All",
    val fresh: List<Long> = emptyList(),
    val hold: List<Long> = emptyList(),
    val feed: Feed? = null,
    val computers: Computers = Computers(),
    val empty: Boolean = false,
) {
    private val byId by lazy { cards.associateBy { it.id } }

    fun card(id: Long): Card? = byId[id]

    @Immutable
    @Serializable
    class Go(
        val id: Long,
        val file: Long,
        val number: Double,
        val season: Int? = null,
        val title: String? = null,
        val at: Float? = null,
        val left: Int? = null,
        val art: String? = null,
        val still: String? = null,
        /** The show's clear logo, in place of its title. */
        val logo: String? = null,
        val synopsis: String? = null,
        val from: String? = null,
    )

    @Immutable
    @Serializable
    class Drop(
        val id: Long,
        val episode: Int,
        val through: Int? = null,
        val season: Int? = null,
        val at: Long,
        val guess: Boolean = false,
        val state: String = "future",
        @SerialName("to_watch") val toWatch: Int? = null,
    )

    @Immutable
    @Serializable
    class Rec(val anilist: Long, val title: String, val poster: String? = null, val owned: Long? = null, val forecast: Int = 0)

    /** The desktop's Feed, as the core sorts it: `Recent` or `Upcoming`, cut in two. */
    @Immutable
    @Serializable
    class Feed(val sort: String = "Recent", val shelves: List<Shelf> = emptyList())

    /** One part of the feed, under its title's message id. */
    @Immutable
    @Serializable
    class Shelf(val part: String, val items: List<FeedItem> = emptyList())

    /** Why a show is where it is: `aired`, `downloaded`, `scheduled` or `none`. */
    @Immutable
    @Serializable
    class FeedItem(val id: Long, val kind: String = "none", val episode: Int? = null, val season: Int? = null, val at: Long = 0)

    @Immutable
    @Serializable
    class Computers(val any: Boolean = false, val away: List<String> = emptyList())
}

@OptIn(ExperimentalSerializationApi::class)
@Serializable
private class HomeAsk(val scope: String? = null, val feed: String? = null)

/** What the core says that changes Home besides a series: a new fit of the recommender, a read of the computers. */
private val WAKES = setOf("RecommendedRefreshed", "HostsRead")

/** One for the whole app: Home draws it, and the side menu and the bar go on from it. */
val LocalHome = staticCompositionLocalOf<HomeModel> { error("no home") } // i18n: none

/**
 * Home, kept on disk as last read: a cold start draws it at once, before the core is open,
 * and the core's answer takes its place.
 */
class HomeModel(private val core: Core, private val kept: File?) : ViewModel() {
    /** The Recommended row's scope, once picked here. */
    var scope by mutableStateOf<String?>(null)
        private set

    /** The feed's sort, once picked here. */
    var feed by mutableStateOf<String?>(null)
        private set

    var refreshing by mutableStateOf(false)
        private set

    private val pulls = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    private var last: Home? = null

    /** Pulls asked for; only a read that starts after the latest one ends its spinner. */
    private val pulled = AtomicInteger()

    val page: StateFlow<Load<Home>> = flow {
        kept?.let { file ->
            withContext(disk) { runCatching { file.readBytes() }.getOrNull() }
                ?.let { bytes -> onCpu { runCatching { Answer(bytes).read<Home>() }.getOrNull() } }
                ?.let {
                    last = it
                    emit(Load.Ready(it))
                }
        }
        val wakes = merge(
            core.says.filter { it is Said.Series || (it is Said.Event && it.kind in WAKES) }.map { },
            pulls,
            snapshotFlow { scope to feed }.drop(1).map { },
        ).onStart { emit(Unit) }.conflate()
        emitAll(wakes.map { read() })
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    init {
        viewModelScope.launch {
            // The other computers' libraries are read again on the way in, and the
            // recommender refits when its last fit is old; both say so when done
            runCatching { core.call<Unit>("LookAtHosts") }
            runCatching { core.call<Unit>("RefreshRecommended") { put("force", false) } }
        }
    }

    private suspend fun read(): Load<Home> {
        val pull = pulled.get()
        return try {
            fetch()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            // A read that fails, or one this build cannot decode, keeps what the page shows
            last?.let { Load.Ready(it) } ?: Load.Failed((e as? CoreException)?.message ?: e.toString())
        } finally {
            if (pull == pulled.get()) refreshing = false
        }
    }

    private suspend fun fetch(): Load<Home> {
        val body = json.encodeToString(HomeAsk(scope, feed)).encodeToByteArray()
        val answer = core.ask("home", body)
        val home = onCpu { answer.read<Home>() }
        kept?.let { file ->
            withContext(disk) {
                runCatching {
                    val next = File(file.path + ".new")
                    next.outputStream().use { it.write(answer.bytes, answer.from, answer.bytes.size - answer.from) }
                    next.renameTo(file)
                }
            }
        }
        last = home
        return Load.Ready(home)
    }

    /** Pull to refresh: the saved computers are read again at once, and Home with them. */
    fun refresh() {
        refreshing = true
        pulled.incrementAndGet()
        viewModelScope.launch {
            // Every saved computer now, however recent its last read; Home reads again
            // when that read says it is done, and once here for the rest
            runCatching { core.ask("hosts.try", ByteArray(0)) }
            pulls.emit(Unit)
        }
    }

    fun pickScope(s: String) {
        scope = s
    }

    fun pickFeed(sort: String) {
        feed = sort
    }
}
