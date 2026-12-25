package com.marcusrosado.anibeam.player

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.TextButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.cast.CastSheet
import com.marcusrosado.anibeam.cast.rememberCasting
import com.marcusrosado.anibeam.cast.toPanel
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import java.util.Locale
import kotlin.math.abs
import kotlinx.serialization.Serializable

/** One track in a picker (`rust/src/player/controls.rs`). */
@Immutable
@Serializable
data class TrackRow(val id: Long, val label: String, val on: Boolean = false)

/** The audio track mpv numbers [id]; the series keeps it. */
class PickAudio(id: Long) : Do("""{"control":{"audio":{"id":$id}}}""")

/** The subtitle track mpv numbers [id], or none; the series keeps it. */
class PickSubtitles(id: Long?) : Do(if (id == null) """{"control":{"subtitles":{}}}""" else """{"control":{"subtitles":{"id":$id}}}""")

/** This episode's speed, which Next and Previous carry on. */
class SetSpeed(to: Double) : Do("""{"control":{"speed":{"to":$to}}}""")

/** A finger held on the picture plays at twice the speed until it lifts. */
class Hold(on: Boolean) : Do("""{"control":{"hold":{"on":$on}}}""")

/** The speeds the picker offers, as `controls::SPEEDS` has them. */
internal val SPEEDS = listOf(0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0)

/** `1.5×`, `0.75×`, `1×`. */
internal fun speedText(speed: Double): String {
    val n = if (speed % 1.0 == 0.0) speed.toLong().toString() else String.format(Locale.ROOT, "%s", speed)
    return "$n×" // i18n: none
}

/** The pickers the controls open. */
enum class Picker { Audio, Subtitles, Speed, Chapters, More, Sleep, Cast }

/** Audio, subtitles, speed, chapters, Mark watched, the rest and the lock, in a tile beside the header. */
@Composable
internal fun Tools(shown: Shown, open: (Picker) -> Unit, ask: (Do) -> Unit, lock: () -> Unit, modifier: Modifier = Modifier) {
    if (shown.waiting || shown.error != null) return
    Row(modifier.glass(CircleShape), verticalAlignment = Alignment.CenterVertically) {
        if (shown.audio.size > 1) {
            ChromeButton(R.drawable.ic_audio_lines, tr("player-chrome-audio"), onTap = { open(Picker.Audio) })
        }
        if (shown.subtitles.isNotEmpty()) {
            ChromeButton(
                R.drawable.ic_captions,
                tr(if (shown.subtitlesOff) "player-chrome-subtitles-off" else "player-chrome-subtitles"),
                onTap = { open(Picker.Subtitles) },
                faint = shown.subtitlesOff,
            )
        }
        SpeedButton(shown.speed) { open(Picker.Speed) }
        if (shown.chapters.size > 1) ChromeButton(R.drawable.ic_list_video, tr("player-chrome-chapters"), onTap = { open(Picker.Chapters) })
        if (shown.canMark) ChromeButton(R.drawable.ic_check, tr("player-chrome-mark-watched"), onTap = { ask(Mark) })
        ChromeButton(R.drawable.ic_cast, tr("player-chrome-cast"), onTap = { open(Picker.Cast) })
        ChromeButton(R.drawable.ic_ellipsis, tr("player-chrome-more"), onTap = { open(Picker.More) })
        ChromeButton(R.drawable.ic_lock, tr("player-lock"), onTap = lock)
    }
}

/** The speed as a word, in the accent while it is not 1×. */
@Composable
private fun SpeedButton(speed: Double, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val name = tr("phone-player-speed")
    TextButton(
        onTap, Modifier.heightIn(min = 48.dp).semantics { contentDescription = name },
        colors = ButtonDefaults.textButtonColors(contentColor = if (speed != 1.0) c.primary else c.onSurface),
    ) { Text(speedText(speed)) }
}

/** One picker, as a sheet: a tap picks and closes it. */
@Composable
internal fun PickerSheet(picker: Picker, shown: Shown, position: () -> Double, ask: (Do) -> Unit, open: (Picker) -> Unit, close: () -> Unit) {
    val title = when (picker) {
        Picker.Audio -> tr("player-audio")
        Picker.Subtitles -> tr("player-subtitles")
        Picker.Speed -> tr("phone-player-speed")
        Picker.Chapters -> return ChaptersSheet(shown, position, ask, close)
        Picker.More -> return MoreSheet(shown, ask, open, close)
        // Back from the timer goes back to More, where it was opened
        Picker.Sleep -> return SleepSheet(shown, ask, close = { open(Picker.More) })
        Picker.Cast -> return TvSheet(close)
    }
    val pick = { what: Do ->
        ask(what)
        close()
    }
    Sheet(close, title) {
        when (picker) {
            Picker.Audio -> shown.audio.forEach { r -> SheetRow(r.label, { pick(PickAudio(r.id)) }, on = r.on) }
            Picker.Subtitles -> {
                SheetRow(tr("player-chrome-subtitles-off"), { pick(PickSubtitles(null)) }, on = shown.subtitlesOff)
                shown.subtitles.forEach { r -> SheetRow(r.label, { pick(PickSubtitles(r.id)) }, on = r.on) }
            }
            Picker.Speed -> SPEEDS.forEach { s ->
                SheetRow(speedText(s), { pick(SetSpeed(s)) }, on = abs(s - shown.speed) < 0.01)
            }
            Picker.Chapters, Picker.More, Picker.Sleep, Picker.Cast -> Unit
        }
    }
}

/**
 * The TVs to cast to. Once one answered the player has stopped and given the TV its episode
 * from where it was, and the panel takes the player's place.
 */
@Composable
private fun TvSheet(close: () -> Unit) {
    val casting = rememberCasting()
    val panel by casting.panel.collectAsStateWithLifecycle()
    val nav = LocalNav.current
    CastSheet(casting, panel, onClose = close) {
        close()
        // The answer can come after a Back: the player gives way to the panel only while on top
        if (nav.here is Route.Player) nav.swap(Route.Cast) else toPanel(nav)
    }
}

/** The pill that says a held finger plays at twice the speed. */
@Composable
internal fun HoldPill(modifier: Modifier = Modifier) {
    Box(modifier.glass(CircleShape).heightIn(min = 36.dp).padding(horizontal = 16.dp), Alignment.Center) {
        Text(tr("player-hold-speed"), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
    }
}
