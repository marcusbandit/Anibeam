package com.marcusrosado.anibeam.settings

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.LookStore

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

/**
 * Settings: the sections as one list, and the one open beside it, either side of a seam that
 * is there. A phone held upright shows one at a time, a section opening over the list.
 */
@Composable
fun SettingsPage(section: String) {
    val core = LocalCore.current
    val context = LocalContext.current.applicationContext
    val model = viewModel { SettingsModel(core, context, BuildConfig.VERSION_NAME) }
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    LaunchedEffect(model) { model.opens.collect { runCatching { uri.openUri(it) } } }

    val open = Section.of(section)
    // The bar names the section a phone held upright shows alone
    val alone = stacked(LocalPosture.current)
    PageFrame(tr(if (alone && open != null) open.word else "settings-title")) {
        val posture = LocalPosture.current
        val one = stacked(posture)
        // Side by side, the first section is open from the start
        val shown = open ?: Section.Computers.takeUnless { one }
        val go = { to: Section ->
            val here = nav.here
            if (!one && here is Route.Settings && here.section.isNotEmpty()) nav.swap(Route.Settings(to.key))
            else nav.open(Route.Settings(to.key))
        }
        Panes(
            posture, LocalPageInsets.current, Modifier.fillMaxSize(),
            // Each pane is always there, empty or not, as Panes lays out two
            side = { pad ->
                // Upright, the list is a page of its own and gives way to the section opened over it
                Box {
                    if (!one || open == null) {
                        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(pad).padding(16.dp, 8.dp, 16.dp, 24.dp)) {
                            Sections(model, shown.takeUnless { one }, go)
                        }
                    }
                }
            },
            main = { pad ->
                Box {
                    if (shown != null) {
                        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(pad).padding(16.dp, 8.dp, 16.dp, 24.dp)) {
                            Column(Modifier.widthIn(max = 720.dp).fillMaxWidth().align(Alignment.CenterHorizontally)) {
                                if (!one) SectionHead(tr(shown.word), Modifier.padding(start = 16.dp, bottom = 8.dp))
                                SectionBody(model, shown, go)
                            }
                        }
                    }
                }
            },
        )
    }
}

/** The list of sections, each with the state it is in; the open one marked beside it. */
@Composable
private fun Sections(model: SettingsModel, shown: Section?, go: (Section) -> Unit) {
    val load by model.choices.collectAsStateWithLifecycle()
    val hosts by model.hosts.collectAsStateWithLifecycle()
    val update by model.update.collectAsStateWithLifecycle()
    val look by LookStore.choice.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val choices = load.ready
    (load as? Load.Failed)?.let { Empty(it.message) }
    val listed = Section.entries.filter { it.listed }
    // What's new opens from About, which stays marked
    val marked = if (shown == Section.WhatsNew) Section.About else shown
    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
        listed.forEachIndexed { i, s ->
            val state = choices?.let { status(s, it, hosts.ready, look, context) }
            val dot = s == Section.About && choices != null && (choices.news || update?.ready != null)
            SegmentedListItem(
                selected = s == marked,
                onClick = { go(s) },
                shapes = ListItemDefaults.segmentedShapes(i, listed.size),
                leadingContent = { Glyph(s.icon) },
                supportingContent = state?.takeIf { it.isNotEmpty() }?.let { { Text(it, maxLines = 1, overflow = TextOverflow.Ellipsis) } },
                trailingContent = if (dot) ({ Badge() }) else null,
                colors = ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
            ) { Text(tr(s.word)) }
        }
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
