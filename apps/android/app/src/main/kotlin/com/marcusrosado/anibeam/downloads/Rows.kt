package com.marcusrosado.anibeam.downloads

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilledTonalIconToggleButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.ListItemColors
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Cubes
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.Progress
import com.marcusrosado.anibeam.ui.theme.marks

/** The words for a state. */
fun State.word() = tr(
    when (this) {
        State.Down -> "dl-state-downloading"
        State.Peers -> "dl-state-peers"
        State.Check -> "dl-state-checking"
        State.Paused -> "dl-state-paused"
        State.Waiting -> "dl-state-waiting"
        State.Ahead -> "dl-state-ahead"
        State.Error -> "dl-state-error"
        State.Done -> "dl-state-done"
    },
)

/** The quiet line under a download's name: what it does, how far, how fast. */
fun Row.line(): String {
    val size = size
    val parts = buildList {
        add(if (episode != null && state != State.Done) tr("dl-joined", "first" to state.word(), "second" to tr("common-episode-n", "n" to number(episode))) else state.word())
        if (state != State.Done && size > 0) add(tr("dl-amount", "got" to bytes(size * done / 1000), "size" to bytes(size)))
        if (state == State.Done && size > 0) add(bytes(size))
        if (rate > 0) add(tr("dl-speed", "rate" to bytes(rate)))
        if (left > 0) add(tr("dl-left", "span" to span(left)))
    }
    return parts.reduce { a, b -> tr("common-join-comma", "a" to a, "b" to b) }
}

/** A row raised off the page, which is the same colour as Material's own segmented rows. */
@Composable
internal fun rowColors(): ListItemColors = ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceContainer)

/**
 * One download: its poster, its name, what it does and how far, the bar waving while it
 * moves. Pause or Resume at the end while it can; a tap opens everything else.
 */
@Composable
fun DownloadRow(row: Row, shapes: ListItemShapes, onOpen: () -> Unit, onToggle: (() -> Unit)?, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    SegmentedListItem(
        onClick = onOpen,
        shapes = shapes,
        modifier = modifier,
        leadingContent = { Poster(row.poster, Modifier.width(40.dp)) },
        supportingContent = {
            Column(Modifier.padding(top = 4.dp), Arrangement.spacedBy(6.dp)) {
                when {
                    row.files.length > 1 -> Cubes(row.files.map { if (it == 'd') 'w' else if (it == 'p') 'l' else 'f' }.joinToString(""))
                    row.state.moving -> LinearWavyProgressIndicator({ row.done / 1000f }, Modifier.fillMaxWidth())
                    row.state == State.Error -> Progress(row.done / 1000f, Modifier.fillMaxWidth(), c.error)
                    row.state != State.Done -> Progress(row.done / 1000f, Modifier.fillMaxWidth(), c.outline)
                }
                Text(row.line(), maxLines = 1, overflow = TextOverflow.Ellipsis)
                row.roll?.let { r -> Text(tr("dl-roll-ahead", "count" to r.ahead), color = c.primary, maxLines = 1) }
            }
        },
        trailingContent = onToggle?.let { toggle ->
            {
                val paused = row.state == State.Paused || row.state == State.Error
                val c = MaterialTheme.colorScheme
                FilledTonalIconToggleButton(
                    !paused, { toggle() }, Modifier.size(48.dp),
                    shape = IconButtonDefaults.filledShape,
                    colors = IconButtonDefaults.filledTonalIconToggleButtonColors(
                        checkedContainerColor = c.primaryContainer, checkedContentColor = c.onPrimaryContainer,
                    ),
                ) {
                    Icon(
                        painterResource(if (paused) R.drawable.ic_play else R.drawable.ic_pause),
                        tr(if (row.state == State.Error) "common-retry" else if (paused) "dl-resume" else "dl-pause"),
                        Modifier.size(22.dp),
                    )
                }
            }
        },
        colors = rowColors(),
    ) { Text(row.title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

/** A subscription: its show, and whether new episodes still come. */
@Composable
fun FollowRow(follow: Follow, shapes: ListItemShapes, onOpen: () -> Unit) {
    val c = MaterialTheme.colorScheme
    SegmentedListItem(
        onClick = onOpen,
        shapes = shapes,
        leadingContent = { Poster(follow.poster, Modifier.width(40.dp)) },
        supportingContent = {
            Text(
                when {
                    follow.stuck -> tr("dl-no-feed")
                    follow.paused -> tr("dl-state-paused")
                    else -> tr("find-ledger-downloads", "count" to follow.taken)
                },
                color = if (follow.stuck) MaterialTheme.marks.orange else c.onSurfaceVariant, maxLines = 1,
            )
        },
        trailingContent = { Glyph(R.drawable.ic_rss, tint = if (follow.stuck || follow.paused) c.outline else c.primary) },
        colors = rowColors(),
    ) { Text(follow.title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

/** One release of a search, picked or not. */
@Composable
fun ReleaseRow(release: Release, picked: Boolean, shapes: ListItemShapes, onPick: () -> Unit) {
    val c = MaterialTheme.colorScheme
    SegmentedListItem(
        checked = picked,
        onCheckedChange = { onPick() },
        shapes = shapes,
        leadingContent = { Checkbox(picked, null) },
        supportingContent = {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(release.facts(), maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (release.have) Text(tr("find-on-disk"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.marks.green)
            }
        },
        colors = rowColors(),
    ) {
        Text(release.title, color = if (release.seeds == 0L) c.onSurfaceVariant else Color.Unspecified, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

/** Group, quality, episodes, size and seeds, the parts a release has. */
fun Release.facts(): String {
    val size = size
    val parts = buildList {
        if (group.isNotEmpty()) add(group)
        if (resolution.isNotEmpty()) add(resolution)
        when {
            batch && from != null && to != null -> add(tr("find-batch", "label" to "$from-$to"))
            batch -> add(tr("find-fact-batch"))
            episode != null -> add(tr("common-episode-n", "n" to number(episode)))
        }
        size?.let { add(bytes(it)) }
        seeds?.let { add(tr("find-fact-seeds", "count" to it)) }
    }
    return parts.joinToString("  ")
}
