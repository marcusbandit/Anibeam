package com.marcusrosado.anibeam.show

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Cubes
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.Progress
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

internal val SIDE = 16.dp

/** How tall the picture is under the bar. */
internal val ART = 200.dp

/** How tall an episode's line is, whatever it holds, so a long list scrolls by sums. */
private val ROW = 80.dp

/**
 * A rounded group's rows: Material's own sit on a raised page, so on the plain one here they
 * take the container a step up, and in a sheet the one above the sheet's.
 */
@Composable
internal fun grouped(inSheet: Boolean = false) =
    ListItemDefaults.segmentedColors(containerColor = if (inSheet) MaterialTheme.colorScheme.surfaceContainerHigh else MaterialTheme.colorScheme.surfaceContainer)

/** The seasons' place in the list. */
internal const val JUMPS = "jumps" // i18n: none

/** The art, the poster and the name: the same for a show the library holds and one it does not. */
@Composable
internal fun Art(title: String, also: List<String>, poster: String?, backdrop: String?, logo: String?, top: Dp, shared: Long? = null) {
    val c = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(top + ART).background(c.surfaceContainer)) {
            val wide = backdrop ?: poster
            if (wide != null) {
                AsyncImage(wide, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, alpha = if (backdrop != null) 1f else 0.35f)
            }
            // The art fades into the page, so the name under it reads on any picture
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.3f to Color.Transparent, 1f to c.surface)))
        }
        Row(
            Modifier.padding(start = SIDE, end = SIDE, top = top + ART - 72.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.Bottom,
        ) {
            Poster(poster, Modifier.width(112.dp), shared = shared)
            Column(Modifier.weight(1f).padding(bottom = 4.dp), Arrangement.spacedBy(4.dp)) {
                if (logo != null) {
                    AsyncImage(
                        logo, title,
                        Modifier.fillMaxWidth().heightIn(max = 72.dp),
                        contentScale = ContentScale.Fit, alignment = Alignment.BottomStart,
                    )
                } else {
                    Text(
                        title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall, color = c.onSurface,
                        maxLines = 3, overflow = TextOverflow.Ellipsis,
                    )
                }
                also.firstOrNull()?.let {
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/** A line of small facts, each kept whole. */
@Composable
internal fun Ledger(parts: List<String>, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    if (parts.isEmpty()) return
    FlowRow(Modifier.fillMaxWidth().padding(horizontal = SIDE), Arrangement.spacedBy(12.dp), Arrangement.spacedBy(2.dp)) {
        parts.forEach { Text(it, style = MaterialTheme.typography.bodyMedium, color = color) }
    }
}

/** The synopsis, four lines until asked for the rest, and the genres and tags under it. */
@Composable
internal fun About(synopsis: String, genres: List<String>, tags: List<String>, also: List<String>, unfolded: Boolean, onFold: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(top = 12.dp)) {
        if (synopsis.isNotBlank()) {
            Text(
                synopsis, Modifier.padding(horizontal = SIDE), style = MaterialTheme.typography.bodyLarge, color = c.onSurface,
                maxLines = if (unfolded) Int.MAX_VALUE else 4, overflow = TextOverflow.Ellipsis,
            )
        }
        if (unfolded && also.size > 1) {
            Text(tr("series-other-titles"), Modifier.padding(horizontal = SIDE).padding(top = 12.dp), style = MaterialTheme.typography.titleSmall, color = c.onSurface)
            also.forEach { Text(it, Modifier.padding(horizontal = SIDE), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant) }
        }
        if (synopsis.length > 220 || also.size > 1) {
            TextButton(onFold, Modifier.padding(horizontal = 4.dp)) { Text(tr(if (unfolded) "series-less" else "series-more")) }
        }
        val chips = genres + tags.filter { it !in genres }
        if (chips.isNotEmpty()) Box(Modifier.padding(top = 8.dp)) { Ledger(chips) }
    }
}

/** The head of a series: art, facts, the big button, the list entry and what it is about. */
internal fun LazyListScope.head(show: Show, state: ShowState, top: Dp, openUri: (String) -> Unit) {
    item("art", "art") { Art(show.title, show.also, show.poster, show.backdrop, show.logo, top, shared = show.id) }
    item("facts", "facts") {
        Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(4.dp)) {
            Ledger(show.facts)
            Ledger(show.scores)
            show.next?.let { next -> Ledger(listOf(airs(next.episode, next.at, next.guess)), MaterialTheme.colorScheme.primary) }
            show.countLine?.let { told ->
                // What the person told the season, with the way back to the sheet that set it
                Row(Modifier.fillMaxWidth().padding(start = SIDE, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(told, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurface)
                    if (!show.far) TextButton({ state.over = Over.Dates }) { Text(tr("dates-change")) }
                }
            }
        }
    }
    item("play", "play") { Actions(show) }
    item("track", "track") { TrackRow(show, state) }
    show.fix?.let { fix ->
        item("fix", "fix") {
            Card(
                Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 8.dp), MaterialTheme.shapes.large,
                CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.tertiaryContainer),
            ) {
                Row(Modifier.padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Text(fix.text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                    // It opens for a look first: which files, and what each will read as
                    QuietButton(tr("series-quick-fix"), { state.over = Over.Fix })
                }
            }
        }
    }
    item("about", "about") {
        About(show.synopsis, show.genres, show.tags, show.also, state.unfolded) { state.unfolded = !state.unfolded }
    }
}

/** The one thing to do with the show at full width, and getting more of it beside. */
@Composable
private fun Actions(show: Show) {
    val nav = LocalNav.current
    val play = show.play
    val get = !show.far && !show.film
    if (play == null && !get) return
    Column(Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 16.dp), Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (play != null) {
                MainButton(
                    play.label,
                    {
                        when {
                            play.waits -> Unit
                            play.series != null -> nav.open(Route.Show(play.series))
                            play.file > 0 -> nav.open(Route.Player(play.file))
                        }
                    },
                    Modifier.weight(1f).heightIn(min = 56.dp),
                    icon = if (play.waits) R.drawable.ic_download else R.drawable.ic_play,
                )
                if (get) {
                    FilledTonalIconButton({ nav.open(Route.Downloads(show.query)) }, IconButtonDefaults.shapes(), Modifier.size(56.dp)) {
                        Icon(painterResource(R.drawable.ic_download), tr("series-get-episodes"), Modifier.size(24.dp))
                    }
                }
            } else {
                MainButton(tr("series-get-episodes"), { nav.open(Route.Downloads(show.query)) }, Modifier.weight(1f).heightIn(min = 56.dp), R.drawable.ic_download)
            }
        }
        // How far into the episode it picks up
        if (play != null && play.at > 0f) Progress(play.at, Modifier.fillMaxWidth().padding(horizontal = 8.dp))
    }
}

