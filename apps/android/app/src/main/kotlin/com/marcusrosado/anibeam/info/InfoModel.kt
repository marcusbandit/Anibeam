package com.marcusrosado.anibeam.info

import androidx.compose.runtime.getValue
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
import com.marcusrosado.anibeam.core.loads
import com.marcusrosado.anibeam.core.tr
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
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/** A scan of every folder under way: its job, and how far it has come when the core says. */
data class Scanning(val job: Long, val done: Long = 0, val total: Long? = null)

class InfoModel(private val core: Core) : ViewModel() {
    var ask by mutableStateOf(InfoAsk())
        private set

    /** What the search field holds; the ask follows it a moment later. */
    var typed by mutableStateOf("")
        private set

    var scanning by mutableStateOf<Scanning?>(null)
        private set

    private var tries by mutableStateOf(0)

    private val said = MutableSharedFlow<String>(extraBufferCapacity = 4)
    val toasts = said.asSharedFlow()

    @OptIn(ExperimentalCoroutinesApi::class)
    val page: StateFlow<Load<Info>> = snapshotFlow { ask to tries }
        .flatMapLatest { (ask, _) -> core.loads { core.view<InfoAsk, Info>("info", ask) } } // i18n: none
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    init {
        @OptIn(FlowPreview::class)
        viewModelScope.launch {
            snapshotFlow { typed }.drop(1).debounce(250).collect { ask = ask.copy(query = it.trim()) }
        }
        // The scan's progress and its end, by its job
        viewModelScope.launch {
            core.says.collect { s ->
                val now = scanning ?: return@collect
                if (s !is Said.Event || s.job?.id != now.job) return@collect
                when (s.kind) {
                    "JobProgress" -> scanning = now.copy( // i18n: none
                        done = s.body["done"]?.jsonPrimitive?.longOrNull ?: now.done, // i18n: none
                        total = s.body["total"]?.jsonPrimitive?.longOrNull, // i18n: none
                    )
                    "ScanFinished", "JobCancelled", "JobFailed" -> { // i18n: none
                        scanning = null
                        tries++
                    }
                }
            }
        }
    }

    fun type(text: String) {
        typed = text
        if (text.isEmpty()) ask = ask.copy(query = "")
    }

    fun filter(f: Filter) {
        ask = ask.copy(filter = f)
    }

    fun complete(o: Order) {
        ask = ask.copy(complete = o)
    }

    fun retry() {
        tries++
    }

    /** Every folder looked at again; Cancel stops it. */
    fun scanAll() = act {
        val r = core.call<JsonObject>("Scan") { put("source", JsonNull) } // i18n: none
        r["job"]?.jsonPrimitive?.longOrNull?.let { scanning = Scanning(it) } // i18n: none
        said.tryEmit(tr("metadata-scan-started"))
    }

    fun cancelScan() {
        val job = scanning?.job ?: return
        act { core.call<Unit>("CancelJob") { put("job", job) } } // i18n: none
    }

    fun findRest() = act {
        core.call<Unit>("AutoMatch") // i18n: none
        said.tryEmit(tr("metadata-find-rest-started"))
    }

    fun refreshAll() = act {
        core.call<Unit>("RefreshAll") // i18n: none
        said.tryEmit(tr("metadata-refresh-all-started"))
    }

    /** A folder that is gone, and its history, out of Anibeam. */
    fun forget(id: Long, title: String) = act {
        core.call<Unit>("ForgetSeries") { put("series", id) } // i18n: none
        said.tryEmit(tr("metadata-forgot", "title" to title))
    }

    private fun act(work: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                work()
            } catch (e: CoreException) {
                said.tryEmit(e.message)
            }
        }
    }
}
