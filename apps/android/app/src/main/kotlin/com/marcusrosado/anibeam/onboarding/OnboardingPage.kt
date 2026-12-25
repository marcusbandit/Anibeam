package com.marcusrosado.anibeam.onboarding

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.toShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.settings.CapRows
import com.marcusrosado.anibeam.settings.Group
import com.marcusrosado.anibeam.settings.LanguageRow
import com.marcusrosado.anibeam.settings.NetworkRow
import com.marcusrosado.anibeam.settings.Notice
import com.marcusrosado.anibeam.settings.NotificationsSection
import com.marcusrosado.anibeam.settings.SettingsModel
import com.marcusrosado.anibeam.settings.TrackersSection
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.Progress
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Posture
import com.marcusrosado.anibeam.ui.theme.marks

/** The steps, one idea each. Every one after the first can be skipped. */
enum class Step(@param:DrawableRes val icon: Int) {
    Welcome(R.drawable.ic_glyph_mono), Language(R.drawable.ic_captions), Computer(R.drawable.ic_monitor),
    Lists(R.drawable.ic_user_check), Downloads(R.drawable.ic_download), Sources(R.drawable.ic_rss),
    Notifications(R.drawable.ic_bell),
}

/** The one main thing the foot of a step offers. */
private class Main(val word: String, val enabled: Boolean = true, val onTap: () -> Unit)

/**
 * The introduction: what Anibeam gives, then the language, a computer, a list, how to
 * download, a search source and notifications. Shown at the first start and from Settings
 * again, with a way out from its first page. Each step is what it shows and what it asks:
 * flat, one over the other; bent or on its side, one half each, so nothing crosses the seam.
 */
@Composable
fun OnboardingPage() {
    val core = LocalCore.current
    val context = LocalContext.current.applicationContext
    val model = viewModel { OnboardingModel(core) }
    val settings = viewModel { SettingsModel(core, context, BuildConfig.VERSION_NAME) }
    val sources = viewModel { SourcesModel(core) }
    val nav = LocalNav.current
    // Opened at a later step, Back from there returns to where it was opened
    val start = rememberSaveable { Intro.takeStart() }
    var step by rememberSaveable { mutableIntStateOf(start) }
    // Kept above the steps, so a refused code goes back to the address as typed
    var typed by rememberSaveable { mutableStateOf("") }
    val close = {
        model.finish()
        nav.back()
    }
    // Back goes a step back, and from the first one leaves as the close button does
    BackHandler { if (step > start) step-- else close() }
    // Signing in to a list opens the tracker's page in the browser
    val uri = LocalUriHandler.current
    LaunchedEffect(settings) { settings.opens.collect { runCatching { uri.openUri(it) } } }
    val last = step == Step.entries.lastIndex
    val link by model.link.collectAsStateWithLifecycle()
    val choices by settings.choices.collectAsStateWithLifecycle()
    val notice by settings.notice.collectAsStateWithLifecycle()
    val ready by sources.ready.collectAsStateWithLifecycle()
    val now = Step.entries[step]
    val next: () -> Unit = { if (last) close() else step++ }
    // A step done goes on; one not done offers its own action, or only to skip it
    val done = when (now) {
        Step.Welcome, Step.Language, Step.Downloads, Step.Notifications -> true
        Step.Computer -> link is Link.Linked
        Step.Lists -> choices.ready?.let { it.anilist.on || it.mal.on } == true
        Step.Sources -> ready > 0
    }
    val l = link
    val main = when {
        done -> Main(tr(if (last) "onboarding-get-started" else "onboarding-continue"), onTap = next)
        now == Step.Computer && l is Link.Code -> Main(tr("pair-trust")) { model.trust(true) }
        now == Step.Computer && (l is Link.Typing || l == Link.Asking) ->
            Main(tr(if (l == Link.Asking) "pair-asking" else "pair-start"), l != Link.Asking) { model.connect(typed) }
        else -> null
    }
    val quiet: Pair<String, () -> Unit>? = when {
        done -> null
        now == Step.Computer && l is Link.Code -> tr("pair-ask-refuse") to { model.trust(false) }
        else -> tr("onboarding-skip-step") to next
    }
    val bar = Step.entries.size
    val at by animateFloatAsState((step + 1f) / bar, MaterialTheme.motionScheme.defaultEffectsSpec(), label = "steps") // i18n: none
    Frame(
        top = {
            Row(Modifier.fillMaxWidth().heightIn(min = 56.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                if (step > start) IconTap(R.drawable.ic_arrow_left, tr("common-back"), { step-- })
                Progress(at, Modifier.weight(1f).padding(horizontal = if (step > start) 0.dp else 12.dp))
                IconTap(R.drawable.ic_x, tr("common-close"), close)
            }
        },
        hero = { Hero(now) },
        shown = {
            when (now) {
                Step.Welcome -> Welcome(model)
                Step.Computer -> ComputerShown(model)
                Step.Lists -> Title(tr("onboarding-title-lists"))
                Step.Notifications -> Title(tr("onb-notify-title"))
                Step.Language -> Title(tr("onb-language-title"))
                Step.Downloads -> Title(tr("settings-downloads-title"))
                Step.Sources -> SourcesShown(sources)
            }
        },
        asked = {
            when (now) {
                Step.Welcome -> Unit
                Step.Computer -> ComputerAsked(model, typed) { typed = it }
                Step.Lists -> choices.ready?.let {
                    TrackersSection(settings, it, notice?.takeIf { n -> n.first == "trackers" }?.second, accountsOnly = true) // i18n: none
                }
                Step.Notifications -> NotificationsSection()
                Step.Language -> {
                    choices.ready?.let { Group { LanguageRow(settings, it) } }
                    Said(settings)
                }
                Step.Downloads -> {
                    choices.ready?.let {
                        NetworkRow(settings, it)
                        CapRows(settings, it)
                    }
                    Said(settings)
                }
                Step.Sources -> SourcesAsked(sources)
            }
        },
        foot = {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                quiet?.let { (word, onTap) ->
                    TextButton(onTap, Modifier.heightIn(min = 48.dp)) { Text(word, maxLines = 2) }
                }
                Spacer(Modifier.weight(1f))
                main?.let { MainButton(it.word, it.onTap, Modifier.widthIn(min = 160.dp), enabled = it.enabled) }
            }
        },
    )
}

