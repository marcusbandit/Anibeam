package com.marcusrosado.anibeam.library

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.loads
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.view
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Something the page says for a moment at its foot, and what Undo does, if anything. */
class Toast(val text: String, val undo: (() -> Unit)? = null)

class LibraryModel(private val core: Core) : ViewModel() {
    /** What the page asks for. Choices start as the core keeps them. */
    var ask by mutableStateOf(LibraryAsk())
        private set

    /** What the search field holds; the ask follows it a moment later. */
    var typed by mutableStateOf("")
        private set

    /** The series picked, while the page picks several. */
    var picked by mutableStateOf(emptySet<Long>())
        private set

    val picking get() = picked.isNotEmpty()

    private var tries by mutableStateOf(0)

    /** Reads again, after a read the core refused. */
    fun retry() {
        tries++
    }

    private val said = MutableSharedFlow<Toast>(extraBufferCapacity = 4)
    val toasts = said.asSharedFlow()

    @OptIn(ExperimentalCoroutinesApi::class)
    val page: StateFlow<Load<Library>> = snapshotFlow { ask to tries }
        .flatMapLatest { (ask, _) -> core.loads { core.view<_, Library>("library", ask) } }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    init {
        // The other computers' libraries are read again on the way in, never on a timer
        viewModelScope.launch { runCatching { core.call<Unit>("LookAtHosts") } }
        @OptIn(FlowPreview::class)
        viewModelScope.launch {
            snapshotFlow { typed }.drop(1).debounce(150).collect { ask = ask.copy(query = it) }
        }
    }

    fun type(text: String) {
        typed = text
        if (text.isEmpty()) ask = ask.copy(query = "")
    }

    fun tab(tab: LibraryTab) {
        picked = emptySet()
        ask = ask.copy(tab = tab)
    }

    fun sort(sort: Sort) {
        ask = ask.copy(sort = sort, direction = sort.first)
    }

    fun direction(d: Direction) {
        ask = ask.copy(direction = d)
    }

    fun arrange(a: Arrange) {
        ask = ask.copy(arrange = a)
    }

    /** Every show, unsearched and of every genre, arranged by watch state: where See all opens. */
    fun byWatchState() {
        picked = emptySet()
        typed = ""
        ask = ask.copy(tab = LibraryTab.All, query = "", genre = "", arrange = Arrange.WatchState)
    }

    fun group(on: Boolean) {
        ask = ask.copy(group = on)
    }

    fun watched(on: Boolean) {
        ask = ask.copy(watched = on)
    }

    fun genre(genre: String) {
        ask = ask.copy(genre = genre)
    }

    fun toggle(ids: Collection<Long>) {
        picked = if (ids.all(picked::contains)) picked - ids.toSet() else picked + ids
    }

    fun pickAll() {
        picked = page.value.ready?.shownIds()?.toSet().orEmpty()
    }

    fun unpick() {
        picked = emptySet()
    }

    /** Hides the picks, or shows them again on the Hidden tab, with an Undo. */
    fun hide(hide: Boolean, said: (Int) -> String) {
        val ids = picked.toList()
        act(ids, buildJsonObject { put("Hide", buildJsonObject { put("hidden", hide) }) }) {
            // Undone while picking again, the new picks stay
            Toast(said(ids.size)) { act(ids, buildJsonObject { put("Hide", buildJsonObject { put("hidden", !hide) }) }, unpick = false) }
        }
    }

    /** One score for every pick, out of ten; null clears it. */
    fun rate(score: Double?, said: String) = act(
        picked.toList(),
        buildJsonObject { put("Score", buildJsonObject { put("score", score?.let(::JsonPrimitive) ?: JsonNull) }) },
    ) { Toast(said) }

    fun list(status: String, said: String) = act(
        picked.toList(),
        buildJsonObject { put("ListStatus", buildJsonObject { put("status", status) }) },
    ) { Toast(said) }

    fun rescan(said: String) = act(picked.toList(), JsonPrimitive("Rescan")) { Toast(said) }

    fun findMatch(said: String) = act(picked.toList(), JsonPrimitive("FindMatch")) { Toast(said) }

    /** One call for every pick. A refusal says why; the picks go either way. [done] is what it says when it worked, if anything. */
    private fun act(ids: List<Long>, action: JsonElement, unpick: Boolean = true, done: () -> Toast? = { null }) {
        if (unpick) picked = emptySet()
        viewModelScope.launch {
            val toast = try {
                core.call<Unit>("ActOnSeries") {
                    put("series", JsonArray(ids.map(::JsonPrimitive)))
                    put("action", action)
                }
                done()
            } catch (e: CoreException) {
                Toast(e.message)
            }
            if (toast != null) said.emit(toast)
        }
    }
}
