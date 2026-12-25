package com.marcusrosado.anibeam.library

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A place the fast scroll stops, by item in the grid, and what it says there. */
@Immutable
data class Stop(val at: Int, val label: String)

/**
 * A thumb down the grid's edge for a long library: dragged, the grid follows and a bubble
 * says the letter, month or section under it. Shown while the grid moves, and gone a moment
 * after; with nothing to stop at, never.
 */
@Composable
fun FastScroll(state: LazyGridState, stops: List<Stop>, modifier: Modifier = Modifier) {
    if (stops.size < 2) return
    val scope = rememberCoroutineScope()
    var dragging by remember { mutableStateOf(false) }
    var shown by remember { mutableStateOf(false) }
    val moving = state.isScrollInProgress
    LaunchedEffect(moving, dragging) {
        if (moving || dragging) shown = true else {
            delay(1200)
            shown = false
        }
    }
    val total by remember { derivedStateOf { state.layoutInfo.totalItemsCount.coerceAtLeast(1) } }
    val first by remember { derivedStateOf { state.firstVisibleItemIndex } }
    var held by remember { mutableFloatStateOf(0f) }
    val c = MaterialTheme.colorScheme
    AnimatedVisibility(shown, modifier.fillMaxHeight().width(56.dp), enter = fadeIn(tween(120)), exit = fadeOut(tween(300))) {
        BoxWithConstraints(Modifier.fillMaxHeight()) {
            val thumb = 44.dp
            val room = maxHeight - thumb
            val fraction = if (dragging) held else first.toFloat() / total
            val label = stops.lastOrNull { it.at <= (fraction * total).toInt() }?.label ?: stops.first().label
            Box(
                Modifier.fillMaxHeight().width(56.dp).pointerInput(stops, total) {
                    detectVerticalDragGestures(
                        onDragStart = { o ->
                            dragging = true
                            held = (o.y / size.height).coerceIn(0f, 1f)
                        },
                        onDragEnd = { dragging = false },
                        onDragCancel = { dragging = false },
                    ) { change, _ ->
                        held = (change.position.y / size.height).coerceIn(0f, 1f)
                        val target = (held * total).toInt()
                        // To the stop under the finger, so a drag lands on a letter's first tile
                        val stop = stops.lastOrNull { it.at <= target }?.at ?: 0
                        scope.launch { state.scrollToItem(stop) }
                    }
                },
            ) {
                Row(
                    Modifier.align(Alignment.TopEnd).offset(y = room * fraction.coerceIn(0f, 1f)),
                    Arrangement.spacedBy(8.dp),
                    Alignment.CenterVertically,
                ) {
                    if (dragging) {
                        Surface(shape = CircleShape, color = c.primaryContainer) {
                            Text(label, Modifier.padding(horizontal = 16.dp, vertical = 10.dp), style = MaterialTheme.typography.titleSmall, maxLines = 1)
                        }
                    }
                    Box(Modifier.padding(end = 4.dp).size(6.dp, thumb).clip(CircleShape).background(if (dragging) c.primary else c.outlineVariant))
                }
            }
        }
    }
}