/** What went wrong with a change on a step, as Settings says it. */
@Composable
private fun Said(settings: SettingsModel) {
    val notice by settings.notice.collectAsStateWithLifecycle()
    Notice(notice?.takeIf { it.first != "trackers" }?.second) // i18n: none
}

/** How a step's two parts share the screen. */
private enum class Lay { Column, Beside, Above }

private fun lay(p: Posture): Lay {
    val seam = p.seam
    return when {
        seam != null && seam.upright -> Lay.Beside
        seam != null -> Lay.Above
        p.short -> Lay.Beside
        else -> Lay.Column
    }
}

/** How wide a step reads at most, in one column or in its half. */
private val MOST = 560.dp

/**
 * A step's frame, one tree in every posture. Flat, the bar, what the step shows, then what it
 * asks with its buttons at the foot; bent or on its side, what it shows on one half and what
 * it asks on the other. Only where the parts sit changes, and it slides.
 */
@Composable
private fun Frame(
    top: @Composable () -> Unit,
    hero: @Composable () -> Unit,
    shown: @Composable ColumnScope.() -> Unit,
    asked: @Composable ColumnScope.() -> Unit,
    foot: @Composable () -> Unit,
) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val lay = lay(posture)
    val seam = posture.seam
    val ltr = LayoutDirection.Ltr
    val start = insets.calculateStartPadding(ltr)
    val end = insets.calculateEndPadding(ltr)
    val topBar = insets.calculateTopPadding()
    val bottom = insets.calculateBottomPadding()
    // Where the second half starts: the seam, the middle of a phone on its side, or nowhere
    val cut by animateDpAsState(
        when (lay) {
            Lay.Beside -> seam?.to ?: (posture.page / 2)
            Lay.Above -> seam?.to ?: 0.dp
            Lay.Column -> 0.dp
        },
        MaterialTheme.motionScheme.slowSpatialSpec(), label = "cut", // i18n: none
    )
    val firstEnds = when (lay) {
        Lay.Beside -> seam?.from ?: (posture.page / 2)
        Lay.Above -> seam?.from ?: 0.dp
        Lay.Column -> 0.dp
    }
    val showPad = when (lay) {
        Lay.Column -> PaddingValues(start = start, end = end)
        Lay.Beside -> PaddingValues(start = start, bottom = bottom)
        Lay.Above -> PaddingValues(start = start, end = end)
    }
    val askPad = when (lay) {
        Lay.Column -> PaddingValues(start = start, end = end, bottom = bottom)
        Lay.Beside -> PaddingValues(end = end, top = topBar, bottom = bottom)
        Lay.Above -> PaddingValues(start = start, end = end, bottom = bottom)
    }
    Surface(Modifier.fillMaxSize()) {
        Layout(
            contents = listOf<@Composable () -> Unit>(
                {
                    Column(
                        Modifier.fillMaxSize().padding(showPad).padding(PaddingValues(top = topBar)).padding(horizontal = 24.dp),
                    ) {
                        top()
                        Under(hero, Modifier.weight(1f).fillMaxWidth()) {
                            Column(
                                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(top = 8.dp, bottom = 16.dp),
                                Arrangement.spacedBy(16.dp),
                                content = shown,
                            )
                        }
                    }
                },
                {
                    Column(Modifier.padding(askPad).padding(24.dp, 8.dp, 24.dp, 16.dp)) {
                        Column(
                            Modifier.weight(1f, fill = false).fillMaxWidth().verticalScroll(rememberScrollState()),
                            Arrangement.spacedBy(12.dp),
                            content = asked,
                        )
                        Box(Modifier.padding(top = 12.dp)) { foot() }
                    }
                },
            ),
            modifier = Modifier.fillMaxSize(),
        ) { (showM, askM), box ->
            val w = box.maxWidth
            val h = box.maxHeight
            val most = (MOST + 48.dp).roundToPx()
            fun fixed(width: Int, height: Int) = Constraints.fixed(width.coerceAtLeast(0), height.coerceAtLeast(0))
            val split = cut.roundToPx()
            val ends = firstEnds.roundToPx()
            when (lay) {
                Lay.Column -> {
                    val width = minOf(w, most)
                    val x = (w - width) / 2
                    // What is asked keeps its room; what is shown scrolls in the rest
                    val a = askM.first().measure(Constraints(width, width, 0, (h * 0.62f).toInt()))
                    val s = showM.first().measure(fixed(width, h - a.height))
                    layout(w, h) {
                        s.place(x, 0)
                        a.place(x, h - a.height)
                    }
                }
                Lay.Beside -> {
                    val left = minOf(ends, most)
                    val right = minOf(w - split, most)
                    val s = showM.first().measure(fixed(left, h))
                    val a = askM.first().measure(Constraints(right, right, 0, h))
                    layout(w, h) {
                        s.place((ends - left) / 2, 0)
                        a.place(split + (w - split - right) / 2, h - a.height)
                    }
                }
                Lay.Above -> {
                    val width = minOf(w, most)
                    val x = (w - width) / 2
                    val s = showM.first().measure(fixed(width, ends))
                    val a = askM.first().measure(Constraints(width, width, 0, (h - split).coerceAtLeast(0)))
                    layout(w, h) {
                        s.place(x, 0)
                        a.place(x, h - a.height)
                    }
                }
            }
        }
    }
}

