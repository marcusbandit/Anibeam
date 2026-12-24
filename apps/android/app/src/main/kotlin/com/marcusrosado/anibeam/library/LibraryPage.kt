package com.marcusrosado.anibeam.library

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.foundation.border
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.TabHead
import com.marcusrosado.anibeam.ui.parts.TileGrid
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.delay
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import android.os.StatFs
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.downloads.Storage
import com.marcusrosado.anibeam.downloads.bytes
import com.marcusrosado.anibeam.ui.parts.ShowMenu
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject

/** Which sheet is open over the page. */
private enum class Open { None, View, Genres, Rate, Lists }

/**
 * Every series there is to watch, on this phone and on the computers it knows, with the
 * desktop's tabs, sorts, directions and arrangements. Held half folded like a laptop, the
 * grid takes the upper half and every control the lower.
 */
@Composable
fun LibraryPage() {
    val core = LocalCore.current
    val nav = LocalNav.current
    val model = viewModel { LibraryModel(core) }
    val load by model.page.collectAsStateWithLifecycle()
    val library = load.ready
    var open by rememberSaveable { mutableStateOf(Open.None) }
    var stack by remember { mutableStateOf<String?>(null) }
    var held by remember { mutableStateOf<Pair<Long, String>?>(null) }
    val scope = rememberCoroutineScope()
    val now by clock()
    val posture = LocalPosture.current
    val tent = posture.seam?.upright == false
    val book = posture.seam?.takeIf { it.upright }
    val snacks = remember { SnackbarHostState() }
    val grid = rememberLazyGridState()

    LaunchedEffect(model) {
        model.toasts.collect { t ->
            val undo = t.undo
            val r = snacks.showSnackbar(t.text, undo?.let { tr("library-undo") }, duration = SnackbarDuration.Short)
            if (r == SnackbarResult.ActionPerformed) undo?.invoke()
        }
    }
    BackHandler(model.picking) { model.unpick() }
    // A new cut starts at its top, once its read is drawn: the grid would keep its place by
    // the first card's key, wherever that card went
    val cut = library?.let { listOf(it.tab, it.sort, it.direction, it.arrange, it.group, it.watched, it.genre) }
    var shown by remember { mutableStateOf<List<Any>?>(null) }
    LaunchedEffect(cut) {
        // See all scrolls to its own section, so a cut it made does not go to the top
        if (cut != null && shown != null && cut != shown && nav.reveal == null) grid.scrollToItem(0)
        if (cut != null) shown = cut
    }

    val controls: @Composable (Boolean) -> Unit = { roomy ->
        Controls(model, library, roomy, onView = { open = Open.View }, onGenres = { open = Open.Genres })
    }
    val cells = remember(library) { library?.let(::cellsOf).orEmpty() }
    // Home's See all opens on one watch state: arranged by it first, then at its section
    val reveal = nav.reveal
    var arranged by remember { mutableStateOf(false) }
    LaunchedEffect(reveal, library) {
        val box = reveal ?: return@LaunchedEffect
        val lib = library ?: return@LaunchedEffect
        // A tab, search or genre left from before could hide the section, so all are reset
        val plain = lib.arrange == Arrange.WatchState && lib.tab == LibraryTab.All &&
            model.ask.query.isEmpty() && model.ask.genre.isEmpty()
        if (!plain && !arranged) {
            arranged = true
            return@LaunchedEffect model.byWatchState()
        }
        arranged = false
        val at = cells.indexOfFirst { it is Cell.Head && lib.sections[it.section].key == box }
        // The cut's own scroll to the top runs first; this one lands after it
        shown = listOf(lib.tab, lib.sort, lib.direction, lib.arrange, lib.group, lib.watched, lib.genre)
        nav.reveal = null
        // The controls lead the grid unless they sit under the seam
        if (at >= 0) grid.scrollToItem(at + if (tent) 0 else 1)
    }
    val stops = remember(library, cells, tent) { library?.let { stopsOf(it, cells, first = if (tent) 0 else 1) }.orEmpty() }

    Box(Modifier.fillMaxSize()) {
        val insets = LocalPageInsets.current
        val seam = posture.seam?.takeIf { tent }
        // Half folded flat: the grid above the seam, the controls below it. As a book: the grid
        // the left page and the glance the right, the grid sliding between the two
        val gridWidth by animateDpAsState(book?.from ?: posture.page, tween(320), label = "grid") // i18n: none
        val gridModifier = when {
            seam != null -> Modifier.height(seam.from)
            // Out of a book too, until the grid has slid back to the page's width
            book != null || gridWidth < posture.page -> Modifier.fillMaxHeight().width(gridWidth)
            else -> Modifier.fillMaxSize()
        }
        val gridInsets = when {
            seam != null -> PaddingValues(
                start = insets.calculateStartPadding(LayoutDirection.Ltr), top = insets.calculateTopPadding(),
                end = insets.calculateEndPadding(LayoutDirection.Ltr),
            )
            book != null -> PaddingValues(
                start = insets.calculateStartPadding(LayoutDirection.Ltr), top = insets.calculateTopPadding(),
                bottom = insets.calculateBottomPadding(),
            )
            else -> insets
        }
        Box(gridModifier) {
            // As a book the grid lays out on its own page, with no seam through it
            val gridPosture = remember(posture, book) { if (book != null) posture.copy(seam = null, page = book.from) else posture }
            CompositionLocalProvider(LocalPageInsets provides gridInsets, LocalPosture provides gridPosture) {
                TileGrid(Modifier.fillMaxSize(), grid) {
                    if (seam == null) item("controls", { GridItemSpan(maxLineSpan) }, "controls") { controls(false) }
                    items(
                        cells.size,
                        key = { cells[it].key },
                        span = { if (cells[it] is Cell.Head) GridItemSpan(maxLineSpan) else GridItemSpan(1) },
                        contentType = { cells[it].type },
                    ) { at ->
                        val lib = library ?: return@items
                        when (val cell = cells[at]) {
                            is Cell.Head -> Head(lib.sections[cell.section], lib.arrange, now)
                            is Cell.Card -> {
                                val face = remember(lib, cell.index) { lib.cards.face(cell.index) }
                                Tile(
                                    face, now,
                                    onOpen = { if (model.picking) model.toggle(listOf(face.id)) else nav.open(Route.Show(face.id)) },
                                    onHold = { if (model.picking) model.toggle(listOf(face.id)) else held = face.id to face.title },
                                    pick = pickOf(model, listOf(face.id)),
                                )
                            }
                            is Cell.Stack -> {
                                val s = lib.stacks[cell.stack]
                                val ids = s.members.map { lib.cards.id[it] }
                                StackTile(
                                    lib.cards.face(s.members.first()), s.title, s.members.size, now,
                                    onOpen = { if (model.picking) model.toggle(ids) else stack = s.id },
                                    onHold = { model.toggle(ids) },
                                    pick = pickOf(model, ids),
                                )
                            }
                        }
                    }
                    when (val state = load) {
                        is Load.Failed -> item("failed", { GridItemSpan(maxLineSpan) }) {
                            Empty(state.message) { QuietButton(tr("action-try-again"), model::retry) }
                        }
                        is Load.Ready -> if (state.value.empty) item("empty", { GridItemSpan(maxLineSpan) }) { Nothing(model, state.value) }
                        Load.Waiting -> Unit
                    }
                }
            }
            FastScroll(grid, stops, Modifier.align(Alignment.CenterEnd).padding(gridInsets).padding(top = 8.dp))
        }
        if (book != null) {
            Glance(
                library,
                Modifier.offset(x = book.to).width(posture.page - book.to).fillMaxHeight()
                    .padding(top = insets.calculateTopPadding(), bottom = insets.calculateBottomPadding())
                    .padding(end = insets.calculateEndPadding(LayoutDirection.Ltr)),
            )
        }
        if (seam != null) {
            Column(
                Modifier.fillMaxWidth().offset(y = seam.to).height(posture.size.height - seam.to)
                    .padding(start = insets.calculateStartPadding(LayoutDirection.Ltr) + 16.dp, end = 16.dp)
                    .padding(bottom = insets.calculateBottomPadding())
                    .verticalScroll(rememberScrollState()),
            ) { controls(true) }
        }
        if (model.picking && library != null) PickBar(model, library, Modifier.align(Alignment.BottomCenter), onRate = { open = Open.Rate }, onList = { open = Open.Lists })
        SnackbarHost(snacks, Modifier.align(Alignment.BottomCenter).padding(bottom = if (model.picking) 132.dp else 16.dp)) {
            Snackbar(it, containerColor = Look.colors.raised, contentColor = Look.colors.text, actionColor = Look.colors.accentInk)
        }
    }

    val lib = library
    when (open) {
        Open.None -> Unit
        Open.View -> Sheet({ open = Open.None }) { Column(Modifier.clearOfSeam()) { ViewChoices(model, lib) } }
        Open.Genres -> Sheet({ open = Open.None }, tr("library-group-genre")) {
            Column(Modifier.clearOfSeam()) {
                SheetRow(tr("library-all-genres"), { model.genre(""); open = Open.None }, on = model.ask.genre.isEmpty())
                lib?.genres?.forEach { g -> SheetRow(g, { model.genre(g); open = Open.None }, on = model.ask.genre == g) }
            }
        }
        Open.Rate -> Sheet({ open = Open.None }, tr("library-rate")) {
            Column(Modifier.clearOfSeam()) { RateChoices(model) { open = Open.None } }
        }
        Open.Lists -> Sheet({ open = Open.None }, tr("library-move-to-list")) {
            Column(Modifier.clearOfSeam()) {
                LISTS.forEach { (status, word) ->
                    SheetRow(tr(word), {
                        model.list(status, tr("library-moving", "count" to model.picked.size, "list" to tr(word)))
                        open = Open.None
                    })
                }
            }
        }
    }
    held?.let { (id, title) ->
        ShowMenu(id, title, { held = null }, scope, onSaid = { said -> scope.launch { snacks.showSnackbar(said) } }) { close ->
            SheetRow(tr("lib-select"), { close(); model.toggle(listOf(id)) }, icon = R.drawable.ic_check)
        }
    }
    // Found again in every read by its id, as its members' places change with each one
    val s = stack?.let { id -> lib?.stacks?.firstOrNull { it.id == id } }
    if (stack != null && lib != null && s == null) LaunchedEffect(Unit) { stack = null }
    if (s != null && lib != null) {
        Sheet({ stack = null }, s.title) {
            FlowRow(
                Modifier.clearOfSeam().padding(horizontal = 16.dp),
                Arrangement.spacedBy(Space.grout),
                Arrangement.spacedBy(Space.grout),
            ) {
                s.members.forEach { i ->
                    val face = lib.cards.face(i)
                    Tile(face, now, { stack = null; nav.open(Route.Show(face.id)) }, Modifier.width(Space.tile))
                }
            }
        }
    }
}

