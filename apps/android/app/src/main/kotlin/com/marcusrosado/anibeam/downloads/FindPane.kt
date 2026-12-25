package com.marcusrosado.anibeam.downloads

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SearchField
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route

/**
 * Getting more: the field, shows by name as it is typed, then a search's releases with Get
 * floating over their foot. [idle] fills it while nothing is typed.
 */
@Composable
fun FindPane(model: DownloadsModel, more: More?, padding: PaddingValues, state: LazyListState, get: (Sendable?) -> Unit, idle: LazyListScope.() -> Unit) {
    val nav = LocalNav.current
    val found = model.found.lastOrNull()
    val density = LocalDensity.current
    val ltr = LayoutDirection.Ltr
    val bottom = padding.calculateBottomPadding()
    // The Get bar floats over the list's foot, so the list ends above it
    var bar by remember { mutableStateOf(0.dp) }
    val getting = found != null && found.rows.isNotEmpty()
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.fillMaxSize(),
            state,
            contentPadding = PaddingValues(
                start = padding.calculateStartPadding(ltr) + 16.dp,
                end = padding.calculateEndPadding(ltr) + 16.dp,
                top = padding.calculateTopPadding() + 8.dp,
                bottom = bottom + 24.dp + if (getting) bar else 0.dp,
            ),
        ) {
            item("field", "field") {
                SearchField(
                    model.field, { model.field = it }, tr("dl-search-placeholder"), Modifier.fillMaxWidth().padding(bottom = 8.dp),
                    clear = tr("common-clear"), onClear = model::close, onGo = { model.search(model.field) },
                )
            }
            val searching = model.searching
            when {
                searching != null -> item("searching", "note") {
                    Text(tr("find-searching-for", "text" to searching), Modifier.padding(12.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                found != null -> {
                    item("found", "found") { FoundHead(model, found) { id -> nav.open(Route.Show(id)) } }
                    itemsIndexed(found.rows, { i, r -> "${found.id} $i ${r.title}" }, { _, _ -> "release" }) { i, r -> // i18n: none
                        Box(Modifier.padding(top = if (i > 0) ListItemDefaults.SegmentedGap else 0.dp)) {
                            ReleaseRow(r, i in model.picks, ListItemDefaults.segmentedShapes(i, found.rows.size)) { model.pick(i) }
                        }
                    }
                    if (found.rows.isEmpty()) item("none", "empty") { Empty(tr("find-releases", "count" to 0)) }
                }
                more != null && more.sources == 0 -> item("no-sources", "empty") {
                    Empty(tr("find-no-sites-title")) {
                        QuietButton(tr("nav-settings"), { nav.open(Route.Settings("sources")) }, icon = R.drawable.ic_settings) // i18n: none
                    }
                }
                model.field.isBlank() -> idle()
                else -> itemsIndexed(model.names, { _, n -> "name ${n.series} ${n.title}" }, { _, _ -> "name" }) { i, n -> // i18n: none
                    Box(Modifier.padding(top = if (i > 0) ListItemDefaults.SegmentedGap else 0.dp)) {
                        NameRow(n, i, model.names.size) { model.search(n.title) }
                    }
                }
            }
        }
        if (getting) {
            GetBar(
                model, found!!, more, LocalPosture.current.short, get,
                Modifier.align(Alignment.BottomCenter)
                    .padding(start = padding.calculateStartPadding(ltr) + 12.dp, end = padding.calculateEndPadding(ltr) + 12.dp, bottom = bottom + 12.dp)
                    .onSizeChanged { bar = with(density) { it.height.toDp() } },
            )
        }
    }
}

@Composable
private fun NameRow(named: Named, i: Int, n: Int, onTap: () -> Unit) {
    val facts = listOfNotNull(
        named.year?.toString(),
        named.episodes?.let { tr("common-episodes", "count" to it) },
        if (named.series != null) tr("find-library-line") else null,
        if (named.airing) tr("find-airing") else null,
    )
    SegmentedListItem(
        onClick = onTap,
        shapes = ListItemDefaults.segmentedShapes(i, n),
        leadingContent = { Poster(named.poster, Modifier.width(36.dp)) },
        supportingContent = if (facts.isNotEmpty()) ({ Text(facts.joinToString("  "), maxLines = 1) }) else null,
        colors = rowColors(),
    ) { Text(named.title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

@Composable
private fun FoundHead(model: DownloadsModel, found: Found, onShow: (Long) -> Unit) {
    val c = MaterialTheme.colorScheme
    var word by rememberSaveable(found.id) { mutableStateOf("") }
    Column(Modifier.padding(bottom = 12.dp), Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconTap(
                if (model.found.size > 1) R.drawable.ic_arrow_left else R.drawable.ic_x,
                tr(if (model.found.size > 1) "find-back-step" else "common-close"),
                model::back,
                // The page is no Surface, so it hands down no colour of its own
                tint = c.onSurface,
            )
            Column(Modifier.weight(1f).padding(start = 4.dp)) {
                Text(found.query, style = MaterialTheme.typography.titleLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(tr("find-releases", "count" to found.rows.size), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            }
            found.show?.let { show -> QuietButton(tr("dl-open-show"), { onShow(show.series) }) }
        }
        // Each source a chip: the one asked is on, and another asks it instead
        if (found.tried.size > 1 || found.tried.any { it.status == "unreachable" }) {
            Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                found.tried.forEach { t ->
                    Pill(
                        if (t.status == "unreachable") tr("common-join-comma", "a" to t.name, "b" to tr("find-source-silent")) else t.name,
                        t.name == found.endpoint,
                        { if (t.name != found.endpoint) model.search(found.query, t.name) },
                    )
                }
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            SearchField(
                word, { word = it }, tr("find-narrow-placeholder"), Modifier.weight(1f),
                clear = tr("common-clear"), onGo = { model.narrow(word) },
            )
            if (found.best) Pill(tr("find-best-fit"), false, { model.narrow(null) })
        }
    }
}

/** What Get takes and where it sends it: the computer first while there is one, this phone second. */
@Composable
private fun GetBar(model: DownloadsModel, found: Found, more: More?, short: Boolean, get: (Sendable?) -> Unit, modifier: Modifier) {
    val computers = more?.computers.orEmpty()
    val to = model.target(more)
    val count = model.picks.size.takeIf { it > 0 } ?: found.rows.size
    Surface(
        modifier.fillMaxWidth(),
        MaterialTheme.shapes.extraLarge,
        MaterialTheme.colorScheme.surfaceContainerHigh,
        tonalElevation = 3.dp,
        shadowElevation = 6.dp,
    ) {
        Column(Modifier.padding(12.dp), Arrangement.spacedBy(8.dp)) {
            val pills: @Composable () -> Unit = {
                computers.forEach { pc -> Pill(pc.name, to?.id == pc.id, { model.sendTo(pc.id) }, icon = R.drawable.ic_monitor) }
                if (computers.isNotEmpty()) Pill(tr("find-this-phone"), to == null, { model.sendTo(Prefs.PHONE) }, icon = R.drawable.ic_smartphone)
                Pill(tr("find-follow-new"), model.follow, { model.follow = !model.follow }, icon = R.drawable.ic_rss)
                if (count > 1) Pill(tr("find-roll-title"), model.rolling, { model.rolling = !model.rolling })
            }
            val label = if (model.picks.isEmpty()) tr("find-get-all", "count" to count) else tr("dl-get-count", "count" to count)
            if (short) {
                // A phone on its side keeps its height for the releases: one row, Get always in view
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) { pills() }
                    MainButton(label, { get(to) }, icon = R.drawable.ic_download)
                }
            } else {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) { pills() }
                MainButton(label, { get(to) }, Modifier.fillMaxWidth(), icon = R.drawable.ic_download)
            }
        }
    }
}