/** [words] with [hero] in the room above them; without enough of it, the words alone from the top. */
@Composable
private fun Under(hero: @Composable () -> Unit, modifier: Modifier, words: @Composable () -> Unit) {
    Layout(listOf(hero, words), modifier) { (heroM, wordsM), box ->
        val w = box.maxWidth
        val h = box.maxHeight
        val text = wordsM.first().measure(Constraints(w, w, 0, h))
        val room = h - text.height
        if (room < 136.dp.roundToPx()) return@Layout layout(w, h) { text.place(0, 0) }
        val side = minOf(room - 32.dp.roundToPx(), (w * 0.7f).toInt(), 256.dp.roundToPx())
        val picture = heroM.first().measure(Constraints.fixed(side, side))
        layout(w, h) {
            picture.place((w - side) / 2, (room - side) / 2)
            text.place(0, room)
        }
    }
}

/** The step's sign on a Material shape. */
@Composable
private fun Hero(step: Step) {
    val c = MaterialTheme.colorScheme
    val shape = when (step) {
        Step.Welcome -> MaterialShapes.Cookie9Sided
        Step.Language -> MaterialShapes.Clover4Leaf
        Step.Computer -> MaterialShapes.Square
        Step.Lists -> MaterialShapes.Cookie6Sided
        Step.Downloads -> MaterialShapes.Arch
        Step.Sources -> MaterialShapes.Sunny
        Step.Notifications -> MaterialShapes.Cookie12Sided
    }
    Surface(Modifier.fillMaxSize(), shape.toShape(), c.secondaryContainer, c.primary) {
        Box(Modifier.fillMaxSize(), Alignment.Center) {
            // The app's own sign has the room of a launcher icon around it
            Icon(painterResource(step.icon), null, Modifier.fillMaxSize(if (step == Step.Welcome) 0.9f else 0.42f))
        }
    }
}

