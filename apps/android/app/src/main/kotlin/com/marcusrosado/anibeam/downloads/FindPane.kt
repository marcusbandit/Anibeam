package com.marcusrosado.anibeam.downloads

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route

/** Getting more: the field, shows by name as it is typed, then a search's releases and Get. */
@Composable
fun FindPane(model: DownloadsModel, more: More?, padding: PaddingValues, lay: Lay, get: (Sendable?) -> Unit, idle: LazyListScope.() -> Unit) {
    val nav = LocalNav.current
    val found = model.found.lastOrNull()
    Column(Modifier.fillMaxSize().padding(padding)) {
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 16.dp, top = if (lay == Lay.Side) 8.dp else 0.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            item("field", "field") { Field(model) }
            val searching = model.searching
            when {
                searching != null -> item("searching", "note") {
                    Text(tr("find-searching-for", "text" to searching), Modifier.padding(12.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                found != null -> {
                    item("found", "found") { FoundHead(model, found) { id -> nav.open(Route.Show(id)) } }
                    itemsIndexed(found.rows, { i, r -> "${found.id} $i ${r.title}" }, { _, _ -> "release" }) { i, r -> // i18n: none
                        ReleaseRow(r, i in model.picks) { model.pick(i) }
                    }
                    if (found.rows.isEmpty()) item("none", "empty") { Empty(tr("find-releases", "count" to 0)) }
                }
                more != null && more.sources == 0 -> item("no-sources", "empty") {
                    Empty(tr("find-no-sites-title")) {
                        QuietButton(tr("nav-settings"), { nav.open(Route.Settings("sources")) }, icon = R.drawable.ic_settings) // i18n: none
                    }
                }
                model.field.isBlank() -> idle()
                else -> items(model.names, { "name ${it.series} ${it.title}" }, { "name" }) { n -> NameRow(n) { model.search(n.title) } } // i18n: none
            }
        }
        if (found != null && found.rows.isNotEmpty()) GetBar(model, found, more, LocalPosture.current.short, get)
    }
}

@Composable
private fun Field(model: DownloadsModel) {
    val c = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().padding(vertical = 8.dp).height(52.dp).clip(CircleShape).background(c.surfaceContainerHighest).padding(start = 16.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_search, tint = c.onSurfaceVariant)
        Box(Modifier.weight(1f), Alignment.CenterStart) {
            if (model.field.isEmpty()) Text(tr("dl-search-placeholder"), style = MaterialTheme.typography.bodyMedium, color = c.outline, maxLines = 1)
            BasicTextField(
                model.field,
                { model.field = it },
                Modifier.fillMaxWidth(),
                textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.onSurface),
                singleLine = true,
                cursorBrush = SolidColor(c.primary),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { model.search(model.field) }),
            )
        }
        if (model.field.isNotEmpty()) IconTap(R.drawable.ic_x, tr("common-clear"), model::close, tint = c.onSurfaceVariant)
    }
}

@Composable
private fun NameRow(named: Named, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium).clickable(onClick = onTap).heightIn(min = 64.dp).padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Poster(named.poster, Modifier.width(36.dp))
        Column(Modifier.weight(1f)) {
            Text(named.title, style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val facts = listOfNotNull(
                named.year?.toString(),
                named.episodes?.let { tr("common-episodes", "count" to it) },
                if (named.series != null) tr("find-library-line") else null,
                if (named.airing) tr("find-airing") else null,
            )
            if (facts.isNotEmpty()) Text(facts.joinToString("  "), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1)
        }
    }
}

@Composable
private fun FoundHead(model: DownloadsModel, found: Found, onShow: (Long) -> Unit) {
    val c = MaterialTheme.colorScheme
    var word by rememberSaveable(found.id) { mutableStateOf("") }
    Column(Modifier.padding(bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconTap(
                if (model.found.size > 1) R.drawable.ic_arrow_left else R.drawable.ic_x,
                tr(if (model.found.size > 1) "find-back-step" else "common-close"),
                model::back,
            )
            Column(Modifier.weight(1f).padding(start = 4.dp)) {
                Text(found.query, style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(tr("find-releases", "count" to found.rows.size), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            }
            found.show?.let { show -> QuietButton(tr("dl-open-show"), { onShow(show.series) }) }
        }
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
            Row(
                Modifier.weight(1f).height(44.dp).clip(CircleShape).background(c.surfaceContainerHighest).padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.weight(1f), Alignment.CenterStart) {
                    if (word.isEmpty()) Text(tr("find-narrow-placeholder"), style = MaterialTheme.typography.bodyMedium, color = c.outline, maxLines = 1)
                    BasicTextField(
                        word, { word = it }, Modifier.fillMaxWidth(),
                        textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.onSurface), singleLine = true, cursorBrush = SolidColor(c.primary),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { model.narrow(word) }),
                    )
                }
            }
            if (found.best) Pill(tr("find-best-fit"), false, { model.narrow(null) })
        }
    }
}

/** What Get takes and where it sends it: the computer first while there is one, this phone second. */
@Composable
private fun GetBar(model: DownloadsModel, found: Found, more: More?, short: Boolean, get: (Sendable?) -> Unit) {
    val computers = more?.computers.orEmpty()
    val c = MaterialTheme.colorScheme
    val to = model.target(more)
    val count = model.picks.size.takeIf { it > 0 } ?: found.rows.size
    Column(
        Modifier.fillMaxWidth().background(c.surfaceContainer).padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(8.dp),
    ) {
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
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { pills() }
            MainButton(label, { get(to) }, Modifier.fillMaxWidth(), icon = R.drawable.ic_download)
        }
    }
}
