package com.marcusrosado.anibeam.player

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** A frame of the playing file for the seek bubble, from near [at] seconds. */
@Immutable
class Preview(val image: ImageBitmap, val at: Double)

/** Frames of the playing file while the seek bar is held (`rust/src/player/thumbs.rs`). */
interface Previews {
    val preview: StateFlow<Preview?>

    /** The frame at [at]; a newer ask replaces one not yet started. */
    fun ask(at: Double)

    /** The drag ended: the next one starts without the last frame. */
    fun clear()
}

/** The app's [Previews] are [NativePreviews]; a test provides its own, or none. */
val LocalPreviews = staticCompositionLocalOf<Previews?> { null }

/** The seek preview's half of the Rust library. Only [NativePreviews] calls it. */
internal object PlayerThumbs {
    init {
        System.loadLibrary("anibeam")
    }

    /** Hears frames, on the preview's own thread. */
    interface Sink {
        /** [pixels] are ARGB, a row of [width] after another. */
        fun shot(width: Int, height: Int, pixels: IntArray, at: Double)
    }

    @JvmStatic external fun listen(sink: Sink)

    @JvmStatic external fun at(at: Double)
}

/** The process's previews, over the Rust ones. */
object NativePreviews : Previews {
    private val now = MutableStateFlow<Preview?>(null)
    override val preview: StateFlow<Preview?> = now.asStateFlow()

    /** The spots this drag asked for. A frame for any other is late: from a drag let go, or a file before. */
    private val asked = ArrayDeque<Double>()

    init {
        PlayerThumbs.listen(object : PlayerThumbs.Sink {
            override fun shot(width: Int, height: Int, pixels: IntArray, at: Double) {
                if (synchronized(asked) { at !in asked }) return
                runCatching { Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888) }
                    .onSuccess { bitmap ->
                        synchronized(asked) { if (at in asked) now.value = Preview(bitmap.asImageBitmap(), at) }
                    }
            }
        })
    }

    override fun ask(at: Double) {
        synchronized(asked) {
            asked.addLast(at)
            while (asked.size > 64) asked.removeFirst()
        }
        PlayerThumbs.at(at)
    }

    override fun clear() {
        synchronized(asked) {
            asked.clear()
            now.value = null
        }
    }
}

/** How wide the bubble is. */
private val BUBBLE = 168.dp

/**
 * Over the seek bar while it is held: the frame near [at], the time, and the chapter's name
 * where the file names its chapters. It follows the finger across the bar's width.
 */
@Composable
internal fun PreviewBubble(at: Double, shown: Shown, previews: Previews?) {
    val c = Look.colors
    val frame = previews?.preview?.collectAsState()?.value
    val chapter = shown.chapters.indexOfLast { it <= at + 0.5 }
    val name = shown.chapterTitles.getOrNull(chapter).orEmpty()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val share = if (shown.duration > 0) (at / shown.duration).coerceIn(0.0, 1.0).toFloat() else 0f
        Column(
            Modifier.offset(x = (maxWidth - BUBBLE).coerceAtLeast(0.dp) * share).width(BUBBLE).glass(RoundedCornerShape(16.dp)).padding(6.dp),
            Arrangement.spacedBy(4.dp),
            Alignment.CenterHorizontally,
        ) {
            val ratio = frame?.let { it.image.width.toFloat() / it.image.height.coerceAtLeast(1) } ?: (16f / 9f)
            Box(Modifier.fillMaxWidth().aspectRatio(ratio).clip(RoundedCornerShape(10.dp)).background(Color.Black)) {
                if (frame != null) Image(frame.image, null, Modifier.fillMaxWidth(), contentScale = ContentScale.Crop)
            }
            Text(clock(at), style = Type.figure, color = c.text)
            if (name.isNotEmpty()) {
                Text(name, style = Type.ledger, color = c.dim, maxLines = 2, textAlign = TextAlign.Center)
            } else if (chapter >= 0 && shown.chapters.size > 1) {
                Text(tr("player-chapter", "number" to chapter + 1), style = Type.ledger, color = c.dim, maxLines = 1)
            }
        }
    }
}
