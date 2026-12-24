package com.marcusrosado.anibeam.home

import android.graphics.Bitmap
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import coil3.imageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The desktop's PosterTone, as the Slint app has it: on a 24x36 copy, every pixel with some
 * colour votes for one of 24 hue bins with the square of its chroma, and the heaviest bin's
 * average colour wins, held between 30% and 70% lightness. None for a grey poster.
 */
internal fun tone(pixels: IntArray): Color? {
    val bins = 24
    val weight = FloatArray(bins)
    val sum = Array(bins) { FloatArray(3) }
    for (p in pixels) {
        val r = (p shr 16 and 0xff) / 255f
        val g = (p shr 8 and 0xff) / 255f
        val b = (p and 0xff) / 255f
        val max = maxOf(r, g, b)
        val min = minOf(r, g, b)
        val chroma = max - min
        if (chroma < 0.12f || max < 0.18f) continue
        val sector = when (max) {
            r -> ((g - b) / chroma).mod(6f)
            g -> (b - r) / chroma + 2f
            else -> (r - g) / chroma + 4f
        }
        val bin = (sector * 60f / (360f / bins)).toInt().coerceIn(0, bins - 1)
        val w = chroma * chroma
        weight[bin] += w
        sum[bin][0] += r * w
        sum[bin][1] += g * w
        sum[bin][2] += b * w
    }
    val best = weight.indices.maxBy { weight[it] }
    val w = weight[best]
    if (w <= 0f) return null
    return held(Color(sum[best][0] / w, sum[best][1] / w, sum[best][2] / w))
}

/** [c] with its HSL lightness held between 30% and 70%. */
private fun held(c: Color): Color {
    val max = maxOf(c.red, c.green, c.blue)
    val min = minOf(c.red, c.green, c.blue)
    val l = (max + min) / 2f
    val to = l.coerceIn(0.3f, 0.7f)
    if (to == l) return c
    // Toward black or white keeps the hue and moves the lightness
    return if (to > l) lerp(c, Color.White, (to - l) / (1f - l)) else lerp(c, Color.Black, (l - to) / l)
}

/** The poster's tone, read once off a small copy, off the main thread; null until then, or for none. */
@Composable
internal fun posterTone(path: String?): State<Color?> {
    val context = LocalContext.current
    return produceState<Color?>(null, path) {
        if (path == null) return@produceState
        val request = ImageRequest.Builder(context).data(path).size(24, 36).allowHardware(false).build()
        val result = context.imageLoader.execute(request) as? SuccessResult ?: return@produceState
        value = withContext(Dispatchers.Default) {
            val small = Bitmap.createScaledBitmap(result.image.toBitmap(), 24, 36, true)
            val pixels = IntArray(24 * 36)
            small.getPixels(pixels, 0, 24, 0, 0, 24, 36)
            tone(pixels)
        }
    }
}
