package com.marcusrosado.anibeam.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import kotlin.math.roundToInt

/** The subtitle size moves by [by], a share of the plain size; the settings keep it. */
class SizeSubtitles(by: Double) : Do("""{"control":{"sub_size":{"by":$by}}}""")

/** The picture covers the screen, or fits inside it, for every episode while the app runs. */
class Fill(on: Boolean) : Do("""{"control":{"fill":{"on":$on}}}""")

/** Pause after [minutes], at the end of this episode, or neither (`controls::Control::Sleep`). */
class Sleep(minutes: Int?, end: Boolean = false) : Do(
    when {
        minutes != null -> """{"control":{"sleep":{"minutes":$minutes}}}"""
        end -> """{"control":{"sleep":{"end":true}}}"""
        else -> """{"control":{"sleep":{}}}"""
    },
)

/** The sleep timer's choices: off, minutes, and the end of the episode. */
internal sealed interface SleepFor {
    data object Off : SleepFor
    data class Minutes(val minutes: Int) : SleepFor
    data object End : SleepFor
}

internal val SLEEPS: List<SleepFor> = listOf(SleepFor.Off) + listOf(15, 30, 45, 60).map { SleepFor.Minutes(it) } + SleepFor.End

internal fun Shown.sleepFor(): SleepFor = when {
    sleepEnd -> SleepFor.End
    sleepMinutes > 0 -> SleepFor.Minutes(sleepMinutes)
    else -> SleepFor.Off
}

@Composable
internal fun sleepWord(s: SleepFor): String = when (s) {
    SleepFor.Off -> tr("common-off")
    is SleepFor.Minutes -> tr("player-sleep-minutes", "minutes" to s.minutes)
    SleepFor.End -> tr("player-sleep-end")
}

/** `120%`, as `controls::percent` writes a subtitle size. */
internal fun percent(share: Double): String = "${(share * 100).roundToInt()}%" // i18n: none

/** The settings allow subtitles from half to twice the plain size. */
private const val SMALLEST = 0.5
private const val LARGEST = 2.0

/** The rest of the player: the subtitle size, the delays, Fill and the sleep timer. */
@Composable
internal fun MoreSheet(shown: Shown, ask: (Do) -> Unit, open: (Picker) -> Unit, close: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Sheet(close, tr("player-chrome-more")) {
        if (shown.subtitles.isNotEmpty()) {
            Stepped(
                tr("player-sub-size"), percent(shown.subSize), lit = shown.subSize != 1.0,
                less = tr("player-sub-size-smaller") to (shown.subSize > SMALLEST + 1e-6),
                more = tr("player-sub-size-bigger") to (shown.subSize < LARGEST - 1e-6),
                step = { ask(SizeSubtitles(it * 0.1)) },
            )
        }
        DelayRow(tr("player-more-sub-delay"), shown.subtitleDelay, "subtitles", "player-delays-subtitles-earlier", "player-delays-subtitles-later", ask)
        DelayRow(tr("player-more-audio-delay"), shown.audioDelay, "audio", "player-delays-audio-earlier", "player-delays-audio-later", ask)
        val plain = ListItemDefaults.colors(containerColor = Color.Transparent)
        val room = PaddingValues(horizontal = 24.dp, vertical = 12.dp)
        ListItem(
            checked = shown.fill, onCheckedChange = { ask(Fill(it)) }, colors = plain, contentPadding = room,
            shapes = ListItemDefaults.shapes(), trailingContent = { Switch(shown.fill, null) },
        ) { Text(tr("player-fill")) }
        val sleep = shown.sleepFor()
        ListItem(
            onClick = { open(Picker.Sleep) }, colors = plain, contentPadding = room,
            trailingContent = {
                Text(sleepWord(sleep), style = MaterialTheme.typography.bodyMedium, color = if (sleep != SleepFor.Off) c.primary else c.onSurfaceVariant)
            },
        ) { Text(tr("player-sleep")) }
    }
}

/** A value stepped down and up, as the delays are. */
@Composable
private fun Stepped(name: String, value: String, lit: Boolean, less: Pair<String, Boolean>, more: Pair<String, Boolean>, step: (Int) -> Unit) {
    val c = MaterialTheme.colorScheme
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f).padding(start = 8.dp), style = MaterialTheme.typography.bodyMedium, color = c.onSurface)
        StepButton("−", less.first, enabled = less.second) { step(-1) } // i18n: none
        Text(value, Modifier.width(80.dp), style = MaterialTheme.typography.labelMedium, color = if (lit) c.primary else c.onSurfaceVariant, textAlign = TextAlign.Center)
        StepButton("+", more.first, enabled = more.second) { step(1) } // i18n: none
        // Where the delays have their reset, so the values line up
        Spacer(Modifier.size(48.dp))
    }
}

/** The sleep timer's choices; a pick starts it again from now. */
@Composable
internal fun SleepSheet(shown: Shown, ask: (Do) -> Unit, close: () -> Unit) {
    val now = shown.sleepFor()
    Sheet(close, tr("player-sleep")) {
        SLEEPS.forEach { s ->
            SheetRow(sleepWord(s), {
                ask(
                    when (s) {
                        SleepFor.Off -> Sleep(null)
                        is SleepFor.Minutes -> Sleep(s.minutes)
                        SleepFor.End -> Sleep(null, end = true)
                    },
                )
                close()
            }, on = s == now)
        }
    }
}

/** The chapters by name, or by number where the file names none, each a jump to its start. */
@Composable
internal fun ChaptersSheet(shown: Shown, position: () -> Double, ask: (Do) -> Unit, close: () -> Unit) {
    val c = MaterialTheme.colorScheme
    // Only a new chapter draws the rows again, not every move of the position
    val here by remember(shown.chapters) { derivedStateOf { shown.chapters.indexOfLast { it <= position() + 0.5 } } }
    Sheet(close, tr("player-chrome-chapters")) {
        shown.chapters.forEachIndexed { i, start ->
            val title = shown.chapterTitles.getOrNull(i).orEmpty()
            val name = if (title.isEmpty()) tr("player-chapter", "number" to i + 1) else title
            ListItem(
                onClick = {
                    ask(Do.Seek(start))
                    close()
                },
                colors = ListItemDefaults.colors(containerColor = Color.Transparent, contentColor = if (i == here) c.primary else c.onSurface),
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 12.dp),
                trailingContent = { Text(clock(start), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant) },
            ) { Text(name) }
        }
    }
}
