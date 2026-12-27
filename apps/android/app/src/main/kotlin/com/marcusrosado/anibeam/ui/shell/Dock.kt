package com.marcusrosado.anibeam.ui.shell

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipAnchorPosition
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.coerceAtMost
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.IconTap
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

private val GLYPH = 24.dp

/** The rail's own width, beside the cutout. */
val RAIL = 80.dp

/** A tab in the rail, and what is between two. */
private val STOP = 48.dp
private val APART = 8.dp

/** With text this large the bar writes the names out, since holding a finger on it to read them is more to ask. */
private val worded @Composable get() = LocalDensity.current.fontScale > 1.3f

/** How large a name in the bar is. Past this a word no longer fits its tab. */
private val wordSize @Composable get() = with(LocalDensity.current) { 12.sp.toDp() }.coerceAtMost(18.dp)

private val row @Composable get() = if (worded) wordSize * 4 / 3 + GLYPH + 14.dp else 48.dp

/** The room the tabs keep from the page over them, and from a screen's edge with no system bar on it. */
private val AIR = 8.dp

/** All the tab bar covers of a page's end, over a system bar [below] tall. */
@Composable
fun dock(below: Dp) = AIR + row + below.coerceAtLeast(AIR)

/**
 * The tab bar, flat on the page's end. A tap opens a tab. A finger held or slid along the bar
 * carries a lens from tab to tab with the name over it, and the tab it lets go of opens. Moved
 * off the bar it opens none.
 */
@Composable
fun Dock(nav: Nav, tabs: List<Tab>, below: Dp, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val ground = c.surface
    val ink = c.onSurface
    val worded = worded
    val tall = row
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val scope = rememberCoroutineScope()
    val lens = remember(tabs.size) { Lens(tabs.size, scope) }
    BoxWithConstraints(
        modifier.fillMaxWidth()
            // A tap beside the tabs is not one on the page under them
            .pointerInput(Unit) {}
            .drawBehind {
                val up = lens.lift.value
                if (up > 0f) {
                    // The page goes quiet behind the name
                    val far = HAZE.toPx()
                    val haze = Brush.verticalGradient(
                        listOf(ground.copy(alpha = 0f), ground.copy(alpha = 0.9f * up.coerceAtMost(1f))), -far, -far + 56.dp.toPx(),
                    )
                    drawRect(haze, Offset(0f, -far), Size(size.width, far))
                }
                drawRect(ground)
            }
            .padding(top = AIR, bottom = below.coerceAtLeast(AIR)).height(tall),
    ) {
        val slot = if (worded) (maxWidth / tabs.size).coerceAtMost(112.dp) else (maxWidth / (tabs.size.coerceAtLeast(4) + 1)).coerceIn(48.dp, 88.dp)
        val lead = (maxWidth - slot * tabs.size) / 2
        // Where the lens is, from the bar's left edge
        val across = { lead + slot * ((if (rtl) tabs.size - 1 - lens.at.value else lens.at.value) + 0.5f) }
        Row(
            Modifier.fillMaxHeight().padding(horizontal = lead).selectableGroup()
                .slid(lens, slot, rtl) { nav.go(tabs[it]) }
                .drawBehind { lens(lens, across() - lead, ink) },
        ) {
            tabs.forEachIndexed { i, tab ->
                Stop(tab, nav.tab == tab, i, lens, worded, Modifier.width(slot).fillMaxHeight()) { nav.go(tab) }
            }
        }
        if (lens.over in tabs.indices) {
            Name(
                tr(tabs[lens.over].word),
                Modifier.layout { it, room ->
                    val p = it.measure(Constraints())
                    // As wide as the bar, so it starts at the left edge whichever way the text runs
                    layout(room.maxWidth, 0) {
                        val edge = 8.dp.roundToPx()
                        val x = (across().toPx() - p.width / 2f).roundToInt().coerceAtMost(room.maxWidth - p.width - edge).coerceAtLeast(edge)
                        p.placeWithLayer(x, (tall / 2 - 34.dp).roundToPx() - p.height) {
                            val up = lens.lift.value
                            alpha = up.coerceIn(0f, 1f)
                            scaleX = 0.7f + 0.3f * up
                            scaleY = scaleX
                        }
                    }
                },
            )
        }
    }
}

