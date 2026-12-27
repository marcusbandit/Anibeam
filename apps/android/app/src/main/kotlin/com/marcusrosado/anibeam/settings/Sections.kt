package com.marcusrosado.anibeam.settings

import android.Manifest
import android.content.Context
import android.os.Build
import android.text.format.DateUtils
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.onboarding.Step
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.shell.EditTabs
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.LookChoice
import com.marcusrosado.anibeam.ui.theme.LookStore
import com.marcusrosado.anibeam.ui.theme.Palette
import com.marcusrosado.anibeam.ui.theme.Themes
import com.marcusrosado.anibeam.ui.theme.hues
import com.marcusrosado.anibeam.ui.theme.marks
import com.marcusrosado.anibeam.ui.theme.theme
import java.util.Locale
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject

private fun size(context: Context, bytes: Long) = Formatter.formatShortFileSize(context, bytes)

private fun gb(gb: Double) = tr("fmt-bytes-gb", "value" to if (gb % 1.0 == 0.0) "${gb.toInt()}" else "%.1f".format(gb))

/** The state a section is in, under its name in the list. */
internal fun status(s: Section, c: Choices, hosts: Hosts?, look: LookChoice?, context: Context): String? = when (s) {
    Section.Computers -> hosts?.computers?.firstOrNull()?.let { tr("common-join-comma", "a" to it.title, "b" to stateWord(it.state)) }
        ?: tr("more-computer-status-none")
    Section.Watching -> qualityWord(c.quality)
    Section.Trackers -> when {
        c.anilist.on && c.mal.on -> tr("more-accounts-syncing-both")
        c.anilist.on -> tr("more-accounts-syncing", "tracker" to tr("tracker-anilist"))
        c.mal.on -> tr("more-accounts-syncing", "tracker" to tr("tracker-mal"))
        else -> tr("more-accounts-none")
    }
    Section.Appearance -> look?.let { lookStatus(it) }
    Section.Notifications -> if (Device.notificationsOn(context)) tr("common-on") else tr("common-off")
    Section.Downloads -> when {
        c.wifiOnly && c.capOn -> tr("more-dl-status-wifi-cap", "cap" to gb(c.capGb))
        c.wifiOnly -> tr("more-dl-status-wifi")
        c.capOn -> tr("more-dl-status-mobile-cap", "cap" to gb(c.capGb))
        else -> tr("more-dl-status-mobile")
    }
    Section.Storage -> tr("disk-storage-line", "used" to size(context, c.episodes + c.imageBytes))
    Section.Backup -> null
    Section.About -> com.marcusrosado.anibeam.BuildConfig.VERSION_NAME
    Section.WhatsNew -> null
}

private fun lookStatus(l: LookChoice) = when (l.mode) {
    0 -> theme(l.dark, true).name
    1 -> theme(l.light, false).name
    else -> tr("more-look-status-phone")
}

private fun stateWord(state: String) = when (state) {
    "online" -> tr("settings-computer-online") // i18n: none
    "unread" -> tr("common-checking") // i18n: none
    "pair" -> tr("settings-computer-pair") // i18n: none
    else -> tr("settings-computer-offline")
}

private val QUALITIES = listOf("Auto", "Original", "P1080", "P720", "P480") // i18n: none

private fun qualityWord(q: String) = when (q) {
    "Auto" -> tr("stream-quality-auto") // i18n: none
    "Original" -> tr("stream-quality-original") // i18n: none
    else -> q.removePrefix("P") + "p" // i18n: none
}

private fun ago(at: Long?) = at?.let { DateUtils.getRelativeTimeSpanString(it * 1000).toString() } ?: tr("tracker-row-never")

// ── Your computers ──

