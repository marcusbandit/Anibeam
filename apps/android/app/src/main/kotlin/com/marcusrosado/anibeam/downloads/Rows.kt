package com.marcusrosado.anibeam.downloads

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Cubes
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Palette
import com.marcusrosado.anibeam.ui.theme.Type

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

/** The colour of a state's dot and bar. */
fun Palette.of(state: State): Color = when (state) {
    State.Down, State.Check -> accent
    State.Peers, State.Paused, State.Waiting, State.Ahead -> dim
    State.Error -> red
    State.Done -> green
}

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

/**
 * One download: its poster, its name, what it does and how far. Pause or Resume at the
 * end while it can; a tap opens everything else.
 */
@Composable
fun DownloadRow(row: Row, onOpen: () -> Unit, onToggle: (() -> Unit)?, modifier: Modifier = Modifier) {
    val c = Look.colors
    Row(
        modifier.fillMaxWidth().clip(Corner.row).clickable(onClickLabel = row.title, onClick = onOpen)
            .heightIn(min = 72.dp).padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Poster(row.poster, Modifier.width(40.dp))
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(row.title, style = Type.title, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (row.files.length > 1) {
                Cubes(row.files.map { if (it == 'd') 'w' else if (it == 'p') 'l' else 'f' }.joinToString(""))
            } else if (row.state != State.Done) {
                Bar(row.done, c.of(row.state))
            }
            Text(row.line(), style = Type.ledger, color = c.dim, maxLines = 1, overflow = TextOverflow.Ellipsis)
            row.roll?.let { r ->
                Text(
                    tr("dl-roll-ahead", "count" to r.ahead),
                    style = Type.ledger, color = c.accentInk, maxLines = 1,
                )
            }
        }
        if (onToggle != null) {
            val paused = row.state == State.Paused || row.state == State.Error
            IconTap(
                if (paused) R.drawable.ic_play else R.drawable.ic_pause,
                tr(if (row.state == State.Error) "common-retry" else if (paused) "dl-resume" else "dl-pause"),
                onToggle,
                tint = c.dim,
            )
        }
    }
}

/** How far, a thin line in the state's colour. */
@Composable
fun Bar(thousandths: Int, ink: Color, modifier: Modifier = Modifier) {
    val ground = Look.colors.lineStrong
    Spacer(
        modifier.fillMaxWidth().height(4.dp).drawBehind {
            val r = CornerRadius(size.height / 2)
            drawRoundRect(ground, cornerRadius = r)
            val w = size.width * (thousandths / 1000f)
            if (w > 0) drawRoundRect(ink, size = Size(w.coerceAtLeast(size.height), size.height), cornerRadius = r)
        },
    )
}

/** A subscription: its show, and whether new episodes still come. */
@Composable
fun FollowRow(follow: Follow, onOpen: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().clip(Corner.row).clickable(onClickLabel = follow.title, onClick = onOpen)
            .heightIn(min = 64.dp).padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Poster(follow.poster, Modifier.width(40.dp))
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
            Text(follow.title, style = Type.title, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                when {
                    follow.stuck -> tr("dl-no-feed")
                    follow.paused -> tr("dl-state-paused")
                    else -> tr("find-ledger-downloads", "count" to follow.taken)
                },
                style = Type.ledger, color = if (follow.stuck) c.orange else c.dim, maxLines = 1,
            )
        }
        Glyph(R.drawable.ic_rss, tint = if (follow.stuck || follow.paused) c.faint else c.accentInk)
    }
}

/** One release of a search, picked or not. */
@Composable
fun ReleaseRow(release: Release, picked: Boolean, onPick: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().clip(Corner.row)
            .background(if (picked) c.accentSoft else Color.Transparent)
            .toggleable(picked, role = Role.Checkbox, onValueChange = { onPick() })
            .heightIn(min = 64.dp).padding(horizontal = 12.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(22.dp).clip(CircleShape)
                .background(if (picked) c.accent else Color.Transparent)
                .then(if (picked) Modifier else Modifier.drawBehind { drawCircle(c.lineStrong, style = androidx.compose.ui.graphics.drawscope.Stroke(1.5.dp.toPx())) }),
            Alignment.Center,
        ) { if (picked) Glyph(R.drawable.ic_check, Modifier.size(14.dp), tint = c.onAccent) }
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(release.title, style = Type.body, color = if (release.seeds == 0L) c.dim else c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(release.facts(), style = Type.ledger, color = c.dim, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (release.have) {
            Text(
                tr("find-on-disk"),
                Modifier.clip(Corner.tag).background(c.raised).padding(horizontal = 8.dp, vertical = 3.dp),
                style = Type.ledger, color = c.green,
            )
        }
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