/** How far over the bar the page goes quiet while a finger slides along it. */
private val HAZE = 142.dp

@Composable
private fun Name(name: String, modifier: Modifier) = Text(
    name,
    modifier.clearAndSetSemantics {}.clip(CircleShape).background(MaterialTheme.colorScheme.inverseSurface).padding(14.dp, 7.dp),
    MaterialTheme.colorScheme.inverseOnSurface,
    style = MaterialTheme.typography.labelLarge,
    maxLines = 1,
)

/** One tab: its glyph, filled and in full ink when open, on a faint pill. */
@Composable
private fun Stop(tab: Tab, on: Boolean, index: Int, lens: Lens, worded: Boolean, modifier: Modifier, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val ink = c.onSurface
    val name = tr(tab.word)
    val touch = remember { MutableInteractionSource() }
    val pressed by touch.collectIsPressedAsState()
    val focused by touch.collectIsFocusedAsState()
    val pill by animateFloatAsState(if (on || focused) 1f else if (pressed) 0.5f else 0f, spring(stiffness = if (on) 700f else 2500f))
    val fill by animateFloatAsState(if (on) 1f else if (pressed) 0.55f else 0f, spring(stiffness = 700f))
    val push by animateFloatAsState(if (pressed) 0.92f else 1f, spring(stiffness = 1500f))
    val near = { lens.near(index) }
    val full = { maxOf(fill * (1f - lens.lift.value), near()).coerceIn(0f, 1f) }
    Column(
        modifier
            .selectable(on, touch, null, role = Role.Tab, onClick = onTap)
            .semantics { contentDescription = name }
            .drawBehind {
                val shown = pill * (1f - lens.lift.value).coerceIn(0f, 1f)
                if (shown <= 0f) return@drawBehind
                val w = if (worded) size.width - 4.dp.toPx() else (size.width - 12.dp.toPx()).coerceIn(44.dp.toPx(), 68.dp.toPx())
                capsule(center, w, if (worded) size.height - 4.dp.toPx() else 44.dp.toPx(), 0.8f + 0.2f * pill, ink.copy(alpha = PILL * shown))
            },
        Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
        Alignment.CenterHorizontally,
    ) {
        Glyph(tab, full, Modifier.graphicsLayer { scaleX = push * (1f + 0.1f * near()); scaleY = scaleX })
        if (worded) Text(
            name,
            Modifier.padding(horizontal = 6.dp).clearAndSetSemantics {},
            if (on) ink else c.onSurfaceVariant,
            fontSize = with(LocalDensity.current) { wordSize.toSp() }, lineHeight = with(LocalDensity.current) { (wordSize * 4 / 3).toSp() }, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
    }
}

/** A tab's outline, and its filled form over it as far as [full] says. */
@Composable
private fun Glyph(tab: Tab, full: () -> Float, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Box(modifier.size(GLYPH)) {
        Layer(tab.icon, c.onSurfaceVariant) { 1f - full() }
        Layer(tab.on, c.onSurface, full)
    }
}

@Composable
private fun Layer(@DrawableRes icon: Int, tint: Color, shown: () -> Float) =
    Icon(painterResource(icon), null, Modifier.size(GLYPH).graphicsLayer { alpha = shown() }, tint)

/** The ink an open tab's pill is made of, and a lens's and the rail's. */
private const val PILL = 0.08f
private const val LENS = 0.1f

/** What follows a finger along the bar. [at] is where its middle is, in tabs from the first. */
@Stable
private class Lens(private val count: Int, private val scope: CoroutineScope) {
    val at = Animatable(0f)
    val lift = Animatable(0f)

    /** The tab it is on. The last one stays while the lens fades. */
    var over by mutableIntStateOf(-1)
        private set

    /** Up at [raw], where the finger took hold. */
    fun take(raw: Float) {
        over = nearest(raw)
        scope.launch { at.snapTo(pulled(raw)) }
        scope.launch { lift.animateTo(1f, spring(0.8f, 700f)) }
    }

    /** To [raw]; true when that is another tab. */
    fun move(raw: Float): Boolean {
        scope.launch { at.animateTo(pulled(raw), spring(0.86f, 2000f)) }
        val now = nearest(raw)
        return (now != over).also { over = now }
    }

    fun drop() {
        scope.launch { at.animateTo(over.toFloat(), spring(0.86f, 2000f)) }
        scope.launch { lift.animateTo(0f, spring(stiffness = 900f)); over = -1 }
    }

    /** How much of the lens tab [i] feels. */
    fun near(i: Int): Float = lift.value.let { if (it <= 0f) 0f else it * exp(-2.6f * (i - at.value) * (i - at.value)) }

    private fun nearest(raw: Float) = raw.roundToInt().coerceIn(0, count - 1)

    /** A tab holds the lens as the finger leaves it, and past the last it only gives a little. */
    private fun pulled(raw: Float): Float {
        val end = (count - 1).toFloat()
        if (raw < 0f) return raw * GIVE
        if (raw > end) return end + (raw - end) * GIVE
        val tab = raw.roundToInt()
        val off = abs(raw - tab) * 2
        return tab + sign(raw - tab) * off * (0.55f + 0.45f * off * off) / 2
    }
}

private const val GIVE = 0.26f

private fun DrawScope.lens(lens: Lens, x: Dp, ink: Color) {
    val up = lens.lift.value
    if (up <= 0f) return
    val stretch = (abs(lens.at.velocity) / 38f).coerceAtMost(0.28f)
    val w = 60.dp.toPx() * (1f + stretch)
    val h = 42.dp.toPx() * (1f - 0.55f * stretch)
    capsule(Offset(x.toPx(), size.height / 2), w, h, 0.9f + 0.2f * up, ink.copy(alpha = LENS * up.coerceAtMost(1f)))
}

private fun DrawScope.capsule(middle: Offset, w: Float, h: Float, scale: Float, color: Color) {
    val size = Size(w * scale, h * scale)
    drawRoundRect(color, Offset(middle.x - size.width / 2, middle.y - size.height / 2), size, CornerRadius(size.height / 2))
}

/** A finger held on the tabs, or slid along them, moves the [lens] and opens the tab it lets go of. */
@Composable
private fun Modifier.slid(lens: Lens, slot: Dp, rtl: Boolean, pick: (Int) -> Unit): Modifier {
    val hand = LocalHapticFeedback.current
    val act by rememberUpdatedState(pick)
    return pointerInput(lens, slot, rtl) {
        fun raw(x: Float) = (if (rtl) size.width - x else x) / slot.toPx() - 0.5f
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            var x = down.position.x
            // Until the finger moves off or the time is out this is a tap, and the tab's own
            val held = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                while (true) {
                    val at = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id }
                    if (at == null || !at.pressed) return@withTimeoutOrNull false
                    x = at.position.x
                    val aside = abs(x - down.position.x)
                    val upright = abs(at.position.y - down.position.y)
                    // More up or down than along, it is a scroll that began here
                    if (upright > viewConfiguration.touchSlop && upright > aside) return@withTimeoutOrNull false
                    if (aside > viewConfiguration.touchSlop) {
                        at.consume()
                        return@withTimeoutOrNull true
                    }
                }
                @Suppress("UNREACHABLE_CODE") false
            } ?: true
            if (!held) return@awaitEachGesture
            lens.take(raw(x))
            hand.performHapticFeedback(HapticFeedbackType.SegmentTick)
            var up = true
            try {
                while (true) {
                    val all = awaitPointerEvent(PointerEventPass.Initial).changes
                    val at = all.firstOrNull { it.id == down.id }
                    // A gesture the system took away ends used up, and opens nothing
                    val lost = at?.isConsumed != false
                    // A second finger taps no tab meanwhile
                    all.forEach { it.consume() }
                    if (at == null) break
                    if (!at.pressed) {
                        if (up && !lost) act(lens.over)
                        break
                    }
                    // Off the bar by its own height the lens goes, and with it the pick, until the finger is back
                    val on = at.position.y > -size.height
                    if (on != up) {
                        up = on
                        if (on) lens.take(raw(at.position.x)) else lens.drop()
                    } else if (on && lens.move(raw(at.position.x))) hand.performHapticFeedback(HapticFeedbackType.SegmentTick)
                }
            } finally {
                if (up) lens.drop()
            }
            while (currentEvent.changes.any { it.pressed }) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
        }
    }
}

