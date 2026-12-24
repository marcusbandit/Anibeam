package com.marcusrosado.anibeam.library

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.PosterTile
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.TabHead
import com.marcusrosado.anibeam.ui.parts.TileGrid
import com.marcusrosado.anibeam.ui.parts.whole
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route

/** Every series there is to watch, on this phone and on the computers it knows. */
@Composable
fun LibraryPage() {
    val core = LocalCore.current
    val nav = LocalNav.current
    val model = viewModel { LibraryModel(core) }
    val load by model.page.collectAsStateWithLifecycle()
    var sorting by rememberSaveable { mutableStateOf(false) }
    val library = load.ready

    TileGrid {
        whole("head") { TabHead(tr("library-title")) }
        whole("tabs") {
            Row(
                Modifier.horizontalScroll(rememberScrollState()),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                LibraryTab.entries.filter { it.always || (library?.counts?.of(it) ?: 0) > 0 || it == model.ask.tab }.forEach { tab ->
                    Pill(tr(tab.word), model.ask.tab == tab, { model.ask = model.ask.copy(tab = tab) })
                }
                Pill(
                    tr(model.ask.sort.word), false, { sorting = true },
                    icon = if (model.ask.direction == Direction.Desc) R.drawable.ic_arrow_down_wide_narrow
                    else R.drawable.ic_arrow_up_narrow_wide,
                )
            }
        }
        items(library?.series.orEmpty(), { it.id }, contentType = { "tile" }) { card ->
            PosterTile(card, { nav.open(Route.Show(card.id)) })
        }
        when (val now = load) {
            is Load.Failed -> whole("failed") { Empty(now.message) }
            is Load.Ready -> if (now.value.series.isEmpty()) whole("empty") {
                Empty(
                    if (model.ask.tab == LibraryTab.All) tr("library-empty-none")
                    else tr("library-none-here", "what" to model.ask.tab.holds),
                )
            }
            Load.Waiting -> Unit
        }
    }

    if (sorting) {
        Sheet({ sorting = false }) {
            Sort.entries.forEach { sort ->
                SheetRow(tr(sort.word), { model.ask = model.ask.copy(sort = sort, direction = sort.first) }, on = sort == model.ask.sort)
            }
            val sort = model.ask.sort
            Row(Modifier.align(Alignment.CenterHorizontally), Arrangement.spacedBy(8.dp)) {
                Direction.entries.forEach { d ->
                    Pill(tr(sort.way(d)), model.ask.direction == d, { model.ask = model.ask.copy(direction = d) })
                }
            }
        }
    }
}