@Composable
internal fun ComputersSection(model: SettingsModel) {
    val hosts by model.hosts.collectAsStateWithLifecycle()
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    val computers = hosts.ready?.computers.orEmpty()
    val nav = LocalNav.current
    Group {
        if (computers.isEmpty()) FactRow(tr("more-computer-status-none"))
        computers.forEach { pc ->
            val facts = listOfNotNull(
                stateWord(pc.state),
                pc.episodes.takeIf { it > 0 }?.let { tr("common-episodes", "count" to it) },
                pc.error.takeIf { pc.state == "offline" }, // i18n: none
            )
            LinkRow(pc.title, { picked = pc.address }, value = facts.joinToString(" · "), icon = R.drawable.ic_monitor) // i18n: none
        }
        LinkRow(tr("onb-computer-add"), { Intro.open(nav, Step.Computer) }, icon = R.drawable.ic_plus)
    }
    computers.firstOrNull { it.address == picked }?.let { pc ->
        Sheet({ picked = null }, pc.title) {
            SheetRow(tr("settings-about-check-now"), {
                picked = null
                model.tryNow()
            }, icon = R.drawable.ic_refresh_cw)
            SheetRow(tr("settings-computer-forget"), {
                picked = null
                model.forget(pc.address)
            }, icon = R.drawable.ic_trash_2, danger = true)
        }
    }
}

// ── Watching ──

/** The languages offered first; the codes subtitle and audio tracks are matched by. */
private val LANGUAGES = listOf("en", "ja", "es", "pt", "fr", "de", "it", "ru", "ko", "zh", "da", "nl", "pl", "ar") // i18n: none

private fun languageName(code: String): String {
    val here = Locale.getDefault()
    return Locale.forLanguageTag(code).getDisplayLanguage(here).replaceFirstChar { it.titlecase(here) }
}

@Composable
internal fun WatchingSection(model: SettingsModel, c: Choices) {
    Group {
        ChoiceRow(tr("more-set-stream-quality"), QUALITIES, c.quality, ::qualityWord, { model.set("quality" to it) })
    }
    Group(tr("settings-playback-languages")) {
        ChoiceRow(
            tr("settings-playback-subtitle-languages"), LANGUAGES, c.subs.firstOrNull() ?: "en", ::languageName, // i18n: none
            { first -> model.set("subs" to listOf(first) + c.subs.filter { it != first }) },
        )
        ChoiceRow(
            tr("settings-playback-audio-languages"), LANGUAGES, c.audio.firstOrNull() ?: "ja", ::languageName, // i18n: none
            { first -> model.set("audio" to listOf(first) + c.audio.filter { it != first }) },
        )
    }
    Group(tr("settings-subtitles-title")) {
        SliderRow(
            tr("settings-subtitles-size"), c.subsScale.toFloat(), 0.5f..2f,
            { model.set("subs_scale" to (Math.round(it * 20) / 20.0)) }, { "%.2f×".format(it) }, // i18n: none
        )
        ChoiceRow(
            tr("settings-subtitles-styled"), listOf("AsScripted", "ScaleOnly", "Force"), c.styled, // i18n: none
            {
                when (it) {
                    "AsScripted" -> tr("settings-subtitles-as-made") // i18n: none
                    "Force" -> tr("settings-subtitles-mine") // i18n: none
                    else -> tr("settings-subtitles-size-only")
                }
            },
            { model.set("styled" to it) },
        )
    }
    Group {
        SwitchRow(tr("settings-playback-skip-intros"), c.skipIntro, { model.set("skip_intro" to it) })
        SwitchRow(tr("settings-playback-skip-outros"), c.skipOutro, { model.set("skip_outro" to it) })
    }
}

// ── Trackers ──

private val TRACKERS = listOf("Anilist", "Mal") // i18n: none

private fun trackerName(t: String) = if (t == "Mal") tr("tracker-mal") else tr("tracker-anilist") // i18n: none

