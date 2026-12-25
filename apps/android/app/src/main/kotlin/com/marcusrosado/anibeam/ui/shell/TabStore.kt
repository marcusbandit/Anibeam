package com.marcusrosado.anibeam.ui.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.core.Kept
import java.io.File
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer

/** What the tab bar has room for. */
const val BAR_MOST = 4

/** The tabs in the bar, in their order. The rest are in the side menu alone. */
object TabStore {
    private val first = listOf(Tab.Home, Tab.Schedule, Tab.Library, Tab.Discover)
    private val kept = Kept("tabs.json", ListSerializer(String.serializer()), first.map { it.name })

    /** Null until read. */
    val names: StateFlow<List<String>?> = kept.value

    fun load(files: File) = kept.load(files)

    fun pick(tabs: List<Tab>) = kept.pick { tabs.map { it.name } }

    /** The names as tabs. One an older or newer Anibeam wrote and this one lacks is left out. */
    fun tabs(names: List<String>?): List<Tab> {
        val known = names?.mapNotNull { n -> Tab.entries.find { it.name == n } }?.distinct()?.take(BAR_MOST)
        return known?.takeIf { it.isNotEmpty() } ?: first
    }
}

/** [tab] put in the bar, at its end. A full bar gives up its last. */
fun List<Tab>.with(tab: Tab) = if (tab in this) this else take(BAR_MOST - 1) + tab

/** [tab] taken out of the bar, which keeps at least one. */
fun List<Tab>.without(tab: Tab) = if (size > 1) this - tab else this

/** The one at [from] moved to [to]. */
fun List<Tab>.moved(from: Int, to: Int) = toMutableList().apply { add(to, removeAt(from)) }

@Composable
fun barTabs(): List<Tab> {
    val names by TabStore.names.collectAsStateWithLifecycle()
    return TabStore.tabs(names)
}
