package com.marcusrosado.anibeam.player

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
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
    val c = Look.colors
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
        Row(
            Modifier.fillMaxWidth().toggleable(value = shown.fill, role = Role.Switch, onValueChange = { ask(Fill(it)) })
                .heightIn(min = 56.dp).padding(horizontal = 24.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(tr("player-fill"), Modifier.weight(1f), style = Type.body, color = c.text)
            Switch(
                shown.fill, null,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = c.onAccent, checkedTrackColor = c.accent, checkedBorderColor = c.accent,
                    uncheckedThumbColor = c.dim, uncheckedTrackColor = c.raised, uncheckedBorderColor = c.lineStrong,
                ),
            )
        }
        val sleep = shown.sleepFor()
        Row(
            Modifier.fillMaxWidth().clickable(role = Role.Button) { open(Picker.Sleep) }
                .heightIn(min = 56.dp).padding(horizontal = 24.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterVertically,
        ) {
            Text(tr("player-sleep"), Modifier.weight(1f), style = Type.body, color = c.text)
            Text(sleepWord(sleep), style = Type.body, color = if (sleep != SleepFor.Off) c.accentInk else c.dim)
        }
    }
}

/** A value stepped down and up, as the delays are. */
@Composable
private fun Stepped(name: String, value: String, lit: Boolean, less: Pair<String, Boolean>, more: Pair<String, Boolean>, step: (Int) -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 56.dp).padding(horizontal = 16.dp),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        Text(name, Modifier.weight(1f).padding(start = 8.dp), style = Type.body, color = c.text)
        StepButton("−", less.first, enabled = less.second) { step(-1) } // i18n: none
        Text(value, Modifier.width(80.dp), style = Type.figure, color = if (lit) c.accentInk else c.dim, textAlign = TextAlign.Center)
        StepButton("+", more.first, enabled = more.second) { step(1) } // i18n: none
        // Where the delays have their reset, so the values line up
        Spacer(Modifier.size(Space.touch))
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
    val c = Look.colors
    // Only a new chapter draws the rows again, not every move of the position
    val here by remember(shown.chapters) { derivedStateOf { shown.chapters.indexOfLast { it <= position() + 0.5 } } }
    Sheet(close, tr("player-chrome-chapters")) {
        shown.chapters.forEachIndexed { i, start ->
            val title = shown.chapterTitles.getOrNull(i).orEmpty()
            val name = if (title.isEmpty()) tr("player-chapter", "number" to i + 1) else title
            Row(
                Modifier.fillMaxWidth().clickable {
                    ask(Do.Seek(start))
                    close()
                }.heightIn(min = 52.dp).padding(horizontal = 24.dp, vertical = 8.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                Text(name, Modifier.weight(1f), style = Type.body, color = if (i == here) c.accentInk else c.text)
                Text(clock(start), style = Type.figure, color = c.dim)
            }
        }
    }
}
