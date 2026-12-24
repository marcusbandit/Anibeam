package com.marcusrosado.anibeam.player

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.ActivityInfo
import android.media.AudioManager
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.ui.draw.alpha
import kotlin.coroutines.cancellation.CancellationException
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.delay
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/** One delay moves by [by] seconds, or back to 0 with none (`controls::Control::Delay`). */
class Nudge(of: String, by: Double?) :
    Do(if (by == null) """{"control":{"delay":{"of":"$of"}}}""" else """{"control":{"delay":{"of":"$of","by":$by}}}""")

/** Marks the episode watched where it lives; the player says how it went. */
data object Mark : Do("""{"control":"mark"}""")

/** `+0.1 s`, `-0.25 s`, `0.0 s`, as `controls::seconds` writes a delay. */
internal fun seconds(v: Double): String {
    val r = (v * 100).roundToInt() / 100.0
    val value = when {
        r == 0.0 -> "0.0" // i18n: none
        abs(r * 10 - (r * 10).roundToInt()) > 1e-6 -> String.format(Locale.ROOT, "%+.2f", r)
        else -> String.format(Locale.ROOT, "%+.1f", r)
    }
    return tr("phone-player-delay-seconds", "value" to value)
}

/** The delays, a row each: a step earlier, the value, a step later, and back to 0. */
@Composable
internal fun DelaySheet(shown: Shown, ask: (Do) -> Unit, close: () -> Unit) {
    Sheet(close, tr("player-delays-title")) {
        DelayRow(tr("player-delays-subtitles"), shown.subtitleDelay, "subtitles", "player-delays-subtitles-earlier", "player-delays-subtitles-later", ask)
        DelayRow(tr("player-delays-audio"), shown.audioDelay, "audio", "player-delays-audio-earlier", "player-delays-audio-later", ask)
    }
}

@Composable
private fun DelayRow(name: String, value: Double, of: String, earlier: String, later: String, ask: (Do) -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f).padding(start = 8.dp), style = Type.body, color = c.text)
        StepButton("−", tr(earlier)) { ask(Nudge(of, -0.1)) } // i18n: none
        Text(
            seconds(value), Modifier.width(80.dp), style = Type.figure,
            color = if (value != 0.0) c.accentInk else c.dim, textAlign = TextAlign.Center,
        )
        StepButton("+", tr(later)) { ask(Nudge(of, 0.1)) } // i18n: none
        ChromeButton(R.drawable.ic_rotate_ccw, tr("player-delays-reset"), onTap = { ask(Nudge(of, null)) }, enabled = value != 0.0)
    }
}

@Composable
private fun StepButton(sign: String, name: String, onTap: () -> Unit) {
    Box(
        Modifier.size(Space.touch).clip(CircleShape).background(Look.colors.raised)
            .clickable(onClickLabel = name, role = Role.Button, onClick = onTap)
            .semantics { contentDescription = name },
        Alignment.Center,
    ) { Text(sign, style = Type.title, color = Look.colors.text) }
}

/**
 * Locked, every touch on the player is let go but one: Unlock stays, faint, and a tap or
 * Back brings it up for a moment. Back does nothing more until it is pressed.
 */
@Composable
internal fun LockCover(unlock: () -> Unit) {
    var hint by remember { mutableIntStateOf(0) }
    PredictiveBackHandler { progress ->
        try {
            progress.collect {}
            hint++
        } catch (_: CancellationException) {
            // The swipe went back to where it started
        }
    }
    LaunchedEffect(hint) {
        if (hint > 0) {
            delay(2_500)
            hint = 0
        }
    }
    Box(
        Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { hint++ } }.padding(bottom = 32.dp),
        Alignment.BottomCenter,
    ) {
        val strength by animateFloatAsState(if (hint > 0) 1f else 0.35f, label = "unlock") // i18n: none
        Row(
            Modifier.alpha(strength).glass(CircleShape).clickable(role = Role.Button, onClick = unlock)
                .heightIn(min = Space.touch).padding(horizontal = 20.dp),
            Arrangement.spacedBy(10.dp),
            Alignment.CenterVertically,
        ) {
            Icon(painterResource(R.drawable.ic_lock_open), null, Modifier.size(20.dp), Look.colors.text)
            Text(tr("player-unlock"), style = Type.strong, color = Look.colors.text)
        }
    }
}

