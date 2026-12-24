package com.marcusrosado.anibeam.settings

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.ui.theme.LookStore
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.library.SearchField
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.PageHead
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Posture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type

/** Settings' sections, computers first, by the key `Route.Settings` names them with. */
enum class Section(val key: String, val word: String, @param:DrawableRes val icon: Int, val listed: Boolean = true) {
    Computers("computers", "settings-computers", R.drawable.ic_monitor), // i18n: none
    Watching("watching", "settings-watching", R.drawable.ic_play), // i18n: none
    Trackers("trackers", "settings-tracking-title", R.drawable.ic_user_check), // i18n: none
    Appearance("look", "settings-appearance-title", R.drawable.ic_palette), // i18n: none
    Notifications("notifications", "onb-notify-title", R.drawable.ic_bell), // i18n: none
    Downloads("downloads", "settings-downloads-title", R.drawable.ic_download), // i18n: none
    Storage("storage", "more-storage", R.drawable.ic_hard_drive), // i18n: none
    Backup("backup", "backup-title", R.drawable.ic_archive), // i18n: none
    About("about", "settings-about-title", R.drawable.ic_info), // i18n: none
    WhatsNew("whats-new", "settings-about-whats-new", R.drawable.ic_info, listed = false); // i18n: none

    companion object {
        fun of(key: String) = entries.firstOrNull { it.key == key }
    }
}

/** How the two panes share the page. */
@Immutable
private sealed interface Split {
    /** One pane at a time, the phone held flat. */
    data object One : Split

    /** Side by side: the list ends at [listEnd] and the section starts at [detailStart]. */
    data class Side(val listEnd: Dp, val detailStart: Dp) : Split

    /** Bent like a laptop: the list above the seam, the section below it. */
    data class Stack(val listEnd: Dp, val detailStart: Dp) : Split
}

private fun split(p: Posture): Split {
    val seam = p.seam
    return when {
        seam != null && seam.upright -> Split.Side(seam.from, seam.to)
        seam != null -> Split.Stack(seam.from, seam.to)
        p.wide || p.page >= 720.dp -> Split.Side(minOf(380.dp, p.page * 0.42f), minOf(380.dp, p.page * 0.42f))
        else -> Split.One
    }
}

/** Settings: the sections on one side and the one open on the other, or one at a time on a flat phone. */
@Composable
fun SettingsPage(section: String) {
    val core = LocalCore.current
    val context = LocalContext.current.applicationContext
    val model = viewModel { SettingsModel(core, context, BuildConfig.VERSION_NAME) }
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    LaunchedEffect(model) { model.opens.collect { runCatching { uri.openUri(it) } } }

    val posture = LocalPosture.current
    val split = split(posture)
    val open = Section.of(section)
    // On a flat phone the last section stays while it slides away; side by side the first is open from the start
    var last by remember { mutableStateOf(open) }
    SideEffect { if (open != null) last = open }
    val shown = open ?: if (split == Split.One) last else Section.Computers
    val go = { to: Section ->
        val here = nav.here
        if (split != Split.One && here is Route.Settings && here.section.isNotEmpty()) nav.swap(Route.Settings(to.key))
        else nav.open(Route.Settings(to.key))
    }

    Panes(
        split,
        detailShown = open != null,
        list = { insets ->
            var query by rememberSaveable { mutableStateOf("") }
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(insets).padding(horizontal = 12.dp)) {
                PageHead(tr("settings-title"))
                SearchField(query, { query = it }, tr("more-search"), Modifier.fillMaxWidth().padding(bottom = 12.dp))
                if (query.isBlank()) Sections(model, shown.takeIf { split != Split.One }, go)
                else Hits(model, query, go)
            }
        },
        detail = { insets ->
            if (shown != null) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(insets).padding(horizontal = 16.dp)) {
                    if (split == Split.One || shown == Section.WhatsNew) PageHead(tr(shown.word))
                    else SectionHead(tr(shown.word), Modifier.padding(top = 8.dp, bottom = 8.dp))
                    Column(Modifier.widthIn(max = 720.dp).align(Alignment.CenterHorizontally)) {
                        SectionBody(model, shown, go)
                    }
                    Spacer(Modifier.height(24.dp))
                }
            }
        },
    )
}