/** A step's headline, big and in Archivo's display cut; smaller on a phone on its side. */
@Composable
internal fun Title(text: String) {
    Text(
        text, Modifier.padding(top = 8.dp).semantics { heading() },
        style = if (LocalPosture.current.short) MaterialTheme.typography.headlineMedium else MaterialTheme.typography.displaySmall,
        color = MaterialTheme.colorScheme.onSurface,
    )
}

/** What Anibeam gives: the library already here when there is one, and the three things it does. */
@Composable
private fun Welcome(model: OnboardingModel) {
    val shows by model.shows.collectAsStateWithLifecycle()
    val c = MaterialTheme.colorScheme
    Title(tr("onboarding-title-welcome"))
    if (shows.isNotEmpty()) Shelf(shows)
    val payoffs = listOf(
        R.drawable.ic_library_big to "onboarding-payoff-library",
        R.drawable.ic_play to "onboarding-payoff-plays",
        R.drawable.ic_user_check to "onboarding-payoff-list",
    )
    Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
        payoffs.forEachIndexed { i, (icon, word) ->
            SegmentedListItem(
                shapes = ListItemDefaults.segmentedShapes(i, payoffs.size),
                leadingContent = { Icon(painterResource(icon), null, Modifier.size(24.dp), c.primary) },
                colors = ListItemDefaults.segmentedColors(containerColor = c.surfaceContainer),
            ) { Text(tr(word), style = MaterialTheme.typography.titleSmall) }
        }
    }
}

/** A computer's step as it stands: what to do, the code to compare, or its shows. */
@Composable
private fun ComputerShown(model: OnboardingModel) {
    val link by model.link.collectAsStateWithLifecycle()
    val c = MaterialTheme.colorScheme
    Title(tr("onb-computer-title"))
    when (val now = link) {
        is Link.Typing, Link.Asking -> Text(tr("onb-computer-share"), style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant)
        is Link.Code -> {
            Text(tr("pair-compare", "host" to now.host), style = MaterialTheme.typography.bodyLarge, color = c.onSurface)
            Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.extraLarge, c.surfaceContainer) {
                Text(
                    now.code, Modifier.padding(vertical = 28.dp),
                    style = MaterialTheme.typography.displayMedium, textAlign = TextAlign.Center,
                )
            }
        }
        is Link.Waiting -> Text(tr("pair-waiting", "host" to now.host), style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant)
        is Link.Linked -> {
            val shows by model.shows.collectAsStateWithLifecycle()
            val count by model.count.collectAsStateWithLifecycle()
            Text(tr("pair-done", "host" to now.host), style = MaterialTheme.typography.titleMedium, color = MaterialTheme.marks.green)
            if (count > 0) Text(tr("onboarding-scan-found", "count" to count), style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant)
            Shelf(shows)
        }
    }
}

/** The address, while there is one to type, and why the last one did not answer. */
@Composable
private fun ComputerAsked(model: OnboardingModel, typed: String, onType: (String) -> Unit) {
    val link by model.link.collectAsStateWithLifecycle()
    val now = link
    if (now !is Link.Typing && now != Link.Asking) return
    AddressField(typed, onType, tr("more-computer-placeholder"), now != Link.Asking) { model.connect(typed) }
    (now as? Link.Typing)?.error?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error) }
}

/** The first of the library's shows, three or four to a row. */
@Composable
private fun Shelf(shows: List<String?>) {
    val posters = shows.filterNotNull()
    if (posters.isEmpty()) return
    val across = if (LocalPosture.current.wide) 4 else 3
    Column(Modifier.fillMaxWidth().widthIn(max = MOST), Arrangement.spacedBy(8.dp)) {
        posters.take(across * 2).chunked(across).forEach { row ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                row.forEach { poster -> Poster(poster, Modifier.weight(1f)) }
                repeat(across - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** An address typed on one line, Go on the keyboard doing what the step's button does. */
@Composable
internal fun AddressField(
    value: String,
    onChange: (String) -> Unit,
    placeholder: String,
    enabled: Boolean,
    onGo: () -> Unit,
) {
    TextField(
        value, onChange, Modifier.fillMaxWidth(),
        enabled = enabled,
        placeholder = { Text(placeholder, maxLines = 1) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, autoCorrectEnabled = false),
        keyboardActions = KeyboardActions(onGo = { onGo() }),
    )
}
