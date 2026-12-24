package com.marcusrosado.anibeam.library

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Card
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Cubes
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type

/** What a tile draws of a series, from the Library's columns or Home's cards. */
@Immutable
data class Face(
    val id: Long,
    val title: String,
    val poster: String?,
    val cubes: String = "",
    val film: Boolean = false,
    val watched: Int? = null,
    val total: Int? = null,
    val estimate: Boolean = false,
    val have: Int = 0,
    val score: Double? = null,
    val list: String? = null,
    val next: Int? = null,
    val nextAt: Long = 0,
    val guess: Boolean = false,
    val new: Boolean = false,
    val downloading: Boolean = false,
    val hidden: Boolean = false,
    val matched: Boolean = true,
    /** Held on this phone, how many computers hold it, and the first one's name. */
    val here: Boolean = true,
    val hosts: Int = 0,
    val device: String? = null,
    /** What its place tag says, from the library view: 0 where most shows are. */
    val place: Int = 0,
) {
    val dropped get() = list == "Dropped"
    val onHold get() = list == "Paused"

    companion object {
        fun of(c: Card) = Face(
            id = c.id, title = c.title, poster = c.poster, cubes = c.cubes, film = c.film, watched = c.watched,
            total = c.total, have = c.have.toInt(), score = c.mine ?: c.score, list = c.list,
            next = c.next?.episode, nextAt = c.next?.at ?: 0, guess = c.next?.guess ?: false,
        )
    }
}

/** The pick a tile is in while the page picks several: none, not picked, picked. */
enum class Pick { None, Out, In }

/** The poster's own colours, whatever the theme: the words sit on a dark scrim. */
private val OnPoster = Color(0xFFF4F4F2)
private val OnPosterDim = Color(0xB8F4F4F2)
private val TagFill = Color(0x8C0B0C0F)

/**
 * A series as the desktop's compact grid draws it: the poster to the edges, and on a scrim at
 * its foot the name, one line of where it stands and the score, with the episode cubes under
 * them. Tags along the top say what is new, downloading, on hold, dropped or hidden. A series
 * with no poster is its initials and its name. [meta] says something else on the line,
 * as Home's rows do.
 */
@Composable
fun Tile(
    face: Face,
    now: Long,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    onHold: (() -> Unit)? = null,
    pick: Pick = Pick.None,
    meta: String? = null,
) {
    val c = Look.colors
    val context = LocalContext.current
    Box(
        modifier
            .aspectRatio(2f / 3f)
            .clip(Corner.row)
            .background(c.raised)
            .semantics { if (pick != Pick.None) selected = pick == Pick.In }
            .combinedClickable(role = Role.Button, onClick = onOpen, onLongClick = onHold),
    ) {
        val poster = face.poster
        val quiet = face.dropped
        if (poster != null) {
            val request = remember(poster) { ImageRequest.Builder(context).data(poster).build() }
            AsyncImage(
                request, null, Modifier.fillMaxSize().alpha(if (quiet) 0.6f else 1f),
                contentScale = ContentScale.Crop,
            )
            Box(Modifier.fillMaxSize().scrim())
        } else {
            Initials(face.title, Modifier.align(Alignment.TopStart).padding(start = 10.dp, top = 36.dp))
        }
        val ink = if (poster != null) OnPoster else c.text
        val dim = if (poster != null) OnPosterDim else c.dim
        val hot = if (poster != null) c.accent else c.accentInk
        val tags = tagsOf(face)
        // The top is the count's while no tag wants it; under the pick's check it waits
        val count = countOf(face, meta).takeIf { tags.isEmpty() }
        Words(face, now, meta, ink, dim, hot, Modifier.align(Alignment.BottomStart), counted = count != null)
        if (count != null && pick == Pick.None) Tag(count, OnPoster, Modifier.align(Alignment.TopStart).padding(6.dp))
        Tags(tags, pick, Modifier.align(Alignment.TopEnd).padding(6.dp))
        if (pick != Pick.None) Check(pick == Pick.In, Modifier.align(Alignment.TopStart).padding(6.dp))
        if (pick == Pick.In) Box(Modifier.fillMaxSize().border(2.dp, c.accent, Corner.row))
        else Box(Modifier.fillMaxSize().border(1.dp, c.line, Corner.row))
    }
}

private fun Modifier.scrim() = drawWithCache {
    val brush = Brush.verticalGradient(
        0f to Color.Transparent, 0.42f to Color.Transparent, 1f to Color(0xE6000000),
    )
    onDrawBehind { drawRect(brush) }
}

/** A series with no poster: the first letters of its first words, large and quiet. */
@Composable
private fun Initials(title: String, modifier: Modifier) {
    val letters = remember(title) {
        title.split(' ', '-', ':').filter { it.firstOrNull()?.isLetterOrDigit() == true }.take(2)
            .joinToString("") { it.first().uppercase() }
    }
    Text(letters, modifier, style = Type.page.copy(fontSize = 34.sp, lineHeight = 36.sp), color = Look.colors.faint)
}

/** Whether a tile draws its episode cubes: a show under way, or one with an episode missing. */
private fun strip(face: Face): Boolean {
    val seen = face.cubes.count { it == 'w' || it == 'l' }
    val wrong = face.cubes.any { it == 'm' || it == 'e' || it == 't' }
    val rowSeen = seen > 0 && seen == face.cubes.length
    return !face.dropped && !rowSeen && (seen > 0 || wrong)
}

/**
 * With no progress to show, the count of episodes goes on the poster and the line under
 * the title keeps the score, as the desktop's card does: a show all watched, or one not
 * started that has files. A show half seen still says how far it came.
 */
