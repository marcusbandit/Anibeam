package com.marcusrosado.anibeam.discover

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.SearchField
import com.marcusrosado.anibeam.schedule.span
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.PageBar
import com.marcusrosado.anibeam.ui.parts.TileGrid
import com.marcusrosado.anibeam.ui.parts.Trouble
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.parts.whole
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.delay

/** Which sheet is open over the page. */
private enum class Open { None, Sort, Filter, Show, Entry }

/**
 * What there is to find: Airing now with the desktop's seasons, filters, hides and sorts,
 * Recommended with its scopes, and the tracker lists with Stats a step in, under one search of
 * AniList. A phone held upright keeps the
 * controls at the top of the grid; with room, or across a seam, they get a pane of their own.
 */
@Composable
fun DiscoverPage() {
    val core = LocalCore.current
    val nav = LocalNav.current
    val context = LocalContext.current
    val model = viewModel { DiscoverModel(core) }
    val airing by model.airingPage.collectAsStateWithLifecycle()
    val ranked by model.recommendedPage.collectAsStateWithLifecycle()
    val lists by model.listsPage.collectAsStateWithLifecycle()
    val found by model.found.collectAsStateWithLifecycle()
    var open by rememberSaveable { mutableStateOf(Open.None) }
    var held by remember { mutableStateOf<Tile?>(null) }
    var heldEntry by remember { mutableStateOf<Pair<Part, Entry>?>(null) }
    val snacks = remember { SnackbarHostState() }
    val now by produceState(System.currentTimeMillis() / 1000) {
        while (true) {
            delay(30_000)
            value = System.currentTimeMillis() / 1000
        }
    }

    LaunchedEffect(model) {
        model.toasts.collect { t ->
            val undo = t.undo
            val r = snacks.showSnackbar(t.text, undo?.let { tr("airing-undo") }, duration = SnackbarDuration.Short)
            if (r == SnackbarResult.ActionPerformed) undo?.invoke()
        }
    }
    // Back clears a search first, then goes back to Airing now; the tab's own back does the rest
    BackHandler(model.query.isNotEmpty()) { model.query = "" }
    BackHandler(model.query.isEmpty() && model.section != Section.Airing) { model.section = Section.Airing }

    fun openShow(t: Tile) = nav.open(if (t.series > 0) Route.Show(t.series) else Route.Listing(t.anilist))
    val hold = { t: Tile -> held = t; open = Open.Show }
    val holdEntry = { p: Part, e: Entry -> heldEntry = p to e; open = Open.Entry }

    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val controls: @Composable () -> Unit = {
        PageBar(tr("nav-discover")) {
            IconTap(R.drawable.ic_refresh_cw, tr("action-refresh"), {
                when (model.section) {
                    Section.Airing -> model.refresh(force = true)
                    Section.Recommended -> model.rank(force = true)
                    Section.Lists -> model.watch(force = true)
                }
            })
        }
        Controls(model, airing, ranked, { open = Open.Sort }, { open = Open.Filter })
    }
    val grid: @Composable (header: (@Composable () -> Unit)?) -> Unit = { header ->
        Results(model, airing, ranked, lists, found, now, header, ::openShow, hold, holdEntry)
    }

    Box(Modifier.fillMaxSize()) {
        if (stacked(posture)) {
            // Upright on a phone: the controls scroll away with the grid
            grid { Column(Modifier.fillMaxWidth()) { controls() } }
        } else {
            Panes(posture, insets, Modifier.fillMaxSize(), side = { pad ->
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(pad).padding(horizontal = 16.dp)) {
                    controls()
                    Spacer(Modifier.height(16.dp))
                }
            }) { pad ->
                BoxWithConstraints(Modifier.fillMaxSize()) {
                    // The grid lays out in its own pane: its width, its bars, and no seam inside it
                    CompositionLocalProvider(
                        LocalPosture provides posture.copy(page = maxWidth, seam = null),
                        LocalPageInsets provides pad,
                    ) { grid(null) }
                }
            }
        }
        SnackbarHost(snacks, Modifier.align(Alignment.BottomCenter).padding(insets).padding(16.dp))
    }

    if (open == Open.Sort) {
        val ask = model.airing
        val rising = (airing as? Load.Ready)?.value?.read?.rising ?: ask.rising ?: true
        Sheet({ open = Open.None }, tr("library-sort")) {
            Order.entries.forEach { o ->
                SheetRow(tr(o.word), { model.sort(o); open = Open.None }, on = o == ask.sort)
            }
            Spacer(Modifier.height(8.dp))
            SheetRow(tr(ask.sort.up), { model.sort(ask.sort, true); open = Open.None }, R.drawable.ic_arrow_up_narrow_wide, on = rising)
            SheetRow(tr(ask.sort.down), { model.sort(ask.sort, false); open = Open.None }, R.drawable.ic_arrow_down_wide_narrow, on = !rising)
        }
    }
    if (open == Open.Filter) {
        val ask = model.airing
        val counts = (airing as? Load.Ready)?.value?.read?.counts
        Sheet({ open = Open.None }) {
            Filter.entries.forEach { f ->
                SheetRow(counted(f.word, counts?.of(f)), { model.filter(f); open = Open.None }, on = ask.filter == f)
            }
            Spacer(Modifier.height(8.dp))
            if (ask.filter != Filter.Lists) SheetRow(tr("airing-hide-lists"), { model.hideListed(!ask.hideListed) }, on = ask.hideListed)
            if (ask.filter != Filter.Library) SheetRow(tr("airing-hide-library"), { model.hideOwned(!ask.hideOwned) }, on = ask.hideOwned)
        }
    }
    val show = held
    if (open == Open.Show && show != null) {
        Sheet({ open = Open.None }, show.title) {
            if (!show.listed) SheetRow(tr("airing-plan-to-watch"), { model.plan(show); open = Open.None }, R.drawable.ic_plus)
            SheetRow(
                tr(if (show.series > 0) "airing-get-more-episodes" else "airing-get-episodes"),
                { open = Open.None; nav.open(Route.Downloads(show.title)) },
                R.drawable.ic_download,
            )
            show.url?.let { url ->
                SheetRow(tr("airing-open-on-anilist"), {
                    open = Open.None
                    // A phone with nothing that opens a link says nothing rather than closing
                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                }, R.drawable.ic_external_link)
            }
            SheetRow(tr("airing-not-interested"), { model.notInterested(show); open = Open.None }, R.drawable.ic_x, danger = true)
        }
    }
    val entry = heldEntry
    if (open == Open.Entry && entry != null) {
        val (part, e) = entry
        Sheet({ open = Open.None }, e.title) {
            if (e.series > 0 && part == Part.Planning) {
                SheetRow(tr("watching-start-watching"), { open = Open.None; model.play(e, true, nav::open) }, R.drawable.ic_play)
            } else if (e.series > 0 && part != Part.Done) {
                SheetRow(tr("watching-play-next"), { open = Open.None; model.play(e, false, nav::open) }, R.drawable.ic_play)
            }
            if (e.series > 0) SheetRow(tr("action-open-series"), { open = Open.None; nav.open(Route.Show(e.series)) }, R.drawable.ic_library_big)
            if (part != Part.Done) SheetRow(
                tr(if (e.series > 0) "airing-get-more-episodes" else "airing-get-episodes"),
                { open = Open.None; nav.open(Route.Downloads(e.search ?: e.title)) },
                R.drawable.ic_download,
            )
            e.url?.let { url ->
                SheetRow(tr("watching-open-on-anilist"), {
                    open = Open.None
                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                }, R.drawable.ic_external_link)
            }
        }
    }
}

