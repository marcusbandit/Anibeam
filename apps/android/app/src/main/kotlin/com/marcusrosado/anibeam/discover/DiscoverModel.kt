package com.marcusrosado.anibeam.discover

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.library.Toast
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

/** Discover's places: the desktop's Airing now, Recommended, and the tracker lists. */
enum class Section(val word: String) { Airing("nav-airing"), Recommended("nav-recommended"), Lists("onb-lists-title") }

/** A read and the ask it answers, so a page never lays one season's shows under another's name. */
data class Shown<A, R>(val ask: A, val read: R)

/** The core's events that bring a new read of each page. */
private val AIRING = setOf("AiringNowRefreshed", "WatchingRefreshed", "TrackerConnected", "JobFailed") // i18n: none
private val RANKED = setOf("RecommendedRefreshed", "WatchingRefreshed", "TrackerConnected", "JobFailed") // i18n: none
private val LISTED = setOf("WatchingRefreshed", "TrackerConnected", "TrackersChanged", "JobFailed") // i18n: none

class DiscoverModel(private val core: Core) : ViewModel() {
    var section by mutableStateOf(Section.Airing)
    var airing by mutableStateOf(AiringAsk())
        private set
    var query by mutableStateOf("")

    // Each page reads again on its own count, so a refresh of one leaves the others be
    private var airingAttempt by mutableIntStateOf(0)
    private var rankedAttempt by mutableIntStateOf(0)
    private var listsAttempt by mutableIntStateOf(0)
    private var searchAttempt by mutableIntStateOf(0)

    private val said = MutableSharedFlow<Toast>(extraBufferCapacity = 4)
    val toasts = said.asSharedFlow()

    /** Reads the page showing again. */
    fun retry() {
        when (section) {
            Section.Airing -> airingAttempt++
            Section.Recommended -> rankedAttempt++
            Section.Lists -> listsAttempt++
        }
    }

    fun retrySearch() {
        searchAttempt++
    }

    fun season(pick: JsonElement) {
        if (pick == airing.season) return
        airing = airing.copy(season = pick)
        refresh(force = false)
    }

    fun filter(f: Filter) {
        // A filter to the very shows a hide leaves out takes that hide off
        airing = airing.copy(
            filter = f,
            hideListed = airing.hideListed && f != Filter.Lists,
            hideOwned = airing.hideOwned && f != Filter.Library,
        )
    }

    fun hideListed(on: Boolean) {
        airing = airing.copy(hideListed = on)
    }

    fun hideOwned(on: Boolean) {
        airing = airing.copy(hideOwned = on)
    }

    fun showEverything() {
        airing = airing.copy(filter = Filter.All, hideListed = false, hideOwned = false)
    }

    fun sort(order: Order, rising: Boolean? = null) {
        airing = airing.copy(sort = order, rising = rising)
    }

