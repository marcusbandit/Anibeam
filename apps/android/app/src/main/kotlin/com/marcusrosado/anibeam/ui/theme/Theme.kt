package com.marcusrosado.anibeam.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.shape.RoundedCornerShape
import com.marcusrosado.anibeam.R

/** A cut of Archivo at a width and a weight: the desktop's one face, by the same axes. */
@OptIn(ExperimentalTextApi::class)
private fun archivo(file: Int, width: Float, weight: Int) = FontFamily(
    Font(
        file,
        weight = FontWeight(weight),
        variationSettings = FontVariation.Settings(FontVariation.width(width), FontVariation.weight(weight)),
    ),
)

/** The type, one style per role, as in the desktop's `Tokens.qml`. */
@Immutable
object Type {
    private val display = archivo(R.font.archivo, 68f, 330)
    private val named = archivo(R.font.archivo_strong, 86f, 600)
    private val ledger_ = archivo(R.font.archivo, 88f, 500)
    private val ui = archivo(R.font.archivo, 100f, 450)
    private val strong_ = archivo(R.font.archivo_strong, 100f, 600)
    private val figures = FontFamily(Font(R.font.b612))

    private fun style(face: FontFamily, weight: Int, size: Int, line: Int) =
        TextStyle(fontFamily = face, fontWeight = FontWeight(weight), fontSize = size.sp, lineHeight = line.sp)

    /** A page's title. */
    val page = style(display, 330, 40, 42)

    /** A section's title. */
    val section = style(display, 330, 28, 32)

    /** The name of a show. */
    val title = style(named, 600, 16, 20)
    val titleLarge = style(named, 600, 24, 28)
    val body = style(ui, 450, 15, 21)

    /** A button's label, a row's name. */
    val strong = style(strong_, 600, 15, 20)

    /** A small fact. */
    val ledger = style(ledger_, 500, 12, 16)

    /** Counts, times and sizes. */
    val figure = style(figures, 400, 12, 16)
}

/** Space comes in steps of 4, and the grout is the gap between tiles and the page's margin. */
object Space {
    val grout = 12.dp
    val gap = 8.dp
    val section = 28.dp

    /** The least a finger is given, however small the drawing. */
    val touch = 48.dp

    /** The narrowest a poster tile gets; the grid adds columns as the width allows. */
    val tile = 104.dp

    /** The widest a page of words and rows runs. */
    val content = 1080.dp
}

/** A pane's corners 18, a row's or a poster's 10. Controls are pills. */
object Corner {
    val pane = RoundedCornerShape(18.dp)
    val row = RoundedCornerShape(10.dp)
    val tag = RoundedCornerShape(6.dp)
}

private val LocalPalette = staticCompositionLocalOf { AnibeamDark }

/** `Look.colors.accent`, wherever a page draws. */
object Look {
    val colors: Palette
        @Composable @ReadOnlyComposable get() = LocalPalette.current
}

@Composable
fun AnibeamTheme(palette: Palette = if (isSystemInDarkTheme()) AnibeamDark else AnibeamLight, content: @Composable () -> Unit) {
    val scheme = remember(palette) { material(palette) }
    CompositionLocalProvider(LocalPalette provides palette) {
        MaterialTheme(colorScheme = scheme, typography = typography, shapes = shapes, content = content)
    }
}

/** Material's own controls, sheets and menus in the theme's colours. */
private fun material(p: Palette) = (if (p.dark) darkColorScheme() else lightColorScheme()).copy(
    primary = p.accent, onPrimary = p.onAccent,
    primaryContainer = mix(p.surface, p.accent, 0.18f), onPrimaryContainer = p.text,
    secondary = p.text, onSecondary = p.ground,
    secondaryContainer = mix(p.surface, p.accent, 0.18f), onSecondaryContainer = p.text,
    tertiary = p.cyan, onTertiary = p.ground,
    background = p.ground, onBackground = p.text,
    surface = p.ground, onSurface = p.text, onSurfaceVariant = p.dim,
    surfaceContainerLowest = p.ground, surfaceContainerLow = p.surface, surfaceContainer = p.surface,
    surfaceContainerHigh = p.raised, surfaceContainerHighest = p.raised, surfaceVariant = p.raised,
    surfaceTint = p.surface,
    outline = p.faint, outlineVariant = p.lineStrong,
    error = p.red, onError = p.ground,
    inverseSurface = p.text, inverseOnSurface = p.ground, inversePrimary = p.accent,
)

private val typography = Typography(
    displaySmall = Type.page, headlineLarge = Type.page, headlineMedium = Type.section, headlineSmall = Type.section,
    titleLarge = Type.titleLarge, titleMedium = Type.title, titleSmall = Type.strong,
    bodyLarge = Type.body, bodyMedium = Type.body, bodySmall = Type.ledger,
    labelLarge = Type.strong, labelMedium = Type.ledger, labelSmall = Type.ledger,
)

private val shapes = Shapes(
    extraSmall = Corner.tag, small = Corner.row, medium = Corner.pane, large = Corner.pane, extraLarge = Corner.pane,
)
