package com.marcusrosado.anibeam.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.marcusrosado.anibeam.R

/**
 * The app in one theme: Material 3's colour roles, type scale, shapes and motion, filled from
 * [palette]. Pages read `MaterialTheme` and nothing else; the few colours Material has no role
 * for are [marks].
 */
@Composable
fun AnibeamTheme(palette: Palette = if (isSystemInDarkTheme()) AnibeamDark else AnibeamLight, content: @Composable () -> Unit) {
    val scheme = remember(palette) { scheme(palette) }
    val marks = remember(palette) { marks(palette) }
    CompositionLocalProvider(LocalMarks provides marks, LocalPalette provides palette) {
        MaterialExpressiveTheme(scheme, MotionScheme.expressive(), Shapes(), typography, content)
    }
}

/**
 * What a colour says about an episode or a job, where Material has no role: the same six on a
 * mark, a bar and a tag. The error is Material's own.
 */
@Immutable
class Marks(
    val green: Color,
    val orange: Color,
    val yellow: Color,
    val blue: Color,
    val purple: Color,
    val dark: Boolean,
)

private val LocalMarks = staticCompositionLocalOf { marks(AnibeamDark) }

/** The theme the roles were filled from, for a part of the app that is themed again. */
val LocalPalette = staticCompositionLocalOf { AnibeamDark }

/** `MaterialTheme.marks.green`, beside Material's own roles. */
val MaterialTheme.marks: Marks
    @Composable @ReadOnlyComposable get() = LocalMarks.current

private fun marks(p: Palette) = Marks(p.green, p.orange, p.yellow, p.blue, p.purple, p.dark)

/**
 * A theme's few colours as Material's roles. The accent where it reads as words is the
 * primary; at full strength, whatever it is, it is the primary container, so the one main
 * thing on a page is always the theme's own colour. The surfaces step evenly between the
 * theme's three.
 */
internal fun scheme(p: Palette): ColorScheme {
    val soft = mix(p.surface, p.accent, if (p.dark) 0.2f else 0.24f)
    val third = mix(p.surface, p.purple, if (p.dark) 0.24f else 0.2f)
    val bad = mix(p.surface, p.red, if (p.dark) 0.26f else 0.18f)
    return (if (p.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.accentInk, onPrimary = p.over(p.accentInk),
        primaryContainer = p.accent, onPrimaryContainer = p.onAccent,
        secondary = mix(p.dim, p.accentInk, 0.4f), onSecondary = p.ground,
        secondaryContainer = soft, onSecondaryContainer = p.over(soft),
        tertiary = p.purple, onTertiary = p.over(p.purple),
        tertiaryContainer = third, onTertiaryContainer = p.over(third),
        error = p.red, onError = p.over(p.red),
        errorContainer = bad, onErrorContainer = p.over(bad),
        background = p.ground, onBackground = p.text,
        surface = p.ground, onSurface = p.text,
        surfaceVariant = p.raised, onSurfaceVariant = p.dim,
        surfaceTint = p.accentInk,
        surfaceDim = if (p.dark) p.ground else p.raised,
        surfaceBright = if (p.dark) mix(p.raised, p.text, 0.08f) else p.ground,
        surfaceContainerLowest = mix(p.ground, if (p.dark) Color.Black else Color.White, if (p.dark) 0.3f else 0.6f),
        surfaceContainerLow = mix(p.ground, p.surface, 0.6f),
        surfaceContainer = p.surface,
        surfaceContainerHigh = mix(p.surface, p.raised, 0.6f),
        surfaceContainerHighest = p.raised,
        outline = p.faint, outlineVariant = mix(p.ground, p.text, if (p.dark) 0.16f else 0.2f),
        inverseSurface = p.text, inverseOnSurface = p.ground, inversePrimary = p.accentOn(p.text),
    )
}

/** The accent as words on [fill], taken toward the ground only as far as they need to read. */
private fun Palette.accentOn(fill: Color) =
    (0..10).map { mix(accent, ground, it / 10f) }.firstOrNull { contrast(fill, it) >= 4.5f } ?: ground

/** The words on [fill]: whichever of the theme's text and ground reads best there. */
private fun Palette.over(fill: Color) = listOf(text, ground, raised).maxBy { contrast(fill, it) }

/** A cut of Archivo at a width and a weight: Anibeam's one face, by the same axes everywhere. */
@OptIn(ExperimentalTextApi::class)
private fun archivo(file: Int, width: Float, weight: Int) = FontFamily(
    Font(
        file,
        weight = FontWeight(weight),
        variationSettings = FontVariation.Settings(FontVariation.width(width), FontVariation.weight(weight)),
    ),
)

/** Material's type scale, its sizes and jobs, in Archivo: narrow and light where it is large. */
private val typography = run {
    val display = archivo(R.font.archivo, 68f, 330)
    val named = archivo(R.font.archivo_strong, 90f, 600)
    val strong = archivo(R.font.archivo_strong, 100f, 600)
    val text = archivo(R.font.archivo, 100f, 450)
    fun style(face: FontFamily, weight: Int, size: Int, line: Int) =
        // Figures one width each, so a countdown or a speed stands still as it changes
        TextStyle(fontFamily = face, fontWeight = FontWeight(weight), fontSize = size.sp, lineHeight = line.sp, fontFeatureSettings = "tnum")
    Typography(
        displayLarge = style(display, 330, 57, 60),
        displayMedium = style(display, 330, 48, 52),
        displaySmall = style(display, 330, 40, 44),
        headlineLarge = style(display, 330, 34, 40),
        headlineMedium = style(display, 330, 30, 36),
        headlineSmall = style(display, 330, 26, 32),
        titleLarge = style(named, 600, 22, 28),
        titleMedium = style(named, 600, 16, 22),
        titleSmall = style(strong, 600, 14, 20),
        bodyLarge = style(text, 450, 16, 24),
        bodyMedium = style(text, 450, 14, 20),
        bodySmall = style(text, 450, 12, 16),
        labelLarge = style(strong, 600, 14, 20),
        labelMedium = style(strong, 600, 12, 16),
        labelSmall = style(strong, 600, 11, 16),
    )
}