/** The list entry: status, score, notes, a rewatch under way, and how far along. */
@Composable
private fun TrackRow(show: Show, state: ShowState) {
    val t = show.track
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(horizontal = SIDE), Arrangement.spacedBy(10.dp)) {
        if (!show.hidden && !show.far) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Pill(t.status?.let { tr(it.word) } ?: tr("phone-show-add-to-list"), t.status != null, { state.over = Over.Status })
                Pill(
                    t.score?.let { tr("phone-show-your-score", "score" to score(it)) } ?: tr("show-rate"),
                    t.score != null, { state.over = Over.Score },
                )
                if (t.status != null) Pill(tr(if (t.notes.isBlank()) "show-add-notes" else "show-your-notes"), false, { state.over = Over.Notes })
                if (t.rewatching) Pill(tr("series-stop-rewatching"), false, state.model::stopRewatch)
            }
        }
        if (show.cubes.isNotEmpty()) Cubes(show.cubes, height = 6.dp)
        Text(t.progress, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
    }
}

/** "8.5", the way the desktop writes a score. */
internal fun score(x: Double): String = String.format(java.util.Locale.ROOT, "%.1f", x)

/**
 * The episodes: a head, the seasons, and every row, read a window at a time. A season's rows
 * are one rounded group. [under] is how far down the list the bar reaches.
 */