private val <T> Load<T>.value: T? get() = (this as? Load.Ready<T>)?.value

/** The search, the two places, and the controls of the one showing. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Controls(
    model: DiscoverModel,
    airing: Load<Shown<AiringAsk, Airing>>,
    ranked: Load<Recommended>,
    sort: () -> Unit,
    filter: () -> Unit,
) {
    SearchField(model.query, { model.query = it }, tr("match-search-placeholder", "provider" to tr("tracker-anilist")))
    if (model.query.isNotBlank()) return
    Spacer(Modifier.height(12.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Section.entries.forEach { s -> Pill(tr(s.word), model.section == s, { model.section = s }) }
    }
    Spacer(Modifier.height(16.dp))
    when (model.section) {
        Section.Airing -> AiringControls(model, airing.value?.read, sort, filter)
        Section.Lists -> {
            val nav = LocalNav.current
            Pill(tr("stats-title"), false, { nav.open(Route.Stats()) }, icon = R.drawable.ic_chart_column)
        }
        Section.Recommended -> {
            val counts = ranked.value?.counts
            val on = ranked.value?.scope ?: Scope.All
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Scope.entries.forEach { s ->
                    val n = when (s) {
                        Scope.All -> counts?.all
                        Scope.InLibrary -> counts?.library
                        Scope.OnList -> counts?.lists
                    }
                    val word = if (n == null) tr(s.word) else tr("find-lens-with-count", "lens" to tr(s.word), "count" to n)
                    Pill(word, on == s, { model.scope(s) })
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AiringControls(model: DiscoverModel, read: Airing?, sort: () -> Unit, filter: () -> Unit) {
    val ask = model.airing
    val c = MaterialTheme.colorScheme
    // The season by name, stepped a quarter at a time by its arrows, as the desktop steps it
    if (read != null) Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            read.label,
            Modifier.weight(1f).semantics { heading() },
            style = MaterialTheme.typography.headlineSmall, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        val earlier = read.earlier
        val later = read.later
        if (earlier != null) IconTap(R.drawable.ic_chevron_left, tr("feed-earlier"), { model.season(earlier) })
        if (later != null) IconTap(R.drawable.ic_chevron_right, tr("schedule-later"), { model.season(later) })
    }
    Spacer(Modifier.height(8.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (ask.season != NOW) Pill(tr("airing-this-season"), false, { model.season(NOW) })
        val narrowed = ask.filter != Filter.All || ask.hideListed || ask.hideOwned
        Pill(counted(ask.filter.word, read?.counts?.of(ask.filter)), narrowed, filter, icon = R.drawable.ic_chevron_down)
        val rising = read?.rising ?: ask.rising ?: true
        Pill(
            tr(ask.sort.word), false, sort,
            icon = if (rising) R.drawable.ic_arrow_up_narrow_wide else R.drawable.ic_arrow_down_wide_narrow,
        )
    }
}

/** A filter's word with how many it holds, once the read says. */
private fun counted(word: String, n: Int?) = if (n == null) tr(word) else tr("find-lens-with-count", "lens" to tr(word), "count" to n)

