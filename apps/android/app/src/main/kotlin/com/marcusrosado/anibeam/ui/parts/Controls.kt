package com.marcusrosado.anibeam.ui.parts

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

@Composable
fun Glyph(@DrawableRes icon: Int, modifier: Modifier = Modifier, tint: Color = LocalContentColor.current) =
    Icon(painterResource(icon), null, modifier.size(20.dp), tint)

/** A round button that is only a glyph; [name] is what a screen reader says. */
@Composable
fun IconTap(
    @DrawableRes icon: Int,
    name: String,
    onTap: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = LocalContentColor.current,
    enabled: Boolean = true,
) {
    IconButton(
        onTap, IconButtonDefaults.shapes(), modifier.size(48.dp), enabled,
        colors = IconButtonDefaults.iconButtonColors(contentColor = tint),
    ) { Icon(painterResource(icon), name, Modifier.size(22.dp)) }
}

/** One main thing to do: the accent, filled. */
@Composable
fun MainButton(text: String, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true) =
    Button(
        onTap, ButtonDefaults.shapes(), modifier.heightIn(min = 48.dp), enabled,
        // The theme's own colour at full strength, in light as in dark
        colors = ButtonDefaults.buttonColors(MaterialTheme.colorScheme.primaryContainer, MaterialTheme.colorScheme.onPrimaryContainer),
    ) { Said(text, icon) }

/** Anything else to do: a quiet, tonal button. */
@Composable
fun QuietButton(text: String, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, enabled: Boolean = true) =
    FilledTonalButton(onTap, ButtonDefaults.shapes(), modifier.heightIn(min = 48.dp), enabled) { Said(text, icon) }

@Composable
private fun RowScope.Said(text: String, @DrawableRes icon: Int?) {
    if (icon != null) {
        Icon(painterResource(icon), null, Modifier.size(ButtonDefaults.IconSize))
        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
    }
    Text(text, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
}

/** One of a few, or a filter that is on or off. */
@Composable
fun Pill(text: String, on: Boolean, onTap: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null) =
    FilterChip(
        selected = on,
        onClick = onTap,
        label = { Text(text, maxLines = 1) },
        modifier = modifier,
        leadingIcon = icon?.let { { Icon(painterResource(it), null, Modifier.size(FilterChipDefaults.IconSize)) } },
        shape = MaterialTheme.shapes.large,
    )

/** How far along something is, 0 to 1. */
@Composable
fun Progress(at: Float, modifier: Modifier = Modifier, color: Color = MaterialTheme.colorScheme.primary) =
    LinearProgressIndicator({ at.coerceIn(0f, 1f) }, modifier, color, gapSize = 2.dp, drawStopIndicator = {})

/** A page whose read has not come back. */
@Composable
fun Busy(modifier: Modifier = Modifier) =
    Box(modifier.fillMaxWidth().padding(48.dp), Alignment.Center) { LoadingIndicator(Modifier.size(56.dp)) }

/** A page with nothing on it: what is so, and what to do about it. */
@Composable
fun Empty(text: String, modifier: Modifier = Modifier, action: @Composable () -> Unit = {}) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
        Arrangement.spacedBy(20.dp),
        Alignment.CenterHorizontally,
    ) {
        Text(text, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface, textAlign = TextAlign.Center)
        action()
    }
}