/** The lists a pick can go to, the core's name and its word. */
internal val LISTS = listOf(
    "Watching" to "status-watching", "Planning" to "status-planning", "Completed" to "status-completed",
    "Paused" to "status-on-hold", "Dropped" to "status-dropped", "Repeating" to "status-rewatching",
)

private fun pickOf(model: LibraryModel, ids: List<Long>) = when {
    !model.picking -> Pick.None
    ids.all(model.picked::contains) -> Pick.In
    else -> Pick.Out
}

/** Unix seconds now, again each half minute while the page shows. */
@Composable
internal fun clock(): androidx.compose.runtime.State<Long> {
    val now = remember { mutableLongStateOf(System.currentTimeMillis() / 1000) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000)
            now.longValue = System.currentTimeMillis() / 1000
        }
    }
    return now
}

/** The head, search, tabs and filters. [roomy] lays the choices out in full, as the lower half of a bent phone has room to. */
@Composable
private fun Controls(model: LibraryModel, library: Library?, roomy: Boolean, onView: () -> Unit, onGenres: () -> Unit) {
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        val nav = LocalNav.current
        TabHead(tr("library-title")) { IconTap(R.drawable.ic_info, tr("metadata-title"), { nav.open(Route.Info) }) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            SearchField(model.typed, model::type, tr("library-search-placeholder"), Modifier.weight(1f))
            if (!roomy) {
                IconTap(
                    if ((model.ask.direction ?: library?.direction) == Direction.Asc) R.drawable.ic_arrow_up_narrow_wide
                    else R.drawable.ic_arrow_down_wide_narrow,
                    tr("library-sort"), onView,
                )
            }
        }
        // Not here, or not only: the same words in Downloads, which looks for the show itself
        val typed = model.typed.trim()
        if (typed.isNotEmpty()) {
            QuietButton(tr("lib-find-in-downloads", "query" to typed), { nav.open(Route.Downloads(typed)) }, icon = R.drawable.ic_download)
        }
        val tab = model.ask.tab ?: library?.tab ?: LibraryTab.All
        Row(
            Modifier.horizontalScroll(rememberScrollState()),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            LibraryTab.entries.filter { it.always || (library?.counts?.of(it) ?: 0) > 0 || it == tab }.forEach { t ->
                TabPill(tr(t.word), library?.counts?.of(t), tab == t) { model.tab(t) }
            }
            if (!library?.genres.isNullOrEmpty()) {
                Pill(
                    model.ask.genre.ifEmpty { tr("library-all-genres") }, model.ask.genre.isNotEmpty(), onGenres,
                    icon = R.drawable.ic_chevron_down,
                )
            }
        }
        if (roomy) ViewChoices(model, library)
    }
}

