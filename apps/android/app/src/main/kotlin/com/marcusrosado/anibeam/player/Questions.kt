package com.marcusrosado.anibeam.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.QuietButton

/**
 * The rating prompt once the last episode of a show is marked (#1997), in the player and on
 * the cast page alike. [title] names the show when another one is on by now.
 */
@Composable
internal fun RatePrompt(title: String, rate: () -> Unit, later: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Column(modifier.widthIn(max = 480.dp).padding(16.dp), Arrangement.spacedBy(12.dp)) {
        if (title.isNotEmpty()) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        Text(tr("player-rate-prompt"), style = MaterialTheme.typography.bodyMedium, color = c.onSurface)
        Row(Modifier.align(Alignment.End), Arrangement.spacedBy(8.dp)) {
            QuietButton(tr("player-not-now"), later)
            MainButton(tr("player-rate"), rate)
        }
    }
}

/** The rewatch question (#1915) on an episode of a show already finished; pressed, it turns to a check. */
@Composable
internal fun RewatchButton(started: Boolean, tap: () -> Unit, modifier: Modifier = Modifier) =
    QuietButton(tr("player-rewatching"), tap, modifier, icon = if (started) R.drawable.ic_check else R.drawable.ic_rotate_ccw)
