package com.marcusrosado.anibeam.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.theme.Look
import kotlinx.coroutines.delay

/**
 * The seek bar, as the desktop draws it: a groove, the skip windows a brighter band, the
 * played part in the accent, a notch at each chapter. A drag moves the knob and the time
 * [scrub] reports, and the release seeks once, wherever it lands: a seek per move would read
 * as playing to the auto-skip and the ticks. The position is read where it is drawn, so a
 * moving bar recomposes nothing.
 */
@Composable
fun SeekBar(
    at: State<At>,
    duration: Double,
    bands: List<List<Double>>,
    chapters: List<Double>,
    onScrub: (Double?) -> Unit,
    onSeek: (Double) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = Look.colors
    // The scrub target while held, and after the release until playback reaches it, so the
    // knob does not flick back while mpv seeks. Negative when idle.
    var scrub by remember { mutableFloatStateOf(-1f) }
    var held by remember { mutableStateOf(false) }
    val length = duration.toFloat()
    fun timeAt(x: Float, across: Float) = if (length > 0f && across > 0f) (x / across).coerceIn(0f, 1f) * length else 0f
    // A seek mpv clamps or refuses never lands within reach: the knob goes back to the truth
    LaunchedEffect(scrub, held) {
        if (scrub >= 0f && !held) {
            delay(1_500)
            scrub = -1f
        }
    }
    // Settled: playback reached the place the drag let go of
    LaunchedEffect(at) {
        snapshotFlow { at.value.position }.collect { p ->
            if (!held && scrub >= 0f && kotlin.math.abs(p.toFloat() - scrub) < 2f) scrub = -1f
        }
    }
    val groove = Color.White.copy(alpha = 0.16f)
    val cached = Color.White.copy(alpha = 0.28f)
    val notch = c.ground
    val accent = c.accent
    Canvas(
        modifier.fillMaxWidth().height(40.dp)
            .semantics {
                progressBarRangeInfo = ProgressBarRangeInfo(at.value.position.toFloat(), 0f..length.coerceAtLeast(1f))
                setProgress { to ->
                    onSeek(to.toDouble())
                    true
                }
            }
            .pointerInput(length) {
                detectTapGestures { o ->
                    scrub = timeAt(o.x, size.width.toFloat())
                    onSeek(scrub.toDouble())
                }
            }
            .pointerInput(length) {
                detectHorizontalDragGestures(
                    onDragStart = { o ->
                        held = true
                        scrub = timeAt(o.x, size.width.toFloat())
                        onScrub(scrub.toDouble())
                    },
                    onDragEnd = {
                        held = false
                        onSeek(scrub.toDouble())
                        onScrub(null)
                    },
                    onDragCancel = {
                        held = false
                        scrub = -1f
                        onScrub(null)
                    },
                ) { change, _ ->
                    change.consume()
                    scrub = timeAt(change.position.x, size.width.toFloat())
                    onScrub(scrub.toDouble())
                }
            },
    ) {
        val h = 4.dp.toPx()
        val y = (size.height - h) / 2
        val r = CornerRadius(h / 2)
        fun x(t: Float) = if (length > 0f) (t / length).coerceIn(0f, 1f) * size.width else 0f
        val now = at.value
        val played = if (scrub >= 0f) scrub else now.position.toFloat()
        drawRoundRect(groove, Offset(0f, y), Size(size.width, h), r)
        if (now.cached > now.position) {
            drawRoundRect(cached, Offset(0f, y), Size(x(now.cached.toFloat()), h), r)
        }
        bands.forEachIndexed { i, b ->
            if (b.size < 2) return@forEachIndexed
            val from = x(b[0].toFloat())
            val w = (x(b[1].toFloat()) - from).coerceAtLeast(2.dp.toPx())
            drawRoundRect(Color.White.copy(alpha = if (i == 0) 0.38f else 0.24f), Offset(from, y), Size(w, h), r)
        }
        drawRoundRect(accent, Offset(0f, y), Size(x(played), h), r)
        chapters.forEach { t ->
            if (t > 1 && t < length - 1) {
                val cx = x(t.toFloat())
                drawRect(notch, Offset(cx - 1.dp.toPx(), y), Size(2.dp.toPx(), h))
            }
        }
        val knob = if (held) 6.dp.toPx() else 4.dp.toPx()
        drawRoundRect(
            accent,
            Offset(x(played) - knob, size.height / 2 - knob * 2),
            Size(knob * 2, knob * 4),
            CornerRadius(knob),
        )
    }
}