    /** Switches Recommended's scope, kept where Home's row reads it; the reads after only read. */
    fun scope(s: Scope) {
        viewModelScope.launch {
            ask { core.view<RecommendedAsk, Recommended>("discover-recommended", RecommendedAsk(s)) }
            rankedAttempt++
        }
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    val airingPage: StateFlow<Load<Shown<AiringAsk, Airing>>> = snapshotFlow { airingAttempt to airing }
        .flatMapLatest { (_, ask) ->
            changes(AIRING).transform { emit(read { Shown(ask, core.view<AiringAsk, Airing>("discover-airing", ask)) }) }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    @OptIn(ExperimentalCoroutinesApi::class)
    val recommendedPage: StateFlow<Load<Recommended>> = snapshotFlow { rankedAttempt }
        .flatMapLatest {
            changes(RANKED).transform { emit(read { core.view<RecommendedAsk, Recommended>("discover-recommended", RecommendedAsk()) }) }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    @OptIn(ExperimentalCoroutinesApi::class)
    val listsPage: StateFlow<Load<Lists>> = snapshotFlow { listsAttempt }
        .flatMapLatest {
            // The lists are AniList's: a library change moves nothing on them, as on the desktop
            changes(LISTED, series = false).transform { emit(read { core.view<ListsAsk, Lists>("discover-lists", ListsAsk()) }) }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    /**
     * AniList's hits once the typing stops, read once a query; nothing for an empty field. The
     * last hits stay up while the next are read.
     */
    @OptIn(ExperimentalCoroutinesApi::class, FlowPreview::class)
    val found: StateFlow<Load<Shown<String, Found>>?> = snapshotFlow { searchAttempt to query.trim() }
        .debounce { (_, q) -> if (q.isEmpty()) 0 else 400 }
        .flatMapLatest { (_, q) ->
            if (q.isEmpty()) flowOf(null)
            else flow<Load<Shown<String, Found>>?> { emit(read { Shown(q, core.view<SearchAsk, Found>("discover-search", SearchAsk(q))) }) }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    private suspend fun <T> read(work: suspend () -> T): Load<T> = try {
        Load.Ready(work())
    } catch (e: CoreException) {
        Load.Failed(e.message)
    }

    /** Now, then after each burst of changes that can move a page: a series, or one of [wakes]. */
    @OptIn(FlowPreview::class)
    private fun changes(wakes: Set<String>, series: Boolean = true): Flow<Unit> = core.says
        .filter { (series && it is Said.Series) || (it is Said.Event && it.kind in wakes) }
        .debounce(250)
        .map { }
        .onStart { emit(Unit) }
        .conflate()

    /** Asks AniList for the season again; the core reads only a stale one unless [force]. */
    fun refresh(force: Boolean) {
        viewModelScope.launch {
            ask {
                core.call<Unit>("RefreshAiringNow") {
                    put("season", airing.season)
                    put("force", JsonPrimitive(force))
                }
            }
            // Read again now the job is under way, so the page says it is reading
            airingAttempt++
        }
    }

    /** Ranks again when the last fit is twelve hours old, or at once with [force]. */
    fun rank(force: Boolean) {
        viewModelScope.launch {
            ask { core.call<Unit>("RefreshRecommended") { put("force", JsonPrimitive(force)) } }
            rankedAttempt++
        }
    }

    /** Reads the AniList lists again when the last read is five minutes old, or at once with [force]. */
    fun watch(force: Boolean) {
        viewModelScope.launch {
            ask { core.call<Unit>("RefreshWatching") { put("force", JsonPrimitive(force)) } }
            listsAttempt++
        }
    }

    /**
     * Plays the series' next up, as the desktop does; a show with nothing to play opens instead.
     * [start] first moves a show on Planning to Watching, and plays only once it has moved.
     */
    fun play(e: Entry, start: Boolean, go: (Route) -> Unit) {
        viewModelScope.launch {
            if (start) {
                var moved = false
                ask {
                    core.call<Unit>("SetListStatus") {
                        put("series", JsonPrimitive(e.series))
                        put("status", JsonPrimitive("Watching")) // i18n: none
                    }
                    moved = true
                }
                if (!moved) return@launch
            }
            val file = try {
                core.view<NextAsk, NextFile>("discover-next", NextAsk(e.series)).file
            } catch (_: CoreException) {
                null
            }
            go(if (file != null) Route.Player(file) else Route.Show(e.series))
        }
    }

    fun plan(show: Tile) {
        viewModelScope.launch {
            ask {
                core.call<Unit>("PlanToWatch") { put("anilist_id", JsonPrimitive(show.anilist)) }
                said.tryEmit(Toast(tr("find-going-planning", "title" to show.title)))
            }
        }
    }

    fun notInterested(show: Tile, on: Boolean = true) {
        viewModelScope.launch {
            ask {
                core.call<Unit>("SetNotInterested") {
                    put("anilist_id", JsonPrimitive(show.anilist))
                    put("not_interested", JsonPrimitive(on))
                }
                // The read waits for no event: the mark is the core's own
                airingAttempt++
                rankedAttempt++
                if (on) said.tryEmit(Toast(tr("airing-dismissed-one", "title" to show.title)) { notInterested(show, false) })
            }
        }
    }

    private suspend fun ask(work: suspend () -> Unit) {
        try {
            work()
        } catch (e: CoreException) {
            said.tryEmit(Toast(e.message))
        }
    }

    init {
        refresh(force = false)
        rank(force = false)
        watch(force = false)
    }
}