/** The list and the open section, laid out by [split]. Both are always there, so holding the phone otherwise only moves them. */
@Composable
private fun Panes(
    split: Split,
    detailShown: Boolean,
    list: @Composable (PaddingValues) -> Unit,
    detail: @Composable (PaddingValues) -> Unit,
) {
    val insets = LocalPageInsets.current
    val ltr = LayoutDirection.Ltr
    val start = insets.calculateStartPadding(ltr)
    val end = insets.calculateEndPadding(ltr)
    val top = insets.calculateTopPadding()
    val bottom = insets.calculateBottomPadding()
    // A flat phone slides the section in over the list
    val over by animateFloatAsState(if (detailShown) 1f else 0f, tween(320, easing = CubicBezierEasing(0.2f, 0f, 0f, 1f)), label = "over")
    val listInsets = when (split) {
        Split.One -> insets
        is Split.Side -> PaddingValues(start = start, top = top, bottom = bottom)
        is Split.Stack -> PaddingValues(start = start, end = end, top = top)
    }
    val detailInsets = when (split) {
        Split.One -> insets
        is Split.Side -> PaddingValues(end = end, top = top, bottom = bottom)
        is Split.Stack -> PaddingValues(start = start, end = end, bottom = bottom, top = 8.dp)
    }
    val c = Look.colors
    Layout(
        contents = listOf<@Composable () -> Unit>(
            { Box(Modifier.background(c.ground).hiddenIf(split == Split.One && detailShown)) { list(listInsets) } },
            { Box(Modifier.background(c.ground).hiddenIf(split == Split.One && !detailShown)) { detail(detailInsets) } },
        ),
        modifier = Modifier.fillMaxSize(),
    ) { (listPane, detailPane), box ->
        val w = box.maxWidth
        val h = box.maxHeight
        fun fixed(width: Int, height: Int) = Constraints.fixed(width.coerceAtLeast(0), height.coerceAtLeast(0))
        when (split) {
            Split.One -> {
                val l = listPane.first().measure(fixed(w, h))
                val d = detailPane.first().measure(fixed(w, h))
                layout(w, h) {
                    l.place((-w * 0.25f * over).toInt(), 0)
                    d.place((w * (1 - over)).toInt(), 0)
                }
            }
            is Split.Side -> {
                val at = split.listEnd.roundToPx()
                val from = split.detailStart.roundToPx()
                val l = listPane.first().measure(fixed(at, h))
                val d = detailPane.first().measure(fixed(w - from, h))
                layout(w, h) {
                    l.place(0, 0)
                    d.place(from, 0)
                }
            }
            is Split.Stack -> {
                val at = split.listEnd.roundToPx()
                val from = split.detailStart.roundToPx()
                val l = listPane.first().measure(fixed(w, at))
                val d = detailPane.first().measure(fixed(w, h - from))
                layout(w, h) {
                    l.place(0, 0)
                    d.place(0, from)
                }
            }
        }
    }
}

/** A pane slid out of sight is out of reach too, for touch and for TalkBack. */
private fun Modifier.hiddenIf(hidden: Boolean) = if (hidden) clearAndSetSemantics {} else this

/** The list of sections, each with the state it is in. */
@Composable
private fun ColumnScope.Sections(model: SettingsModel, shown: Section?, go: (Section) -> Unit) {
    val load by model.choices.collectAsStateWithLifecycle()
    val hosts by model.hosts.collectAsStateWithLifecycle()
    val update by model.update.collectAsStateWithLifecycle()
    val look by LookStore.choice.collectAsStateWithLifecycle()
    val choices = load.ready
    if (load is Load.Failed) Empty((load as Load.Failed).message)
    Section.entries.filter { it.listed }.forEach { s ->
        val state = choices?.let { status(s, it, hosts.ready, look, LocalContext.current) }
        val dot = s == Section.About && choices != null && (choices.news || update?.ready != null)
        SectionRow(s, state, s == shown, dot) { go(s) }
    }
}

/** What a search finds, each with the section it is in; a tap opens that section. */
@Composable
private fun Hits(model: SettingsModel, query: String, go: (Section) -> Unit) {
    // The last hits stay while the next are read, so typing does not flicker
    val hits by produceState<List<SettingHit>?>(null, query) { value = model.find(query) }
    val now = hits ?: return
    if (now.isEmpty()) Empty(tr("more-search-none"))
    now.forEach { hit ->
        val s = Section.of(hit.section) ?: return@forEach
        HitRow(hit.label, s) { go(s) }
    }
}

@Composable
private fun HitRow(label: String, s: Section, onTap: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().clip(Corner.row).clickable(role = Role.Button, onClick = onTap)
            .heightIn(min = 60.dp).padding(horizontal = 12.dp, vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Glyph(s.icon, tint = c.dim)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(label, style = Type.strong, color = c.text)
            Text(tr(s.word), style = Type.ledger, color = c.dim, maxLines = 1)
        }
    }
}

@Composable
private fun SectionRow(s: Section, state: String?, on: Boolean, dot: Boolean, onTap: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().clip(Corner.row)
            .background(if (on) c.accentSoft else c.ground)
            .semantics { selected = on }
            .clickable(role = Role.Tab, onClick = onTap)
            .heightIn(min = 60.dp).padding(horizontal = 12.dp, vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Glyph(s.icon, tint = if (on) c.accentInk else c.dim)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(tr(s.word), style = Type.strong, color = c.text)
            if (!state.isNullOrEmpty()) Text(state, style = Type.ledger, color = c.dim, maxLines = 1)
        }
        if (dot) Box(Modifier.size(8.dp).clip(CircleShape).background(c.accent))
    }
}

/** One section's rows. */
@Composable
private fun SectionBody(model: SettingsModel, s: Section, go: (Section) -> Unit) {
    val load by model.choices.collectAsStateWithLifecycle()
    val notice by model.notice.collectAsStateWithLifecycle()
    when (val now = load) {
        Load.Waiting -> Unit
        is Load.Failed -> Empty(now.message)
        is Load.Ready -> {
            val c = now.value
            val said = notice?.takeIf { it.first == s.key || it.first.isEmpty() }?.second
            run {
                when (s) {
                    Section.Computers -> ComputersSection(model)
                    Section.Watching -> WatchingSection(model, c)
                    Section.Trackers -> TrackersSection(model, c, said)
                    Section.Appearance -> LookSection(model, c)
                    Section.Notifications -> NotificationsSection()
                    Section.Downloads -> DownloadsSection(model, c)
                    Section.Storage -> StorageSection(model, c, said)
                    Section.Backup -> BackupSection(model, said)
                    Section.About -> AboutSection(model, c, said, go)
                    Section.WhatsNew -> WhatsNewSection(model)
                }
            }
        }
    }
}
