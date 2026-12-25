package com.marcusrosado.anibeam.cast

import androidx.compose.foundation.background
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.player.RatePrompt
import com.marcusrosado.anibeam.player.RewatchButton
import com.marcusrosado.anibeam.player.clock
import com.marcusrosado.anibeam.show.ScoreSheet
import com.marcusrosado.anibeam.library.Initials
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlin.math.abs
import kotlinx.coroutines.delay

/** The app's link, or the test's. */
@Composable
fun rememberCasting(): Casting {
    val core = LocalCore.current
    val context = LocalContext.current
    return LocalCasting.current ?: remember(core) { Casting.of(core, context) }
}

/**
 * The control panel in place of the player while a TV is linked: the poster and what it is of,
 * the bar with the skip windows, the buttons, the tracks and the TV's volume. Beside a seam or
 * with room the poster takes one pane and the controls the other.
 */
@Composable
fun CastPage() {
    val casting = rememberCasting()
    val panel by casting.panel.collectAsStateWithLifecycle()
    val nav = LocalNav.current
    // A link that ends while the panel shows takes the panel with it; one just made may still be on its way
    val linking by casting.linking.collectAsStateWithLifecycle()
    var seen by remember { mutableStateOf(false) }
    LaunchedEffect(panel.linked, linking) {
        if (panel.linked || linking) {
            seen = true
            return@LaunchedEffect
        }
        if (!seen) delay(2_000)
        if (nav.here == Route.Cast) nav.back()
    }
    CastPanelPage(panel, casting::send, casting)
}

/** What [CastPage] draws, over any [panel] and a way to give [order]s. */
@Composable
fun CastPanelPage(panel: CastPanel, order: (Order) -> Unit, casting: Casting? = null) {
    var picker by rememberSaveable { mutableStateOf<String?>(null) }
    // The show the score sheet rates, kept from the prompt that opened it
    var rated by rememberSaveable { mutableStateOf<Long?>(null) }
    PageFrame(panel.device.ifEmpty { tr("nav-cast") }, actions = { if (casting != null) CastButton(casting) }) {
        val insets = LocalPageInsets.current
        val posture = LocalPosture.current
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurface) {
            Panes(
                posture, insets, Modifier.fillMaxSize(),
                side = { pad -> Showing(panel, Modifier.padding(pad)) },
                main = { pad ->
                    Controls(
                        panel, order,
                        open = {
                            if (it == RATE) rated = panel.rate?.series
                            picker = it
                        },
                        Modifier.padding(pad),
                    )
                },
            )
        }
    }
    when (picker) {
        AUDIO -> Sheet({ picker = null }, tr("player-audio")) {
            panel.audio.forEach { t -> SheetRow(t.label, { order(Order.Audio(t.id)); picker = null }, on = t.on) }
        }
        SUBTITLES -> Sheet({ picker = null }, tr("player-subtitles")) {
            SheetRow(tr("common-off"), { order(Order.Subtitles(null)); picker = null }, on = panel.subtitlesOff)
            panel.subtitles.forEach { t -> SheetRow(t.label, { order(Order.Subtitles(t.id)); picker = null }, on = t.on) }
        }
        RATE -> rated?.let { series -> ScoreSheet(null, "", { picker = null }) { score -> order(Order.Rate(series, score)) } }
    }
}

private const val AUDIO = "audio" // i18n: none
private const val SUBTITLES = "subtitles" // i18n: none
private const val RATE = "rate" // i18n: none