internal fun LazyListScope.episodes(show: Show, state: ShowState, list: LazyListState, under: Dp) {
    item("eps", "section") {
        SectionHead(tr(if (show.film) "series-film" else "series-episodes"), Modifier.padding(horizontal = SIDE).padding(top = 20.dp, bottom = 4.dp))
    }
    if (show.jumps.isNotEmpty()) item(JUMPS, JUMPS) { Jumps(show, list, under, Modifier.padding(bottom = 8.dp)) }
    if (show.count == 0) {
        item("none", "empty") {
            Text(tr("series-no-episodes"), Modifier.padding(SIDE), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    val heads = show.jumps.map { it.row }.sorted()
    items(show.count, key = { "r$it" }, contentType = { if (heads.binarySearch(it) >= 0) "head" else "row" }) { i -> // i18n: none
        val row = state.model.shown(i)
        // The group the row is in: from the head before it to the next one
        val at = heads.binarySearch(i).let { if (it >= 0) it else -it - 2 }
        val from = if (at >= 0) heads[at] + 1 else 0
        val to = heads.getOrNull(at + 1) ?: show.count
        EpisodeRow(row, show, state, i - from, to - from)
    }
}

@Composable
private fun EpisodeRow(row: Row?, show: Show, state: ShowState, at: Int, of: Int) {
    val c = MaterialTheme.colorScheme
    val nav = LocalNav.current
    val place = Modifier.padding(horizontal = SIDE).padding(bottom = ListItemDefaults.SegmentedGap).height(ROW)
    val shapes = ListItemDefaults.segmentedShapes(at.coerceAtLeast(0), of.coerceAtLeast(1))
    if (row == null) {
        // A row still on its way: its shape, at its height
        SegmentedListItem(shapes, place, verticalAlignment = Alignment.CenterVertically, colors = grouped(), leadingContent = { Frame {} }) {
            Surface(Modifier.width(120.dp).height(14.dp), MaterialTheme.shapes.extraSmall, c.surfaceContainerHighest) {}
        }
        return
    }
    if (row.head) {
        Text(
            row.title,
            Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = SIDE + 8.dp).padding(top = 20.dp, bottom = 8.dp).semantics { heading() },
            style = MaterialTheme.typography.titleSmall, color = c.primary,
        )
        return
    }
    val title: @Composable () -> Unit = {
        Text(row.title, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (row.k == "u") c.onSurfaceVariant else c.onSurface)
    }
    val line = listOfNotNull(
        row.note.takeIf { it.isNotEmpty() },
        row.at.takeIf { it > 0 }?.let { day(it, row.k == "u", row.guess) },
        row.on.takeIf { it.isNotEmpty() },
    ).joinToString("  ")
    val supporting: (@Composable () -> Unit)? = if (line.isEmpty()) null else ({
        Text(
            line, maxLines = 1, overflow = TextOverflow.Ellipsis,
            color = when {
                row.next -> c.primary
                row.warn -> MaterialTheme.marks.yellow
                else -> c.onSurfaceVariant
            },
        )
    })
    if (state.picking) {
        // Picking what to delete: the row is the box, and only a file here can be picked
        val picks = row.playable && !row.far
        val picked = picks && row.file in state.picked
        SegmentedListItem(
            checked = picked,
            onCheckedChange = { if (picks) { if (picked) state.picked.remove(row.file) else state.picked.add(row.file) } },
            shapes = shapes,
            modifier = place,
            enabled = picks,
            leadingContent = { Still(row) },
            trailingContent = if (picks) ({ Checkbox(picked, null) }) else null,
            supportingContent = supporting,
            verticalAlignment = Alignment.CenterVertically,
            colors = grouped(),
            content = title,
        )
        return
    }
    val mark = row.mark
    SegmentedListItem(
        onClick = { if (row.playable) nav.open(Route.Player(row.file)) else state.over = Over.Episode(row) },
        shapes = shapes,
        modifier = place,
        leadingContent = { Still(row) },
        trailingContent = if (mark != null && !show.far) ({ Mark(row) { state.model.mark(row, show.before) } }) else null,
        supportingContent = supporting,
        verticalAlignment = Alignment.CenterVertically,
        onLongClick = { state.over = Over.Episode(row) },
        colors = grouped(),
        content = title,
    )
}

/** An episode's picture frame: 16 by 9, rounded. */
@Composable
private fun Frame(content: @Composable () -> Unit) =
    Surface(Modifier.width(96.dp).aspectRatio(16f / 9f), MaterialTheme.shapes.small, MaterialTheme.colorScheme.surfaceContainerHighest) {
        Box(contentAlignment = Alignment.Center) { content() }
    }

/** The episode's still, or its number where it has none, with how far into it you are. */
@Composable
private fun Still(row: Row) = Frame {
    val c = MaterialTheme.colorScheme
    if (row.still != null) {
        AsyncImage(row.still, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    } else {
        Text(row.n, style = MaterialTheme.typography.titleMedium, color = if (row.k == "u") c.outline else c.onSurfaceVariant)
    }
    if (row.resume > 0f) {
        Box(Modifier.fillMaxSize().padding(6.dp), Alignment.BottomCenter) { Progress(row.resume, Modifier.fillMaxWidth()) }
    }
}

/** Watched or not: ticking it marks watched up to here, unticking marks unwatched from here. */
@Composable
private fun Mark(row: Row, onMark: () -> Unit) {
    val word = tr(if (row.seen) "frame-mark-unwatched" else "frame-mark-watched")
    val said = tr(if (row.seen) "phone-watched" else "phone-not-watched")
    Checkbox(
        row.seen, { onMark() },
        Modifier.semantics {
            contentDescription = word
            stateDescription = said
        },
    )
}

/** A day as the list says it: the date it aired, or when it airs, "about" a guess. */
internal fun day(at: Long, coming: Boolean, guess: Boolean): String {
    val date = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault())
    if (!coming) return DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).format(date)
    val pattern = android.text.format.DateFormat.getBestDateTimePattern(java.util.Locale.getDefault(), "EEEdMMM") // i18n: none
    val short = DateTimeFormatter.ofPattern(pattern).format(date)
    return if (guess) tr("phone-about-date", "date" to short) else short
}

/** "Episode 13 airs in 2d 4h 10m". */
internal fun airs(episode: Int, at: Long, guess: Boolean): String {
    val wait = at - System.currentTimeMillis() / 1000
    if (guess) return tr("phone-about-date", "date" to day(at, true, false))
    return tr("phone-next-airs", "n" to episode, "time" to countdown(wait))
}

internal fun countdown(secs: Long): String {
    if (secs <= 0) return tr("fmt-now")
    val d = secs / 86_400
    val h = secs % 86_400 / 3_600
    val m = secs % 3_600 / 60
    return when {
        d > 0 -> tr("fmt-countdown-days", "d" to d.toString(), "h" to h.toString(), "m" to m.toString())
        h > 0 -> tr("fmt-countdown-hours", "h" to h.toString(), "m" to m.toString())
        else -> tr("fmt-minutes-short", "n" to m.toString())
    }
}

/** A row of shows beside this one. */
@Composable
internal fun PickShelf(title: String, picks: List<Pick>, open: (Pick) -> Unit, more: @Composable () -> Unit = {}) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(top = 24.dp)) {
        SectionHead(title, Modifier.padding(horizontal = SIDE))
        LazyRow(contentPadding = PaddingValues(horizontal = SIDE), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(picks, { it.anilist }, contentType = { "pick" }) { p -> // i18n: none
                Column(Modifier.width(112.dp).clip(MaterialTheme.shapes.medium).clickable(role = Role.Button) { open(p) }, Arrangement.spacedBy(6.dp)) {
                    Poster(p.poster)
                    Text(p.title, style = MaterialTheme.typography.titleSmall, color = c.onSurface, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    val under = p.line.ifEmpty { if (p.owned != null) tr("show-card-owned") else "" }
                    if (under.isNotEmpty()) Text(under, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        more()
    }
}

@Composable
internal fun FamilyShelf(model: ShowModel, open: (Pick) -> Unit) {
    LaunchedEffect(model) { model.wantFamily() }
    val family by model.family.collectAsStateWithLifecycle()
    val f = family ?: return
    if (f.picks.isEmpty() && !f.filling) return
    PickShelf(tr("phone-show-related"), f.picks, open) {
        if (f.filling) Text(tr("show-related-filling"), Modifier.padding(horizontal = SIDE, vertical = 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
internal fun PeopleShelf(people: List<Person>) {
    val c = MaterialTheme.colorScheme
    val uri = LocalUriHandler.current
    Column(Modifier.fillMaxWidth().padding(top = 24.dp)) {
        SectionHead(tr("show-characters"), Modifier.padding(horizontal = SIDE))
        LazyRow(contentPadding = PaddingValues(horizontal = SIDE), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(people, { it.name + it.role }, contentType = { "person" }) { p -> // i18n: none
                // A character with an AniList page opens it
                val page = p.anilist?.let { "https://anilist.co/character/$it" } // i18n: none
                Column(
                    Modifier.width(88.dp).clip(MaterialTheme.shapes.medium)
                        .then(if (page != null) Modifier.clickable(role = Role.Button) { uri.openUri(page) } else Modifier)
                        .semantics(mergeDescendants = true) {}
                        .padding(vertical = 4.dp),
                    Arrangement.spacedBy(6.dp),
                    Alignment.CenterHorizontally,
                ) {
                    Surface(Modifier.size(72.dp), CircleShape, c.surfaceContainerHighest) {
                        Box(contentAlignment = Alignment.Center) {
                            if (p.image != null) {
                                AsyncImage(p.image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                            } else {
                                Text(initials(p.name), style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant)
                            }
                        }
                    }
                    Text(p.name, style = MaterialTheme.typography.bodySmall, color = c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
                    Text(p.actor ?: p.role, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

private fun initials(name: String) = name.split(' ').filter { it.isNotEmpty() }.take(2).joinToString("") { it.take(1) }.uppercase()

/** The facts for a show not in the library: its lines, its scores, and that it is not here. */
@Composable
internal fun ListingFacts(page: Listing) {
    Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(4.dp)) {
        Ledger(page.facts)
        Ledger(page.scores)
        Ledger(listOf(tr("show-not-in-library")), MaterialTheme.colorScheme.primary)
    }
}
