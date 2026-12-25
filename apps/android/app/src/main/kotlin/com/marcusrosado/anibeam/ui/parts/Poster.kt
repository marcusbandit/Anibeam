package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage

/**
 * A 2:3 poster out of the core's cache, decoded at the size it is drawn. A [shared] series'
 * poster moves with it from page to page.
 */
@Composable
fun Poster(path: String?, modifier: Modifier = Modifier, shared: Long? = null, over: @Composable BoxScope.() -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    Box(
        modifier
            .aspectRatio(2f / 3f)
            .sharedPoster(shared)
            .clip(MaterialTheme.shapes.medium)
            .background(c.surfaceContainerHighest)
            .drawWithContent {
                drawContent()
                val w = 1.dp.toPx()
                drawRoundRect(
                    c.outlineVariant,
                    topLeft = Offset(w / 2, w / 2),
                    size = Size(size.width - w, size.height - w),
                    cornerRadius = CornerRadius(10.dp.toPx() - w / 2),
                    style = Stroke(w),
                )
            },
    ) {
        if (path != null) AsyncImage(path, null, Modifier.matchParentSize(), contentScale = ContentScale.Crop)
        over()
    }
}
