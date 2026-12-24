package com.marcusrosado.anibeam.settings

import android.graphics.Typeface
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import kotlin.math.roundToInt

/** The families every Android phone carries, by the names libass finds them under. Empty is the stock one. */
private val FONTS = listOf("", "Roboto", "Noto Serif", "Droid Sans Mono", "Coming Soon") // i18n: none

/** The desktop's swatches, so a look made on one reads the same on the other. */
private val INKS = listOf("#ffffff", "#d0d0d0", "#ffe14d", "#8fe0ff", "#a6f0a0") // i18n: none
private val LINES = listOf("#000000", "#3a3a3a", "#13294b", "#4a1530", "#ffffff") // i18n: none

private val SPOTS = listOf("Top", "Middle", "Bottom") // i18n: none

/** What a subtitle looks like in the player: size, place, font, colours, outline, shadow and box. */
@Composable
internal fun SubtitleLook(model: SettingsModel, c: Choices) {
    Group(tr("settings-subtitles-title")) {
        Sample(c)
        SliderRow(
            tr("settings-subtitles-size"), c.subsScale.toFloat(), 0.5f..2f,
            { model.set("subs_scale" to (Math.round(it * 20) / 20.0)) }, { "%.2f×".format(it) }, // i18n: none
        )
        ChoiceRow(
            tr("settings-subtitles-position"), SPOTS, c.subsSpot.orEmpty(),
            {
                when (it) {
                    "Top" -> tr("settings-subtitles-top") // i18n: none
                    "Middle" -> tr("settings-subtitles-middle") // i18n: none
                    "Bottom" -> tr("settings-subtitles-bottom") // i18n: none
                    else -> ""
                }
            },
            { model.set("subs_spot" to it) },
        )
        ChoiceRow(
            tr("settings-subtitles-font"), (FONTS + c.subsFont).distinct(), c.subsFont,
            { it.ifEmpty { tr("settings-subtitles-font-default") } },
            { model.set("subs_font" to it) },
        )
        SwitchRow(tr("settings-subtitles-bold"), c.subsBold, { model.set("subs_bold" to it) })
        SwatchRow(tr("settings-subtitles-text-colour"), INKS, c.subsColour) { model.set("subs_colour" to it) }
        SwatchRow(tr("settings-subtitles-outline-colour"), LINES, c.subsLine) { model.set("subs_line" to it) }
        SliderRow(
            tr("settings-subtitles-outline"), c.subsOutline.toFloat(), 0f..5f,
            { model.set("subs_outline" to (Math.round(it * 20) / 20.0)) }, { "%.2f".format(it) }, // i18n: none
        )
        SliderRow(
            tr("settings-subtitles-shadow"), c.subsShadow.toFloat(), 0f..5f,
            { model.set("subs_shadow" to (Math.round(it * 10) / 10.0)) }, { "%.1f".format(it) }, // i18n: none
        )
        SliderRow(
            tr("settings-subtitles-box"), c.subsBox.toFloat(), 0f..1f,
            { model.set("subs_box" to (Math.round(it * 20) / 20.0)) }, { "${(it * 100).roundToInt()}%" }, // i18n: none
        )
        ChoiceRow(
            tr("settings-subtitles-styled"), listOf("AsScripted", "ScaleOnly", "Force"), c.styled, // i18n: none
            {
                when (it) {
                    "AsScripted" -> tr("settings-subtitles-as-made") // i18n: none
                    "Force" -> tr("settings-subtitles-mine") // i18n: none
                    else -> tr("settings-subtitles-size-only")
                }
            },
            { model.set("styled" to it) },
        )
        if (c.subsRestyled) {
            LinkRow(tr("settings-subtitles-start-over"), { model.set("subs_reset" to true) }, icon = R.drawable.ic_rotate_ccw, chevron = false)
        }
    }
}

private fun colorOf(hex: String): Color =
    hex.removePrefix("#").toLongOrNull(16)?.let { Color(0xff00_0000 or it) } ?: Color.White

/** A family as the phone draws it, for the sample: the nearest of its own. */
private fun familyOf(font: String): FontFamily = when (font) {
    "Noto Serif" -> FontFamily.Serif // i18n: none
    "Droid Sans Mono" -> FontFamily.Monospace // i18n: none
    "Coming Soon" -> FontFamily(Typeface.create("casual", Typeface.NORMAL)) // i18n: none
    "" -> FontFamily.SansSerif
    else -> FontFamily(Typeface.create(font, Typeface.NORMAL))
}

/** A line over a picture, drawn the way the player will: it follows every change at once. */
@Composable
private fun Sample(c: Choices) {
    val px = with(LocalDensity.current) { 1.dp.toPx() }
    val style = TextStyle(
        fontFamily = familyOf(c.subsFont),
        fontWeight = if (c.subsBold) FontWeight.Bold else FontWeight.Normal,
        fontSize = (17 * c.subsScale).sp,
        textAlign = TextAlign.Center,
    )
    val line = "Let's head back." // i18n: none
    Box(
        Modifier
            .fillMaxWidth()
            .height(150.dp)
            .background(Brush.verticalGradient(listOf(Color(0xff4a5d70), Color(0xff1c232b))))
            .padding(horizontal = 16.dp, vertical = 12.dp),
        when (c.subsSpot) {
            "Top" -> Alignment.TopCenter // i18n: none
            "Middle" -> Alignment.Center // i18n: none
            else -> Alignment.BottomCenter
        },
    ) {
        Box(Modifier.background(Color.Black.copy(alpha = c.subsBox.toFloat())).padding(horizontal = 6.dp, vertical = 2.dp)) {
            if (c.subsOutline > 0) {
                // The outline under the line, read once by TalkBack
                Text(
                    line, Modifier.clearAndSetSemantics {},
                    style = style.copy(color = colorOf(c.subsLine), drawStyle = Stroke(width = (c.subsOutline * 2 * px).toFloat())),
                )
            }
            Text(
                line,
                style = style.copy(
                    color = colorOf(c.subsColour),
                    shadow = if (c.subsShadow > 0) Shadow(Color.Black.copy(alpha = 0.7f), Offset((c.subsShadow * 1.5 * px).toFloat(), (c.subsShadow * 1.5 * px).toFloat())) else null,
                ),
            )
        }
    }
}

/** A colour picked from a few, under the row's name. */
@Composable
private fun SwatchRow(title: String, hexes: List<String>, picked: String, onPick: (String) -> Unit) {
    val c = Look.colors
    Column(Modifier.fillMaxWidth().background(c.surface).padding(16.dp, 12.dp, 16.dp, 6.dp)) {
        Text(title, style = Type.body, color = c.text)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            hexes.forEach { hex ->
                val on = hex.equals(picked, ignoreCase = true)
                Box(
                    Modifier
                        .size(Space.touch)
                        .selectable(on, role = Role.RadioButton) { onPick(hex) }
                        .semantics { contentDescription = hex },
                    Alignment.Center,
                ) {
                    Box(
                        Modifier
                            .size(30.dp)
                            .border(if (on) 2.dp else 1.dp, if (on) c.accent else c.lineStrong, CircleShape)
                            .padding(if (on) 4.dp else 1.dp)
                            .clip(CircleShape)
                            .background(colorOf(hex)),
                    )
                }
            }
        }
    }
}
