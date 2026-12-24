package com.marcusrosado.anibeam.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import kotlin.math.max
import kotlin.math.min

/**
 * One theme's colours, mixed from a base16 file as the desktop mixes them
 * (`apps/desktop/src/theme/tokens.rs`): three surfaces, three inks, one accent, and hues with
 * one job each.
 */
@Immutable
class Palette(
    val id: String,
    val name: String,
    val dark: Boolean,
    val ground: Color,
    val surface: Color,
    val raised: Color,
    val text: Color,
    val dim: Color,
    val faint: Color,
    val accent: Color,
    val red: Color,
    val orange: Color,
    val yellow: Color,
    val green: Color,
    val cyan: Color,
    val blue: Color,
    val purple: Color,
) {
    /** White over a dark ground, the text over a light one. */
    val ink = if (dark) Color.White else text
    val pressed = ink.copy(alpha = if (dark) 0.11f else 0.13f)
    val line = ink.copy(alpha = if (dark) 0.06f else 0.1f)
    val lineStrong = ink.copy(alpha = if (dark) 0.14f else 0.2f)

    /** The words on an accent fill: whichever of the ground, the text and the raised surface reads best. */
    val onAccent = listOf(ground, text, raised).maxBy { contrast(accent, it) }
    val accentSoft = accent.copy(alpha = if (dark) 0.16f else 0.14f)

    /** The accent where it is words or a glyph on the page, moved toward the text until it reads. */
    val accentInk: Color = (0..19).map { mix(accent, text, it / 20f) }
        .firstOrNull { contrast(it, ground) >= 4.5f && contrast(it, surface) >= 4.5f } ?: text

    override fun equals(other: Any?) = other is Palette && other.id == id && other.accent == accent
    override fun hashCode() = id.hashCode() * 31 + accent.hashCode()
}

fun contrast(a: Color, b: Color): Float {
    val (x, y) = a.luminance() to b.luminance()
    return (max(x, y) + 0.05f) / (min(x, y) + 0.05f)
}

internal fun mix(a: Color, b: Color, t: Float) = Color(
    a.red + (b.red - a.red) * t,
    a.green + (b.green - a.green) * t,
    a.blue + (b.blue - a.blue) * t,
)

internal fun base16(id: String, name: String, dark: Boolean, accentSlot: Int, vararg base: Long): Palette {
    fun c(i: Int) = Color(0xFF000000 or base[i])
    return Palette(
        id, name, dark,
        ground = c(0), surface = c(1), raised = c(2),
        text = c(5), dim = c(4), faint = mix(c(0), c(5), 0.45f),
        accent = c(accentSlot),
        red = c(8), orange = c(9), yellow = c(10), green = c(11), cyan = c(12), blue = c(13), purple = c(14),
    )
}

/** `apps/desktop/themes/anibeam-dark.yaml` and `anibeam-light.yaml`. */
val AnibeamDark = base16(
    "anibeam-dark", "Anibeam Dark", true, 10, // i18n: none
    0x0d0e11, 0x15161a, 0x1f2025, 0x33353c, 0x92959e, 0xeceef1, 0xf5f6f8, 0xffffff,
    0xf0626a, 0xf59a4c, 0xfdc901, 0x8ccf8a, 0x6cc9c4, 0x7cb6f0, 0xb9a2ea,
)
val AnibeamLight = base16(
    "anibeam-light", "Anibeam Light", false, 7, // i18n: none
    0xfaf9f6, 0xf2f0eb, 0xe7e4dc, 0xcfcbc0, 0x5e5b52, 0x16150f, 0x0d0e11, 0xe3a900,
    0xc23a34, 0xb05a10, 0x8a6500, 0x3c7538, 0x22706c, 0x245f96, 0x7150a8,
)