@Composable
internal fun TrackersSection(model: SettingsModel, c: Choices, said: String?, accountsOnly: Boolean = false) {
    val waiting by model.waiting.collectAsStateWithLifecycle()
    var leaving by rememberSaveable { mutableStateOf<String?>(null) }
    Group(tr("settings-accounts-lists")) {
        TRACKERS.forEach { t ->
            val a = c.account(t)
            val state = when {
                t in waiting -> tr("tracker-row-waiting")
                a.on -> tr("tracker-row-connected", "user" to (a.name ?: tr("tracker-row-unknown-user")), "when" to ago(a.synced))
                !a.can -> tr("acct-not-in-build")
                else -> tr("tracker-row-not-connected")
            }
            LinkRow(
                trackerName(t),
                { if (a.on) leaving = t else if (a.can) model.signIn(t) },
                value = state,
                icon = if (a.on) R.drawable.ic_log_out else R.drawable.ic_external_link,
                chevron = false,
            )
        }
    }
    Notice(said)
    leaving?.let { t ->
        Sheet({ leaving = null }, tr("tracker-row-disconnect-question", "name" to trackerName(t))) {
            SheetRow(tr("tracker-row-disconnect"), {
                leaving = null
                model.signOut(t)
            }, icon = R.drawable.ic_log_out, danger = true)
            SheetRow(tr("common-cancel"), { leaving = null })
        }
    }
    if (accountsOnly) return
    if (c.anilist.on || c.mal.on) {
        Group {
            if (c.anilist.on && c.mal.on) {
                ChoiceRow(tr("settings-accounts-main-list"), TRACKERS, c.main, ::trackerName, model::main)
            }
            LinkRow(tr("settings-accounts-sync-now"), model::sync, icon = R.drawable.ic_refresh_cw, chevron = false)
        }
    }
    Group {
        SwitchRow(tr("settings-tracking-update-after-watching"), c.markAfter, { model.set("mark_after" to it) })
        SwitchRow(tr("settings-tracking-show-airing-time"), c.airingTime, { model.set("airing_time" to it) })
        SwitchRow(tr("settings-accounts-move-on-hold"), c.onHold, { model.set("on_hold" to it) })
        if (c.onHold) {
            // The row's title already counts in days
            StepRow(tr("settings-accounts-after-line"), c.onHoldDays, 1..365, { model.set("on_hold_days" to it) }) {
                "$it"
            }
        }
    }
}

// ── Look ──

@Composable
internal fun LookSection(model: SettingsModel, c: Choices) {
    val context = LocalContext.current
    val look = LookStore.choice.collectAsStateWithLifecycle().value ?: LookChoice()
    var editing by rememberSaveable { mutableStateOf(false) }
    Group(tr("settings-appearance-mode")) {
        row("mode") { shapes -> // i18n: none
            SegmentedListItem(shapes = shapes, colors = rowColors()) {
                val words = listOf("look-dark", "look-light", "look-system")
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                    words.forEachIndexed { i, word ->
                        ToggleButton(
                            look.mode == i,
                            { LookStore.pick { it.copy(mode = i) } },
                            Modifier.weight(1f).semantics { role = Role.RadioButton },
                            shapes = when (i) {
                                0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                                words.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                                else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                            },
                        ) { Text(tr(word), maxLines = 1) }
                    }
                }
            }
        }
    }
    if (look.mode != 1) ThemePicker(tr("look-dark-theme"), true, look.dark) { id -> LookStore.pick { it.copy(dark = id) } }
    if (look.mode != 0) ThemePicker(tr("look-light-theme"), false, look.light) { id -> LookStore.pick { it.copy(light = id) } }
    val dark = MaterialTheme.marks.dark
    Group(tr("look-accent")) {
        row("accent") { shapes -> // i18n: none
            SegmentedListItem(shapes = shapes, colors = rowColors()) {
                val base = theme(if (dark) look.dark else look.light, dark)
                FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
                    (listOf(base.accent) + base.hues).forEachIndexed { i, colour ->
                        Swatch(colour, look.accent == i - 1, tr("look-accent")) { LookStore.pick { it.copy(accent = i - 1) } }
                    }
                }
            }
        }
    }
    Group(tr("look-text-size")) {
        row("size") { shapes -> // i18n: none
            SegmentedListItem(shapes = shapes, colors = rowColors()) { TextSizes(look.size) { i -> LookStore.pick { it.copy(size = i) } } }
        }
    }
    var icon by remember { mutableStateOf(Device.icon(context)) }
    Group {
        LanguageRow(model, c)
        ChoiceRow(
            tr("settings-appearance-app-icon"), Device.ICONS.map { it.first }, icon,
            { name -> tr(Device.ICONS.first { it.first == name }.second) },
            {
                Device.pickIcon(context, it)
                icon = it
            },
        )
        LinkRow(tr("nav-edit-tabs"), { editing = true }, icon = R.drawable.ic_pencil)
    }
    if (editing) EditTabs { editing = false }
}

