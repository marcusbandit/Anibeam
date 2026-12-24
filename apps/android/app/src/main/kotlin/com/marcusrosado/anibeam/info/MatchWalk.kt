package com.marcusrosado.anibeam.info

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.show.MatchSheet
import com.marcusrosado.anibeam.show.ShowModel
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull

/**
 * The series that need a match, one at a time in the match sheet, as the desktop walks them:
 * a match or Skip opens the next, closing stops. [onEnd] hears how many were left, the one
 * open included; none when the walk ran to its end.
 */
@Composable
internal fun MatchWalk(ids: List<Long>, onEnd: (left: Int) -> Unit, onSaid: (String) -> Unit) {
    var at by rememberSaveable(ids) { mutableIntStateOf(0) }
    val core = LocalCore.current
    // Every show the walk opened says how its match went, also once the next one is open,
    // bar the plain "applied" each step would pile up
    val opened = remember(ids) { mutableStateListOf<ShowModel>() }
    val applied = tr("match-applied")
    opened.forEach { m ->
        key(m) {
            LaunchedEffect(m) {
                snapshotFlow { m.note }.drop(1).filterNotNull().collect { if (it.text != applied) onSaid(it.text) }
            }
        }
    }
    if (at >= ids.size) {
        LaunchedEffect(ids) { onEnd(0) }
        return
    }
    val id = ids[at]
    key(id) {
        val model = viewModel(key = "walk $id") { ShowModel(core, id) } // i18n: none
        LaunchedEffect(model) { if (model !in opened) opened += model }
        val load by model.page.collectAsStateWithLifecycle()
        when (val now = load) {
            is Load.Ready -> MatchSheet(
                now.value, model,
                onClose = { onEnd(ids.size - at) },
                walk = if (ids.size > 1) tr("metadata-walk-position", "at" to at + 1, "total" to ids.size) else null,
                onDone = { at++ },
                onSkip = if (ids.size > 1) ({ at++ }) else null,
            )
            // One that went away since the list was read is passed over
            is Load.Failed -> LaunchedEffect(Unit) { at++ }
            Load.Waiting -> Unit
        }
    }
}
