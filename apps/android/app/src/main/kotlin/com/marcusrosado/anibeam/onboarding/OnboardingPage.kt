package com.marcusrosado.anibeam.onboarding

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.marks

/** The steps, one idea each. Every one after the first can be skipped. */
enum class Step { Welcome, Language, Computer, Lists, Downloads, Sources, Notifications }

/**
 * The introduction: what Anibeam gives, then the language, a computer, a list, how to
 * download, a search source and notifications. Shown at
 * the first start and from Settings again, with a way out from its first page.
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
    val ready by sources.ready.collectAsStateWithLifecycle()
    // A step not done yet offers only to skip it; done, it goes on
    val done = when (Step.entries[step]) {
        Step.Welcome, Step.Language, Step.Downloads, Step.Notifications -> true
        Step.Computer -> link is Link.Linked
        Step.Lists -> choices.ready?.let { it.anilist.on || it.mal.on } == true
        Step.Sources -> ready > 0
    }
    Frame(
        top = {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Steps(step, Modifier.weight(1f))
                IconTap(R.drawable.ic_x, tr("common-close"), close)
            }
        },
        body = {
            when (Step.entries[step]) {
                Step.Welcome -> Welcome(model)
                Step.Computer -> ComputerStep(model)
                Step.Lists -> {
                    Title(tr("onboarding-title-lists"))
                    val load by settings.choices.collectAsStateWithLifecycle()
                    val notice by settings.notice.collectAsStateWithLifecycle()
                    load.ready?.let { TrackersSection(settings, it, notice?.takeIf { n -> n.first == "trackers" }?.second, accountsOnly = true) } // i18n: none
                }
                Step.Notifications -> {
                    Title(tr("onb-notify-title"))
                    NotificationsSection()
                }
                Step.Language -> {
                    Title(tr("onb-language-title"))
                    choices.ready?.let { Group { LanguageRow(settings, it) } }
                    Said(settings)
                }
                Step.Downloads -> {
                    Title(tr("settings-downloads-title"))
                    choices.ready?.let {
                        NetworkRow(settings, it)
                        CapRows(settings, it)
                    }
                    Said(settings)
                }
                Step.Sources -> SourcesStep(sources)
            }
        },
        foot = {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (step > start) QuietButton(tr("onb-back"), { step-- })
                if (done) {
                    MainButton(
                        tr(if (last) "onboarding-get-started" else "onboarding-continue"),
                        { if (last) close() else step++ },
                        Modifier.weight(1f),
                    )
                } else {
                    QuietButton(tr("onboarding-skip-step"), { if (last) close() else step++ }, Modifier.weight(1f))
                }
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

/**
 * The steps' frame. Flat, one column with the buttons at the foot; bent, the step on one half
 * and the buttons on the other, so nothing crosses the seam. The same tree either way.
 */
@Composable
private fun Frame(top: @Composable () -> Unit, body: @Composable ColumnScope.() -> Unit, foot: @Composable ColumnScope.() -> Unit) {
    val posture = LocalPosture.current
    val seam = posture.seam
    val insets = LocalPageInsets.current
    val ltr = LayoutDirection.Ltr
    val start by animateDpAsState(insets.calculateStartPadding(ltr), tween(320), label = "start")
    val end by animateDpAsState(insets.calculateEndPadding(ltr), tween(320), label = "end")
    val c = MaterialTheme.colorScheme
    Layout(
        contents = listOf<@Composable () -> Unit>(
            {
                Column(
                    Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                        .padding(PaddingValues(start = start, end = if (seam?.upright == true) 0.dp else end, top = insets.calculateTopPadding()))
                        .padding(horizontal = 20.dp),
                    Arrangement.spacedBy(16.dp),
                ) {
                    top()
                    body()
                    Spacer(Modifier.height(16.dp))
                }
            },
            {
                Column(
                    Modifier.background(c.surface)
                        .padding(PaddingValues(start = if (seam?.upright == true) 0.dp else start, end = end, bottom = insets.calculateBottomPadding()))
                        .padding(20.dp, 12.dp, 20.dp, 16.dp),
                    Arrangement.spacedBy(8.dp),
                ) { foot() }
            },
        ),
        modifier = Modifier.fillMaxSize().background(c.surface),
    ) { (bodyPane, footPane), box ->
        val w = box.maxWidth
        val h = box.maxHeight
        val most = 560.dp.roundToPx()
        fun fixed(width: Int, height: Int) = Constraints.fixed(width.coerceAtLeast(0), height.coerceAtLeast(0))
        when {
            seam != null && seam.upright -> {
                val left = seam.from.roundToPx()
                val right = seam.to.roundToPx()
                val f = footPane.first().measure(Constraints(maxWidth = (w - right).coerceAtLeast(0), maxHeight = h))
                val b = bodyPane.first().measure(fixed(left, h))
                layout(w, h) {
                    b.place(0, 0)
                    f.place(right, h - f.height)
                }
            }
            seam != null -> {
                val top = seam.from.roundToPx()
                val bottom = seam.to.roundToPx()
                val width = minOf(w, most + 40.dp.roundToPx())
                val x = (w - width) / 2
                val f = footPane.first().measure(Constraints(maxWidth = width, maxHeight = (h - bottom).coerceAtLeast(0)))
                val b = bodyPane.first().measure(fixed(width, top))
                layout(w, h) {
                    b.place(x, 0)
                    f.place(x, h - f.height)
                }
            }
            else -> {
                val width = minOf(w, most + 40.dp.roundToPx())
                val x = (w - width) / 2
                val f = footPane.first().measure(Constraints(maxWidth = width, maxHeight = h))
                val b = bodyPane.first().measure(fixed(width, h - f.height))
                layout(w, h) {
                    b.place(x, 0)
                    f.place(x, h - f.height)
                }
            }
        }
    }
}

