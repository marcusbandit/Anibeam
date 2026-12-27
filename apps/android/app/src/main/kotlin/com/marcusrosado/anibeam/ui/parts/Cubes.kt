package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.theme.Marks
import com.marcusrosado.anibeam.ui.theme.marks

/** What a cube of each code is filled with and edged by, as `Tokens.cubeStates` on the desktop. */
fun cube(code: Char, c: ColorScheme, m: Marks): Pair<Color?, Color?> = when (code) {
    'w' -> m.green to null
    'l' -> m.green.copy(alpha = if (m.dark) 0.2f else 0.16f) to m.green
    'd' -> c.onSurface to null
    't' -> m.purple to null
    'm' -> m.yellow to null
    'e' -> c.error to null
    'f' -> null to c.onSurface.copy(alpha = if (m.dark) 0.2f else 0.28f)
    else -> c.onSurface.copy(alpha = if (m.dark) 0.16f else 0.18f) to null
}

/**
 * A show's episodes in one line, one mark each. Past what the width holds at a mark's least,
 * the marks stand for runs of episodes and take the most urgent state in the run.
 */
@Composable
fun Cubes(codes: String, modifier: Modifier = Modifier, height: Dp = 5.dp) {
    val c = MaterialTheme.colorScheme
    val m = MaterialTheme.marks
    Spacer(
        modifier.fillMaxWidth().height(height).drawBehind {
            if (codes.isEmpty()) return@drawBehind
            val gap = 2.dp.toPx()
            val least = 3.dp.toPx()
            val room = ((size.width + gap) / (least + gap)).toInt().coerceAtLeast(1)
            // Episodes past the room fold together, and a folded mark keeps the most urgent
            // state among them, the desktop's rule, so a gap never hides inside a run
            val fold = ((codes.length + room - 1) / room).coerceAtLeast(1)
            val cells = (codes.indices step fold).map { from ->
                (from until minOf(codes.length, from + fold)).map(codes::get).minBy { urgency(it) }
            }
            val n = cells.size
            val w = minOf((size.width - gap * (n - 1)) / n, size.height * 2.4f)
            val r = CornerRadius(minOf(w, size.height) * 0.3f)
            val edge = 1.dp.toPx()
            for (i in 0 until n) {
                val (fill, line) = cube(cells[i], c, m)
                val at = Offset(i * (w + gap), 0f)
                if (fill != null) drawRoundRect(fill, at, Size(w, size.height), r)
                if (line != null) {
                    drawRoundRect(line, at + Offset(edge / 2, edge / 2), Size(w - edge, size.height - edge), r, Stroke(edge))
                }
            }
        },
    )
}

/** The order a folded mark picks its state in, most urgent first: the desktop's `urgency`. */
private const val URGENCY = "emtpgadlwfn" // i18n: none

private fun urgency(code: Char) = URGENCY.indexOf(code).let { if (it < 0) 4 else it }