/** The five text sizes, each saying itself in a size of its own. */
@Composable
private fun TextSizes(picked: Int, onPick: (Int) -> Unit) {
    val t = MaterialTheme.typography
    val c = MaterialTheme.colorScheme
    val faces = listOf(t.bodySmall, t.bodyLarge, t.titleLarge, t.headlineSmall, t.headlineMedium)
    val words = listOf("look-size-smaller", "look-size-normal", "look-size-large", "look-size-larger", "look-size-largest")
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        faces.forEachIndexed { i, face ->
            val on = i == picked
            val word = tr(words[i])
            Surface(
                selected = on,
                onClick = { onPick(i) },
                modifier = Modifier.weight(1f).height(64.dp).semantics { contentDescription = word; role = Role.RadioButton },
                shape = MaterialTheme.shapes.large,
                color = if (on) c.secondaryContainer else c.surfaceContainerHighest,
                border = if (on) BorderStroke(2.dp, c.primary) else null,
            ) {
                Box(contentAlignment = Alignment.Center) { Text("Aa", style = face, maxLines = 1) } // i18n: none
            }
        }
    }
}

internal fun GroupScope.LanguageRow(model: SettingsModel, c: Choices) = row("language") { shapes -> // i18n: none
    val context = LocalContext.current
    val codes = c.languages.map { it.code }
    val picked = (if (Device.perAppLanguage) Device.appLanguage(context, codes) else "").ifEmpty { c.language }
    var open by rememberSaveable { mutableStateOf(false) }
    val word = { code: String -> if (code.isEmpty()) tr("lang-follow-phone") else c.languages.firstOrNull { it.code == code }?.name ?: code }
    SegmentedListItem(
        onClick = { open = true },
        shapes = shapes,
        supportingContent = { Text(word(picked)) },
        colors = rowColors(),
    ) { Text(tr("settings-appearance-language")) }
    if (open) {
        Sheet({ open = false }, tr("settings-appearance-language")) {
            (listOf("") + codes).forEach { code ->
                SheetRow(word(code), {
                    open = false
                    model.speak(context, code)
                }, on = code == picked)
            }
        }
    }
}

