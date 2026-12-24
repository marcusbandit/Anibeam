package com.marcusrosado.anibeam.onboarding

import android.os.Build
import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.library.Library
import com.marcusrosado.anibeam.library.LibraryAsk
import com.marcusrosado.anibeam.settings.Computer
import com.marcusrosado.anibeam.settings.Hosts
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

/** Where connecting a computer stands, from typing its address to its library on screen. */
@Immutable
sealed interface Link {
    /** Nothing asked yet, or the last try's [error]. */
    data class Typing(val error: String? = null) : Link

    /** The computer is being read, or asked for a code. */
    data object Asking : Link

    /** The same [code] shows on [host]; this phone has not answered yet. */
    data class Code(val code: String, val host: String) : Link

    /** This phone trusted it, and [host] has still to. */
    data class Waiting(val host: String) : Link

    /** It answers, and these are its shows. */
    data class Linked(val host: String) : Link
}

@Serializable
private class PairCode(val code: String, val host: String = "", val lasts: Long = 0)

@Serializable
private class Trusted(val paired: Boolean = false)

/** Onboarding's own asks: a computer added, paired and read (`rust/src/views/hosts.rs`), and its library. */
class OnboardingModel(private val core: Core) : ViewModel() {
    private val linkNow = MutableStateFlow<Link>(Link.Typing())
    val link: StateFlow<Link> = linkNow.asStateFlow()

    private val shelf = MutableStateFlow<List<String?>>(emptyList())

    /** The posters of the first of the library's shows, once it answers. */
    val shows: StateFlow<List<String?>> = shelf.asStateFlow()

    private val counted = MutableStateFlow(0)

    /** How many shows the library holds. */
    val count: StateFlow<Int> = counted.asStateFlow()

    private var address = ""

    /** The addresses saved before this one was added, to tell the new one apart. */
    private var before = emptySet<String>()

    init {
        // Reopened later, the first page shows the shows already here
        viewModelScope.launch { readShelf() }
        viewModelScope.launch {
            core.says.collect { s ->
                val linked = linkNow.value is Link.Linked
                when {
                    s is Said.Series && linked -> readShelf()
                    s is Said.Event && s.kind == "HostsRead" && address.isNotEmpty() -> reread()
                }
            }
        }
    }

    /** Adds the computer at [typed] and reads it; one that wants pairing is asked for a code at once. */
    fun connect(typed: String) {
        address = typed.trim()
        if (address.isEmpty()) return
        linkNow.value = Link.Asking
        act {
            before = core.view<JsonObject, Hosts>("hosts", JsonObject(emptyMap())).computers.map { it.address }.toSet()
            val hosts = core.view<JsonObject, Hosts>("hosts.add", buildJsonObject { put("address", JsonPrimitive(address)) })
            val pc = hosts.find()
            if (pc == null) linkNow.value = Link.Typing(com.marcusrosado.anibeam.core.tr("common-retry")) else settle(pc)
        }
    }

    /** This phone's answer to the code on both screens. It waits for the computer's answer too. */
    fun trust(yes: Boolean) {
        val host = (linkNow.value as? Link.Code)?.host ?: return
        if (!yes) {
            linkNow.value = Link.Typing()
            act { core.view<JsonObject, Trusted>("hosts.trust", buildJsonObject { put("trust", JsonPrimitive(false)) }) }
            return
        }
        linkNow.value = Link.Waiting(host)
        act {
            val paired = core.view<JsonObject, Trusted>("hosts.trust", buildJsonObject { put("trust", JsonPrimitive(true)) }).paired
            if (!paired) {
                linkNow.value = Link.Typing(com.marcusrosado.anibeam.core.tr("pair-not-done", "host" to host))
                return@act
            }
            settle(core.view<JsonObject, Hosts>("hosts.try", JsonObject(emptyMap())).find())
        }
    }

    /** Back to typing, as when the address was wrong. */
    fun again() {
        linkNow.value = Link.Typing()
    }

    /** Onboarding is over, whichever way it ended. */
    fun finish() {
        Intro.done()
        // Closing pops this page at once, so the write must outlive it
        viewModelScope.launch(NonCancellable) {
            runCatching { core.view<JsonObject, JsonElement>("settings-set", buildJsonObject { put("onboarded", JsonPrimitive(true)) }) }
        }
    }

    /**
     * The computer just typed. The core keeps the address in its own form, such as with the
     * port added, so a new entry counts as it, and one saved before by how it starts.
     */
    private fun Hosts.find(): Computer? = computers.firstOrNull { it.address == address }
        ?: computers.singleOrNull { it.address !in before }
        ?: computers.firstOrNull { it.address.startsWith(address) || address.startsWith(it.address) }

    private suspend fun settle(pc: Computer?) {
        when (pc?.state) {
            null -> linkNow.value = Link.Typing()
            "online" -> { // i18n: none
                linkNow.value = Link.Linked(pc.title)
                readShelf()
            }
            "pair" -> { // i18n: none
                val code = core.view<JsonObject, PairCode>(
                    "hosts.pair",
                    buildJsonObject {
                        put("address", JsonPrimitive(pc.address))
                        put("name", JsonPrimitive(Build.MODEL.orEmpty()))
                    },
                )
                linkNow.value = Link.Code(code.code, code.host.ifEmpty { pc.title })
            }
            "offline" -> linkNow.value = Link.Typing(pc.error ?: com.marcusrosado.anibeam.core.tr("host-asking")) // i18n: none
            // Not asked yet: the read runs, and HostsRead says when it is done
            else -> linkNow.value = Link.Asking
        }
    }

    private suspend fun reread() {
        val now = linkNow.value
        if (now !is Link.Asking && now !is Link.Linked) return
        val hosts = runCatching { core.view<JsonObject, Hosts>("hosts", JsonObject(emptyMap())) }.getOrNull() ?: return
        settle(hosts.find())
    }

    private suspend fun readShelf() {
        val lib = runCatching { core.view<LibraryAsk, Library>("library", LibraryAsk()) }.getOrNull() ?: return
        val cards = lib.cards
        counted.value = lib.counts.all.toInt()
        val posters = (0 until cards.size).map(cards::poster)
        // Only shows with a poster: a shelf of blank boxes says nothing
        shelf.value = posters.filterNotNull().take(SHELF)
    }

    private fun act(work: suspend () -> Unit) {
        viewModelScope.launch {
            try {
                work()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreException) {
                linkNow.value = Link.Typing(e.message)
            }
        }
    }

    private companion object {
        const val SHELF = 12
    }
}