/** Sort, its direction, the arrangement and the two switches. */
@Composable
private fun ViewChoices(model: LibraryModel, library: Library?) {
    val sort = model.ask.sort ?: library?.sort ?: Sort.Alpha
    val direction = model.ask.direction ?: library?.direction ?: sort.first
    val arrange = (model.ask.arrange ?: library?.arrange ?: Arrange.Flat).let { if (it == Arrange.Related) Arrange.Season else it }
    val group = model.ask.group ?: library?.group ?: true
    val watched = model.ask.watched ?: library?.watched ?: false
    Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp), Arrangement.spacedBy(8.dp)) {
        Label(tr("library-sort"))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Sort.entries.forEach { s -> Pill(tr(s.word), s == sort, { model.sort(s) }) }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Direction.entries.forEach { d -> Pill(tr(sort.way(d)), d == direction, { model.direction(d) }) }
        }
        Label(tr("library-group"))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Arrange.entries.filter { it != Arrange.Related }.forEach { a -> Pill(tr(a.word), a == arrange, { model.arrange(a) }) }
        }
        Label(tr("library-display"))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Pill(tr("library-franchises-together"), group, { model.group(!group) }, icon = if (group) R.drawable.ic_check else null)
            Pill(tr("library-watched-shows"), watched, { model.watched(!watched) }, icon = if (watched) R.drawable.ic_check else null)
        }
    }
}

