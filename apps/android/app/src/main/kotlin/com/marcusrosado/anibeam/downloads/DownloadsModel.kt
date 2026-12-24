package com.marcusrosado.anibeam.downloads

import android.os.StatFs
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.loads
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import java.io.File
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject

/** A line the page shows after something was done, red when it went wrong. */
data class Note(val text: String, val wrong: Boolean = false)

/**
 * The Downloads page: the queue the whole process shares, what changes when the person does
 * something, and a search with its narrowing and its picks.
 */
@OptIn(ExperimentalCoroutinesApi::class, FlowPreview::class)
class DownloadsModel(private val core: Core, query: String, private val prefs: Prefs?, files: File? = null) : ViewModel() {
    /** The process's queue; a test's core has no process, so it is read here. */
    val queue: StateFlow<Load<Queue>> = if (Downloads.running) Downloads.queue
    else core.loads { core.view<JsonObject, Queue>("downloads", JsonObject(emptyMap())) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    private val again = MutableStateFlow(0)

    val more: StateFlow<Load<More>> = again
        .flatMapLatest { core.loads { core.view<JsonObject, More>("downloads.more", JsonObject(emptyMap())) } }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    /** What is typed in the search field. */
    var field by mutableStateOf(query)

    /** Shows by that name, as it is typed. */
    var names by mutableStateOf<List<Named>>(emptyList())
        private set

    /** Searches, the newest last: each narrowing is one, and Back a step goes to the one before. */
    var found by mutableStateOf<List<Found>>(emptyList())
        private set

    /** A search under way, by what it searches. */
    var searching by mutableStateOf<String?>(null)
        private set

    var picks by mutableStateOf<Set<Int>>(emptySet())

    var follow by mutableStateOf(false)
    var rolling by mutableStateOf(false)

    /** Where the person sent Get on this page: [Prefs.PHONE] or a computer's id; null till they pick. */
    var sendTo by mutableStateOf<String?>(null)
        private set

    var wifiOnly by mutableStateOf(prefs?.wifiOnly ?: true)
        private set

    var said by mutableStateOf<Note?>(null)

    /** What the phone has free, read once. */
    var free by mutableStateOf<Long?>(null)
        private set

    private var running: Job? = null

    init {
        viewModelScope.launch {
            snapshotFlow { field.trim() }.distinctUntilChanged().debounce(NAMES_AFTER).collect { typed ->
                names = if (found.lastOrNull()?.query == typed || typed.length < 2) emptyList()
                else runCatching { core.view<NamesAsk, List<Named>>("find.names", NamesAsk(typed)) }.getOrDefault(emptyList())
            }
        }
        if (query.isNotBlank()) search(query)
        if (files != null) viewModelScope.launch(Dispatchers.IO) { free = runCatching { StatFs(files.path).availableBytes }.getOrNull()?.takeIf { it > 0 } }
    }

    /** Where Get goes now: the place picked on this page, else where the Rust view says. */
    fun target(more: More?): Sendable? {
        val computers = more?.computers.orEmpty()
        return when (val to = sendTo ?: more?.to.orEmpty().ifEmpty { Prefs.PHONE }) {
            Prefs.PHONE -> null
            else -> computers.firstOrNull { it.id == to } ?: computers.firstOrNull()
        }
    }

    fun sendTo(to: String) {
        sendTo = to
        prefs?.setSendTo(to)
    }

    fun setWifi(on: Boolean) {
        wifiOnly = on
        if (prefs != null) Downloads.wifiOnly(on)
    }

    fun search(text: String, endpoint: String? = null) {
        val query = text.trim()
        if (query.isEmpty()) return
        field = query
        names = emptyList()
        running?.cancel()
        searching = query
        said = null
        lateinit var job: Job
        // Lazy, so `running` names it before its first line runs
        job = viewModelScope.launch(start = CoroutineStart.LAZY) {
            try {
                val now = core.view<FindAsk, Found>("find", FindAsk(query, endpoint))
                found = listOf(now)
                picks = emptySet()
                follow = false
            } catch (e: CoreException) {
                said = Note(e.message, wrong = true)
            } finally {
                // A search that replaced this one is still going
                if (running === job) searching = null
            }
        }
        running = job
        job.start()
    }

    /** Back a step through narrowing, and out of the search from its first. */
    fun back() {
        if (found.size > 1) found = found.dropLast(1) else close()
        picks = emptySet()
        said = null
    }

    fun close() {
        running?.cancel()
        found = emptyList()
        searching = null
        picks = emptySet()
        field = ""
        said = null
    }

    fun narrow(word: String?) {
        val now = found.lastOrNull() ?: return
        if (word != null && word.isBlank()) {
            said = Note(tr("find-refine-empty"), wrong = true)
            return
        }
        running?.cancel()
        running = viewModelScope.launch {
            try {
                val step = core.view<NarrowAsk, Narrowed>(
                    "find.narrow",
                    if (word == null) NarrowAsk("best", now.id) else NarrowAsk("word", now.id, word),
                )
                val next = step.found
                // The search moved on while this narrowed: it is no longer the one shown
                if (found.lastOrNull()?.id != now.id) return@launch
                if (next != null) {
                    found = found + next
                    picks = emptySet()
                    said = null
                } else {
                    said = Note(
                        tr(
                            when (step.not) {
                                "zero_results" -> "find-refine-nothing-left"
                                "no_match" -> "find-refine-no-match"
                                "empty_term" -> "find-refine-empty"
                                else -> "find-refine-no-change"
                            },
                        ),
                        wrong = true,
                    )
                }
            } catch (e: CoreException) {
                said = Note(e.message, wrong = true)
            }
        }
    }

    fun pick(i: Int) {
        picks = if (i in picks) picks - i else picks + i
    }

    /** Get: what is picked, or every release when none is, to [to] or this phone. */
    fun get(to: Sendable?) {
        val now = found.lastOrNull() ?: return
        val picked = picks.ifEmpty { now.rows.indices.toSet() }.sorted()
        if (picked.isEmpty()) return
        said = Note(if (to != null) tr("find-sending-to", "name" to to.name) else tr("common-working"))
        viewModelScope.launch {
            try {
                val got = core.view<GetAsk, Got>(
                    "find.get",
                    GetAsk(
                        id = now.id, picks = picked, to = to?.id.orEmpty(), name = to?.name.orEmpty(), follow = follow,
                        rolling = if (picked.size > 1) rolling else null, limit = prefs?.limit,
                    ),
                )
                said = Note(
                    when {
                        got.unfollowed != null -> tr("find-not-subscribed", "error" to got.unfollowed)
                        got.to.isNotEmpty() && got.followed -> tr("find-subscribed-desk", "name" to got.to)
                        got.to.isNotEmpty() -> tr("desk-sent", "what" to tr("find-releases", "count" to got.count), "name" to got.to)
                        got.followed -> tr("find-subscribed")
                        else -> tr("find-downloading", "count" to got.count)
                    },
                    wrong = got.unfollowed != null,
                )
                picks = emptySet()
                Downloads.poke()
                again.value++
            } catch (e: CoreException) {
                said = Note(
                    // These lines end on the core's own words, as they always did; a sentence reads wrong after the colon
                    if (to != null) tr("find-desk-refused", "name" to to.name, "error" to e.detail.ifEmpty { e.message })
                    else tr("find-not-added", "error" to e.detail.ifEmpty { e.message }),
                    wrong = true,
                )
            }
        }
    }

    /** A button on the queue, a subscription or storage. */
    fun act(body: JsonObject, after: (Done) -> String? = { null }) {
        viewModelScope.launch {
            try {
                val done = Downloads.act(core, body)
                after(done)?.let { said = Note(it) }
                again.value++
            } catch (e: CoreException) {
                said = Note(e.message, wrong = true)
            }
        }
    }

    private companion object {
        const val NAMES_AFTER = 350L
    }
}