@Composable
private fun ThemePicker(title: String, dark: Boolean, picked: String, onPick: (String) -> Unit) {
    val now = theme(picked, dark).id
    Group(title) {
        row("themes") { shapes -> // i18n: none
            SegmentedListItem(shapes = shapes, colors = rowColors()) {
                BoxWithConstraints {
                    val across = ((maxWidth + 10.dp) / 106.dp).toInt().coerceAtLeast(2)
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Themes.filter { it.dark == dark }.chunked(across).forEach { line ->
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                line.forEach { p -> ThemeTile(p, p.id == now, Modifier.weight(1f)) { onPick(p.id) } }
                                repeat(across - line.size) { Spacer(Modifier.weight(1f)) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** A theme as it looks: its ground, its text, its accent. Its colours are the theme's own, shown. */
@Composable
private fun ThemeTile(p: Palette, on: Boolean, modifier: Modifier, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(modifier, Arrangement.spacedBy(6.dp)) {
        Surface(
            selected = on,
            onClick = onTap,
            modifier = Modifier.fillMaxWidth().height(60.dp).semantics { role = Role.RadioButton },
            shape = MaterialTheme.shapes.medium,
            color = p.ground,
            contentColor = p.text,
            border = if (on) BorderStroke(3.dp, c.primary) else BorderStroke(1.dp, c.outlineVariant),
        ) {
            Box(Modifier.padding(10.dp)) {
                Text("Aa", style = MaterialTheme.typography.titleMedium) // i18n: none
                Row(Modifier.align(Alignment.BottomEnd), Arrangement.spacedBy(4.dp)) {
                    listOf(p.accent, p.green, p.red).forEach { Surface(Modifier.size(10.dp), CircleShape, it) {} }
                }
            }
        }
        Text(
            p.name,
            style = if (on) MaterialTheme.typography.labelMedium else MaterialTheme.typography.bodySmall,
            color = if (on) c.onSurface else c.onSurfaceVariant, maxLines = 2,
        )
    }
}

@Composable
private fun Swatch(colour: Color, on: Boolean, name: String, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Surface(
        selected = on,
        onClick = onTap,
        modifier = Modifier.size(48.dp).semantics { contentDescription = name; role = Role.RadioButton },
        shape = CircleShape,
        color = c.surfaceContainer,
        border = if (on) BorderStroke(2.dp, c.onSurface) else null,
    ) {
        Box(Modifier.padding(6.dp)) { Surface(Modifier.matchParentSize(), CircleShape, colour) {} }
    }
}

// ── Notifications ──

@Composable
internal fun NotificationsSection() {
    val context = LocalContext.current
    var on by remember { mutableStateOf(Device.notificationsOn(context)) }
    var asked by rememberSaveable { mutableStateOf(false) }
    // Android's answer, or its settings page, comes back here
    LifecycleResumeEffect(Unit) {
        on = Device.notificationsOn(context)
        onPauseOrDispose {}
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        asked = true
        on = granted
    }
    Group {
        LinkRow(
            if (on || asked || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) tr("notify-row-open-settings") else tr("notify-row-allow"),
            {
                if (!on && !asked && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) ask.launch(Manifest.permission.POST_NOTIFICATIONS)
                else context.startActivity(Device.notificationSettings(context))
            },
            value = if (on) tr("common-on") else tr("common-off"),
            icon = R.drawable.ic_bell,
        )
    }
}

// ── Downloads ──

@Composable
internal fun DownloadsSection(model: SettingsModel, c: Choices) {
    NetworkRow(model, c)
    NetCheckGroup()
    CapRows(model, c)
    Group {
        SwitchRow(tr("settings-downloads-to-computer"), c.toComputer, { model.set("to_computer" to it) })
    }
    val r = c.rolling
    Group(tr("more-set-rolling")) {
        SwitchRow(tr("more-roll-big"), r.big, { model.set("rolling" to r.copy(big = it)) })
        StepRow(tr("more-roll-ahead"), r.ahead, 1..48, { model.set("rolling" to r.copy(ahead = it)) })
        StepRow(tr("more-roll-over"), r.over, 2..200, { model.set("rolling" to r.copy(over = it)) })
        ChoiceRow(
            tr("more-roll-watched"), listOf(true, false), r.deleteWatched,
            { if (it) tr("more-roll-delete") else tr("more-roll-keep-all") },
            { model.set("rolling" to r.copy(deleteWatched = it)) },
        )
        if (r.deleteWatched) StepRow(tr("more-roll-behind"), r.keepWatched, 0..12, { model.set("rolling" to r.copy(keepWatched = it)) })
    }
}

/** Wi-Fi only, or mobile data too: leaving Wi-Fi only asks first, as an episode is big. */
@Composable
internal fun NetworkRow(model: SettingsModel, c: Choices) {
    var asking by remember { mutableStateOf(false) }
    Group {
        ChoiceRow(
            tr("more-network"), listOf(true, false), c.wifiOnly,
            { if (it) tr("more-network-wifi") else tr("more-network-mobile") },
            { if (it) model.set("wifi_only" to true) else if (c.wifiOnly) asking = true },
        )
    }
    if (asking) {
        Sheet({ asking = false }, tr("app-mobile-title")) {
            SheetRow(tr("app-mobile-keep"), { asking = false })
            SheetRow(tr("app-mobile-use"), {
                asking = false
                model.set("wifi_only" to false)
            })
        }
    }
}

/** The storage cap, and how far it goes: up to all the phone could hold. */
@Composable
internal fun CapRows(model: SettingsModel, c: Choices) {
    val free by model.free.collectAsStateWithLifecycle()
    Group {
        SwitchRow(tr("more-set-storage-cap"), c.capOn, { model.set("cap_on" to it) })
        if (c.capOn) {
            // What is free and what the episodes take now
            val most = (((free ?: 0L) + c.episodes) / 1e9).coerceIn(minOf(c.capGb.coerceAtLeast(20.0), 4000.0), 4000.0).toFloat()
            SliderRow("", c.capGb.toFloat(), 1f..most, { model.set("cap_gb" to it.toDouble()) }, { gb(snapCap(it)) })
        }
    }
}

/** As the core snaps a slid cap: half gigabytes up to 100, whole ones past it. */
internal fun snapCap(gb: Float): Double = if (gb < 100f) Math.round(gb.coerceAtLeast(1f) * 2) / 2.0 else Math.round(gb).toDouble()

// ── Storage ──

@Composable
internal fun StorageSection(model: SettingsModel, c: Choices, said: String?) {
    val context = LocalContext.current
    val free by model.free.collectAsStateWithLifecycle()
    var clearing by rememberSaveable { mutableStateOf(false) }
    Group {
        FactRow(
            tr("disk-on-phone"),
            free?.let { tr("disk-storage-line-free", "used" to size(context, c.episodes), "free" to size(context, it)) }
                ?: tr("disk-storage-line", "used" to size(context, c.episodes)),
        )
    }
    Group {
        FactRow(
            tr("backup-images-title"),
            if (c.images == 0L) tr("backup-images-none")
            else tr("backup-images-line", "size" to size(context, c.imageBytes), "count" to c.images),
        )
        if (c.images > 0) LinkRow(tr("common-clear"), { clearing = true }, icon = R.drawable.ic_trash_2, danger = true, chevron = false)
    }
    Notice(said)
    if (clearing) {
        Sheet({ clearing = false }, tr("backup-images-question", "count" to c.images)) {
            SheetRow(tr("common-clear"), {
                clearing = false
                model.clearImages()
            }, icon = R.drawable.ic_trash_2, danger = true)
            SheetRow(tr("backup-keep"), { clearing = false })
        }
    }
}

// ── Backup ──

@Composable
internal fun BackupSection(model: SettingsModel, said: String?) {
    var private by rememberSaveable { mutableStateOf(false) }
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { model.backUp(it, private) }
    }
    val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let(model::restore)
    }
    Group {
        LinkRow(tr("backup-export"), { save.launch("anibeam-backup.json") }, icon = R.drawable.ic_file_down, chevron = false) // i18n: none
        SwitchRow(tr("backup-private"), private, { private = it })
    }
    Group {
        LinkRow(tr("backup-restore"), { open.launch(arrayOf("application/json", "application/octet-stream", "text/plain")) }, icon = R.drawable.ic_file_up, chevron = false) // i18n: none
    }
    Notice(said)
}

// ── About ──

@Composable
internal fun AboutSection(model: SettingsModel, c: Choices, said: String?, go: (Section) -> Unit) {
    val nav = LocalNav.current
    val update by model.update.collectAsStateWithLifecycle()
    val saveLog = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        uri?.let(model::saveLog)
    }
    LaunchedEffect(Unit) { if (Device.asksForUpdates && update == null) model.checkUpdate(c.nightly) }
    Group {
        FactRow(tr("settings-about-version"), com.marcusrosado.anibeam.BuildConfig.VERSION_NAME)
        LinkRow(tr("settings-about-whats-new"), { nav.open(Route.Settings(Section.WhatsNew.key)) }, dot = c.news)
        LinkRow(tr("settings-about-run-setup"), { nav.open(Route.Onboarding) })
    }
    if (Device.asksForUpdates) {
        Group {
            ChoiceRow(
                tr("settings-about-updates"), listOf(false, true), c.nightly,
                { if (it) tr("settings-about-nightly") else tr("settings-about-stable") },
                {
                    model.set("nightly" to it)
                    model.checkUpdate(it)
                },
            )
            when (val u = update) {
                is Load.Ready -> u.value?.let { offer ->
                    LinkRow(tr("more-update-out", "version" to offer.version), { model.open(offer.url) }, icon = R.drawable.ic_download, dot = true)
                } ?: LinkRow(tr("update-notice-up-to-date"), { model.checkUpdate(c.nightly) }, icon = R.drawable.ic_refresh_cw, chevron = false)
                is Load.Failed -> LinkRow(tr("settings-about-check-now"), { model.checkUpdate(c.nightly) }, value = u.message, icon = R.drawable.ic_refresh_cw, chevron = false)
                Load.Waiting, null -> FactRow(tr("common-checking"))
            }
        }
    }
    Group(tr("settings-privacy-title")) {
        SwitchRow(tr("settings-about-usage"), c.usage, { model.set("usage" to it) })
        LinkRow(tr("settings-about-privacy-policy"), { model.open(Device.PRIVACY) }, icon = R.drawable.ic_shield_check, chevron = false)
        LinkRow(tr("more-activity"), { nav.open(Route.Activity) }, icon = R.drawable.ic_logs)
        LinkRow(tr("settings-about-save-log"), { saveLog.launch("anibeam-log.txt") }, icon = R.drawable.ic_file_down, chevron = false) // i18n: none
    }
    Notice(said)
    Group(tr("settings-about-credits")) {
        FactRow(tr("about-ratings"), tr("about-ratings-credit"))
        FactRow(tr("about-tmdb"), tr("about-tmdb-credit"))
    }
}

// ── What's new ──

@Immutable
@Serializable
private data class Notes(val line: String = "", val above: Int = 0, val versions: List<Version> = emptyList()) {
    @Immutable
    @Serializable
    data class Version(val version: String, val title: String = "", val day: String = "", val lit: Boolean = true, val blocks: List<Block> = emptyList())

    @Immutable
    @Serializable
    data class Block(val kind: String, val text: String = "", val items: List<Item> = emptyList())

    @Immutable
    @Serializable
    data class Item(val lead: String = "", val body: String = "")
}

@Serializable
private class NotesAsk(val version: String)

@Serializable
private class News(val news: Boolean = false)

/**
 * This version's notes are not read yet: the app opens What's new once at its start. They
 * count as read from here, so a page left before they load does not open again.
 */
suspend fun takeNews(core: com.marcusrosado.anibeam.core.Core): Boolean {
    val version = com.marcusrosado.anibeam.BuildConfig.VERSION_NAME
    val news = runCatching { core.view<NotesAsk, News>("news", NotesAsk(version)).news }.getOrDefault(false)
    if (news) runCatching { core.view<JsonObject, JsonElement>("settings-set", buildJsonObject { put("read_notes", JsonPrimitive(version)) }) }
    return news
}

@Composable
internal fun WhatsNewSection(model: SettingsModel) {
    val core = LocalCore.current
    val notes by produceState<Notes?>(null) {
        value = runCatching { core.view<NotesAsk, Notes>("whats-new", NotesAsk(com.marcusrosado.anibeam.BuildConfig.VERSION_NAME)) }.getOrNull()
        model.readNotes()
    }
    val c = MaterialTheme.colorScheme
    notes?.versions?.forEachIndexed { i, v ->
        val ink = if (v.lit) c.onSurface else c.onSurfaceVariant
        Column(Modifier.padding(bottom = 24.dp), Arrangement.spacedBy(10.dp)) {
            Text(listOf(v.version, v.title).filter { it.isNotEmpty() }.joinToString(" · "), style = MaterialTheme.typography.headlineSmall, color = ink) // i18n: none
            if (v.day.isNotEmpty()) Text(v.day, style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            v.blocks.forEach { b ->
                when (b.kind) {
                    "heading" -> Text(b.text, style = MaterialTheme.typography.titleSmall, color = ink) // i18n: none
                    "list" -> b.items.forEach { item -> // i18n: none
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Box(Modifier.padding(top = 8.dp).size(5.dp).clip(CircleShape).background(c.primary))
                            Text(
                                androidx.compose.ui.text.buildAnnotatedString {
                                    if (item.lead.isNotEmpty()) {
                                        pushStyle(androidx.compose.ui.text.SpanStyle(fontWeight = FontWeight.SemiBold))
                                        append(item.lead + ". ") // i18n: none
                                        pop()
                                    }
                                    append(item.body)
                                },
                                style = MaterialTheme.typography.bodyMedium, color = ink,
                            )
                        }
                    }
                    else -> Text(b.text, style = MaterialTheme.typography.bodyMedium, color = ink)
                }
            }
        }
        if (i + 1 == notes?.above && !notes?.line.isNullOrEmpty()) {
            Text(notes!!.line, Modifier.padding(bottom = 24.dp), style = MaterialTheme.typography.titleSmall, color = c.primary)
        }
    }
    if (notes != null) {
        Group {
            LinkRow(tr("notes-github"), { model.open(Device.CHANGELOG) }, icon = R.drawable.ic_external_link, chevron = false)
        }
    }
}
