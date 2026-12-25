package com.marcusrosado.anibeam.ui.parts

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import com.marcusrosado.anibeam.ui.shell.Posture

/** How the two panes share the page. */
private enum class Lay { Stacked, Beside, Above }

private fun lay(posture: Posture): Lay {
    val seam = posture.seam
    return when {
        seam != null && seam.upright -> Lay.Beside
        seam != null -> Lay.Above
        posture.wide || posture.short -> Lay.Beside
        else -> Lay.Stacked
    }
}

/** A phone held upright, where [Panes] puts one pane over the other. */
fun stacked(posture: Posture) = lay(posture) == Lay.Stacked

/**
 * Two panes, a side and a main one, as the phone is held: one over the other on a phone held
 * upright, side by side with room or on its side, and either side of a seam that is there.
 * One tree in every posture; only where the panes sit moves, and it slides.
 *
 * Each pane is handed the system bars it touches, to pad by.
 */
@Composable
fun Panes(
    posture: Posture,
    insets: PaddingValues,
    modifier: Modifier = Modifier,
    side: @Composable (PaddingValues) -> Unit,
    main: @Composable (PaddingValues) -> Unit,
) {
    val seam = posture.seam
    val lay = lay(posture)
    // Where the side pane ends and the main one starts, in the page's own coordinates
    val (cut, gap) = when {
        seam != null -> seam.from to (seam.to - seam.from)
        lay == Lay.Beside -> min(posture.page * 0.42f, 420.dp) to 0.dp
        else -> 0.dp to 0.dp
    }
    val ends by animateDpAsState(cut, MaterialTheme.motionScheme.slowSpatialSpec(), label = "cut") // i18n: none
    val l = LayoutDirection.Ltr
    val start = insets.calculateStartPadding(l)
    val end = insets.calculateEndPadding(l)
    val top = insets.calculateTopPadding()
    val bottom = insets.calculateBottomPadding()
    val (sidePad, mainPad) = when (lay) {
        Lay.Stacked -> PaddingValues(start, top, end, 0.dp) to PaddingValues(start, 0.dp, end, bottom)
        Lay.Beside -> PaddingValues(start, top, 0.dp, bottom) to PaddingValues(0.dp, top, end, bottom)
        Lay.Above -> PaddingValues(start, top, end, 0.dp) to PaddingValues(start, 0.dp, end, bottom)
    }
    Layout({ side(sidePad); main(mainPad) }, modifier) { (a, b), c ->
        val w = c.maxWidth
        val h = c.maxHeight
        val split = ends.roundToPx().coerceIn(0, if (lay == Lay.Above) h else w)
        val skip = gap.roundToPx()
        when (lay) {
            Lay.Stacked -> {
                val pa = a.measure(Constraints(w, w, 0, h))
                val pb = b.measure(Constraints.fixed(w, (h - pa.height).coerceAtLeast(0)))
                layout(w, h) {
                    pa.place(0, 0)
                    pb.place(0, pa.height)
                }
            }
            Lay.Beside -> {
                val pa = a.measure(Constraints.fixed(split, h))
                val pb = b.measure(Constraints.fixed((w - split - skip).coerceAtLeast(0), h))
                layout(w, h) {
                    pa.place(0, 0)
                    pb.place(split + skip, 0)
                }
            }
            Lay.Above -> {
                val pa = a.measure(Constraints.fixed(w, split))
                val pb = b.measure(Constraints.fixed(w, (h - split - skip).coerceAtLeast(0)))
                layout(w, h) {
                    pa.place(0, 0)
                    pb.place(0, split + skip)
                }
            }
        }
    }
}