/** The poster and what it is of: beside the words where the pane is wider than tall, over them otherwise. */
@Composable
private fun Showing(panel: CastPanel, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    BoxWithConstraints(modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 16.dp), Alignment.Center) {
        val across = maxWidth > maxHeight * 1.2f && maxHeight != Dp.Infinity
        // A pane of its own is the poster's to fill. Upright it keeps room for the controls under it
        val own = constraints.hasFixedHeight
        val tall = if (maxHeight == Dp.Infinity) 300.dp else maxHeight
        val posterW = when {
            across -> min(tall * 2f / 3f, maxWidth * 0.4f)
            own -> min(maxWidth, 340.dp)
            else -> min(min(maxWidth * 0.5f, 220.dp), tall * 0.6f)
        }
        val words: @Composable (TextAlign, Alignment.Horizontal) -> Unit = { align, side ->
            Column(horizontalAlignment = side, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (panel.title.isEmpty()) {
                    Text(panel.place, style = MaterialTheme.typography.titleMedium, color = c.onSurface, textAlign = align, maxLines = 2, overflow = TextOverflow.Ellipsis)
                } else {
                    Text(
                        panel.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall, color = c.onSurface,
                        textAlign = align, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                }
                if (panel.episode.isNotEmpty()) {
                    Text(panel.episode, style = MaterialTheme.typography.bodyLarge, color = c.onSurfaceVariant, textAlign = align, maxLines = 2, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        if (across) {
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp), verticalAlignment = Alignment.CenterVertically) {
                Poster(panel.poster, Modifier.width(posterW), shared = panel.series.takeIf { it > 0 }) {
                    if (panel.poster.isNullOrEmpty()) Initials(panel.title, Modifier.align(Alignment.TopStart).padding(16.dp))
                }
                Box(Modifier.weight(1f)) { words(TextAlign.Start, Alignment.Start) }
            }
        } else {
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Poster(panel.poster, (if (own) Modifier.weight(1f, fill = false) else Modifier).widthIn(max = posterW), shared = panel.series.takeIf { it > 0 }) {
                    if (panel.poster.isNullOrEmpty()) Initials(panel.title, Modifier.align(Alignment.TopStart).padding(16.dp))
                }
                words(TextAlign.Center, Alignment.CenterHorizontally)
            }
        }
    }
}

/** The bar, the buttons, what the TV is doing, the tracks, the volume and Stop casting. */
@Composable
private fun Controls(panel: CastPanel, order: (Order) -> Unit, open: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val apart = if (LocalPosture.current.short) 8.dp else 16.dp
    BoxWithConstraints(modifier.fillMaxSize()) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = if (maxHeight == Dp.Infinity) 0.dp else maxHeight).padding(horizontal = 24.dp, vertical = 12.dp),
            Arrangement.Center,
            Alignment.CenterHorizontally,
        ) {
            Column(Modifier.widthIn(max = 560.dp).fillMaxWidth(), Arrangement.spacedBy(apart), Alignment.CenterHorizontally) {
                if (panel.line.isNotEmpty()) {
                    Text(
                        panel.line, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center,
                        color = if (panel.failed) c.error else c.onSurfaceVariant,
                    )
                }
                if (panel.failed) MainButton(tr("common-retry"), { order(Order.Retry) }, icon = R.drawable.ic_refresh_cw)
                panel.rate?.let { r ->
                    RatePrompt(
                        r.title, rate = { open(RATE) }, later = { order(Order.NotNow) },
                        Modifier.clip(MaterialTheme.shapes.large).background(c.surfaceContainerHigh),
                    )
                }
                panel.rewatch?.let { started -> RewatchButton(started, { order(Order.Rewatch) }) }
                if (panel.holds && panel.duration > 0) Bar(panel, order)
                Buttons(panel, order)
                panel.skip?.let { words -> QuietButton(words, { order(Order.Skip) }, icon = R.drawable.ic_skip_forward) }
                Tracks(panel, open)
                panel.volume?.let { Volume(it, panel.muted, order) }
                QuietButton(tr("phone-cast-stop"), { order(Order.Stop) }, icon = R.drawable.ic_x)
            }
        }
    }
}

/** Where the episode is on the TV, counted on here between the TV's words while it plays. */
@Composable
private fun rememberPlace(panel: CastPanel): State<Double> {
    val now by rememberUpdatedState(panel)
    return produceState(panel.position, panel.position, panel.playing, panel.duration) {
        val from = System.nanoTime()
        value = panel.position
        while (now.playing) {
            delay(250)
            val ran = (System.nanoTime() - from) / 1e9
            value = (panel.position + ran).coerceAtMost(panel.duration.takeIf { it > 0 } ?: Double.MAX_VALUE)
        }
    }
}

