package com.marcusrosado.anibeam.show

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Cubes
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.cube
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlinx.coroutines.launch

private val SIDE = 16.dp

/** How tall an episode's line is, whatever it holds, so a long list scrolls by sums. */
private val ROW = 76.dp

/** The art, the poster and the name: the same for a show the library holds and one it does not. */
@Composable
internal fun Art(title: String, also: List<String>, poster: String?, backdrop: String?, logo: String?, top: Dp, shared: Long? = null) {
    val c = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(top + 188.dp).background(c.surfaceContainer)) {
            val wide = backdrop ?: poster
            if (wide != null) {
                AsyncImage(wide, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, alpha = if (backdrop != null) 1f else 0.35f)
            }
            // The art fades into the page, so the name under it reads on any picture
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0.35f to Color.Transparent, 1f to c.surface)))
        }
        Row(
            Modifier.padding(start = SIDE, end = SIDE, top = top + 120.dp),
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
                    Text(it, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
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
        parts.forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = color) }
    }
}

/** The synopsis, four lines until asked for the rest, and the genres and tags under it. */
@Composable
internal fun About(synopsis: String, genres: List<String>, tags: List<String>, also: List<String>, unfolded: Boolean, onFold: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 8.dp), Arrangement.spacedBy(12.dp)) {
        if (synopsis.isNotBlank()) {
            Text(
                synopsis, style = MaterialTheme.typography.bodyMedium, color = c.onSurface,
                maxLines = if (unfolded) Int.MAX_VALUE else 4, overflow = TextOverflow.Ellipsis,
            )
        }
        if (unfolded && also.size > 1) {
            Text(tr("series-other-titles"), style = MaterialTheme.typography.titleSmall, color = c.onSurface)
            also.forEach { Text(it, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant) }
        }
        if (synopsis.length > 220 || also.size > 1) {
            Text(
                tr(if (unfolded) "series-less" else "series-more"),
                Modifier.clip(CircleShape).clickable(role = Role.Button, onClick = onFold).heightIn(min = 48.dp).padding(vertical = 14.dp),
                style = MaterialTheme.typography.titleSmall, color = c.primary,
            )
        }
        val chips = genres + tags.filter { it !in genres }
        if (chips.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                chips.forEach {
                    Text(
                        it, Modifier.clip(CircleShape).background(c.surfaceContainerHighest).padding(horizontal = 12.dp, vertical = 6.dp),
                        style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

/** The head of a series: art, facts, the big button, the list entry and what it is about. */
internal fun LazyListScope.head(show: Show, state: ShowState, top: Dp, openUri: (String) -> Unit) {
    item("art", "art") { Art(show.title, show.also, show.poster, show.backdrop, show.logo, top, shared = show.id) }
    item("facts", "facts") {
        Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(6.dp)) {
            Ledger(show.facts)
            Ledger(show.scores)
            show.next?.let { next -> Ledger(listOf(airs(next.episode, next.at, next.guess))) }
            show.countLine?.let { told ->
                // What the person told the season, with the way back to the sheet that set it
                Row(Modifier.fillMaxWidth().padding(start = SIDE, end = SIDE - 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(told, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurface)
                    if (!show.far) {
                        Text(
                            tr("dates-change"),
                            Modifier.clip(MaterialTheme.shapes.medium).clickable(role = Role.Button) { state.over = Over.Dates }
                                .heightIn(min = 48.dp).padding(horizontal = 12.dp).wrapContentHeight(),
                            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
            }
        }
    }
    item("play", "play") { PlayButton(show) }
    item("track", "track") { TrackRow(show, state) }
    show.fix?.let { fix ->
        item("fix", "fix") {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 8.dp).clip(MaterialTheme.shapes.medium)
                    .background(MaterialTheme.marks.yellow.copy(alpha = 0.14f)).padding(start = 16.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Text(fix.text, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurface)
                // It opens for a look first: which files, and what each will read as
                QuietButton(tr("series-quick-fix"), { state.over = Over.Fix })
            }
        }
    }
    item("about", "about") {
        About(show.synopsis, show.genres, show.tags, show.also, state.unfolded) { state.unfolded = !state.unfolded }
    }
}

@Composable
private fun PlayButton(show: Show) {
    val nav = LocalNav.current
    val play = show.play ?: return
    val c = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 12.dp)) {
        MainButton(
            play.label,
            {
                when {
                    play.waits -> Unit
                    play.series != null -> nav.open(Route.Show(play.series))
                    play.file > 0 -> nav.open(Route.Player(play.file))
                }
            },
            Modifier.fillMaxWidth().then(if (play.waits) Modifier else Modifier),
            icon = if (play.waits) R.drawable.ic_download else R.drawable.ic_play,
        )
        if (play.at > 0f) {
            // How far into the episode it picks up, along the button's foot
            Box(
                Modifier.align(Alignment.BottomStart).padding(horizontal = 28.dp).fillMaxWidth().height(3.dp)
                    .drawBehind {
                        drawRect(c.onPrimary.copy(alpha = 0.25f), size = size)
                        drawRect(c.onPrimary, size = Size(size.width * play.at, size.height))
                    },
            )
        }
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
        Text(t.progress, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
    }
}

/** "8.5", the way the desktop writes a score. */
internal fun score(x: Double): String = String.format(java.util.Locale.ROOT, "%.1f", x)

/** The episodes: a head, the season chips, and every row, read a window at a time. */
internal fun LazyListScope.episodes(show: Show, state: ShowState, list: LazyListState, top: Dp) {
    item("eps", "section") {
        SectionHead(tr(if (show.film) "series-film" else "series-episodes"), Modifier.padding(horizontal = SIDE).padding(top = 12.dp))
    }
    if (show.jumps.isNotEmpty()) {
        stickyHeader("jumps", "jumps") {
            val scope = rememberCoroutineScope()
            // Only a new part under the chips draws them again, not every pixel of scroll
            val current by remember(show.jumps, list) {
                derivedStateOf {
                    val first = list.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { (it.key as? String)?.removePrefix("r")?.toIntOrNull() } ?: 0
                    show.jumps.lastOrNull { it.row <= first } ?: show.jumps.first()
                }
            }
            Row(
                Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surface).padding(top = top)
                    .horizontalScroll(rememberScrollState()).padding(horizontal = SIDE, vertical = 6.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                show.jumps.forEach { jump ->
                    Pill(jump.label, jump == current, {
                        // The list's own index of the row: what comes before the rows, plus the row
                        val before = list.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { item ->
                            (item.key as? String)?.removePrefix("r")?.toIntOrNull()?.let { item.index - it }
                        }
                        if (before != null) scope.launch { list.scrollToItem(before + jump.row) }
                    })
                }
            }
        }
    }
    if (show.count == 0) {
        item("none", "empty") {
            Text(tr("series-no-episodes"), Modifier.padding(SIDE), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    val heads = show.jumps.mapTo(HashSet()) { it.row }
    items(show.count, key = { "r$it" }, contentType = { if (it in heads) "head" else "row" }) { i ->
        val row = state.model.shown(i)
        EpisodeRow(row, show, state, i)
    }
}

@Composable
private fun EpisodeRow(row: Row?, show: Show, state: ShowState, index: Int) {
    val c = MaterialTheme.colorScheme
    val nav = LocalNav.current
    if (row == null) {
        // A row still on its way: its shape, at its height
        Row(Modifier.fillMaxWidth().height(ROW).padding(horizontal = SIDE, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Box(Modifier.width(104.dp).fillMaxHeight().clip(MaterialTheme.shapes.extraSmall).background(c.surfaceContainer))
            Box(Modifier.weight(1f).height(14.dp).clip(MaterialTheme.shapes.extraSmall).background(c.surfaceContainer))
        }
        return
    }
    if (row.head) {
        Text(
            row.title,
            Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = SIDE).padding(top = 16.dp, bottom = 4.dp).semantics { heading() },
            style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant,
        )
        return
    }
    val picks = state.picking && row.playable && !row.far
    val picked = picks && row.file in state.picked
    Row(
        Modifier.fillMaxWidth().height(ROW)
            .background(if (picked) c.secondaryContainer else Color.Transparent)
            .combinedClickable(
                onClick = {
                    when {
                        state.picking -> if (picks) { if (picked) state.picked.remove(row.file) else state.picked.add(row.file) }
                        row.playable -> nav.open(Route.Player(row.file))
                        else -> state.over = Over.Episode(row)
                    }
                },
                onLongClick = { if (!state.picking) state.over = Over.Episode(row) },
            )
            .padding(start = SIDE, end = 4.dp, top = 8.dp, bottom = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Still(row, Modifier.width(104.dp).fillMaxHeight())
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(
                row.title, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                color = if (row.k == "u") c.onSurfaceVariant else c.onSurface,
            )
            val line = listOfNotNull(
                row.note.takeIf { it.isNotEmpty() },
                row.at.takeIf { it > 0 }?.let { day(it, row.k == "u", row.guess) },
                row.on.takeIf { it.isNotEmpty() },
            ).joinToString("  ")
            if (line.isNotEmpty()) {
                Text(
                    line, style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    color = when {
                        row.next -> c.primary
                        row.warn -> MaterialTheme.marks.yellow
                        else -> c.onSurfaceVariant
                    },
                )
            }
        }
        val mark = row.mark
        if (state.picking) {
            if (picks) Tick(picked)
        } else if (mark != null && !show.far) {
            MarkBox(row) { state.model.mark(row, show.before) }
        } else {
            Spacer(Modifier.width(8.dp))
        }
    }
}

/** The episode's still, or its number where it has none, with how far into it you are. */
@Composable
private fun Still(row: Row, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    Box(modifier.clip(MaterialTheme.shapes.extraSmall).background(c.surfaceContainer), Alignment.Center) {
        if (row.still != null) {
            AsyncImage(row.still, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        } else {
            Text(row.n, style = MaterialTheme.typography.labelMedium.copy(fontSize = MaterialTheme.typography.labelMedium.fontSize * 1.4f), color = if (row.k == "u") c.outline else c.onSurfaceVariant)
        }
        if (row.resume > 0f) {
            Box(
                Modifier.align(Alignment.BottomStart).fillMaxWidth().height(3.dp).drawBehind {
                    drawRect(Color.Black.copy(alpha = 0.4f), size = size)
                    drawRect(c.primary, size = Size(size.width * row.resume, size.height))
                },
            )
        }
    }
}

/** The episode's cube, which marks watched up to here, or unwatched from here. */
@Composable
private fun MarkBox(row: Row, onMark: () -> Unit) {
    val c = MaterialTheme.colorScheme
    // Filled once watched; any other state is an empty box, its colour on the cubes above
    val (cubeFill, cubeLine) = cube(row.cube?.firstOrNull() ?: if (row.seen) 'w' else 'd', c, MaterialTheme.marks)
    val fill = if (row.seen) cubeFill else null
    val line = if (row.seen) cubeLine else null
    val word = tr(if (row.seen) "frame-mark-unwatched" else "frame-mark-watched")
    Box(
        Modifier.size(48.dp).clip(CircleShape)
            .clickable(onClickLabel = word, role = Role.Checkbox, onClick = onMark)
            .semantics { stateDescription = tr(if (row.seen) "phone-watched" else "phone-not-watched") },
        Alignment.Center,
    ) {
        Box(
            Modifier.size(22.dp).drawBehind {
                val r = CornerRadius(6.dp.toPx())
                if (fill != null) drawRoundRect(fill, cornerRadius = r)
                val edge = line ?: c.outlineVariant
                val w = 1.5.dp.toPx()
                drawRoundRect(edge, Offset(w / 2, w / 2), Size(size.width - w, size.height - w), r, style = androidx.compose.ui.graphics.drawscope.Stroke(w))
            },
            Alignment.Center,
        ) {
            if (row.seen) Glyph(R.drawable.ic_check, Modifier.size(14.dp), tint = c.surface)
        }
    }
}

@Composable
private fun Tick(on: Boolean) {
    val c = MaterialTheme.colorScheme
    Box(Modifier.size(48.dp), Alignment.Center) {
        Box(
            Modifier.size(22.dp).clip(CircleShape).background(if (on) c.primary else Color.Transparent)
                .border(1.5.dp, if (on) Color.Transparent else c.outlineVariant, CircleShape),
            Alignment.Center,
        ) { if (on) Glyph(R.drawable.ic_check, Modifier.size(14.dp), tint = c.onPrimary) }
    }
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
    Column(Modifier.fillMaxWidth().padding(top = 20.dp)) {
        SectionHead(title, Modifier.padding(horizontal = SIDE))
        LazyRow(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = SIDE), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(picks, { it.anilist }, contentType = { "pick" }) { p ->
                Column(Modifier.width(112.dp).clip(MaterialTheme.shapes.medium).clickable { open(p) }, Arrangement.spacedBy(6.dp)) {
                    Poster(p.poster)
                    Text(p.title, style = MaterialTheme.typography.titleMedium.copy(fontSize = MaterialTheme.typography.bodySmall.fontSize * 1.1f, lineHeight = MaterialTheme.typography.bodySmall.lineHeight), color = c.onSurface, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis)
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
        if (f.filling) Text(tr("show-related-filling"), Modifier.padding(horizontal = SIDE, vertical = 8.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
internal fun PeopleShelf(people: List<Person>) {
    val c = MaterialTheme.colorScheme
    val uri = androidx.compose.ui.platform.LocalUriHandler.current
    Column(Modifier.fillMaxWidth().padding(top = 20.dp)) {
        SectionHead(tr("show-characters"), Modifier.padding(horizontal = SIDE))
        LazyRow(contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = SIDE), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(people, { it.name + it.role }, contentType = { "person" }) { p ->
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
                    Box(Modifier.size(72.dp).clip(CircleShape).background(c.surfaceContainerHighest), Alignment.Center) {
                        if (p.image != null) {
                            AsyncImage(p.image, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                        } else {
                            Text(initials(p.name), style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant)
                        }
                    }
                    Text(p.name, style = MaterialTheme.typography.bodySmall, color = c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                    Text(p.actor ?: p.role, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

private fun initials(name: String) = name.split(' ').filter { it.isNotEmpty() }.take(2).joinToString("") { it.take(1) }.uppercase()