internal fun countOf(face: Face, meta: String?): String? {
    if (meta != null || strip(face)) return null
    val seen = face.cubes.count { it == 'w' || it == 'l' }
    val allSeen = seen > 0 && seen == face.cubes.length &&
        (face.total == null || face.total <= face.cubes.length || (face.watched ?: 0) >= face.total)
    return when {
        face.film && (allSeen || seen == 0) -> tr("series-film")
        allSeen && face.total != null && !face.estimate -> Said.files(false, face.total)
        // Not started, here or on a tracker
        allSeen || (seen == 0 && (face.watched ?: 0) == 0 && face.have > 0) -> Said.files(false, face.have).takeIf { face.have > 0 }
        else -> null
    }
}

@Composable
private fun Words(face: Face, now: Long, meta: String?, ink: Color, dim: Color, hot: Color, modifier: Modifier, counted: Boolean) {
    val strip = strip(face)
    val airs = meta == null && face.next != null && face.nextAt > now
    val line = meta ?: when {
        counted -> null
        face.watched != null -> Said.watched(face.watched, face.total, face.estimate)
        face.film || face.have > 0 -> Said.files(face.film, face.have)
        else -> null
    }
    Column(modifier.fillMaxWidth().padding(start = 8.dp, end = 8.dp, bottom = 7.dp), Arrangement.spacedBy(2.dp)) {
        Text(
            face.title, style = Type.title.copy(fontSize = 13.sp, lineHeight = 16.sp), color = ink,
            maxLines = 2, overflow = TextOverflow.Ellipsis,
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                if (airs) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(Said.episode(face.next!!.toDouble(), null), style = Type.ledger, color = dim, maxLines = 1)
                        Text(
                            Said.countdown(face.nextAt - now).let { if (face.guess) tr("card-predicted", "time" to it) else it },
                            style = Type.ledger, color = hot,
                            maxLines = 1, overflow = TextOverflow.Ellipsis,
                        )
                    }
                } else if (line != null) {
                    Text(line, style = Type.ledger, color = dim, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            if (face.score != null && meta == null) {
                Text("\u2605 " + "%.1f".format(face.score), style = Type.ledger, color = dim, maxLines = 1) // i18n: none
            }
        }
        if (strip) Cubes(face.cubes, Modifier.padding(top = 3.dp), height = 4.dp)
    }
}

/** The tags along the top: new, downloading, on hold, dropped, hidden, and where it lives. */
@Composable
private fun tagsOf(face: Face): List<Pair<String, Color>> {
    val c = Look.colors
    return buildList {
        if (face.new && !face.dropped && !face.onHold) add(tr("card-tag-new") to c.accent)
        if (face.downloading) add(tr("card-tag-downloading") to c.purple)
        if (face.onHold) add(tr("status-on-hold") to OnPoster)
        if (face.dropped) add(tr("status-dropped") to OnPosterDim)
        if (face.hidden) add(tr("card-tag-hidden") to OnPosterDim)
        // Rare now it says only what differs, so it reads at full strength
        placeOf(face)?.let { add(it to OnPoster) }
    }
}

/**
 * Where a show lives (#1778), said only where it differs from where most shows are: with
 * everything on one computer, only what is on this phone says so.
 */
internal fun placeOf(face: Face): String? = when (face.place) {
    PLACE_HERE -> tr("lib-place-here")
    PLACE_ALSO_HERE -> tr("lib-place-also-here")
    PLACE_HOSTS, PLACE_ALSO_HOSTS -> {
        val also = face.place == PLACE_ALSO_HOSTS
        when {
            face.hosts == 1 -> face.device?.let { tr(if (also) "lib-place-also-on-host" else "lib-place-on-host", "device" to it) }
            face.hosts > 1 -> tr(if (also) "lib-place-also-on-hosts" else "lib-place-on-hosts", "count" to face.hosts)
            else -> null
        }
    }
    else -> null
}

// The library view's place codes (`views::library::place`)
internal const val PLACE_HERE = 1
internal const val PLACE_ALSO_HERE = 2
internal const val PLACE_HOSTS = 3
internal const val PLACE_ALSO_HOSTS = 4

@Composable
private fun Tags(tags: List<Pair<String, Color>>, pick: Pick, modifier: Modifier) {
    if (tags.isEmpty()) return
    // As wide as the tile, clear of the pick's check: a long name ends in an ellipsis
    Column(modifier.fillMaxWidth().padding(start = if (pick == Pick.None) 0.dp else 30.dp), Arrangement.spacedBy(4.dp), Alignment.End) {
        // With the pick's check at the left, only the first tag keeps its place
        tags.take(if (pick == Pick.None) 3 else 1).forEach { (text, ink) -> Tag(text, ink) }
    }
}

@Composable
private fun Tag(text: String, ink: Color, modifier: Modifier = Modifier) = Text(
    text,
    modifier.clip(Corner.tag).background(TagFill).padding(horizontal = 6.dp, vertical = 2.dp),
    style = Type.ledger.copy(fontSize = 11.sp), color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis,
)

@Composable
private fun Check(on: Boolean, modifier: Modifier) {
    val c = Look.colors
    Box(
        modifier.size(24.dp).clip(CircleShape)
            .background(if (on) c.accent else TagFill)
            .border(1.dp, if (on) TagFill else OnPosterDim, CircleShape),
        Alignment.Center,
    ) {
        if (on) Icon(painterResource(R.drawable.ic_check), null, Modifier.size(16.dp), c.onAccent)
    }
}