@Composable
private fun Label(text: String) =
    Text(text, Modifier.padding(top = 8.dp), style = Type.ledger, color = Look.colors.dim)

@Composable
private fun RateChoices(model: LibraryModel, close: () -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = 24.dp),
        Arrangement.spacedBy(8.dp),
        Arrangement.spacedBy(8.dp),
    ) {
        (1..10).forEach { n ->
            Pill("$n", false, {
                model.rate(n.toDouble(), tr("library-rating", "count" to model.picked.size, "score" to n))
                close()
            })
        }
        Pill(tr("action-clear"), false, {
            model.rate(null, tr("library-clearing-score", "count" to model.picked.size))
            close()
        })
    }
}

/** What there is to do with every pick. Rate and a list need a tracker and a match, Find a match a pick without one. */
@Composable
private fun PickBar(model: LibraryModel, library: Library, modifier: Modifier, onRate: () -> Unit, onList: () -> Unit) {
    val c = Look.colors
    val hidden = (model.ask.tab ?: library.tab) == LibraryTab.Hidden
    val faces = remember(library, model.picked) {
        (0 until library.cards.size).filter { library.cards.id[it] in model.picked }.map { library.cards.has(it, Columns.MATCHED) }
    }
    val tracked = library.tracked && faces.any { it }
    val unmatched = faces.any { !it }
    val head: @Composable () -> Unit = {
        IconTap(R.drawable.ic_x, tr("common-close"), model::unpick)
        Text(
            tr("library-picked", "count" to model.picked.size),
            style = Type.strong, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        Pill(tr("library-pick-all"), false, model::pickAll)
    }
    val actions: @Composable () -> Unit = {
        QuietButton(tr(if (hidden) "library-unhide" else "library-hide"), {
            val n = model.picked.size
            model.hide(!hidden) { if (hidden) tr("library-unhidden", "count" to n) else tr("library-hidden", "count" to n) }
        })
        if (tracked) {
            QuietButton(tr("library-rate"), onRate)
            QuietButton(tr("library-move-to-list"), onList)
        }
        QuietButton(tr("library-rescan"), { model.rescan(tr("library-rescanning", "count" to model.picked.size)) })
        if (unmatched) {
            QuietButton(tr("library-find-match"), {
                model.findMatch(tr("library-finding-matches", "count" to faces.count { !it }))
            })
        }
    }
    val insets = LocalPageInsets.current
    val bar = modifier.fillMaxWidth().clearOfSeam().background(c.surface)
        .padding(start = insets.calculateStartPadding(LayoutDirection.Ltr), end = insets.calculateEndPadding(LayoutDirection.Ltr))
        .padding(horizontal = 12.dp, vertical = 8.dp)
    // With room, one row keeps the grid in sight; narrow, the actions go under the count
    if (LocalPosture.current.page >= 600.dp) {
        Row(bar.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            head()
            Box(Modifier.width(8.dp))
            actions()
        }
    } else {
        Column(bar, Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                head()
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) { actions() }
        }
    }
}