private fun Counts.of(f: Filter) = when (f) {
    Filter.All -> all
    Filter.Lists -> lists
    Filter.Library -> library
}

/** The grid: a search's hits, or the section's shows, under [header] when the page has no side pane. */
@Composable
private fun Results(
    model: DiscoverModel,
    airing: Load<Shown<AiringAsk, Airing>>,
    ranked: Load<Recommended>,
    lists: Load<Lists>,
    found: Load<Shown<String, Found>>?,
    now: Long,
    header: (@Composable () -> Unit)?,
    open: (Tile) -> Unit,
    hold: (Tile) -> Unit,
    holdEntry: (Part, Entry) -> Unit,
) {
    val state = rememberLazyGridState()
    val searching = model.query.isNotBlank()
    // A new season, filter or sort starts at the top
    val scope = (ranked as? Load.Ready)?.value?.scope
    LaunchedEffect(model.airing, model.section, scope, searching) { state.scrollToItem(0) }
    TileGrid(Modifier.fillMaxSize(), state) {
        if (header != null) whole("head") { header() }
        when {
            searching -> searchHits(found, model::retrySearch, open, hold)
            model.section == Section.Airing -> airingShows(model, airing, now, open, hold)
            model.section == Section.Recommended -> recommendedShows(model, ranked, open, hold)
            else -> shelves(model, lists, now, { e -> open(Tile(e.anilist, e.series, e.title, e.poster)) }, holdEntry)
        }
    }
}

private fun LazyGridScope.searchHits(found: Load<Shown<String, Found>>?, retry: () -> Unit, open: (Tile) -> Unit, hold: (Tile) -> Unit) {
    when (found) {
        null, Load.Waiting -> whole("wait") { Quiet(tr("find-suggesting")) }
        is Load.Failed -> whole("failed") {
            Trouble(found, retry, Modifier.padding(top = 32.dp))
        }
        is Load.Ready -> {
            val shows = found.value.read.shows
            if (shows.isEmpty()) whole("none") { Quiet(tr("lib-empty-search", "query" to found.value.ask)) }
            items(shows, { "s${it.anilist}" }) { t -> ShowTile(t, null, { open(t) }, { hold(t) }) } // i18n: none
        }
    }
}

