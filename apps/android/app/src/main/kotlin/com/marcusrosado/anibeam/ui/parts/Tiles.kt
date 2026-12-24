package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.Space

/** How many tiles go in a row, and what is left over at its end. */
internal data class Fit(val columns: Int, val spare: Dp)

/**
 * The most tiles of [least] or wider that fill [width], all one size. A seam at [seam] runs
 * down the gap between two of them, so the half that divides worse keeps some room spare.
 */
internal fun fit(width: Dp, least: Dp, gap: Dp, seam: Dp?): Fit {
    fun holds(room: Dp, tile: Dp) = ((room + gap) / (tile + gap) + 0.001f).toInt()
    val whole = Fit(maxOf(1, holds(width, least)), 0.dp)
    val left = (seam ?: return whole) - gap / 2
    val right = width - left - gap
    val before = holds(left, least)
    if (before < 1) return whole
    // The left half sets the tile, since the row starts there and its last gap is the seam's
    val tile = (left - gap * (before - 1)) / before
    val after = holds(right, tile)
    if (after < 1) return whole
    return Fit(before + after, right - tile * after - gap * (after - 1))
}

/** The grid every page of posters is: its margins, the bars it scrolls under, and the seam. */
@Composable
fun TileGrid(
    modifier: Modifier = Modifier,
    state: LazyGridState = rememberLazyGridState(),
    least: Dp = Space.tile,
    content: LazyGridScope.() -> Unit,
) {
    val insets = LocalPageInsets.current
    val posture = LocalPosture.current
    val margins = insets + PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp)
    val start = margins.calculateStartPadding(LayoutDirection.Ltr)
    val width = posture.page - start - margins.calculateEndPadding(LayoutDirection.Ltr)
    val seam = posture.seam?.takeIf { it.upright }?.let { (it.from + it.to) / 2 - start }
    val fit = remember(width, least, seam) { fit(width, least, Space.grout, seam) }
    LazyVerticalGrid(
        GridCells.Fixed(fit.columns), modifier, state, margins + PaddingValues(end = fit.spare),
        verticalArrangement = Arrangement.spacedBy(16.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.grout),
        content = content,
    )
}

/** An item across the whole width of a [TileGrid]. */
fun LazyGridScope.whole(key: Any, content: @Composable LazyGridItemScope.() -> Unit) =
    item(key, { GridItemSpan(maxLineSpan) }, key, content)
