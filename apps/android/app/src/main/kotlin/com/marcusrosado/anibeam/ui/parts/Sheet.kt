package com.marcusrosado.anibeam.ui.parts

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.ui.shell.LocalPosture

/**
 * A sheet from the bottom. Back, a tap beside it and a pull all close it. On a bent screen
 * it keeps to one half: the right one beside a seam down the middle, the lower one below a
 * seam across.
 */
@Composable
fun Sheet(onClose: () -> Unit, title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val c = MaterialTheme.colorScheme
    val posture = LocalPosture.current
    val seam = posture.seam
    // The sheet's window is the whole screen, so the seam goes back to the window's own edge
    val past = seam?.let { if (it.upright) it.to + (posture.size.width - posture.page) else it.to + posture.top }
    ModalBottomSheet(
        onDismissRequest = onClose,
        modifier = if (seam?.upright == true && past != null) Modifier.padding(start = past) else Modifier,
        sheetMaxWidth = if (seam?.upright == true && past != null) (posture.size.width - past).coerceAtLeast(0.dp) else BottomSheetDefaults.SheetMaxWidth,
        sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded)),
    ) {
        // Below a seam across, the content keeps under it, less the handle's room
        val below = if (seam != null && !seam.upright && past != null) Modifier.heightIn(max = (posture.size.height - past - 32.dp).coerceAtLeast(0.dp)) else Modifier
        Column(below.verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
            if (title != null) Text(title, Modifier.padding(24.dp, 0.dp, 24.dp, 8.dp), style = MaterialTheme.typography.titleLarge, color = c.onSurface)
            content()
        }
    }
}

/** One line of a sheet: a thing to do, or one choice of a few with a tick at the [on] one. */
@Composable
fun SheetRow(text: String, onTap: () -> Unit, @DrawableRes icon: Int? = null, on: Boolean = false, danger: Boolean = false) {
    val c = MaterialTheme.colorScheme
    ListItem(
        onClick = onTap,
        modifier = Modifier.semantics { if (on) selected = true },
        leadingContent = icon?.let { { Glyph(it) } },
        trailingContent = if (on) ({ Glyph(R.drawable.ic_check, tint = c.primary) }) else null,
        colors = ListItemDefaults.colors(
            containerColor = Color.Transparent,
            contentColor = if (danger) c.error else if (on) c.primary else c.onSurface,
            leadingContentColor = if (danger) c.error else c.onSurfaceVariant,
        ),
        contentPadding = PaddingValues(horizontal = 24.dp, vertical = 12.dp),
    ) { Text(text) }
}
