package com.marcusrosado.anibeam.player

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.delay

/**
 * Where the episode is: Material's slider, its track drawn with what is cached, the opening
 * and the credits as bands, and a notch at each chapter. A drag moves the thumb and the time
 * [onScrub] reports, and the release seeks once, wherever it lands: a seek per move would read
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
    val length = duration.toFloat().coerceAtLeast(1f)
    val slider = remember(length) { SliderState(at.value.position.toFloat().coerceIn(0f, length), trackRange = 0f..length) }
    // The scrub target while held, and after the release until playback reaches it, so the
    // thumb does not flick back while mpv seeks. Negative when idle.
    var scrub by remember { mutableFloatStateOf(-1f) }
    var held by remember { mutableStateOf(false) }
    val now by rememberUpdatedState(at)
    // A seek mpv clamps or refuses never lands within reach: the thumb goes back to the truth
    LaunchedEffect(scrub, held) {
        if (scrub >= 0f && !held) {
            delay(1_500)
            scrub = -1f
        }
    }
    LaunchedEffect(slider) {
        snapshotFlow { now.value.position.toFloat() to (held to scrub) }.collect { (p, _) ->
            // Settled: playback reached the place the drag let go of
            if (!held && scrub >= 0f && abs(p - scrub) < 2f) scrub = -1f
            if (scrub < 0f) slider.value = p.coerceIn(0f, length)
        }
    }
    val c = MaterialTheme.colorScheme
    val touch = remember { Touch() }
    Slider(
        state = slider,
        onValueChange = { to ->
            held = true
            scrub = to
            slider.value = to
            onScrub(to.toDouble())
        },
        modifier = modifier.height(48.dp),
        onValueChangeFinished = {
            held = false
            // A drag the system took away, as for the back gesture, leaves playback where it was
            if (touch.taken) scrub = -1f else if (scrub >= 0f) onSeek(scrub.toDouble())
            onScrub(null)
        },
        interactionSource = touch,
        thumb = { SliderDefaults.Thumb(touch, thumbSize = DpSize(4.dp, 28.dp)) },
        track = { state ->
            Canvas(Modifier.fillMaxWidth().height(10.dp).clip(MaterialTheme.shapes.small)) {
                fun x(t: Float) = (t / length).coerceIn(0f, 1f) * size.width
                drawRect(Color.White.copy(alpha = 0.18f))
                val cached = at.value.cached.toFloat()
                if (cached > state.value) drawRect(Color.White.copy(alpha = 0.18f), Offset.Zero, Size(x(cached), size.height))
                bands.forEachIndexed { i, b ->
                    if (b.size < 2) return@forEachIndexed
                    val from = x(b[0].toFloat())
                    val w = (x(b[1].toFloat()) - from).coerceAtLeast(2.dp.toPx())
                    drawRect(Color.White.copy(alpha = if (i == 0) 0.38f else 0.24f), Offset(from, 0f), Size(w, size.height))
                }
                drawRect(c.primary, Offset.Zero, Size(x(state.value), size.height))
                chapters.forEach { t ->
                    if (t > 1 && t < length - 1) drawRect(c.surface, Offset(x(t.toFloat()) - 1.dp.toPx(), 0f), Size(2.dp.toPx(), size.height))
                }
            }
        },
    )
}

/** Knows whether the last drag was let go of or taken away; the slider ends both the same way. */
private class Touch(private val inner: MutableInteractionSource = MutableInteractionSource()) : MutableInteractionSource by inner {
    var taken = false
        private set

    override suspend fun emit(interaction: Interaction) {
        note(interaction)
        inner.emit(interaction)
    }

    override fun tryEmit(interaction: Interaction): Boolean {
        note(interaction)
        return inner.tryEmit(interaction)
    }

    private fun note(interaction: Interaction) {
        taken = interaction is DragInteraction.Cancel
    }
}
