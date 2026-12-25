package com.marcusrosado.anibeam.home

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.library.Face
import com.marcusrosado.anibeam.library.Said
import com.marcusrosado.anibeam.library.Tile
import com.marcusrosado.anibeam.library.clock
import com.marcusrosado.anibeam.schedule.span
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.ShowMenu
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.cast.CastButton
import com.marcusrosado.anibeam.ui.parts.Progress
import com.marcusrosado.anibeam.ui.parts.Busy
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.onboarding.Step
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import java.time.Instant
import java.time.ZoneId
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The Recommended row's three scopes, the core's names and their words. */
private val SCOPES = listOf(
    "All" to "home-recommended-all", "InLibrary" to "home-recommended-in-library", "OnList" to "home-recommended-on-list",
)

private val TILE = 116.dp
private const val MARGIN = 16

/**
 * Everything there is to watch, wherever it lives: what you are watching first, with Play
 * the first thing to reach, then what aired, what airs this week, what was added, what is
 * recommended, what was never started, and what is on hold. Unfolded, the shelf sits beside
 * what you are watching; half folded flat, what you are watching and its Play take the lower
 * half and the rows the upper.
 */
@Composable
fun HomePage() {
    val model = LocalHome.current
    val load by model.page.collectAsStateWithLifecycle()
    val home = load.ready
    val nav = LocalNav.current
    val now by clock()
    var scoping by rememberSaveable { mutableStateOf(false) }
    var held by remember { mutableStateOf<Pair<Long, String>?>(null) }
    val hold: (Long, String) -> Unit = { id, title -> held = id to title }
    val snacks = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    PageFrame(tr("home-title"), snacks = snacks, actions = { CastButton() }) {
        // The posture and the insets of the room under the bar
        val posture = LocalPosture.current
        val insets = LocalPageInsets.current
        val pull = rememberPullToRefreshState()
        PullToRefreshBox(
            model.refreshing, model::refresh, Modifier.fillMaxSize(), pull,
            indicator = { PullToRefreshDefaults.LoadingIndicator(pull, model.refreshing, Modifier.align(Alignment.TopCenter)) },
        ) {
            if (!posture.wide && posture.seam == null) {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.withBottom(24.dp)) {
                    top(home, load, model, nav)
                    if (home != null) {
                        if (home.go.isNotEmpty()) item("hero", contentType = "hero") {
                            // Held sideways the picture goes beside the words, so Play stays on screen
                            Hero(home, nav, Modifier.padding(horizontal = MARGIN.dp), flat = posture.size.height < 560.dp)
                        }
                        rows(home, now, nav, model, hold) { scoping = true }
                    }
                }
            } else {
                Panes(home, now, nav, model, load, hold) { scoping = true }
            }
        }
    }
    held?.let { (id, title) ->
        ShowMenu(id, title, { held = null }, scope, onSaid = { said -> scope.launch { snacks.showSnackbar(said) } })
    }
    if (scoping) {
        Sheet({ scoping = false }, tr("home-recommended-scope")) {
            SCOPES.forEach { (name, word) ->
                SheetRow(tr(word), { model.pickScope(name); scoping = false }, on = (model.scope ?: home?.scope) == name)
            }
        }
    }
}

/**
 * Unfolded: what you are watching in one pane and the rows in the other, beside it, or held
 * half folded flat, the rows above the seam and what you are watching below it. One tree:
 * a fold moves the panes and never builds them again.
 */
@Composable
private fun Panes(home: Home?, now: Long, nav: Nav, model: HomeModel, load: Load<Home>, hold: (Long, String) -> Unit, onScope: () -> Unit) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val seam = posture.seam
    val tent = seam != null && !seam.upright
    val page = posture.page
    val height = posture.tall
    // Side by side the lead takes the seam's left or about two fifths; bent, the lower half
    val move = MaterialTheme.motionScheme.slowSpatialSpec<Dp>()
    val leadW by animateDpAsState(if (tent) page else seam?.from ?: (page * 0.42f).coerceIn(320.dp, 460.dp), move)
    val leadY by animateDpAsState(if (tent) seam!!.to else 0.dp, move)
    val restX by animateDpAsState(if (tent) 0.dp else seam?.to ?: leadW, move)
    val restH by animateDpAsState(if (tent) seam!!.from else height, move)
    val hero = home != null && home.go.isNotEmpty()
    Box(Modifier.fillMaxSize()) {
        LazyColumn(
            Modifier.offset(x = restX).width(page - restX).height(restH),
            contentPadding = if (tent) PaddingValues(top = insets.calculateTopPadding(), bottom = 16.dp)
            else insets.withBottom(24.dp).withStart(0.dp),
        ) {
            // With nothing to continue, what the page says goes in the lead pane
            if (hero) top(home, load, model, nav)
            if (home != null) rows(home, now, nav, model, hold, first = 0.dp, onScope)
        }
        LazyColumn(
            Modifier.offset(y = leadY).width(leadW).height(if (tent) height - leadY else height),
            contentPadding = PaddingValues(
                start = insets.calculateStartPadding(LayoutDirection.Ltr) + MARGIN.dp, end = MARGIN.dp,
                top = if (tent) 12.dp else 4.dp,
                bottom = insets.calculateBottomPadding() + 12.dp,
            ),
            userScrollEnabled = !hero,
        ) {
            if (hero) item("hero", contentType = "hero") { Hero(home!!, nav, Modifier.fillMaxWidth(), flat = tent) }
            else top(home, load, model, nav, inset = 0)
        }
    }
}

