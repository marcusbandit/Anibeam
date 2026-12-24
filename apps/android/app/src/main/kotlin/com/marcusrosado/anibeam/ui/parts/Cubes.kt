package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Palette

/** What a cube of each code is filled with and edged by, as `Tokens.cubeStates` on the desktop. */
fun Palette.cube(code: Char): Pair<Color?, Color?> = when (code) {
    'w' -> green to null
    'l' -> green.copy(alpha = if (dark) 0.2f else 0.16f) to green
    'd' -> ink to null
    't' -> purple to null
    'm' -> yellow to null
    'e' -> red to null
    'f' -> null to ink.copy(alpha = if (dark) 0.2f else 0.28f)
    else -> ink.copy(alpha = if (dark) 0.16f else 0.18f) to null
}

/**
 * A show's episodes in one line, one mark each. Past what the width holds at a mark's least,
 * the marks stand for runs of episodes and take the state that opens the run.
 */
@Composable
fun Cubes(codes: String, modifier: Modifier = Modifier, height: Dp = 5.dp) {
    val c = Look.colors
    Spacer(
        modifier.fillMaxWidth().height(height).drawBehind {
            if (codes.isEmpty()) return@drawBehind
            val gap = 2.dp.toPx()
            val least = 3.dp.toPx()
            val room = ((size.width + gap) / (least + gap)).toInt().coerceAtLeast(1)
            val n = minOf(codes.length, room)
            val w = minOf((size.width - gap * (n - 1)) / n, size.height * 2.4f)
            val r = CornerRadius(minOf(w, size.height) * 0.3f)
            val edge = 1.dp.toPx()
            for (i in 0 until n) {
                val (fill, line) = c.cube(codes[i * codes.length / n])
                val at = Offset(i * (w + gap), 0f)
                if (fill != null) drawRoundRect(fill, at, Size(w, size.height), r)
                if (line != null) {
                    drawRoundRect(line, at + Offset(edge / 2, edge / 2), Size(w - edge, size.height - edge), r, Stroke(edge))
                }
            }
        },
    )
}
