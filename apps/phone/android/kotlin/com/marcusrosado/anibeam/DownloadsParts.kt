package com.marcusrosado.anibeam

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridItemScope
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Something the native side said. Said again in the same words, it is the same thing. */
internal open class Said(o: JSONObject) {
    private val said = o.toString()
    override fun equals(other: Any?) = other is Said && other.said == said
    override fun hashCode() = said.hashCode()
}

internal fun <T> JSONArray.each(read: (JSONObject) -> T) = List(length()) { read(getJSONObject(it)) }

internal fun JSONObject.word(name: String): String = if (isNull(name)) "" else getString(name)

internal fun joined(vararg parts: String) = parts.filter { it.isNotEmpty() }.joinToString(" · ")

/** The page's words and the theme's colours that mean something. */
internal class Look(o: JSONObject) : Said(o) {
    private val words = o.getJSONObject("words").let { w -> w.keys().asSequence().associateWith(w::getString) }
    val sampleTitle: String = o.getString("sampleTitle")
    val sampleText: String = o.getString("sampleText")
    val sampleReady: String = o.getString("sampleReady")
    val ok = Color(o.getLong("ok"))
    val warn = Color(o.getLong("warn"))
    val bad = Color(o.getLong("bad"))
    val moving = Color(o.getLong("moving"))
    val dim = Color(o.getLong("dim"))
    val cubes = colours(o.getJSONArray("cubes"))
    val edges = colours(o.getJSONArray("edges"))

    fun word(id: String) = words[id] ?: id

    private fun colours(a: JSONArray) = List(a.length()) { Color(a.getLong(it)) }
}

internal val LocalLook = staticCompositionLocalOf<Look> { error("no look") }

@Composable
internal fun LookedAt(look: Look, content: @Composable () -> Unit) = CompositionLocalProvider(
    LocalLook provides look,
    LocalContentColor provides MaterialTheme.colorScheme.onSurface,
    content = content,
)

@Composable
internal fun word(id: String) = LocalLook.current.word(id)

/** A download's state: moving, paused, waiting, in trouble, done. */
@Composable
internal fun toneOf(tone: Int): Color = LocalLook.current.let {
    when (tone) {
        1 -> it.dim
        2 -> it.warn
        3 -> it.bad
        4 -> it.ok
        else -> it.moving
    }
}

internal val CardShape = RoundedCornerShape(24.dp)
internal val Scrim = Brush.verticalGradient(0f to Color.Transparent, 0.45f to Color(0x99000000), 1f to Color(0xE6000000))

/** Figures of one width, so a speed that changes does not push what is beside it. */
internal fun TextStyle.figures() = copy(fontFamily = Shell.figure, fontSize = fontSize * 0.85f)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun tonal() = IconButtonDefaults.filledTonalIconButtonColors(
    MaterialTheme.colorScheme.secondaryContainer, MaterialTheme.colorScheme.onSecondaryContainer,
)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun raised() =
    ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh)

/** Posters side by side: three on a phone, more as the width grows. */
internal object Tiles : GridCells {
    override fun Density.calculateCrossAxisCellSizes(availableSize: Int, spacing: Int): List<Int> {
        val count = maxOf(3, (availableSize + spacing) / (132.dp.roundToPx() + spacing))
        val room = availableSize - spacing * (count - 1)
        return List(count) { room / count + if (it < room % count) 1 else 0 }
    }
}

internal fun LazyGridScope.wide(key: String, content: @Composable LazyGridItemScope.() -> Unit) =
    item(key, { GridItemSpan(maxLineSpan) }, key, content)

/** A row that scrolls sideways under the page's own edges, not inside its margins. */
@Composable
internal fun Modifier.across(): Modifier = layout { measurable, constraints ->
    val edge = 16.dp.roundToPx()
    val placed = measurable.measure(constraints.copy(minWidth = 0, maxWidth = constraints.maxWidth + 2 * edge))
    layout(constraints.maxWidth, placed.height) { placed.place(-edge, 0) }
}.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp)