/** The bar: a drag shows where it would go, and the release seeks there once. */
@Composable
private fun Bar(panel: CastPanel, order: (Order) -> Unit) {
    val c = MaterialTheme.colorScheme
    val place = rememberPlace(panel)
    val length = panel.duration.toFloat().coerceAtLeast(1f)
    val slider = remember(length) { SliderState(place.value.toFloat().coerceIn(0f, length), trackRange = 0f..length) }
    var scrub by remember { mutableFloatStateOf(-1f) }
    var held by remember { mutableStateOf(false) }
    // A seek the TV does not land within reach of gives way to the truth
    LaunchedEffect(scrub, held) {
        if (scrub >= 0f && !held) {
            delay(2_000)
            scrub = -1f
        }
    }
    LaunchedEffect(slider) {
        snapshotFlow { place.value.toFloat() }.collect { p ->
            if (!held && scrub >= 0f && abs(p - scrub) < 2f) scrub = -1f
            if (scrub < 0f) slider.value = p.coerceIn(0f, length)
        }
    }
    val touch = remember { MutableInteractionSource() }
    Column(Modifier.fillMaxWidth()) {
        Slider(
            state = slider,
            onValueChange = { to ->
                held = true
                scrub = to
                slider.value = to
            },
            modifier = Modifier.fillMaxWidth().height(44.dp),
            onValueChangeFinished = {
                held = false
                if (scrub >= 0f) order(Order.Seek(scrub.toDouble()))
            },
            interactionSource = touch,
            thumb = { Thumb(touch) },
            track = { state ->
                Track({ state.value / length }) {
                    fun x(t: Double) = (t.toFloat() / length).coerceIn(0f, 1f) * size.width
                    panel.bands.forEachIndexed { i, b ->
                        if (b.size < 2) return@forEachIndexed
                        val from = x(b[0])
                        val w = (x(b[1]) - from).coerceAtLeast(2.dp.toPx())
                        drawRect(c.tertiary.copy(alpha = if (i == 0) 0.7f else 0.45f), Offset(from, 0f), Size(w, size.height))
                    }
                }
            },
        )
        Row(Modifier.fillMaxWidth()) {
            val at = if (scrub >= 0f) scrub.toDouble() else place.value
            Text(clock(at), Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = if (scrub >= 0f) c.primary else c.onSurfaceVariant)
            Text(clock(panel.duration), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
        }
    }
}

@Composable
private fun Thumb(touch: MutableInteractionSource) = SliderDefaults.Thumb(touch, thumbSize = DpSize(4.dp, 28.dp))

/** A slider's line, in the accent as far as [full], over what [marks] draws on it. */
@Composable
private fun Track(full: () -> Float, marks: DrawScope.() -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    Canvas(Modifier.fillMaxWidth().height(10.dp).clip(MaterialTheme.shapes.small)) {
        drawRect(c.surfaceContainerHighest)
        marks()
        drawRect(c.primary, Offset.Zero, Size(full().coerceIn(0f, 1f) * size.width, size.height))
    }
}

/** Previous, ten seconds back, play or pause, ten on, next. */
@Composable
private fun Buttons(panel: CastPanel, order: (Order) -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly, Alignment.CenterVertically) {
        IconTap(R.drawable.ic_skip_back, tr("phone-cast-previous"), { order(Order.Prev) }, enabled = panel.prev)
        IconTap(R.drawable.ic_rotate_ccw, tr("cast-back-10"), { order(Order.Jump(-10.0)) }, enabled = panel.holds)
        FilledIconButton({ order(Order.Toggle) }, IconButtonDefaults.shapes(), Modifier.size(88.dp, 64.dp), enabled = panel.holds) {
            if (panel.busy) {
                LoadingIndicator(Modifier.size(36.dp), color = c.onPrimary)
            } else {
                Icon(
                    painterResource(if (panel.playing) R.drawable.ic_pause else R.drawable.ic_play),
                    tr(if (panel.playing) "phone-cast-pause" else "common-play"), Modifier.size(30.dp),
                )
            }
        }
        IconTap(R.drawable.ic_rotate_cw, tr("cast-forward-10"), { order(Order.Jump(10.0)) }, enabled = panel.holds)
        IconTap(R.drawable.ic_skip_forward, tr("phone-cast-next"), { order(Order.Next) }, enabled = panel.next)
    }
}

/** Audio and subtitles, each opening its list, named by the track that is on. */
@Composable
private fun Tracks(panel: CastPanel, open: (String) -> Unit) {
    if (panel.audio.size < 2 && panel.subtitles.isEmpty()) return
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Arrangement.spacedBy(8.dp)) {
        if (panel.audio.size > 1) {
            val on = panel.audio.firstOrNull { it.on }?.label ?: tr("player-audio")
            QuietButton(on, { open(AUDIO) }, icon = R.drawable.ic_audio_lines)
        }
        if (panel.subtitles.isNotEmpty()) {
            val on = panel.subtitles.firstOrNull { it.on }?.label ?: tr("common-off")
            QuietButton(on, { open(SUBTITLES) }, icon = R.drawable.ic_captions)
        }
    }
}

