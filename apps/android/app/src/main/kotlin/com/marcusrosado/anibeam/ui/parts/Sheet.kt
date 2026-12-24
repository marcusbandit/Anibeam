package com.marcusrosado.anibeam.ui.parts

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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type

/**
 * A sheet from the bottom. Back, a tap beside it and a pull all close it. On a bent screen
 * it keeps to one half: the right one beside a seam down the middle, the lower one below a
 * seam across.
 */
@Composable
fun Sheet(onClose: () -> Unit, title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val c = Look.colors
    val posture = LocalPosture.current
    val seam = posture.seam
    // The sheet's window is the whole screen, so the seam goes back to the window's own edge
    val past = seam?.let { if (it.upright) it.to + (posture.size.width - posture.page) else it.to }
    ModalBottomSheet(
        onDismissRequest = onClose,
        modifier = if (seam?.upright == true && past != null) Modifier.padding(start = past) else Modifier,
        sheetMaxWidth = if (seam?.upright == true && past != null) (posture.size.width - past).coerceAtLeast(0.dp) else BottomSheetDefaults.SheetMaxWidth,
        sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded)),
        containerColor = c.surface,
        contentColor = c.text,
        dragHandle = { Box(Modifier.padding(vertical = 14.dp).size(36.dp, 4.dp).background(c.lineStrong, CircleShape)) },
    ) {
        // Below a seam across, the content keeps under it, less the handle's room
        val below = if (seam != null && !seam.upright && past != null) Modifier.heightIn(max = (posture.size.height - past - 32.dp).coerceAtLeast(0.dp)) else Modifier
        Column(below.verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
            if (title != null) Text(title, Modifier.padding(24.dp, 0.dp, 24.dp, 8.dp), style = Type.section, color = c.text)
            content()
        }
    }
}

/** One line of a sheet: a thing to do, or one choice of a few with a tick at the [on] one. */
@Composable
fun SheetRow(text: String, onTap: () -> Unit, @DrawableRes icon: Int? = null, on: Boolean = false, danger: Boolean = false) {
    val c = Look.colors
    val ink = if (danger) c.red else if (on) c.accentInk else c.text
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onTap).heightIn(min = 52.dp).padding(horizontal = 24.dp, vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Glyph(icon, tint = if (danger) c.red else c.dim)
        Text(text, Modifier.weight(1f), style = Type.body, color = ink)
        if (on) Glyph(R.drawable.ic_check, tint = c.accentInk)
    }
}
