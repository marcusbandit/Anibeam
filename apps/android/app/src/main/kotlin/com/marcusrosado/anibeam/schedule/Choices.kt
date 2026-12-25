package com.marcusrosado.anibeam.schedule

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** The room a choice keeps either side of its word. */
private val SIDE = 10.dp

/**
 * One of two to four, side by side in a connected group that shares the width. Each takes
 * the share its word needs, so a long word is cut only when the row truly cannot hold them all.
 */
@Composable
fun <T> Choices(options: List<Pair<T, String>>, picked: T, onPick: (T) -> Unit, modifier: Modifier = Modifier) {
    val measure = rememberTextMeasurer()
    val style = MaterialTheme.typography.labelLarge
    val words = options.map { it.second }
    val shares = remember(words, style) {
        words.map { measure.measure(it, style, maxLines = 1).size.width.toFloat().coerceAtLeast(1f) }
    }
    // The sides weigh the same for each, so short words do not shrink to nothing
    val side = shares.average().toFloat() * 0.35f
    Row(modifier, Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
        options.forEachIndexed { i, (value, word) ->
            ToggleButton(
                checked = value == picked,
                onCheckedChange = { onPick(value) },
                modifier = Modifier.weight(shares[i] + side).heightIn(min = 48.dp),
                shapes = when (i) {
                    0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                    options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                    else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                },
                contentPadding = PaddingValues(horizontal = SIDE),
            ) { Text(word, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }
}