/** A part's name, with its count beside it, or what is wrong with it under it. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalLayoutApi::class)
@Composable
internal fun Section(title: String, note: String = "", modifier: Modifier = Modifier) {
    FlowRow(
        modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 20.dp, bottom = 4.dp),
        Arrangement.SpaceBetween,
        itemVerticalAlignment = Alignment.Bottom,
    ) {
        Text(title, Modifier.padding(end = 16.dp), style = MaterialTheme.typography.titleLargeEmphasized)
        if (note.isNotEmpty()) Text(
            note,
            Modifier.padding(bottom = 2.dp),
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.bodyMedium.figures(),
        )
    }
}

@Composable
internal fun Quiet(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier.padding(horizontal = 4.dp),
    color = MaterialTheme.colorScheme.onSurfaceVariant,
    style = MaterialTheme.typography.bodyMedium,
)

@Composable
internal fun Trouble(text: String) {
    val bad = toneOf(3)
    Surface(Modifier.fillMaxWidth(), RoundedCornerShape(16.dp), bad.copy(alpha = 0.16f), bad) {
        Text(text, Modifier.padding(16.dp, 12.dp), style = MaterialTheme.typography.bodyMedium)
    }
}

/** A small label on a card, with its dot or its icon. */
@Composable
internal fun Tag(text: String, icon: Int = 0, dot: Color = Color.Unspecified, lit: Boolean = false) {
    val c = MaterialTheme.colorScheme
    Surface(
        shape = CircleShape,
        color = if (lit) c.primaryContainer else c.surfaceContainerHighest,
        contentColor = if (lit) c.onPrimaryContainer else c.onSurface,
    ) {
        Row(
            Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            Arrangement.spacedBy(6.dp),
            Alignment.CenterVertically,
        ) {
            if (icon != 0) Icon(painterResource(icon), null, Modifier.size(14.dp))
            if (dot != Color.Unspecified) Spacer(Modifier.size(8.dp).background(dot, CircleShape))
            Text(text, maxLines = 1, style = MaterialTheme.typography.labelMedium)
        }
    }
}

/** Two more cards under this one: several episodes that came as one download. */
@Composable
internal fun Modifier.stacked(on: Boolean): Modifier {
    if (!on) return this
    val c = MaterialTheme.colorScheme
    val (near, far) = c.surfaceContainerHighest to c.surfaceContainer
    val line = c.outlineVariant
    return padding(bottom = 12.dp).drawBehind {
        val r = CornerRadius(24.dp.toPx())
        for (n in 2 downTo 1) {
            val (inset, drop) = 12.dp.toPx() * n to 6.dp.toPx() * n
            val (at, size) = Offset(inset, drop) to Size(size.width - 2 * inset, size.height)
            drawRoundRect(if (n == 1) near else far, at, size, r)
            drawRoundRect(line, at, size, r, Stroke(1.dp.toPx()))
        }
    }
}

/**
 * A square per episode, in the colours the rest of the app has for them. A show too long for a
 * few rows of them is one bar, with each run of episodes as long as its share.
 */
@Composable
internal fun Cubes(codes: String, size: Dp, gap: Dp, modifier: Modifier = Modifier) {
    val look = LocalLook.current
    fun Density.long(width: Float) = codes.length > 4 * perRow(width, size.toPx(), gap.toPx())
    Spacer(
        modifier.fillMaxWidth().layout { measurable, constraints ->
            val one = (size + gap).toPx()
            val across = perRow(constraints.maxWidth.toFloat(), size.toPx(), gap.toPx())
            val rows = if (long(constraints.maxWidth.toFloat())) 1 else (codes.length + across - 1) / across
            val placed = measurable.measure(Constraints.fixed(constraints.maxWidth, (rows * one - gap.toPx()).toInt() + 1))
            layout(placed.width, placed.height) { placed.place(0, 0) }
        }.drawBehind {
            if (long(this.size.width)) runs(look, codes)
            else squares(codes.length, size.toPx(), gap.toPx()) { i, at, side -> square(look, codes[i].digitToInt(), at, side) }
        },
    )
}