/** A tab with how many it holds, the count quieter than the name. */
@Composable
private fun TabPill(text: String, count: Long?, on: Boolean, onTap: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.minimumInteractiveComponentSize().clip(CircleShape)
            .background(if (on) c.accentSoft else Color.Transparent)
            .border(1.dp, if (on) Color.Transparent else c.lineStrong, CircleShape)
            .selectable(on, role = Role.Tab, onClick = onTap)
            .heightIn(min = 36.dp).padding(horizontal = 14.dp),
        Arrangement.spacedBy(6.dp),
        Alignment.CenterVertically,
    ) {
        Text(text, style = Type.strong, color = if (on) c.accentInk else c.dim, maxLines = 1)
        if (count != null) Text("$count", style = Type.figure, color = if (on) c.accentInk else c.faint, maxLines = 1) // i18n: none
    }
}

/** What an empty tab says, and the way out of it. */
@Composable
private fun Nothing(model: LibraryModel, library: Library) {
    val tab = library.tab
    when {
        model.ask.query.isNotEmpty() -> Empty(tr("library-no-matches", "query" to model.ask.query)) {
            QuietButton(tr("library-clear-search"), { model.type("") }, icon = R.drawable.ic_x)
        }
        model.ask.genre.isNotEmpty() -> Empty(tr("library-none-in-genre", "genre" to model.ask.genre, "what" to tab.holds)) {
            QuietButton(tr("library-all-genres"), { model.genre("") })
        }
        library.counts.none -> Empty(tr("library-empty-none"))
        tab != LibraryTab.All -> Empty(tr("library-none-here", "what" to tab.holds)) {
            QuietButton(tr("library-show-all"), { model.tab(LibraryTab.All) })
        }
        else -> Empty(tr("library-empty-none"))
    }
}