/** What a vertical swipe sets: the window's brightness on the left, the sound on the right. */
enum class Level { Brightness, Volume }

/** The swipe now showing, and where it stands from 0 to 1. */
@Stable
internal class Swipe {
    var level by mutableStateOf<Level?>(null)
    var at by mutableFloatStateOf(0f)
}

/** The phone's side of a swipe: the window's brightness and the media volume. */
internal interface Levels {
    fun read(level: Level): Float
    fun write(level: Level, to: Float)
}

/** The real window and speaker. Brightness is the window's own and goes with the player. */
private class DeviceLevels(private val context: Context) : Levels {
    private val audio = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager

    override fun read(level: Level): Float = when (level) {
        Level.Brightness -> {
            val own = context.activity()?.window?.attributes?.screenBrightness ?: -1f
            if (own >= 0f) {
                own
            } else {
                // The system's own level, on its 0 to 255 scale; some phones count higher
                runCatching { Settings.System.getInt(context.contentResolver, Settings.System.SCREEN_BRIGHTNESS) / 255f }
                    .getOrDefault(0.5f).coerceIn(0f, 1f)
            }
        }
        Level.Volume -> audio?.let {
            it.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / it.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        } ?: 0f
    }

    override fun write(level: Level, to: Float) {
        when (level) {
            Level.Brightness -> context.activity()?.window?.let { w ->
                w.attributes = w.attributes.apply { screenBrightness = to.coerceIn(0.01f, 1f) }
            }
            Level.Volume -> audio?.let {
                val max = it.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
                it.setStreamVolume(AudioManager.STREAM_MUSIC, (to * max).roundToInt().coerceIn(0, max), 0)
            }
        }
    }
}

/** The device's levels, with the window's brightness given back when the player goes. */
@Composable
internal fun rememberLevels(): Levels {
    val view = LocalView.current
    val levels = remember(view) { DeviceLevels(view.context) }
    DisposableEffect(view) {
        onDispose {
            view.context.activity()?.window?.let { w ->
                w.attributes = w.attributes.apply { screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE }
            }
        }
    }
    return levels
}

/** A vertical swipe on the left half sets the brightness, on the right half the volume. */
internal fun Modifier.swipeLevels(levels: Levels, swipe: Swipe): Modifier = pointerInput(levels) {
    var from = 0f
    detectVerticalDragGestures(
        onDragStart = { o ->
            val level = if (o.x < size.width / 2) Level.Brightness else Level.Volume
            from = levels.read(level)
            swipe.at = from
            swipe.level = level
        },
        onDragEnd = { swipe.level = null },
        onDragCancel = { swipe.level = null },
    ) { change, dy ->
        val level = swipe.level ?: return@detectVerticalDragGestures
        change.consume()
        // The whole height is the whole range
        from = (from - dy / size.height).coerceIn(0f, 1f)
        swipe.at = from
        levels.write(level, from)
    }
}

/** The level a swipe sets, as a bar that fills, at the side it was swiped on. */
@Composable
internal fun LevelBar(swipe: Swipe, modifier: Modifier = Modifier) {
    val level = swipe.level ?: return
    val c = Look.colors
    Column(
        modifier.glass(CircleShape).padding(vertical = 14.dp, horizontal = 10.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterHorizontally,
    ) {
        Box(Modifier.width(6.dp).height(120.dp).clip(CircleShape).background(c.text.copy(alpha = 0.18f)), Alignment.BottomCenter) {
            Box(Modifier.fillMaxWidth().height(120.dp * swipe.at).background(c.accent))
        }
        Icon(
            painterResource(if (level == Level.Brightness) R.drawable.ic_sun else R.drawable.ic_volume_2),
            null, Modifier.size(20.dp), c.text,
        )
    }
}

/** A folded phone plays sideways, either way up, and turns back when the player goes. */
@Composable
internal fun Landscape() {
    val view = LocalView.current
    val narrow = LocalConfiguration.current.smallestScreenWidthDp < 600
    DisposableEffect(view, narrow) {
        val activity = view.context.activity()
        val was = activity?.requestedOrientation
        if (narrow) activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        onDispose { if (narrow && was != null) activity.requestedOrientation = was }
    }
}

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}