/** One segment a step, the ones reached in the accent. */
@Composable
private fun Steps(at: Int, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    Row(modifier.padding(end = 8.dp), Arrangement.spacedBy(6.dp)) {
        Step.entries.forEach { s ->
            Box(Modifier.weight(1f).height(3.dp).clip(CircleShape).background(if (s.ordinal <= at) c.primary else c.surfaceContainerHighest))
        }
    }
}

@Composable
internal fun Title(text: String) {
    Text(text, Modifier.padding(top = 8.dp).semantics { heading() }, style = MaterialTheme.typography.headlineLarge, color = MaterialTheme.colorScheme.onSurface)
}

/** What Anibeam gives: the library already here when there is one, or the three things it does. */
@Composable
private fun Welcome(model: OnboardingModel) {
    val shows by model.shows.collectAsStateWithLifecycle()
    val c = MaterialTheme.colorScheme
    if (shows.isEmpty() && !LocalPosture.current.short) {
        androidx.compose.material3.Icon(painterResource(R.drawable.ic_glyph_mono), null, Modifier.padding(top = 24.dp).size(88.dp), c.primary)
    }
    Title(tr("onboarding-title-welcome"))
    if (shows.isNotEmpty()) Shelf(shows)
    Column(Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).background(c.surfaceContainer)) {
        listOf(
            R.drawable.ic_library_big to "onboarding-payoff-library",
            R.drawable.ic_play to "onboarding-payoff-plays",
            R.drawable.ic_user_check to "onboarding-payoff-list",
        ).forEachIndexed { i, (icon, word) ->
            if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.outlineVariant))
            Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                androidx.compose.material3.Icon(painterResource(icon), null, Modifier.size(22.dp), c.primary)
                Text(tr(word), style = MaterialTheme.typography.titleSmall, color = c.onSurface)
            }
        }
    }
}

/** A computer by its address: its code when it wants pairing, then its shows. */
@Composable
private fun ComputerStep(model: OnboardingModel) {
    // Kept above the steps, so a refused code goes back to the address as typed
    var typed by rememberSaveable { mutableStateOf("") }
    val link by model.link.collectAsStateWithLifecycle()
    val c = MaterialTheme.colorScheme
    Title(tr("onb-computer-title"))
    when (val now = link) {
        is Link.Typing, Link.Asking -> {
            Text(tr("onb-computer-share"), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
            val asking = now == Link.Asking
            AddressField(typed, { typed = it }, tr("more-computer-placeholder"), !asking, { model.connect(typed) })
            (now as? Link.Typing)?.error?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = c.error) }
            if (asking) Text(tr("pair-asking"), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
            else QuietButton(tr("pair-start"), { model.connect(typed) }, icon = R.drawable.ic_monitor)
        }
        is Link.Code -> {
            Text(tr("pair-compare", "host" to now.host), style = MaterialTheme.typography.bodyMedium, color = c.onSurface)
            Text(
                now.code,
                Modifier.fillMaxWidth().clip(MaterialTheme.shapes.large).background(c.surfaceContainer).padding(vertical = 28.dp),
                style = MaterialTheme.typography.headlineLarge.copy(fontSize = 52.sp, lineHeight = 56.sp, letterSpacing = 4.sp),
                color = c.onSurface,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                QuietButton(tr("pair-ask-refuse"), { model.trust(false) }, Modifier.weight(1f))
                MainButton(tr("pair-trust"), { model.trust(true) }, Modifier.weight(1f))
            }
        }
        is Link.Waiting -> Text(tr("pair-waiting", "host" to now.host), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
        is Link.Linked -> {
            val shows by model.shows.collectAsStateWithLifecycle()
            val count by model.count.collectAsStateWithLifecycle()
            Text(tr("pair-done", "host" to now.host), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.marks.green)
            if (count > 0) Text(tr("onboarding-scan-found", "count" to count), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
            Shelf(shows)
        }
    }
}

/** The first of the library's shows, three or four to a row. */
@Composable
private fun Shelf(shows: List<String?>) {
    if (shows.isEmpty()) return
    val across = if (LocalPosture.current.wide) 4 else 3
    Column(Modifier.fillMaxWidth().widthIn(max = 560.dp), Arrangement.spacedBy(8.dp)) {
        shows.take(across * 2).chunked(across).forEach { row ->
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
    val c = MaterialTheme.colorScheme
    BasicTextField(
        value,
        onChange,
        Modifier.fillMaxWidth().clip(MaterialTheme.shapes.medium).background(c.surfaceContainer).border(1.dp, c.outlineVariant, MaterialTheme.shapes.medium)
            .heightIn(min = 52.dp).padding(horizontal = 16.dp, vertical = 15.dp),
        enabled = enabled,
        singleLine = true,
        textStyle = MaterialTheme.typography.bodyMedium.copy(color = c.onSurface),
        cursorBrush = SolidColor(c.primary),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go, autoCorrectEnabled = false),
        keyboardActions = KeyboardActions(onGo = { onGo() }),
        decorationBox = { field ->
            Box {
                if (value.isEmpty()) Text(placeholder, style = MaterialTheme.typography.bodyMedium, color = c.outline)
                field()
            }
        },
    )
}