/** A section's head: its name, how many, and its one fact. */
@Composable
private fun Head(s: Library.Section, arrange: Arrange, now: Long) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(top = 12.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.Bottom,
    ) {
        Text(boxTitle(s.key, arrange), style = Type.titleLarge, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text("${s.count}", Modifier.padding(bottom = 3.dp), style = Type.figure, color = c.dim) // i18n: none
        Box(Modifier.weight(1f))
        factOf(s.fact, now)?.let {
            Text(it, Modifier.padding(bottom = 3.dp), style = Type.ledger, color = c.dim, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A box's title in the app's language: the boxes the code names, a season, or a genre as it came. */
internal fun boxTitle(key: String, arrange: Arrange): String = when {
    // A genre is shown as it came, but for the box of series without one
    arrange == Arrange.Genre -> when (key) {
        "Airing" -> tr("library-view-airing")
        "Dropped" -> tr("status-dropped")
        "Unmatched" -> tr("library-view-no-genre")
        else -> key
    }
    else -> typedBox(key)
}

private fun typedBox(key: String): String = when (key) {
    "Airing" -> tr("library-view-airing")
    "No date" -> tr("library-view-no-date") // i18n: none
    "Dropped" -> tr("status-dropped")
    "TV" -> tr("library-view-type-tv")
    "Movies" -> tr("library-view-type-movies")
    "OVA, ONA and specials" -> tr("library-view-type-extras") // i18n: none
    "Music" -> tr("library-view-type-music")
    "Unknown" -> tr("library-view-type-unknown")
    "On hold" -> tr("status-on-hold") // i18n: none
    "Caught up" -> tr("library-view-state-caught-up") // i18n: none
    "Completed" -> tr("status-completed")
    "In progress" -> tr("library-view-state-in-progress") // i18n: none
    "Not started" -> tr("library-view-state-not-started") // i18n: none
    "Unmatched" -> tr("library-view-no-genre")
    else -> Said.season(key)
}

private fun factOf(f: Library.Fact?, now: Long): String? = when (f?.k) {
    "next" -> tr("library-view-next-episode", "span" to Said.countdown(f.at - now))
    "going" -> tr("library-view-in-progress", "count" to f.n)
    "fresh" -> tr("library-view-not-started", "count" to f.n)
    "seen" -> tr("library-view-all-watched")
    "files" -> tr("library-view-on-disk", "count" to f.n)
    "kept" -> tr("library-view-dropped-on-disk", "count" to f.n)
    else -> null
}

/** One cell of the grid after the controls. Keys stay apart: a series can sit under Airing and its season both. */
internal sealed class Cell(val key: String, val type: Int) {
    class Head(val section: Int, key: String) : Cell("h$section $key", 0) // i18n: none
    class Card(val index: Int, section: Int, id: Long) : Cell("$section $id", 1) // i18n: none
    class Stack(val stack: Int, section: Int, id: String) : Cell("s$section $id", 2) // i18n: none
}

internal fun cellsOf(l: Library): List<Cell> = buildList {
    l.sections.forEachIndexed { n, s ->
        if (s.key.isNotEmpty()) add(Cell.Head(n, s.key))
        s.items.forEach { i ->
            if (i >= 0) add(Cell.Card(i, n, l.cards.id[i])) else add(Cell.Stack(-1 - i, n, l.stacks[-1 - i].id))
        }
    }
}

/**
 * Where the fast scroll stops, by place in the grid, [first] being where the cells start
 * (after the controls when they scroll with it): each section's head, or in one flat grid the
 * core's marks, a month worded here.
 */
internal fun stopsOf(l: Library, cells: List<Cell>, first: Int): List<Stop> {
    val heads = cells.withIndex().filter { it.value is Cell.Head }
    if (heads.size > 1) return heads.map { (at, cell) -> Stop(first + at, boxTitle(l.sections[(cell as Cell.Head).section].key, l.arrange)) }
    val offset = first + heads.size
    // A stop for never seen has nothing to say, so it is left out
    return l.marks.filter { it.time != 0L }.map { m ->
        Stop(offset + m.at, m.text ?: m.time?.let { Said.at(it, "schedule-month-format") }.orEmpty())
    }
}

/** The right page of a book with no show open: how many shows, what they take, what is free, and how to reach a show's menu. */
@Composable
private fun Glance(library: Library?, modifier: Modifier) {
    val core = LocalCore.current
    val context = LocalContext.current
    val c = Look.colors
    var used by remember { mutableStateOf<Long?>(null) }
    var free by remember { mutableStateOf<Long?>(null) }
    // Again with each read, so a delete or a finished download shows
    LaunchedEffect(library) {
        used = runCatching { core.view<JsonObject, Storage>("downloads.storage", JsonObject(emptyMap())).bytes }.getOrNull() // i18n: none
        free = withContext(Dispatchers.IO) { runCatching { StatFs(context.filesDir.path).availableBytes }.getOrNull() }
    }
    Column(modifier.padding(horizontal = 32.dp), Arrangement.spacedBy(24.dp, Alignment.CenterVertically)) {
        val shows = library?.counts?.all ?: 0L
        Row(horizontalArrangement = Arrangement.spacedBy(32.dp)) {
            Figure("$shows", tr("lib-shows-caption", "count" to shows)) // i18n: none
            used?.let { Figure(bytes(it), tr("lib-on-phone")) }
            free?.let { Figure(bytes(it), tr("lib-free")) }
        }
        Text(tr("lib-hold-poster"), style = Type.body, color = c.dim)
    }
}

@Composable
private fun Figure(value: String, caption: String) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(value, style = Type.section, color = Look.colors.text, maxLines = 1)
        Text(caption, style = Type.ledger, color = Look.colors.dim, maxLines = 1)
    }
}

/** A franchise of several series as one tile: its lead's poster with the others behind it. */
@Composable
private fun StackTile(lead: Face, title: String, count: Int, now: Long, onOpen: () -> Unit, onHold: () -> Unit, pick: Pick) {
    val c = Look.colors
    Box(Modifier.padding(top = 6.dp)) {
        Box(Modifier.matchParentSize().padding(horizontal = 8.dp).offset(y = (-6).dp).clip(Corner.row).background(c.lineStrong))
        Tile(
            lead.copy(title = title, cubes = "", watched = null, score = null), now, onOpen,
            onHold = onHold, pick = pick, meta = tr("library-franchise-releases", "count" to count),
        )
    }
}

/** Pads its content clear of an upright seam when it would cross it, as a centred sheet does on an unfolded phone. */
@Composable
internal fun Modifier.clearOfSeam(): Modifier {
    val posture = LocalPosture.current
    val seam = posture.seam?.takeIf { it.upright } ?: return this
    val beside = posture.size.width - posture.page
    val density = LocalDensity.current
    var left by remember { mutableStateOf<Dp?>(null) }
    val pad = left?.let { (seam.to + beside - it).coerceAtLeast(0.dp) } ?: 0.dp
    return onGloballyPositioned { left = with(density) { it.positionInRoot().x.toDp() } }
        .padding(start = if (pad > 0.dp) pad + 16.dp else 0.dp)
}
