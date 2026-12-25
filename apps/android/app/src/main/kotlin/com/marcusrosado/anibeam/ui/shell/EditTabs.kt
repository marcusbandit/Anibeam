package com.marcusrosado.anibeam.ui.shell

import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Sheet

private val ROW = 64.dp

/** Which places the tab bar holds, and in what order. Each change is in the bar at once. */
@Composable
fun EditTabs(onClose: () -> Unit) {
    val bar = barTabs()
    val rest = Tab.entries - bar.toSet()
    Sheet(onClose, tr("nav-edit-tabs")) {
        Column(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            Head(tr("nav-in-bar"))
            InBar(bar)
            if (rest.isNotEmpty()) {
                Head(tr("nav-in-menu"))
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    rest.forEachIndexed { i, tab ->
                        val word = tr(tab.word)
                        SegmentedListItem(
                            onClick = { TabStore.pick(bar.with(tab)) },
                            shapes = ListItemDefaults.segmentedShapes(i, rest.size),
                            modifier = Modifier.height(ROW),
                            verticalAlignment = Alignment.CenterVertically,
                            leadingContent = { Glyph(tab.icon) },
                            trailingContent = { IconTap(R.drawable.ic_plus, tr("nav-bar-add", "tab" to word), { TabStore.pick(bar.with(tab)) }) },
                        ) { Text(word) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Head(text: String) = Text(
    text, Modifier.padding(start = 8.dp, top = 8.dp).semantics { heading() },
    style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary,
)

/** The bar's tabs, dragged into order by their handles. */
@Composable
private fun InBar(bar: List<Tab>) {
    val gap = ListItemDefaults.SegmentedGap
    val step = with(LocalDensity.current) { (ROW + gap).toPx() }
    val hand = LocalHapticFeedback.current
    var held by remember { mutableStateOf<Tab?>(null) }
    var off by remember { mutableFloatStateOf(0f) }
    val now by rememberUpdatedState(bar)
    fun move(tab: Tab, by: Int) {
        val from = now.indexOf(tab)
        if (from + by in now.indices) TabStore.pick(now.moved(from, from + by))
    }
    LazyColumn(
        Modifier.fillMaxWidth().height((ROW + gap) * bar.size - gap),
        contentPadding = PaddingValues(0.dp),
        verticalArrangement = Arrangement.spacedBy(gap),
        userScrollEnabled = false,
    ) {
        itemsIndexed(bar, { _, tab -> tab }) { i, tab ->
            val word = tr(tab.word)
            val up = tr("nav-bar-up")
            val down = tr("nav-bar-down")
            // The others make room; the one in hand follows the finger
            val place = if (held == tab) Modifier.zIndex(1f).graphicsLayer { translationY = off } else Modifier.animateItem()
            SegmentedListItem(
                onClick = {},
                shapes = ListItemDefaults.segmentedShapes(i, bar.size),
                modifier = place.height(ROW).semantics {
                    customActions = listOfNotNull(
                        CustomAccessibilityAction(up) { move(tab, -1); true }.takeIf { i > 0 },
                        CustomAccessibilityAction(down) { move(tab, 1); true }.takeIf { i < bar.lastIndex },
                    )
                },
                verticalAlignment = Alignment.CenterVertically,
                leadingContent = {
                    Glyph(
                        R.drawable.ic_grip,
                        Modifier.pointerInput(tab) {
                            detectVerticalDragGestures(
                                onDragStart = { held = tab; off = 0f; hand.performHapticFeedback(HapticFeedbackType.LongPress) },
                                onDragEnd = { held = null },
                                onDragCancel = { held = null },
                            ) { change, by ->
                                change.consume()
                                off += by
                                val at = now.indexOf(tab)
                                if (off > step / 2 && at < now.lastIndex) {
                                    off -= step
                                    move(tab, 1)
                                } else if (off < -step / 2 && at > 0) {
                                    off += step
                                    move(tab, -1)
                                }
                            }
                        },
                    )
                },
                trailingContent = if (bar.size > 1) ({
                    IconTap(R.drawable.ic_minus, tr("nav-bar-remove", "tab" to word), { TabStore.pick(bar.without(tab)) })
                }) else null,
            ) { Text(word) }
        }
    }
}