/** The TV's own volume. A drag holds what it shows over the TV's word for a moment, which trails. */
@Composable
private fun Volume(level: Double, muted: Boolean, order: (Order) -> Unit) {
    var dragged by remember { mutableDoubleStateOf(-1.0) }
    var at by remember { mutableStateOf(0L) }
    LaunchedEffect(at) {
        if (at == 0L) return@LaunchedEffect
        delay(1_500)
        dragged = -1.0
    }
    val slider = remember { SliderState(level.toFloat(), trackRange = 0f..1f) }
    LaunchedEffect(level, dragged) { slider.value = (if (dragged >= 0) dragged else level).toFloat() }
    val touch = remember { MutableInteractionSource() }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        IconTap(
            if (muted) R.drawable.ic_volume_x else R.drawable.ic_volume_2,
            tr(if (muted) "player-chrome-unmute" else "phone-cast-mute"),
            { order(Order.Mute(!muted)) },
        )
        Slider(
            state = slider,
            onValueChange = { to ->
                slider.value = to
                dragged = to.toDouble()
                at = System.nanoTime()
                order(Order.Volume(to.toDouble()))
            },
            modifier = Modifier.weight(1f).height(44.dp).padding(start = 8.dp),
            interactionSource = touch,
            thumb = { Thumb(touch) },
            track = { state -> Track({ state.value }) },
        )
    }
}

/** How tall [CastStrip] is, for its two lines at the size the phone's text is. */
private val stripRow @Composable get() = with(LocalDensity.current) { 36.sp.toDp() }.coerceAtLeast(40.dp) + 16.dp

/** What the strip takes of a page's foot, the room round it included. The tab bar under it, [docked], brings its own. */
@Composable
fun castStrip(docked: Boolean) = stripRow + if (docked) 8.dp else 16.dp

/**
 * On every other page while a TV is linked, flat on the page's foot like the tabs under it:
 * the way back to the panel, with play and pause at hand.
 */
@Composable
fun CastStrip(panel: CastPanel, order: (Order) -> Unit, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val title = panel.title.ifEmpty { panel.place }
    Surface(
        modifier.fillMaxWidth().height(stripRow),
        shape = RoundedCornerShape(16.dp),
        color = c.surfaceContainerHigh,
        contentColor = c.onSurface,
    ) {
        Row(
            Modifier.clickable(onClickLabel = panel.place, role = Role.Button, onClick = onOpen).padding(start = 8.dp, end = 4.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            if (panel.poster != null) {
                Poster(panel.poster, Modifier.height(40.dp))
            } else {
                Icon(painterResource(R.drawable.ic_cast), null, Modifier.padding(start = 8.dp).size(24.dp))
            }
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                val under = if (panel.title.isEmpty()) panel.line else panel.line.ifEmpty { panel.place }
                if (under.isNotEmpty()) {
                    Text(
                        under, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                        color = if (panel.failed) c.error else c.onSurfaceVariant,
                    )
                }
            }
            if (panel.holds) {
                IconTap(
                    if (panel.playing || panel.busy) R.drawable.ic_pause else R.drawable.ic_play,
                    tr(if (panel.playing || panel.busy) "phone-cast-pause" else "common-play"),
                    { order(Order.Toggle) },
                )
            }
        }
    }
}

/**
 * The Cast button of a page's bar, in the accent while a TV is linked: it opens the sheet of
 * TVs. Once one links, [onLinked] moves on, to the panel unless told otherwise.
 */
@Composable
fun CastButton(casting: Casting = rememberCasting(), onLinked: ((handed: Boolean) -> Unit)? = null) {
    val panel by casting.panel.collectAsStateWithLifecycle()
    val nav = LocalNav.current
    var open by remember { mutableStateOf(false) }
    IconTap(
        R.drawable.ic_cast,
        if (panel.linked) tr("player-chrome-casting-to", "device" to panel.device) else tr("player-chrome-cast"),
        { open = true },
        tint = if (panel.linked) MaterialTheme.colorScheme.primary else LocalContentColor.current,
    )
    if (open) {
        CastSheet(casting, panel, onClose = { open = false }) { handed ->
            open = false
            if (onLinked != null) onLinked(handed) else toPanel(nav)
        }
    }
}

/** To the panel, the one already open gone back to. */
fun toPanel(nav: Nav) {
    if (nav.here != Route.Cast) nav.open(Route.Cast)
}
