package com.marcusrosado.anibeam.ui.parts

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type

@Composable
fun Glyph(@DrawableRes icon: Int, modifier: Modifier = Modifier, tint: Color = Look.colors.text) =
    Icon(painterResource(icon), null, modifier.size(20.dp), tint)

/** A round button that is only a glyph; [name] is what a screen reader says. */
@Composable
fun IconTap(@DrawableRes icon: Int, name: String, onTap: () -> Unit, modifier: Modifier = Modifier, tint: Color = Look.colors.text) {
    Box(
        modifier.size(Space.touch).clip(CircleShape).clickable(onClickLabel = name, role = Role.Button, onClick = onTap),
        Alignment.Center,
    ) { Icon(painterResource(icon), name, Modifier.size(22.dp), tint) }
}

/** One main thing to do: the accent, filled. */
@Composable
fun MainButton(text: String, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null) =
    Button(text, onTap, modifier, icon, Look.colors.accent, Look.colors.onAccent)

/** Anything else to do: a quiet pill. */
@Composable
fun QuietButton(text: String, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null) =
    Button(text, onTap, modifier, icon, Look.colors.raised, Look.colors.text)

@Composable
private fun Button(text: String, onTap: () -> Unit, modifier: Modifier, @DrawableRes icon: Int?, fill: Color, ink: Color) {
    Row(
        modifier.clip(CircleShape).background(fill).clickable(role = Role.Button, onClick = onTap)
            .heightIn(min = Space.touch).padding(horizontal = 20.dp),
        Arrangement.spacedBy(Space.gap, Alignment.CenterHorizontally),
        Alignment.CenterVertically,
    ) {
        if (icon != null) Glyph(icon, tint = ink)
        Text(text, style = Type.strong, color = ink, textAlign = TextAlign.Center)
    }
}

/** One of a few, or a filter that is on or off. */
@Composable
fun Pill(text: String, on: Boolean, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null) {
    val c = Look.colors
    Row(
        modifier.minimumInteractiveComponentSize().clip(CircleShape)
            .background(if (on) c.accentSoft else Color.Transparent)
            .border(1.dp, if (on) Color.Transparent else c.lineStrong, CircleShape)
            .selectable(on, role = Role.Tab, onClick = onTap)
            .heightIn(min = 36.dp).padding(horizontal = 14.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        val ink = if (on) c.accentInk else c.dim
        if (icon != null) Icon(painterResource(icon), null, Modifier.size(16.dp), ink)
        Text(text, style = Type.strong, color = ink, maxLines = 1)
    }
}

/** A page with nothing on it: what is so, and what to do about it. */
@Composable
fun Empty(text: String, modifier: Modifier = Modifier, action: @Composable () -> Unit = {}) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
        Arrangement.spacedBy(20.dp),
        Alignment.CenterHorizontally,
    ) {
        Text(text, style = Type.section, color = Look.colors.text, textAlign = TextAlign.Center)
        action()
    }
}