private fun PaddingValues.withBottom(extra: Dp) = PaddingValues(
    start = calculateStartPadding(LayoutDirection.Ltr), top = calculateTopPadding(),
    end = calculateEndPadding(LayoutDirection.Ltr), bottom = calculateBottomPadding() + extra,
)

private fun PaddingValues.withStart(start: Dp) = PaddingValues(
    start = start, top = calculateTopPadding(), end = calculateEndPadding(LayoutDirection.Ltr), bottom = calculateBottomPadding(),
)

/** A computer that is away, connecting one when there is none, and what an empty or failed Home says. */
private fun LazyListScope.top(home: Home?, load: Load<Home>, model: HomeModel, nav: Nav, inset: Int = MARGIN) {
    if (load == Load.Waiting) item("busy", contentType = "busy") { Busy() }
    val away = home?.computers?.away.orEmpty()
    if (away.isNotEmpty()) {
        item("away", contentType = "line") {
            Text(
                if (away.size == 1) tr("home-computer-away", "device" to away[0]) else tr("home-computers-away", "count" to away.size),
                Modifier.padding(horizontal = inset.dp, vertical = 4.dp),
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    if (home != null && !home.computers.any) item("connect", contentType = "connect") { Connect(nav, Modifier.padding(horizontal = inset.dp)) }
    when {
        load is Load.Failed && home == null -> item("failed") {
            Empty(tr("home-failed-title")) { QuietButton(tr("action-try-again"), model::refresh) }
        }
        home != null && home.empty && home.computers.any -> item("empty") { Empty(tr("library-empty-none")) }
    }
}

/** No computer yet: the one thing to do. */
@Composable
private fun Connect(nav: Nav, modifier: Modifier) {
    Card(modifier.widthIn(max = 560.dp).fillMaxWidth().padding(vertical = 8.dp), MaterialTheme.shapes.extraLarge) {
        Column(Modifier.padding(20.dp), Arrangement.spacedBy(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Glyph(R.drawable.ic_monitor, tint = MaterialTheme.colorScheme.primary)
                Text(tr("more-computer"), style = MaterialTheme.typography.headlineSmall)
            }
            MainButton(tr("action-connect"), { Intro.open(nav, Step.Computer) }, Modifier.fillMaxWidth())
        }
    }
}

/** Every row under what you are watching. */
private fun LazyListScope.rows(home: Home, now: Long, nav: Nav, model: HomeModel, hold: (Long, String) -> Unit, first: Dp = 20.dp, onScope: () -> Unit) {
    if (home.go.size > 1) {
        head("continue", tr("home-continue"), top = first)
        item("continue", contentType = "continue") {
            LazyRow(contentPadding = PaddingValues(horizontal = MARGIN.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                items(home.go, { it.id }, contentType = { "go" }) { g -> GoCard(home, g, nav) }
            }
        }
    }
    if (home.aired.isNotEmpty()) {
        head("aired", tr("home-recently-aired"))
        shelf("aired", home.aired.mapNotNull { d -> home.card(d.id)?.let { Triple(it.id, Face.of(it), aired(d, now)) } }, now, nav, hold)
    }
    // The next episode to air stands on its own, its countdown live; the rest of the week follows it.
    // A guessed time is no countdown, so only a drop the provider dated takes the card
    val next = home.soon.firstOrNull { it.at > now && it.state == "future" && !it.guess }?.takeIf { home.card(it.id) != null }
    if (next != null) item("next", contentType = "next") { NextUp(home, next, nav, hold, Modifier.padding(start = MARGIN.dp, end = MARGIN.dp, top = 20.dp)) }
    val later = home.soon.filter { it !== next }
    if (later.isNotEmpty()) {
        // Overdue drops lead the row, and they are not after the next one
        val after = next != null && later.none { it.state == "overdue" }
        head("soon", tr(if (after) "home-after-that" else "home-coming-up-title"))
        shelf("soon", later.mapNotNull { d -> home.card(d.id)?.let { Triple(it.id, Face.of(it), soon(d, now)) } }, now, nav, hold)
    }
    if (home.added.isNotEmpty()) {
        head("added", tr("home-added"))
        shelf("added", home.added.mapNotNull { id -> home.card(id)?.let { Triple(id, Face.of(it), null) } }, now, nav, hold)
    }
    val scope = model.scope ?: home.scope
    if (home.recommended.isNotEmpty() || (home.recs && scope != "All")) {
        head("recommended", tr("home-recommended")) {
            Pill(tr(SCOPES.first { it.first == scope }.second), false, onScope, icon = R.drawable.ic_chevron_down)
        }
        // The scope has nothing left: say so, with the way back to All
        if (home.recommended.isEmpty()) item("recommended none", contentType = "none") { // i18n: none
            Row(Modifier.padding(horizontal = MARGIN.dp, vertical = 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(tr("recommended-nothing-left-title"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                QuietButton(tr("home-recommended-all"), { model.pickScope("All") })
            }
        } else item("recommended", contentType = "shelf") {
            LazyRow(contentPadding = PaddingValues(horizontal = MARGIN.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                items(home.recommended, { it.anilist }, contentType = { "tile" }) { r ->
                    Tile(
                        Face(r.anilist, r.title, r.poster), now,
                        { nav.open(r.owned?.let { Route.Show(it) } ?: Route.Listing(r.anilist)) },
                        Modifier.width(TILE),
                    )
                }
            }
        }
    }
    if (home.fresh.isNotEmpty()) {
        head("fresh", tr("home-fresh"))
        shelf("fresh", home.fresh.mapNotNull { id -> home.card(id)?.let { Triple(id, Face.of(it), null) } }, now, nav, hold)
    }
    if (home.hold.isNotEmpty()) {
        head("hold", tr("home-on-hold"))
        shelf("hold", home.hold.mapNotNull { id -> home.card(id)?.let { Triple(id, Face.of(it), null) } }, now, nav, hold)
    }
    feed(home, now, nav, model, hold)
}

/** The feed's two sorts, the core's names and their words. */
private val SORTS = listOf("Recent" to "feed-recently-released", "Upcoming" to "feed-coming-soon") // i18n: none

/** The desktop's Feed: the sort, kept where the desktop reads it, and its two parts. */
private fun LazyListScope.feed(home: Home, now: Long, nav: Nav, model: HomeModel, hold: (Long, String) -> Unit) {
    val feed = home.feed ?: return
    head("feed", tr("phone-feed-title"))
    item("feed sorts", contentType = "sorts") { // i18n: none
        Row(Modifier.padding(horizontal = MARGIN.dp, vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val on = model.feed ?: feed.sort
            SORTS.forEach { (name, word) -> Pill(tr(word), on == name, { model.pickFeed(name) }) }
        }
    }
    feed.shelves.forEach { s ->
        head("feed ${s.part}", tr(s.part)) // i18n: none
        shelf("feed ${s.part} row", s.items.mapNotNull { i -> home.card(i.id)?.let { Triple(i.id, Face.of(it), fed(i, now)) } }, now, nav, hold) // i18n: none
    }
}

/** A feed card's line: what aired or landed and when, or what airs next and how soon. */
private fun fed(i: Home.FeedItem, now: Long): String? {
    val code = i.episode?.let { Said.episode(it.toDouble(), i.season) }
    return when (i.kind) {
        "aired" -> tr("phone-feed-aired", "ago" to Said.ago(now - i.at)).let { a -> code?.let { tr("common-join-comma", "a" to it, "b" to a) } ?: a } // i18n: none
        "downloaded" -> tr("phone-feed-downloaded", "ago" to Said.ago(now - i.at)) // i18n: none
        "scheduled" -> if (i.at > now && code != null) tr("common-join-comma", "a" to code, "b" to span(i.at - now)) else code // i18n: none
        else -> null
    }
}

/**
 * The next episode to air, set like the head of a show page: the poster, the title, the
 * episode, and the countdown in the poster's own ink, ticking.
 */
@Composable
private fun NextUp(home: Home, d: Home.Drop, nav: Nav, hold: (Long, String) -> Unit, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    val card = home.card(d.id) ?: return
    val tone by posterTone(card.poster)
    val ink = tone?.let { lerp(it, c.onSurface, 0.45f) } ?: c.primary
    val tick by produceState(System.currentTimeMillis() / 1000) {
        while (true) {
            delay(1_000)
            value = System.currentTimeMillis() / 1000
        }
    }
    Row(
        modifier.fillMaxWidth().clip(MaterialTheme.shapes.extraLarge).background(c.surfaceContainer).combinedClickable(onLongClick = { hold(d.id, card.title) }, onClick = { nav.open(Route.Show(d.id)) }).padding(12.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Poster(card.poster, Modifier.width(96.dp))
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) {
            Text(tr("home-next-to-air"), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
            Text(card.title, style = MaterialTheme.typography.headlineSmall, color = c.onSurface, maxLines = 3, overflow = TextOverflow.Ellipsis)
            Text(episodes(d), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            Text(span(d.at - tick), style = MaterialTheme.typography.headlineSmall, color = ink)
        }
    }
}

private fun LazyListScope.head(key: String, title: String, top: Dp = 20.dp, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) =
    item("h $key", contentType = "head") { // i18n: none
        SectionHead(title, Modifier.padding(start = MARGIN.dp, end = MARGIN.dp, top = top, bottom = 4.dp), actions)
    }

private fun LazyListScope.shelf(key: String, tiles: List<Triple<Long, Face, String?>>, now: Long, nav: Nav, hold: (Long, String) -> Unit) =
    item(key, contentType = "shelf") {
        LazyRow(contentPadding = PaddingValues(horizontal = MARGIN.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            // A series can air twice in a week, so a card is its place in the row as well
            items(tiles.size, { "${tiles[it].first} $it" }, contentType = { "tile" }) { at -> // i18n: none
                val (id, face, meta) = tiles[at]
                Tile(face, now, { nav.open(Route.Show(id)) }, Modifier.width(TILE), onHold = { hold(id, face.title) }, meta = meta)
            }
        }
    }

/** "EP 5", "EP 7-9", "S2 EP 5". */
private fun episodes(d: Home.Drop): String =
    Said.episode(d.episode.toDouble(), d.season) + (d.through?.let { "-$it" } ?: "") // i18n: none

private fun aired(d: Home.Drop, now: Long): String {
    val n = d.toWatch ?: 0
    return when {
        // Out but not here yet: on its way, or still to get
        d.state == "downloading" -> tr("common-join-comma", "a" to episodes(d), "b" to tr("home-tile-downloading"))
        d.state == "late" -> tr("common-join-comma", "a" to episodes(d), "b" to tr("home-out-not-downloaded"))
        n > 0 -> tr("home-recently-aired-meta", "episode" to episodes(d), "count" to n)
        else -> tr("common-join-comma", "a" to episodes(d), "b" to Said.ago(now - d.at))
    }
}

private fun soon(d: Home.Drop, now: Long): String {
    val zone = ZoneId.systemDefault()
    val today = Instant.ofEpochSecond(now).atZone(zone).toLocalDate()
    val day = Instant.ofEpochSecond(d.at).atZone(zone).toLocalDate()
    val time = when {
        d.state == "overdue" -> tr("home-tile-not-out")
        day == today -> Said.at(d.at, "home-time-format", zone)
        else -> Said.at(d.at, "home-day-time-format", zone)
    }
    val said = if (d.guess && d.state != "overdue") tr("common-join-comma", "a" to time, "b" to tr("home-tile-estimated")) else time
    return tr("common-join-comma", "a" to episodes(d), "b" to said)
}

/** The episode a Continue entry plays, in words: "EP 5, The Long Night". */
internal fun said(g: Home.Go): String {
    val code = Said.episode(g.number, g.season)
    return g.title?.let { tr("home-card-episode-titled", "episode" to code, "title" to it) } ?: code
}

/**
 * What you are watching, one show at a time, a swipe for the next: its picture, the episode,
 * how far in, and Play. [flat] lays it out on its side, for the lower half of a bent phone.
 */
@Composable
private fun Hero(home: Home, nav: Nav, modifier: Modifier, flat: Boolean = false) {
    val pager = rememberPagerState { home.go.size }
    Column(modifier, Arrangement.spacedBy(10.dp)) {
        HorizontalPager(pager, pageSpacing = 12.dp, key = { home.go[it].id }) { at ->
            val g = home.go[at]
            HeroPage(home, g, nav, flat)
        }
        if (home.go.size > 1) Dots(home.go.size, pager.currentPage, Modifier.align(Alignment.CenterHorizontally))
    }
}

@Composable
private fun HeroPage(home: Home, g: Home.Go, nav: Nav, flat: Boolean) {
    val c = MaterialTheme.colorScheme
    val card = home.card(g.id)
    val title = card?.title.orEmpty()
    val picture = g.art ?: g.still ?: card?.poster
    val play = { nav.open(Route.Player(g.file)) }
    val words: @Composable (Modifier) -> Unit = { m ->
        Column(m, Arrangement.spacedBy(8.dp)) {
            Name(g.logo, title, steady = home.go.any { it.logo != null })
            Text(said(g), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            // Two lines kept on every page once one has a synopsis, so a swipe moves nothing below
            if (home.go.any { it.synopsis != null }) {
                Text(g.synopsis.orEmpty(), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, minLines = 2, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            if (g.at != null) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Progress(g.at, Modifier.weight(1f))
                    g.left?.let { Text(tr("home-hero-min-left", "count" to it), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant) }
                }
            }
            g.from?.let { Text(tr("lib-place-on-host", "device" to it), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant) }
            MainButton(
                tr(if (g.at != null) "dl-resume" else "common-play"), play, Modifier.fillMaxWidth(), icon = R.drawable.ic_play,
            )
        }
    }
    Card(Modifier.fillMaxWidth(), MaterialTheme.shapes.extraLarge) {
        if (flat) {
            Row(Modifier.padding(12.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                Art(picture, Modifier.weight(1f).aspectRatio(16f / 9f).clip(MaterialTheme.shapes.large)) { nav.open(Route.Show(g.id)) }
                words(Modifier.weight(1f))
            }
        } else {
            Art(picture, Modifier.fillMaxWidth().aspectRatio(16f / 9f)) { nav.open(Route.Show(g.id)) }
            words(Modifier.padding(16.dp))
        }
    }
}

/**
 * The show's logo where it has one and it loads, else its title. [steady] keeps the room a
 * logo takes on every page, so a swipe between shows does not move what is below.
 */
@Composable
private fun Name(logo: String?, title: String, steady: Boolean) {
    var failed by remember(logo) { mutableStateOf(false) }
    var loaded by remember(logo) { mutableStateOf(false) }
    val room = if (steady) Modifier.height(64.dp) else Modifier
    Box(room.fillMaxWidth(), contentAlignment = Alignment.CenterStart) {
        // The title stands in while the logo loads, and stays if it never does
        if (logo == null || failed || !loaded) {
            Text(title, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        if (logo != null && !failed) {
            AsyncImage(
                logo, title,
                Modifier.height(64.dp).widthIn(max = 240.dp).alpha(if (loaded) 1f else 0f),
                alignment = Alignment.CenterStart,
                contentScale = ContentScale.Fit,
                onSuccess = { loaded = true },
                onError = { failed = true },
            )
        }
    }
}

@Composable
private fun Art(path: String?, modifier: Modifier, onTap: () -> Unit) {
    Box(modifier.background(MaterialTheme.colorScheme.surfaceContainerHighest).combinedClickable(onClick = onTap)) {
        if (path != null) AsyncImage(path, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    }
}

@Composable
private fun Dots(n: Int, at: Int, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    Row(modifier, Arrangement.spacedBy(6.dp)) {
        // At most twelve, a window that follows the page past them
        val from = (at - 6).coerceIn(0, maxOf(0, n - 12))
        (from until minOf(n, from + 12)).forEach { i ->
            val wide by animateDpAsState(if (i == at) 18.dp else 6.dp, MaterialTheme.motionScheme.fastSpatialSpec(), label = "dot") // i18n: none
            Box(Modifier.size(wide, 6.dp).clip(CircleShape).background(if (i == at) c.primary else c.outlineVariant))
        }
    }
}

/** A Continue entry: the episode's picture and how far in, its show and its number. A tap plays it; a hold opens the show. */
@Composable
private fun GoCard(home: Home, g: Home.Go, nav: Nav) {
    val c = MaterialTheme.colorScheme
    val card = home.card(g.id)
    Column(
        Modifier.width(232.dp).clip(MaterialTheme.shapes.large)
            .combinedClickable(onClick = { nav.open(Route.Player(g.file)) }, onLongClick = { nav.open(Route.Show(g.id)) }),
        Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(MaterialTheme.shapes.large).background(c.surfaceContainerHighest)) {
            val picture = g.still ?: g.art ?: card?.poster
            if (picture != null) AsyncImage(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            if (g.at != null) Progress(g.at, Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(8.dp))
        }
        Text(card?.title.orEmpty(), Modifier.padding(horizontal = 4.dp), style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(said(g), Modifier.padding(start = 4.dp, end = 4.dp, bottom = 6.dp), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
