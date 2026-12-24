package com.marcusrosado.anibeam.downloads

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.shell.Posture

/** How the page's three parts sit for one way of holding the phone. */
enum class Lay {
    /** One column: the head, the search under it, the queue under that. */
    Stack,

    /** Two panes: the head and the queue at the left, the search at the right. */
    Side,

    /** A bent screen lying down: the head and the queue above the seam, the search below it. */
    Tent,
}

fun Posture.lay(): Lay = when {
    seam?.upright == false -> Lay.Tent
    page >= 600.dp -> Lay.Side
    else -> Lay.Stack
}

/** Where the second pane starts and how wide the first is, for [Lay.Side]: on the seam, or halves. */
internal fun Posture.split(): Pair<Dp, Dp> {
    val s = seam?.takeIf { it.upright }
    return if (s != null) s.from to s.to else (page / 2) to (page / 2)
}

/**
 * The page's head, its queue and its search, always the same three, set where the posture
 * puts them. Held one way and then another, they move; nothing is made again. In a column
 * the search shows only its field until it [open]s over the queue.
 */
@Composable
fun Panes(
    posture: Posture,
    open: Boolean,
    field: Dp,
    head: @Composable () -> Unit,
    queue: @Composable () -> Unit,
    find: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    val lay = posture.lay()
    val opened by animateFloatAsState(if (open) 1f else 0f, tween(260), label = "find") // i18n: none
    Layout(
        contents = listOf(head, { queue() }, { find() }),
        modifier = modifier.clipToBounds(),
    ) { (headM, queueM, findM), c ->
        val w = c.maxWidth
        val h = c.maxHeight
        val (cut, from) = posture.split().let { (a, b) -> a.roundToPx().coerceIn(0, w) to b.roundToPx().coerceIn(0, w) }
        val leftW = if (lay == Lay.Side) cut else w
        val headP = headM.first().measure(Constraints(0, leftW, 0, h))
        val headH = headP.height
        fun fixed(width: Int, height: Int) = Constraints.fixed(width.coerceAtLeast(0), height.coerceAtLeast(0))
        when (lay) {
            Lay.Side -> {
                val q = queueM.first().measure(fixed(leftW, h - headH))
                val f = findM.first().measure(fixed(w - from, h))
                layout(w, h) {
                    headP.place(0, 0)
                    q.place(0, headH)
                    f.place(from, 0)
                }
            }
            Lay.Tent -> {
                val seam = posture.seam!!
                val above = seam.from.roundToPx().coerceIn(headH, h)
                val below = seam.to.roundToPx().coerceIn(above, h)
                val q = queueM.first().measure(fixed(w, above - headH))
                val f = findM.first().measure(fixed(w, h - below))
                layout(w, h) {
                    headP.place(0, 0)
                    q.place(0, headH)
                    f.place(0, below)
                }
            }
            Lay.Stack -> {
                val closed = field.roundToPx()
                val findH = (closed + (h - headH - closed) * opened).toInt()
                val f = findM.first().measure(fixed(w, findH))
                val q = queueM.first().measure(fixed(w, h - headH - findH))
                layout(w, h) {
                    headP.place(0, 0)
                    f.place(0, headH)
                    q.place(0, headH + findH)
                }
            }
        }
    }
}

/** The padding each pane scrolls under, by where it sits. */
internal fun PaddingValues.of(lay: Lay, pane: Int): PaddingValues {
    val start = calculateStartPadding(LayoutDirection.Ltr)
    val end = calculateEndPadding(LayoutDirection.Ltr)
    val top = calculateTopPadding()
    val bottom = calculateBottomPadding()
    return when (pane) {
        // The head: the bar above it
        0 -> PaddingValues(start = start, top = top, end = if (lay == Lay.Side) 0.dp else end)
        // The queue
        1 -> PaddingValues(start = start, end = if (lay == Lay.Side) 0.dp else end, bottom = if (lay == Lay.Tent) 0.dp else bottom)
        // The search
        else -> PaddingValues(
            start = if (lay == Lay.Side) 0.dp else start,
            end = end,
            top = if (lay == Lay.Side) top else 0.dp,
            bottom = if (lay == Lay.Stack) 0.dp else bottom,
        )
    }
}