/**
 * The same tabs down the side, where the screen is wider than it is tall or has room for two
 * panes: the menu over them, Settings at the foot, and one highlight that slides to the open tab.
 */
@Composable
fun Rail(nav: Nav, tabs: List<Tab>, posture: Posture, cover: PaddingValues, menu: () -> Unit, modifier: Modifier = Modifier) {
    // A seam across leaves the tabs its upper half
    val over = posture.seam?.takeIf { !it.upright }?.from
    Column(
        modifier.fillMaxHeight().padding(start = cover.calculateLeftPadding(LayoutDirection.Ltr)),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(
            (if (over != null) Modifier.height(over) else Modifier.weight(1f)).padding(top = cover.calculateTopPadding() + 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Named(tr("nav-menu")) { IconTap(R.drawable.ic_menu, it, menu, tint = MaterialTheme.colorScheme.onSurface) }
            Spacer(Modifier.height(8.dp))
            Stops(nav, tabs)
        }
        if (over != null) Spacer(Modifier.weight(1f))
        Named(tr("nav-settings")) {
            IconTap(
                R.drawable.ic_settings, it, { nav.open(Route.Settings()) },
                Modifier.padding(bottom = 12.dp + cover.calculateBottomPadding()), MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun Stops(nav: Nav, tabs: List<Tab>) {
    val ink = MaterialTheme.colorScheme.onSurface
    val open = tabs.indexOf(nav.tab)
    // A place that is only in the menu leaves the highlight to fade where it was
    var last by remember { mutableIntStateOf(open.coerceAtLeast(0)) }
    if (open >= 0) last = open
    val at by animateFloatAsState(last.toFloat(), spring(stiffness = Spring.StiffnessMedium))
    val shown by animateFloatAsState(if (open >= 0) 1f else 0f)
    Column(
        Modifier.verticalScroll(rememberScrollState()).selectableGroup().padding(vertical = 9.dp).drawBehind {
            val side = STOP.toPx()
            drawRoundRect(
                ink.copy(alpha = LENS * shown), Offset((size.width - side) / 2, at * (STOP + APART).toPx()), Size(side, side), CornerRadius(16.dp.toPx()),
            )
        },
        Arrangement.spacedBy(APART),
    ) {
        tabs.forEach { tab ->
            val on = nav.tab == tab
            val full by animateFloatAsState(if (on) 1f else 0f, spring(stiffness = 700f))
            Named(tr(tab.word)) { name ->
                Box(
                    Modifier.size(STOP).clip(RoundedCornerShape(16.dp))
                        .selectable(on, role = Role.Tab) { nav.go(tab) }
                        .semantics { contentDescription = name },
                    Alignment.Center,
                ) { Glyph(tab, { full }) }
            }
        }
    }
}

/** A glyph that says its name beside it, held or pointed at. */
@Composable
private fun Named(name: String, glyph: @Composable (String) -> Unit) = TooltipBox(
    TooltipDefaults.rememberTooltipPositionProvider(TooltipAnchorPosition.End),
    { PlainTooltip { Text(name) } },
    rememberTooltipState(),
) { glyph(name) }
