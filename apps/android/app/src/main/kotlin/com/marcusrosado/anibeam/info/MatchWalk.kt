package com.marcusrosado.anibeam.info

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.show.MatchSheet
import com.marcusrosado.anibeam.show.Show
import com.marcusrosado.anibeam.show.ShowModel
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first

/** How a walk ends after Look up every folder: no count of what is left, as all are being looked up. */
internal const val QUIET = -1

/** One show of the walk, in its own store, so it goes once its writes are answered. */
private class Step : ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()
}

/**
 * The series that need a match, one at a time in the match sheet, as the desktop walks them:
 * a match or Skip opens the next, closing stops. [onEnd] hears how many were left, the one
 * open included, none when the walk ran to its end, or [QUIET]. It waits for every match the
 * walk sent to be answered first, so what each said reaches [onSaid].
 */
@Composable
internal fun MatchWalk(ids: List<Long>, onEnd: (left: Int) -> Unit, onSaid: (String) -> Unit) {
    var at by rememberSaveable(ids) { mutableIntStateOf(0) }
    var stopped by remember(ids) { mutableStateOf<Int?>(null) }
    val core = LocalCore.current
    val steps = remember(ids) { mutableMapOf<Long, Step>() }
    fun step(id: Long) = steps.getOrPut(id) { Step() }
    DisposableEffect(ids) { onDispose { steps.values.forEach { it.viewModelStore.clear() } } }

    val end = stopped ?: if (at >= ids.size) 0 else null
    val current = if (end == null) ids[at] else null
    val next = if (end == null) ids.getOrNull(at + 1) else null

    // Every show the walk opened says how its match went, after the next one is open too; a
    // plain "applied" at each step would pile up, so only a lone match says it
    val opened = remember(ids) { mutableStateListOf<Pair<Long, ShowModel>>() }
    val applied = tr("match-applied")
    opened.forEach { (id, m) ->
        key(id) {
            LaunchedEffect(m) {
                snapshotFlow { m.note }.drop(1).filterNotNull().collect { if (ids.size == 1 || it.text != applied) onSaid(it.text) }
            }
            // A show left behind goes once its writes are answered
            if (id != current && id != next) {
                LaunchedEffect(m) {
                    snapshotFlow { m.working }.first { it == 0 }
                    steps[id]?.viewModelStore?.clear()
                }
            }
        }
    }

    if (end != null) {
        LaunchedEffect(end) {
            snapshotFlow { opened.all { it.second.working == 0 } }.first { it }
            onEnd(end)
        }
        return
    }

    // The next show is read ahead, so its sheet is ready when this one is done
    next?.let { id ->
        key("next", id) { // i18n: none
            val m = viewModel(viewModelStoreOwner = step(id), key = "walk") { ShowModel(core, id) } // i18n: none
            m.page.collectAsStateWithLifecycle()
        }
    }
    val id = current ?: return
    key(id) {
        val model = viewModel(viewModelStoreOwner = step(id), key = "walk") { ShowModel(core, id) } // i18n: none
        LaunchedEffect(model) { if (opened.none { it.second === model }) opened += id to model }
        val load by model.page.collectAsStateWithLifecycle()
        // A read again after a change keeps the sheet up; one that never read is passed over
        var last by remember { mutableStateOf<Show?>(null) }
        LaunchedEffect(load) {
            when (val now = load) {
                is Load.Ready -> last = now.value
                is Load.Failed -> if (last == null) {
                    onSaid(now.message)
                    at++
                }
                Load.Waiting -> Unit
            }
        }
        val show = (load as? Load.Ready)?.value ?: last
        if (show != null) {
            MatchSheet(
                show, model,
                onClose = { stopped = ids.size - at },
                walk = if (ids.size > 1) tr("metadata-walk-position", "at" to at + 1, "total" to ids.size) else null,
                onDone = { at++ },
                onSkip = if (ids.size > 1) ({ at++ }) else null,
                onLookUpAll = { stopped = QUIET },
            )
        }
    }
}