private fun DrawScope.runs(look: Look, codes: String) {
    val bar = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, size), CornerRadius(size.height / 2))) }
    clipPath(bar) {
        var from = 0
        while (from < codes.length) {
            var to = from
            while (to < codes.length && codes[to] == codes[from]) to++
            val code = codes[from].digitToInt()
            drawRect(
                if (code == 5) look.edges[code] else look.cubes[code],
                Offset(size.width * from / codes.length, 0f),
                Size(maxOf(1f, size.width * (to - from) / codes.length), size.height),
            )
            from = to
        }
    }
}

/** As tall as `count` squares in rows take, each as wide as `side` says for the width there is. */
internal fun Modifier.grid(count: Int, gap: Dp, side: Density.(Int) -> Float) =
    layout { measurable, constraints ->
        val width = constraints.maxWidth
        val cell = side(width)
        val rows = if (count == 0) 0 else (count - 1) / perRow(width.toFloat(), cell, gap.toPx()) + 1
        val height = if (rows == 0) 0 else (rows * (cell + gap.toPx()) - gap.toPx()).toInt() + 1
        val placed = measurable.measure(Constraints.fixed(width, height))
        layout(width, height) { placed.place(0, 0) }
    }

internal fun perRow(width: Float, side: Float, gap: Float) = maxOf(1, ((width + gap + 0.5f) / (side + gap)).toInt())

internal inline fun DrawScope.squares(count: Int, side: Float, gap: Float, draw: (Int, Offset, Float) -> Unit) {
    val across = perRow(size.width, side, gap)
    for (i in 0 until count) draw(i, Offset(i % across * (side + gap), i / across * (side + gap)), side)
}

internal fun DrawScope.square(look: Look, code: Int, at: Offset, side: Float) {
    val r = CornerRadius(maxOf(1.5.dp.toPx(), side / 4))
    val one = Size(side, side)
    if (code != 5) drawRoundRect(look.cubes[code], at, one, r)
    if (look.edges[code].alpha > 0f) {
        val line = 1.dp.toPx()
        drawRoundRect(
            look.edges[code], at + Offset(line / 2, line / 2), Size(side - line, side - line), r, Stroke(line),
        )
    }
}

/** A show's poster, from its file, or its initials while it has none. */
@Composable
internal fun Poster(file: String, initials: String, modifier: Modifier, shape: Shape) {
    val image = Posters.of(file)
    Box(
        modifier.clip(shape).background(MaterialTheme.colorScheme.surfaceContainerHighest),
        Alignment.Center,
    ) {
        if (image != null) Image(image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Text(
            initials,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            style = MaterialTheme.typography.titleMedium,
        )
    }
}

/** Posters off the disk, no larger than a tile needs. */
internal object Posters {
    private const val WIDTH = 360
    private val kept = object : LruCache<String, ImageBitmap>(32 * 1024) {
        override fun sizeOf(key: String, value: ImageBitmap) = value.width * value.height * 4 / 1024
    }

    @Composable
    fun of(file: String): ImageBitmap? {
        if (file.isEmpty()) return null
        var image by remember(file) { mutableStateOf(kept[file]) }
        LaunchedEffect(file) {
            // The file may still be on its way down.
            var wait = 500L
            while (image == null) {
                image = withContext(Dispatchers.IO) { read(file) }?.also { kept.put(file, it) }
                if (image == null) delay(wait)
                wait = minOf(wait * 2, 8000)
            }
        }
        return image
    }

    private fun read(file: String): ImageBitmap? {
        if (!File(file).exists()) return null
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file, size)
        val options = BitmapFactory.Options().apply { inPreferredConfig = Bitmap.Config.HARDWARE }
        while (size.outWidth / (options.inSampleSize.coerceAtLeast(1) * 2) >= WIDTH)
            options.inSampleSize = options.inSampleSize.coerceAtLeast(1) * 2
        return BitmapFactory.decodeFile(file, options)?.asImageBitmap()
    }
}
