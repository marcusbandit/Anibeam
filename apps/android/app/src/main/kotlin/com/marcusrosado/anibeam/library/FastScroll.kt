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
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.heightIn
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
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
    val c = Look.colors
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
                        Text(
                            label,
                            Modifier.clip(CircleShape).background(c.accent).padding(horizontal = 14.dp, vertical = 8.dp),
                            style = Type.strong, color = c.onAccent, maxLines = 1,
                        )
                    }
                    Box(Modifier.padding(end = 4.dp).size(6.dp, thumb).clip(CircleShape).background(if (dragging) c.accent else c.lineStrong))
                }
            }
        }
    }
}

/** One line to type into, a glass in front and a way to clear it. */
@Composable
fun SearchField(text: String, onText: (String) -> Unit, hint: String, modifier: Modifier = Modifier) {
    val c = Look.colors
    Row(
        modifier.heightIn(min = 48.dp).clip(CircleShape).background(c.raised).padding(start = 14.dp, end = 4.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Icon(painterResource(R.drawable.ic_search), null, Modifier.size(18.dp), c.dim)
        Box(Modifier.weight(1f)) {
            if (text.isEmpty()) Text(hint, style = Type.body, color = c.faint, maxLines = 1)
            BasicTextField(
                text, onText, singleLine = true,
                textStyle = Type.body.copy(color = c.text), cursorBrush = SolidColor(c.accent),
            )
        }
        if (text.isNotEmpty()) {
            Box(
                Modifier.size(40.dp).clip(CircleShape).clickable(role = Role.Button, onClickLabel = tr("library-clear-search")) { onText("") },
                Alignment.Center,
            ) { Icon(painterResource(R.drawable.ic_x), tr("library-clear-search"), Modifier.size(18.dp), c.dim) }
        }
    }
}
