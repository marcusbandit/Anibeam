package com.marcusrosado.anibeam.settings

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type

/** A few rows that belong together, on one pane, under an optional name. */
@Composable
fun Group(title: String? = null, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val c = Look.colors
    Column(modifier.fillMaxWidth().padding(bottom = 20.dp)) {
        if (title != null) {
            Text(
                title,
                Modifier.padding(start = 16.dp, bottom = 8.dp).semantics { heading() },
                style = Type.strong, color = c.dim,
            )
        }
        Column(
            Modifier.fillMaxWidth().clip(Corner.pane).background(c.line),
            Arrangement.spacedBy(1.dp),
        ) { content() }
    }
}

/** A row's frame: a touch target at least, the surface, the name and what sits at its end. */
@Composable
private fun Line(
    modifier: Modifier,
    title: String,
    value: String?,
    ink: Color = Look.colors.text,
    @DrawableRes icon: Int? = null,
    end: @Composable () -> Unit = {},
) {
    val c = Look.colors
    Row(
        modifier.fillMaxWidth().background(c.surface).heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(14.dp),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Glyph(icon, tint = if (ink == c.text) c.dim else ink)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(title, style = Type.body, color = ink)
            if (!value.isNullOrEmpty()) Text(value, style = Type.ledger, color = c.dim)
        }
        end()
    }
}

/** A row that opens something, or does it. [value] is the state it is in now. */
@Composable
fun LinkRow(
    title: String,
    onTap: () -> Unit,
    value: String? = null,
    @DrawableRes icon: Int? = null,
    danger: Boolean = false,
    dot: Boolean = false,
    chevron: Boolean = true,
) {
    val c = Look.colors
    Line(Modifier.clickable(role = Role.Button, onClick = onTap), title, value, if (danger) c.red else c.text, icon) {
        if (dot) Box(Modifier.size(8.dp).clip(CircleShape).background(c.accent))
        if (chevron) Glyph(R.drawable.ic_chevron_right, tint = c.faint)
    }
}

/** A row that is only words: a fact, or what the person needs to know and can find nowhere else. */
@Composable
fun FactRow(title: String, value: String? = null) = Line(Modifier, title, value)

@Composable
fun SwitchRow(title: String, on: Boolean, onChange: (Boolean) -> Unit, value: String? = null, enabled: Boolean = true) {
    val c = Look.colors
    Line(
        Modifier.toggleable(value = on, enabled = enabled, role = Role.Switch, onValueChange = onChange),
        title, value, if (enabled) c.text else c.faint,
    ) {
        Switch(
            on, null, enabled = enabled,
            colors = SwitchDefaults.colors(
                checkedThumbColor = c.onAccent, checkedTrackColor = c.accent, checkedBorderColor = c.accent,
                uncheckedThumbColor = c.dim, uncheckedTrackColor = c.raised, uncheckedBorderColor = c.lineStrong,
            ),
        )
    }
}

/** One of a few: the row says which, and a sheet picks another. */
@Composable
fun <T> ChoiceRow(title: String, options: List<T>, picked: T, word: (T) -> String, onPick: (T) -> Unit, @DrawableRes icon: Int? = null) {
    var open by rememberSaveable { mutableStateOf(false) }
    LinkRow(title, { open = true }, value = word(picked), icon = icon)
    if (open) {
        Sheet({ open = false }, title) {
            options.forEach { o ->
                SheetRow(word(o), {
                    open = false
                    onPick(o)
                }, on = o == picked)
            }
        }
    }
}

/** A whole number stepped down and up within [range]. */
@Composable
fun StepRow(title: String, value: Int, range: IntRange, onChange: (Int) -> Unit, shown: (Int) -> String = { "$it" }) {
    val c = Look.colors
    Line(Modifier, title, null) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconTap(R.drawable.ic_chevron_down, tr("settings-step-less"), { onChange((value - 1).coerceIn(range)) }, tint = if (value > range.first) c.text else c.faint)
            Text(shown(value), Modifier.widthIn(min = 40.dp), style = Type.figure, color = c.text, textAlign = TextAlign.Center)
            IconTap(R.drawable.ic_chevron_down, tr("settings-step-more"), { onChange((value + 1).coerceIn(range)) }, Modifier.rotate(180f), tint = if (value < range.last) c.text else c.faint)
        }
    }
}

/** A value slid along [range]; [onDone] hears where it stopped, [shown] says it as it moves. */
@Composable
fun SliderRow(title: String, value: Float, range: ClosedFloatingPointRange<Float>, onDone: (Float) -> Unit, shown: (Float) -> String, steps: Int = 0) {
    val c = Look.colors
    var at by remember(value) { mutableFloatStateOf(value) }
    Column(Modifier.fillMaxWidth().background(c.surface).padding(16.dp, 12.dp, 16.dp, 4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, Modifier.weight(1f), style = Type.body, color = c.text)
            Text(shown(at), style = Type.figure, color = c.dim)
        }
        Slider(
            at, { at = it }, Modifier.heightIn(min = Space.touch),
            valueRange = range, steps = steps, onValueChangeFinished = { onDone(at) },
            colors = SliderDefaults.colors(
                thumbColor = c.accent, activeTrackColor = c.accent, inactiveTrackColor = c.raised,
                activeTickColor = c.onAccent, inactiveTickColor = c.lineStrong,
            ),
        )
    }
}

/** Under a group: what just happened there. */
@Composable
fun Notice(line: String?) {
    if (line.isNullOrEmpty()) return
    Text(line, Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 20.dp), style = Type.body, color = Look.colors.dim)
}
