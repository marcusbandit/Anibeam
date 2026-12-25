package com.marcusrosado.anibeam.settings

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Badge
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemColors
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow

/**
 * The rows of one [Group], collected before any is drawn, so each knows its place and rounds
 * its corners for it, whichever rows a condition left out.
 */
class GroupScope internal constructor() {
    internal val rows = mutableListOf<Pair<Any?, @Composable (ListItemShapes) -> Unit>>()

    /** A row of its own making, handed the shape its place gives it. */
    fun row(key: Any? = null, content: @Composable (ListItemShapes) -> Unit) {
        rows += key to content
    }
}

/** A few rows that belong together, joined into one rounded block under an optional name. */
@Composable
fun Group(title: String? = null, modifier: Modifier = Modifier, content: GroupScope.() -> Unit) {
    val rows = GroupScope().apply(content).rows
    if (rows.isEmpty()) return
    Column(modifier.fillMaxWidth().padding(bottom = 24.dp)) {
        if (title != null) {
            Text(
                title,
                Modifier.padding(start = 16.dp, bottom = 8.dp).semantics { heading() },
                style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
            rows.forEachIndexed { i, (k, row) ->
                key(k ?: i) { row(ListItemDefaults.segmentedShapes(i, rows.size)) }
            }
        }
    }
}

/** A row raised off the page, which is the same colour as Material's own segmented rows. */
@Composable
internal fun rowColors(danger: Boolean = false): ListItemColors {
    val c = MaterialTheme.colorScheme
    return if (danger) {
        ListItemDefaults.segmentedColors(containerColor = c.surfaceContainer, contentColor = c.error, leadingContentColor = c.error)
    } else {
        ListItemDefaults.segmentedColors(containerColor = c.surfaceContainer)
    }
}

/** A row that opens something, or does it. [value] is the state it is in now. */
fun GroupScope.LinkRow(
    title: String,
    onTap: () -> Unit,
    value: String? = null,
    @DrawableRes icon: Int? = null,
    danger: Boolean = false,
    dot: Boolean = false,
    chevron: Boolean = true,
) = row(title) { shapes ->
    SegmentedListItem(
        onClick = onTap,
        shapes = shapes,
        leadingContent = icon?.let { { Glyph(it) } },
        supportingContent = value?.takeIf { it.isNotEmpty() }?.let { { Text(it) } },
        trailingContent = if (dot || chevron) ({
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (dot) Badge()
                if (chevron) Glyph(R.drawable.ic_chevron_right)
            }
        }) else null,
        colors = rowColors(danger),
    ) { Text(title) }
}

/** A row that is only words: a fact, or what the person needs to know and can find nowhere else. */
fun GroupScope.FactRow(title: String, value: String? = null) = row(title) { shapes ->
    SegmentedListItem(
        shapes = shapes,
        supportingContent = value?.takeIf { it.isNotEmpty() }?.let { { Text(it) } },
        colors = rowColors(),
    ) { Text(title) }
}

fun GroupScope.SwitchRow(title: String, on: Boolean, onChange: (Boolean) -> Unit, value: String? = null, enabled: Boolean = true) = row(title) { shapes ->
    SegmentedListItem(
        onClick = { onChange(!on) },
        shapes = shapes,
        modifier = Modifier.semantics {
            role = Role.Switch
            toggleableState = ToggleableState(on)
        },
        enabled = enabled,
        supportingContent = value?.takeIf { it.isNotEmpty() }?.let { { Text(it) } },
        trailingContent = { Switch(on, null, enabled = enabled) },
        colors = rowColors(),
    ) { Text(title) }
}

/** One of a few: the row says which, and a sheet picks another. */
fun <T> GroupScope.ChoiceRow(title: String, options: List<T>, picked: T, word: (T) -> String, onPick: (T) -> Unit, @DrawableRes icon: Int? = null) =
    row(title) { shapes ->
        var open by rememberSaveable { mutableStateOf(false) }
        SegmentedListItem(
            onClick = { open = true },
            shapes = shapes,
            leadingContent = icon?.let { { Glyph(it) } },
            supportingContent = { Text(word(picked)) },
            colors = rowColors(),
        ) { Text(title) }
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
fun GroupScope.StepRow(title: String, value: Int, range: IntRange, onChange: (Int) -> Unit, shown: (Int) -> String = { "$it" }) =
    row(title) { shapes ->
        SegmentedListItem(
            shapes = shapes,
            trailingContent = {
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Step(R.drawable.ic_minus, tr("settings-step-less"), value > range.first) { onChange((value - 1).coerceIn(range)) }
                    Text(shown(value), Modifier.widthIn(min = 40.dp), style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
                    Step(R.drawable.ic_plus, tr("settings-step-more"), value < range.last) { onChange((value + 1).coerceIn(range)) }
                }
            },
            colors = rowColors(),
        ) { Text(title) }
    }

@Composable
private fun Step(@DrawableRes icon: Int, name: String, enabled: Boolean, onTap: () -> Unit) =
    FilledTonalIconButton(onTap, IconButtonDefaults.shapes(), Modifier.size(48.dp), enabled) {
        Icon(painterResource(icon), name, Modifier.size(20.dp))
    }

/** A value slid along [range]; [onDone] hears where it stopped, [shown] says it as it moves. */
fun GroupScope.SliderRow(title: String, value: Float, range: ClosedFloatingPointRange<Float>, onDone: (Float) -> Unit, shown: (Float) -> String, steps: Int = 0) =
    row(title.ifEmpty { "slider" }) { shapes -> // i18n: none
        var at by remember(value) { mutableFloatStateOf(value) }
        SegmentedListItem(shapes = shapes, colors = rowColors()) {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(title, Modifier.weight(1f))
                    Text(shown(at), style = MaterialTheme.typography.titleMedium)
                }
                Slider(
                    at, { at = it }, Modifier.heightIn(min = 48.dp),
                    valueRange = range, steps = steps, onValueChangeFinished = { onDone(at) },
                )
            }
        }
    }

/** Under a group: what just happened there. */
@Composable
fun Notice(line: String?) {
    if (line.isNullOrEmpty()) return
    Text(line, Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 24.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}