private fun LazyGridScope.airingShows(
    model: DiscoverModel,
    load: Load<Shown<AiringAsk, Airing>>,
    now: Long,
    open: (Tile) -> Unit,
    hold: (Tile) -> Unit,
) {
    val read = when (load) {
        Load.Waiting -> return whole("wait") { Quiet(tr("airing-reading-title")) }
        is Load.Failed -> return whole("failed") {
            Trouble(load, model::retry, Modifier.padding(top = 32.dp))
        }
        is Load.Ready -> load.value.read
    }
    // What the read answers, not what is being asked now: a new ask's read is on its way
    val asked = (load as Load.Ready).value.ask
    if (read.out.isNotEmpty()) {
        whole("out") { OutNow(read.out, now) { o -> open(Tile(o.anilist, o.series, o.title, o.poster)) } }
    }
    if (read.shows.isEmpty()) {
        whole("empty") {
            val narrowed = asked.filter != Filter.All || asked.hideListed || asked.hideOwned
            val text = when {
                read.reading && read.read == 0L -> tr("airing-reading-title")
                read.read == 0L -> tr("airing-nothing-read")
                narrowed && read.unhidden > 0 -> tr("airing-hides-empty-title")
                asked.filter == Filter.Lists -> tr("airing-lists-empty-title")
                asked.filter == Filter.Library -> tr("airing-library-empty-title")
                asked.season == NOW -> tr("airing-nothing-now")
                else -> tr("airing-nothing-for", "season" to read.label)
            }
            Empty(text, Modifier.padding(top = 32.dp)) {
                if (narrowed) QuietButton(tr("airing-show-everything"), model::showEverything)
                else if (read.read == 0L && !read.reading) QuietButton(tr("common-retry"), { model.refresh(force = true) })
            }
        }
        return
    }
    items(read.shows, { "a${it.anilist}" }) { t -> ShowTile(t, now, { open(t) }, { hold(t) }) } // i18n: none
}

private fun LazyGridScope.recommendedShows(model: DiscoverModel, load: Load<Recommended>, open: (Tile) -> Unit, hold: (Tile) -> Unit) {
    val read = when (load) {
        Load.Waiting -> return whole("wait") { Quiet(tr("recommended-ranking")) }
        is Load.Failed -> return whole("failed") {
            Trouble(load, model::retry, Modifier.padding(top = 32.dp))
        }
        is Load.Ready -> load.value
    }
    if (read.shows.isEmpty()) {
        whole("empty") {
            val text = when {
                read.ranking -> tr("recommended-ranking")
                read.state == "NoScores" -> tr("recommended-no-scores-title") // i18n: none
                read.state == "NoList" -> tr("recommended-no-list-title") // i18n: none
                read.state == "NeverFitted" -> tr("recommended-never-fitted-title") // i18n: none
                else -> tr("recommended-nothing-left-title")
            }
            Empty(text, Modifier.padding(top = 32.dp)) {
                if (!read.ranking) QuietButton(tr("recommended-rank-again"), { model.rank(force = true) })
            }
        }
        return
    }
    items(read.shows, { "r${it.anilist}" }) { t -> ShowTile(t, null, { open(t) }, { hold(t) }) } // i18n: none
}

private fun LazyGridScope.shelves(
    model: DiscoverModel,
    load: Load<Lists>,
    now: Long,
    open: (Entry) -> Unit,
    hold: (Part, Entry) -> Unit,
) {
    val read = when (load) {
        Load.Waiting -> return whole("wait") { Quiet(tr("watching-refreshing")) }
        is Load.Failed -> return whole("failed") {
            Trouble(load, model::retry, Modifier.padding(top = 32.dp))
        }
        is Load.Ready -> load.value
    }
    if (!read.connected) return whole("connect") {
        val nav = LocalNav.current
        Empty(tr("watching-connect-title"), Modifier.padding(top = 32.dp)) {
            QuietButton(tr("watching-connect-anilist"), { nav.open(Route.Settings("trackers")) }) // i18n: none
        }
    }
    if (read.failed) whole("watching-failed") { // i18n: none
        Empty(tr("watching-load-failed-title"), Modifier.padding(top = 32.dp)) { QuietButton(tr("common-retry"), { model.watch(force = true) }) }
    } else if (read.shelves.isEmpty() && !read.planningFailed) return whole("empty") {
        val reading = read.reading && read.read == 0L
        Empty(tr(if (reading) "watching-refreshing" else "watching-empty-title"), Modifier.padding(top = 32.dp)) {
            if (!read.reading) QuietButton(tr("action-refresh"), { model.watch(force = true) })
        }
    }
    read.shelves.forEach { shelf ->
        whole("h-${shelf.part}") { SectionHead(tr(shelf.part.word), Modifier.padding(top = 8.dp)) } // i18n: none
        items(shelf.shows, { "${shelf.part}${it.anilist}" }) { e -> // i18n: none
            EntryTile(shelf.part, e, now, { open(e) }, { hold(shelf.part, e) })
        }
    }
    if (read.planningFailed) whole("planning-failed") { // i18n: none
        Empty(tr("watching-planning-failed-title")) { QuietButton(tr("common-retry"), model::retry) }
    }
}

