package com.marcusrosado.anibeam.info

import android.content.Context
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.library.Said
import com.marcusrosado.anibeam.ui.parts.SearchField
import com.marcusrosado.anibeam.library.clock
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.PageBar
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.TileGrid
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.launch

/**
 * Show info: every series cut into the sections a librarian works in order, with the
 * library's figures over them, as the desktop's page has it. A tile opens the show, where
 * its match can be fixed; a folder that is gone can be forgotten.
 */
@Composable
fun InfoPage() {
    val core = LocalCore.current
    val nav = LocalNav.current
    val context = LocalContext.current
    val model = viewModel { InfoModel(core, context.getSharedPreferences("info", Context.MODE_PRIVATE)) } // i18n: none
    val load by model.page.collectAsStateWithLifecycle()
    val info = load.ready
    val now by clock()
    val snacks = remember { SnackbarHostState() }
    var gone by remember { mutableStateOf<Info.Row?>(null) }
    // The series being matched one after another
    var walk by rememberSaveable { mutableStateOf<List<Long>?>(null) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(model) { model.toasts.collect { snacks.showSnackbar(it) } }

    Box(Modifier.fillMaxSize()) {
        TileGrid(Modifier.fillMaxSize()) {
            item("head", { GridItemSpan(maxLineSpan) }, "head") { // i18n: none
                Head(model, info)
            }
            if (info != null && info.counts.all > 0) {
                item("figures", { GridItemSpan(maxLineSpan) }, "figures") { Figures(info.figures) } // i18n: none
            }
            info?.sections?.forEach { s ->
                item("h ${s.key}", { GridItemSpan(maxLineSpan) }, "section") { // i18n: none
                    SectionHead(s, model) { walk = s.rows.map { it.id } }
                }
                items(s.rows.size, key = { "${s.key} ${s.rows[it].id}" }, contentType = { "tile" }) { at -> // i18n: none
                    val row = s.rows[at]
                    Tile(row, s.key, now) { if (s.key == Key.Missing) gone = row else nav.open(Route.Show(row.id)) }
                }
            }
            when (val state = load) {
                is Load.Failed -> item("failed", { GridItemSpan(maxLineSpan) }) { // i18n: none
                    Empty(tr("metadata-load-failed-title")) { MainButton(tr("action-try-again"), model::retry, icon = R.drawable.ic_refresh_cw) }
                }
                is Load.Ready -> if (state.value.sections.isEmpty()) {
                    item("empty", { GridItemSpan(maxLineSpan) }) { Nothing(model, state.value) } // i18n: none
                }
                Load.Waiting -> Unit
            }
        }
        SnackbarHost(snacks, Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp)) {
            Snackbar(it, containerColor = MaterialTheme.colorScheme.surfaceContainerHighest, contentColor = MaterialTheme.colorScheme.onSurface, actionColor = MaterialTheme.colorScheme.primary)
        }
    }

    walk?.let { ids ->
        MatchWalk(
            ids,
            onEnd = { left ->
                walk = null
                if (left != QUIET) {
                    val said = if (left == 0) tr("metadata-walk-done") else tr("metadata-walk-left", "count" to left)
                    scope.launch { snacks.showSnackbar(said) }
                }
            },
            onSaid = { scope.launch { snacks.showSnackbar(it) } },
        )
    }

    gone?.let { row ->
        // Forgetting takes the show and its watch history out of Anibeam: it asks first
        Sheet({ gone = null }, row.title) {
            Text(tr("metadata-forget-tip"), Modifier.padding(horizontal = 24.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            SheetRow(tr("metadata-forget-armed"), { model.forget(row.id, row.title); gone = null }, icon = R.drawable.ic_trash_2, danger = true)
            SheetRow(tr("common-cancel"), { gone = null })
        }
    }
}

/** The title and its way back, the search, the filter with its counts, and the library-wide actions. */
@Composable
private fun Head(model: InfoModel, info: Info?) {
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        PageBar(tr("metadata-title"))
        SearchField(model.typed, model::type, tr("metadata-search-placeholder"), Modifier.fillMaxWidth())
        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Filter.entries.forEach { f ->
                Pill(tr(f.word, "count" to (info?.counts?.of(f) ?: 0L)), model.ask.filter == f, { model.filter(f) })
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val scan = model.scanning
            if (scan == null) {
                QuietButton(tr("metadata-scan-all"), model::scanAll, icon = R.drawable.ic_scan)
            } else {
                Scan(scan, model::cancelScan)
            }
            QuietButton(tr("metadata-find-rest"), model::findRest, icon = R.drawable.ic_search)
            QuietButton(tr("metadata-refresh-all"), model::refreshAll, icon = R.drawable.ic_refresh_cw)
        }
    }
}

/** A scan under way: how far, and Cancel. */
@Composable
private fun Scan(scan: Scanning, onCancel: () -> Unit) {
    Row(Modifier.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Text(tr("info-scanning"), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        scan.total?.takeIf { it > 0 }?.let { total ->
            Text(tr("metadata-crawl-progress", "done" to scan.done, "total" to total), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        QuietButton(tr("common-cancel"), onCancel, icon = R.drawable.ic_x)
    }
}

/** The sections' counts off the whole library, and the files here against those expected. */
@Composable
private fun Figures(f: Info.Figures) {
    FlowRow(
        Modifier.fillMaxWidth().padding(vertical = 8.dp),
        Arrangement.spacedBy(24.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Key.entries.forEach { k -> Figure("${f.of(k)}", tr(k.word)) } // i18n: none
        Figure(tr("metadata-files-of", "have" to f.have, "expected" to f.expected), tr("metadata-files-on-disk"))
    }
}

@Composable
private fun Figure(value: String, caption: String) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(value, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface, maxLines = 1)
        Text(caption, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
    }
}

/** A section's title with its count; Complete has its own sort beside it. */
@Composable
private fun SectionHead(s: Info.Section, model: InfoModel, onWalk: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(
                tr(s.key.word), style = MaterialTheme.typography.headlineSmall, color = if (s.key == Key.Airing) c.primary else c.onSurface,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            Text("${s.rows.size}", Modifier.padding(bottom = 3.dp), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant) // i18n: none
        }
        if (s.key == Key.Unmatched) {
            QuietButton(tr("scan-summary-match", "count" to s.rows.size), onWalk, icon = R.drawable.ic_search)
        }
        if (s.key == Key.Complete) {
            Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                Order.entries.forEach { o -> Pill(tr(o.word), model.ask.complete == o, { model.complete(o) }) }
            }
        }
    }
}

/** A series: its poster, its title, the section's fact for it, and its season or next episode. */
@Composable
private fun Tile(row: Info.Row, key: Key, now: Long, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.clip(MaterialTheme.shapes.medium).clickable(onClick = onTap), Arrangement.spacedBy(2.dp)) {
        Poster(row.poster, Modifier.fillMaxWidth())
        Text(
            row.title, Modifier.padding(top = 4.dp), style = MaterialTheme.typography.titleMedium.copy(fontSize = MaterialTheme.typography.bodySmall.fontSize * 1.1f),
            color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        stateOf(row, key)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        noteOf(row, now)?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = c.outline, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }
}

/** The section's fact for one series, short enough for a tile: "9 of 12", "5 of 7 aired", "12 of 12 +2". */
internal fun stateOf(row: Info.Row, key: Key): String? = when (key) {
    Key.Missing -> null
    Key.Unmatched -> tr("metadata-no-info")
    Key.Airing -> tr("metadata-state-aired", "have" to row.have, "aired" to row.of)
    Key.Incomplete -> tr("metadata-state-of", "have" to row.have, "expected" to row.of)
    Key.Empty -> tr("metadata-section-empty")
    Key.Complete -> {
        val total: Any = if (row.of > 0) row.of else "?" // i18n: none
        if (row.extra > 0) tr("metadata-state-of-extra", "have" to row.have, "expected" to total, "extra" to row.extra)
        else tr("metadata-state-of", "have" to row.have, "expected" to total)
    }
}

/** The countdown on an airing series, else the season or the year. */
private fun noteOf(row: Info.Row, now: Long): String? = when {
    row.next != null && row.next > now -> tr("metadata-next-in", "wait" to Said.countdown(row.next - now))
    row.season != null -> Said.season(row.season)
    row.year != null -> "${row.year}" // i18n: none
    else -> null
}

/** What an empty page says, and the way out of it. */
@Composable
private fun Nothing(model: InfoModel, info: Info) {
    val nav = LocalNav.current
    when {
        info.counts.all == 0L -> Empty(tr(if (info.folders) "metadata-empty-scanned-title" else "metadata-no-info")) {
            // The phone's one folder is added at start, so with none there is nothing to scan:
            // episodes come from Downloads
            if (!info.folders) {
                MainButton(tr("app-menu-get"), { nav.open(Route.Downloads()) }, icon = R.drawable.ic_download)
            } else if (model.scanning == null) {
                MainButton(tr("metadata-scan-all"), model::scanAll, icon = R.drawable.ic_scan)
            }
        }
        model.ask.query.isNotEmpty() -> Empty(tr("metadata-no-matches", "query" to model.ask.query)) {
            QuietButton(tr("metadata-clear-search"), { model.type("") }, icon = R.drawable.ic_x)
        }
        else -> Empty(tr("metadata-nothing-under", "filter" to model.ask.filter.name)) {
            QuietButton(tr("metadata-show-all"), { model.filter(Filter.All) })
        }
    }
}