/** One show on a list: its poster, its name, and what is next for it. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun EntryTile(part: Part, e: Entry, now: Long, onOpen: () -> Unit, onHold: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.clip(MaterialTheme.shapes.medium).combinedClickable(onClick = onOpen, onLongClick = onHold)) {
        Poster(e.poster)
        Spacer(Modifier.height(6.dp))
        Text(
            e.title, Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.titleMedium.copy(fontSize = MaterialTheme.typography.bodySmall.fontSize * 1.1f, lineHeight = MaterialTheme.typography.bodySmall.lineHeight),
            color = c.onSurface, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis,
        )
        val next = e.next
        val (line, held) = when (part) {
            Part.Airing if next != null ->
                tr("common-join-comma", "a" to tr("common-episode-n", "n" to next.episode), "b" to span((next.at - now).coerceAtLeast(0))) to false
            Part.Planning -> when {
                e.series > 0 -> tr("watching-on-disk") to true
                e.total != null -> tr("count-episodes", "count" to e.total) to false
                else -> tr("watching-on-anilist") to false
            }
            Part.Done -> (e.total ?: e.progress).let { tr("count-episodes", "count" to it) } to false
            else -> tr("common-episode-n", "n" to e.progress + 1) to false
        }
        Text(line, style = MaterialTheme.typography.bodySmall, color = if (held) c.primary else c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun Quiet(text: String) {
    Text(text, Modifier.fillMaxWidth().padding(vertical = 24.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** One show: its poster, its name, and what is next for it or how well it fits. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ShowTile(t: Tile, now: Long?, onOpen: () -> Unit, onHold: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.clip(MaterialTheme.shapes.medium).combinedClickable(onClick = onOpen, onLongClick = onHold)) {
        Poster(t.poster) {
            val mark = t.forecast?.let { tr("recommended-card-forecast", "percent" to it) }
            if (mark != null) {
                Text(
                    mark, Modifier.align(Alignment.TopEnd).padding(6.dp).clip(CircleShape).background(c.primary)
                        .padding(horizontal = 7.dp, vertical = 1.dp),
                    style = MaterialTheme.typography.labelMedium, color = c.onPrimary,
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(
            t.title, Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.titleMedium.copy(fontSize = MaterialTheme.typography.bodySmall.fontSize * 1.1f, lineHeight = MaterialTheme.typography.bodySmall.lineHeight),
            color = c.onSurface, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis,
        )
        val next = t.next
        val (line, held) = when {
            now != null && next != null && next.at > now ->
                tr("common-join-comma", "a" to tr("common-episode-n", "n" to next.episode), "b" to span(next.at - now)) to false
            t.series > 0 -> tr("airing-in-library") to true
            t.year != null -> t.year.toString() to false
            else -> null to false
        }
        if (line != null) Text(line, style = MaterialTheme.typography.bodySmall, color = if (held) c.primary else c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** What came out in the last day, newest first, along the top. */
@Composable
private fun OutNow(out: List<Out>, now: Long, open: (Out) -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
        Text(tr("airing-out-now"), Modifier.padding(bottom = 8.dp).semantics { heading() }, style = MaterialTheme.typography.titleMedium, color = c.onSurface)
        LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(out, { "${it.anilist}:${it.episode}" }) { o -> // i18n: none
                Column(Modifier.width(112.dp).clip(MaterialTheme.shapes.medium).combinedClickable(onClick = { open(o) })) {
                    Poster(o.poster)
                    Spacer(Modifier.height(4.dp))
                    Text(o.title, style = MaterialTheme.typography.bodySmall.copy(color = c.onSurface), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(
                        tr("airing-episode-out", "episode" to tr("common-episode-n", "n" to o.episode), "ago" to ago(now - o.at)),
                        style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 2, minLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

private fun ago(seconds: Long): String = when {
    seconds >= 86_400 -> tr("airing-ago-days", "days" to seconds / 86_400)
    seconds >= 3_600 -> tr("airing-ago-hours", "hours" to seconds / 3_600)
    else -> tr("airing-ago-minutes", "minutes" to (seconds / 60).coerceAtLeast(1))
}
