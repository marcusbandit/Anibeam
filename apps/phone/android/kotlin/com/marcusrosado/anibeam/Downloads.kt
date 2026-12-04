package com.marcusrosado.anibeam

import android.app.Activity
import android.os.Build
import android.window.OnBackInvokedCallback
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.WavyProgressIndicatorDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject

/**
 * The Downloads tab in Material 3 Expressive (#1698). What it shows comes in parts from
 * `own_downloads.rs`, each as its data changes, and what is done goes back through [act].
 * One panel window covers the body. Folded it is one page with the search flow over it; wide,
 * the queue keeps the left and what to get the right, clear of the crease between them.
 */
internal object Downloads {
    /** Something was done on the page, named as `own_downloads.rs` reads it. */
    @JvmStatic
    external fun act(what: String, a: Int, b: Int, c: Int, words: String)

    internal fun send(what: String, a: Int = 0, b: Int = 0, c: Int = 0, words: String = "") =
        act(what, a, b, c, words)

    internal class Place(o: JSONObject) : Said(o) {
        val shown = o.getBoolean("shown")
        val covered = o.getBoolean("covered")
        val split = o.getBoolean("split")
        val x = o.getInt("x")
        val y = o.getInt("y")
        val width = o.getInt("width")
        val height = o.getInt("height")
        val left = o.getInt("left")
        val rightX = o.getInt("rightX")
        val right = o.getInt("right")
        val view = o.getInt("view")
        val listOverShow = o.getBoolean("listOverShow")
        val asking = o.getBoolean("notifyAsk")
    }

    private class Queue(o: JSONObject) : Said(o) {
        val wifi: String = o.getString("wifi")
        val rate: String = o.getString("rate")
        val moving: String = o.getString("moving")
        val free: String = o.getString("free")
        val note: String = o.getString("note")
        val doneNote: String = o.getString("doneNote")
        val notify = o.getInt("notify")
        private val rows = o.getJSONArray("rows").each(::Download).distinctBy { it.hash }
        val going = rows.filter { !it.done }
        val done = rows.filter { it.done }
    }

    @Immutable
    private class Download(o: JSONObject) : Said(o) {
        val hash: String = o.getString("hash")
        val show: String = o.getString("show")
        val name: String = o.getString("name")
        val series = o.getInt("series")
        val poster: String = o.word("poster")
        val initials: String = o.getString("initials")
        val state: String = o.getString("state")
        val what: String = o.getString("what")
        val percent: String = o.getString("percent")
        val progress = o.getDouble("progress").toFloat()
        val amount: String = o.getString("amount")
        val speed: String = o.getString("speed")
        val release: String = o.getString("release")
        val tone = o.getInt("tone")
        val paused = o.getBoolean("paused")
        val done = o.getBoolean("done")
        val batch = o.getBoolean("batch")
        val files: String = o.getString("files")
        val cubes: String = o.getString("cubes")
        val roll = Roll(o)
    }

    /** A rolling download's window; its id is -1 when it does not roll. */
    @Immutable
    private class Roll(o: JSONObject) {
        val id = o.getInt("roll")
        val line: String = o.getString("rollLine")
        val ahead = o.getInt("rollAhead")
        val max = o.getInt("rollMax")
        val left = o.getInt("rollLeft")
        val aheadLine: String = o.getString("aheadLine")
        val more: String = o.getString("moreLine")
        val all: String = o.getString("allLine")
        private val all4 = listOf(id, line, ahead, max, left)
        override fun equals(other: Any?) = other is Roll && other.all4 == all4
        override fun hashCode() = all4.hashCode()
    }

    @Immutable
    private class Disk(o: JSONObject) : Said(o) {
        val shown = o.getBoolean("shown")
        val total: String = o.getString("total")
        val watched: String = o.getString("watched")
        val unwatched: String = o.getString("unwatched")
        val share = o.getDouble("share").toFloat()
        val canDelete = o.getBoolean("canDelete")
        val busy = o.getBoolean("busy")
        val line: String = o.getString("line")
        val hidden = o.getJSONArray("hidden").each { Triple(it.getInt("id"), it.getString("title"), it.getString("ledger")) }
    }

    internal class Find(o: JSONObject) : Said(o) {
        val typed = o.getBoolean("typed")
        val text: String = o.getString("text")
        val sources = o.getJSONArray("sources").each { it.getString("name") to it.getBoolean("on") }
        val line: String = o.getString("line")
        val error: String = o.getString("error")
        val busy = o.getBoolean("busy")
        val note: String = o.getString("note")
        val found = o.getJSONArray("found").each(::Found)
    }

    @Immutable
    internal class Found(o: JSONObject) : Said(o) {
        val title: String = o.getString("title")
        val line: String = o.getString("line")
        val poster: String = o.word("poster")
        val initials: String = o.getString("initials")
        val library = o.getBoolean("library")
        val cubes: String = o.getString("cubes")
    }

    private class Lens(o: JSONObject) : Said(o) {
        val lenses = o.getJSONArray("lenses").let { a -> List(a.length(), a::getString) }
        val lens = o.getInt("lens")
        val line: String = o.getString("line")
        val tiles = o.getJSONArray("tiles").each(::Tile)
    }

    @Immutable
    private class Tile(o: JSONObject) : Said(o) {
        val title: String = o.getString("title")
        val poster: String = o.word("poster")
        val initials: String = o.getString("initials")
        val ledger: String = o.getString("ledger")
        val tone = o.getInt("tone")
        val cubes: String = o.getString("cubes")
    }

    private var place by mutableStateOf<Place?>(null)
    private var look by mutableStateOf<Look?>(null)
    private var queue by mutableStateOf<Queue?>(null)
    private var disk by mutableStateOf<Disk?>(null)
    private var find by mutableStateOf<Find?>(null)
    private var lens by mutableStateOf<Lens?>(null)
    private var panel: Panel? = null

    /** What the field holds, which is ahead of the native side while someone types. */
    private var text by mutableStateOf("")

    /** Takes one part of the page. Called from the native side's own thread. */
    fun show(activity: Activity, json: String) {
        val o = JSONObject(json)
        val set: () -> Unit = when (o.getString("part")) {
            "look" -> Look(o).let { { look = it } }
            "queue" -> Queue(o).let { { queue = it } }
            "disk" -> Disk(o).let { { disk = it } }
            "find" -> Find(o).let {
                {
                    find = it
                    if (!it.typed) text = it.text
                }
            }
            "lens" -> Lens(o).let { { lens = it } }
            "show" -> DownloadsGet.show(o)
            "releases" -> DownloadsGet.releases(o)
            else -> Place(o).let { { place(activity, it) } }
        }
        activity.runOnUiThread(set)
    }

    private fun place(activity: Activity, next: Place) {
        val before = place
        place = next
        if (panel?.activity !== activity) {
            panel?.close()
            panel = Panel(activity, "Anibeam downloads") {
                val (l, p) = look to place
                if (l != null && p != null) Shell.Themed { LookedAt(l) { Page(p) } }
            }
        }
        // A series page opening over it fades it out first, and [gone] takes the window away.
        val fading = next.covered && next.shown && before?.shown == true && !before.covered
        if (!fading) fit(next)
    }

    /** Puts the window where the page is: the queue's side alone, with a series page open. */
    private fun fit(p: Place) = panel?.place(
        p.x, p.y, if (p.covered && p.split) p.left else p.width, p.height,
        p.shown && (!p.covered || p.split),
    )

    private fun gone() {
        place?.let { if (it.covered) fit(it) }
    }

    @Composable
    private fun Page(p: Place) {
        val over by animateFloatAsState(if (p.covered) 0f else 1f, tween(200)) { gone() }
        Box(
            Modifier.fillMaxSize()
                .graphicsLayer { if (!p.split) alpha = over }
                .onPreviewKeyEvent {
                    // Back before Android 13, which comes to this window while it is typed in.
                    (it.key == Key.Back).also { back -> if (back && it.type == KeyEventType.KeyUp) Shell.backEnded(true) }
                },
        ) {
            val queued = rememberLazyGridState()
            val lensed = rememberLazyGridState()
            if (p.split) {
                // A bend moves the panes to their new places.
                val (left, x, right) = with(LocalDensity.current) {
                    Triple(
                        animateDpAsState(p.left.toDp()).value,
                        animateDpAsState(p.rightX.toDp()).value,
                        animateDpAsState(p.right.toDp()).value,
                    )
                }
                Layer(Modifier.width(left), { 1f }, { if (p.view == 0) Shell.way else 0f }) { Main(p, queued) }
                Box(Modifier.offset(x).width(right).clipToBounds().graphicsLayer { alpha = over }) {
                    Steps(p) { Lenses(lensed) }
                }
            } else Steps(p) { Main(p, queued) }
        }
        if (p.asking) Asking()
    }

    /** The page, the show over it and the releases over that. Each back swipe pulls off the top one. */
    @Composable
    private fun Steps(p: Place, page: @Composable () -> Unit) {
        val said = find.takeIf { !p.split }
        val show = slid(p.view == 1 || p.view == 2 && p.listOverShow)
        val list = slid(p.view == 2)
        val pull by animateFloatAsState(Shell.way, if (Shell.way > 0f) snap() else tween(200))
        // What is wholly covered is not drawn.
        val bare by remember(p) { derivedStateOf { p.view == 0 || maxOf(show.value, list.value) < 1f || pull > 0f } }
        val showing by remember(p) { derivedStateOf { show.value > 0f && (p.view != 2 || list.value < 1f || pull > 0f) } }
        val listing by remember { derivedStateOf { list.value > 0f } }
        if (bare) Layer(Modifier, { 1f }, { if (p.view == 0) pull else 0f }, page)
        if (showing) Layer(Modifier, { show.value }, { if (p.view == 1) pull else 0f }) { DownloadsGet.ShowPage(said) }
        if (listing) Layer(Modifier, { list.value }, { if (p.view == 2) pull else 0f }) { DownloadsGet.ReleasesPage(said) }
    }

    @Composable
    private fun slid(on: Boolean): Animatable<Float, *> {
        val way = remember { Animatable(if (on) 1f else 0f) }
        LaunchedEffect(on) { way.animateTo(if (on) 1f else 0f, spring(1f, 500f)) }
        return way
    }

    /** In from the right by `slid`, and as far off as `pull` has it. */
    @Composable
    private fun Layer(modifier: Modifier, slid: () -> Float, pull: () -> Float, content: @Composable () -> Unit) {
        Box(
            modifier.fillMaxSize().graphicsLayer {
                val off = pull()
                translationX = (1f - slid()) * size.width
                scaleX = 1f - 0.08f * off
                scaleY = scaleX
                shape = RoundedCornerShape((28 * off).dp)
                clip = off > 0f
            }.background(MaterialTheme.colorScheme.surface),
        ) { content() }
    }

    @OptIn(ExperimentalFoundationApi::class)
    @Composable
    private fun Main(p: Place, state: LazyGridState) {
        val q = queue ?: return
        val f = find
        val typing = text.isNotEmpty() && (p.view == 0 || !p.split)
        val focus = LocalFocusManager.current
        LazyVerticalGrid(
            if (p.split) GridCells.Fixed(1) else Tiles,
            Modifier.fillMaxSize().imePadding(),
            state,
            PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            wide("head") { Head(q.wifi, q.rate, q.moving, q.free) }
            wide("field") {
                Field(
                    text, word("dl-search-placeholder"), Modifier.padding(top = 4.dp),
                    onSearch = {
                        focus.clearFocus()
                        send("search", words = text)
                    },
                ) {
                    text = it
                    send("typed", words = it)
                }
            }
            if (f != null && f.sources.isNotEmpty()) wide("sources") { Sources(f.sources) }
            if (f != null && f.line.isNotEmpty()) wide("line") { Quiet(f.line) }
            if (f != null && f.error.isNotEmpty()) wide("error") { Trouble(f.error) }
            if (typing) {
                if (f != null) matches(f)
                return@LazyVerticalGrid
            }
            queued(q)
            disk?.let { left(it) }
            if (!p.split) lens?.let { tiles(it) }
        }
    }

    @Composable
    private fun Lenses(state: LazyGridState) {
        val l = lens ?: return
        LazyVerticalGrid(
            Tiles, Modifier.fillMaxSize(), state,
            PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) { tiles(l) }
    }

    /** How downloads stand: the rate only while something moves. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Head(wifi: String, rate: String, moving: String, free: String) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(word("dl-title"), Modifier.weight(1f), style = MaterialTheme.typography.displaySmallEmphasized)
                Icon(painterResource(R.drawable.set_wifi), null, Modifier.size(18.dp), MaterialTheme.colorScheme.onSurfaceVariant)
                Text(
                    wifi,
                    Modifier.padding(start = 6.dp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                val c = MaterialTheme.colorScheme
                if (rate.isNotEmpty()) Figure(
                    rate, moving, c.primaryContainer, c.onPrimaryContainer,
                    Modifier.weight(1f), RoundedCornerShape(24.dp, 6.dp, 6.dp, 24.dp),
                )
                Figure(
                    free, word("dl-free-on-phone"), c.surfaceContainerHigh, c.onSurface, Modifier.weight(1f),
                    if (rate.isEmpty()) RoundedCornerShape(24.dp) else RoundedCornerShape(6.dp, 24.dp, 24.dp, 6.dp),
                )
            }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Figure(value: String, label: String, ground: Color, ink: Color, modifier: Modifier, shape: RoundedCornerShape) {
        Surface(modifier, shape, ground, ink) {
            Column(Modifier.padding(horizontal = 20.dp, vertical = 10.dp)) {
                val style = MaterialTheme.typography.headlineSmallEmphasized.figures()
                Text(value, maxLines = 1, autoSize = TextAutoSize.StepBased(12.sp, style.fontSize), style = style)
                Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.labelMedium)
            }
        }
    }

    /** Where a search looks, in its order. They are turned on and off in More. */
    @Composable
    private fun Sources(sources: List<Pair<String, Boolean>>) {
        Row(Modifier.across(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Text(
                word("dl-sources"),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.labelLarge,
            )
            sources.forEach { (name, on) ->
                AssistChip(
                    { send("sites") },
                    { Text(name) },
                    Modifier.graphicsLayer { alpha = if (on) 1f else 0.45f },
                    colors = AssistChipDefaults.assistChipColors(),
                )
            }
        }
    }

    /** The shows that go by what is typed, the library's first. */
    private fun LazyGridScope.matches(f: Find) {
        wide("shows") { Section(word("find-shows"), f.note) }
        if (f.found.isNotEmpty()) items(f.found.size, span = { GridItemSpan(maxLineSpan) }, contentType = { "show" }) { i ->
            Match(f.found[i], i, f.found.size)
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Match(f: Found, i: Int, of: Int) {
        val focus = LocalFocusManager.current
        SegmentedListItem(
            onClick = {
                focus.clearFocus()
                send("found", i)
            },
            shapes = ListItemDefaults.segmentedShapes(i, of),
            colors = raised(),
            contentPadding = PaddingValues(12.dp, 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            leadingContent = { Poster(f.poster, f.initials, Modifier.size(48.dp, 72.dp), RoundedCornerShape(12.dp)) },
            supportingContent = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(f.line, color = if (f.library) MaterialTheme.colorScheme.onSurface else Color.Unspecified)
                    if (f.cubes.isNotEmpty()) Cubes(f.cubes, 6.dp, 2.dp)
                }
            },
        ) {
            Text(f.title, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMediumEmphasized)
        }
    }

    private fun LazyGridScope.queued(q: Queue) {
        if (q.going.isNotEmpty()) {
            wide("going") { Section(word("dl-downloading"), q.note) }
            if (q.notify != 0) wide("notify") { Pointer() }
            items(q.going, { it.hash }, { GridItemSpan(maxLineSpan) }, { "card" }) {
                Card(it, Modifier.animateItem())
            }
        }
        if (q.done.isNotEmpty()) {
            wide("done") { Section(word("dl-finished"), q.doneNote) }
            wide("finished") {
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    q.done.forEachIndexed { i, d -> key(d.hash) { Finished(d, i, q.done.size) } }
                }
            }
        }
    }

    /** Downloads do not show in the notifications, and the way to have them there. */
    @Composable
    private fun Pointer() {
        Surface(Modifier.fillMaxWidth(), CircleShape, MaterialTheme.colorScheme.surfaceContainerHigh) {
            Row(Modifier.padding(start = 16.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(painterResource(R.drawable.dl_notifications), null, Modifier.size(20.dp), MaterialTheme.colorScheme.onSurfaceVariant)
                Text(
                    word("notify-pointer"),
                    Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 8.dp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodySmall,
                )
                TextButton({ send("notify", 1) }) { Text(word("notify-turn-on")) }
            }
        }
    }

    /**
     * One download not finished yet: what it is, then how far along it is with its controls
     * beside the wave. A batch is a stack of cards, with a square for each file.
     */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Card(d: Download, modifier: Modifier) {
        val c = MaterialTheme.colorScheme
        val tone by animateColorAsState(toneOf(d.tone))
        Surface(
            { if (d.series >= 0) send("series", d.series) },
            modifier.fillMaxWidth().stacked(d.batch),
            enabled = d.series >= 0,
            shape = CardShape,
            color = c.surfaceContainerHigh,
            contentColor = c.onSurface,
        ) {
            Column(Modifier.padding(start = 12.dp, end = 8.dp, top = 12.dp, bottom = 6.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    if (d.poster.isNotEmpty() || d.initials.isNotEmpty())
                        Poster(d.poster, d.initials, Modifier.size(60.dp, 90.dp), RoundedCornerShape(16.dp))
                    Column(Modifier.weight(1f).heightIn(min = 90.dp), Arrangement.Center) {
                        Text(
                            d.show.ifEmpty { d.name },
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            style = if (d.show.isEmpty()) MaterialTheme.typography.bodyMedium
                            else MaterialTheme.typography.titleMediumEmphasized,
                        )
                        Facts(d)
                    }
                }
                if (d.cubes.isNotEmpty()) Files(d)
                Going(d, tone)
                if (d.roll.id >= 0) Rolling(d.roll)
            }
        }
    }

    /** What it is and does, how fast, and how much of what. */
    @Composable
    private fun Facts(d: Download) {
        val c = MaterialTheme.colorScheme
        val small = MaterialTheme.typography.bodySmall.figures()
        Fact(joined(d.state, d.what), c.onSurface, MaterialTheme.typography.bodyMedium)
        Fact(d.speed, c.onSurface, small)
        Fact(joined(d.amount, d.release), c.onSurfaceVariant, small)
    }

    @Composable
    private fun Fact(text: String, ink: Color, style: TextStyle) {
        if (text.isNotEmpty()) Text(text, Modifier.padding(top = 2.dp), ink, maxLines = 2, overflow = TextOverflow.Ellipsis, style = style)
    }

    @Composable
    private fun Files(d: Download) {
        Row(Modifier.padding(top = 10.dp, end = 4.dp), Arrangement.spacedBy(12.dp), Alignment.Top) {
            Tag(d.files.ifEmpty { word("dl-batch-tag") })
            Cubes(d.cubes, 16.dp, 4.dp, Modifier.weight(1f).padding(top = 4.dp))
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Going(d: Download, tone: Color) {
        val at by animateFloatAsState(d.progress, WavyProgressIndicatorDefaults.ProgressAnimationSpec)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                d.percent,
                Modifier.width(60.dp),
                color = tone,
                style = MaterialTheme.typography.titleLargeEmphasized.figures(),
            )
            // The wave runs only while the download does, and lies flat otherwise.
            LinearWavyProgressIndicator(
                { at },
                Modifier.weight(1f).padding(horizontal = 14.dp),
                color = tone,
                trackColor = tone.copy(alpha = 0.22f),
                amplitude = { if (d.tone == 0 && d.speed.isNotEmpty()) 1f else 0f },
            )
            // Held for Wi-Fi, nothing restarts it; a rolling window that is in has nothing to pause.
            if (d.tone != 2 && d.tone != 4) {
                val failed = d.tone == 3
                val start = d.paused || failed
                FilledTonalIconButton(
                    { send("torrent", if (start) 1 else 0, words = d.hash) },
                    IconButtonDefaults.shapes(),
                    colors = if (start) IconButtonDefaults.filledIconButtonColors() else tonal(),
                ) {
                    Icon(
                        painterResource(if (failed) R.drawable.dl_refresh else if (start) R.drawable.dl_play else R.drawable.dl_pause),
                        word(if (failed) "common-retry" else if (start) "dl-resume" else "dl-pause"),
                    )
                }
            }
            FilledTonalIconButton(
                { send("torrent", 2, words = d.hash) },
                IconButtonDefaults.shapes(),
                colors = IconButtonDefaults.filledTonalIconButtonColors(
                    toneOf(3).copy(alpha = 0.16f), toneOf(3),
                ),
            ) { Icon(painterResource(R.drawable.dl_close), word("common-cancel")) }
        }
    }

    /** Where a rolling download's window stands, and moving it. Get all is asked here first. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Rolling(r: Roll) {
        var asking by remember { mutableStateOf(false) }
        Column(
            Modifier.padding(top = 8.dp, end = 4.dp, bottom = 6.dp).animateContentSize(),
            Arrangement.spacedBy(8.dp),
        ) {
            Text(
                if (asking) r.all else r.line,
                color = if (asking) MaterialTheme.colorScheme.onSurface else MaterialTheme.colorScheme.onSurfaceVariant,
                style = if (asking) MaterialTheme.typography.bodyMedium else MaterialTheme.typography.bodySmall,
            )
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                Half(if (asking) word("dl-roll-all") else r.more, Modifier.weight(1f), true, asking, asking || r.left > 0) {
                    if (asking) send("roll", r.id, 2) else send("roll", r.id, 1, r.ahead)
                    asking = false
                }
                Half(if (asking) word("dl-roll-keep") else word("dl-roll-all"), Modifier.weight(1f), false, false, asking || r.left > 0) {
                    asking = !asking
                }
            }
            if (!asking) Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                FilledTonalIconButton({ send("roll", r.id, 0, r.ahead - 1) }, IconButtonDefaults.shapes(), enabled = r.ahead > 1) {
                    Icon(painterResource(R.drawable.dl_remove), null)
                }
                Text(r.aheadLine, style = MaterialTheme.typography.titleMedium.figures())
                FilledTonalIconButton({ send("roll", r.id, 0, r.ahead + 1) }, IconButtonDefaults.shapes(), enabled = r.ahead < r.max) {
                    Icon(painterResource(R.drawable.dl_add), null)
                }
            }
        }
    }

    /** Half of a connected pair: text on one line, whatever its language. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Half(text: String, modifier: Modifier, first: Boolean, lit: Boolean, enabled: Boolean, tap: () -> Unit) {
        val c = MaterialTheme.colorScheme
        val (outer, inner) = 20.dp to 8.dp
        FilledTonalButton(
            tap, modifier, enabled,
            if (first) RoundedCornerShape(outer, inner, inner, outer) else RoundedCornerShape(inner, outer, outer, inner),
            if (lit) ButtonDefaults.buttonColors() else ButtonDefaults.filledTonalButtonColors(c.surfaceContainerHighest, c.onSurface),
            contentPadding = PaddingValues(12.dp, 8.dp),
        ) { Text(text, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Finished(d: Download, i: Int, of: Int) {
        SegmentedListItem(
            onClick = { if (d.series >= 0) send("series", d.series) },
            shapes = ListItemDefaults.segmentedShapes(i, of),
            colors = raised(),
            contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            leadingContent = { Poster(d.poster, d.initials, Modifier.size(40.dp, 60.dp), RoundedCornerShape(10.dp)) },
            trailingContent = {
                TextButton({ send("torrent", 3, words = d.hash) }) { Text(word("common-clear")) }
            },
            supportingContent = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(8.dp).background(toneOf(4), CircleShape))
                    Text(
                        if (d.show.isNotEmpty()) joined(d.what, d.amount) else d.amount,
                        Modifier.padding(start = 8.dp),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            },
        ) { Text(d.show.ifEmpty { d.what.ifEmpty { d.name } }, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }

    /** What the phone's episodes take, what can leave, and the shows kept out of the lists. */
    private fun LazyGridScope.left(d: Disk) {
        if (d.shown) {
            wide("disk") { Section(word("disk-on-phone"), d.total) }
            wide("usage") { Usage(d) }
        }
        if (d.line.isNotEmpty()) wide("deleted") { Quiet(d.line) }
        if (d.hidden.isNotEmpty()) wide("hidden") { Hidden(d.hidden) }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Usage(d: Disk) {
        val c = MaterialTheme.colorScheme
        Surface(Modifier.fillMaxWidth(), CardShape, c.surfaceContainerHigh) {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                val share by animateFloatAsState(d.share)
                val (watched, rest) = toneOf(4) to c.primary
                Spacer(
                    Modifier.fillMaxWidth().height(16.dp).drawBehind {
                        val gap = if (share > 0f && share < 1f) 4.dp.toPx() else 0f
                        val at = (size.width - gap) * share
                        val r = CornerRadius(size.height / 2)
                        if (share > 0f) drawRoundRect(watched, size = Size(at, size.height), cornerRadius = r)
                        if (share < 1f) drawRoundRect(
                            rest, Offset(at + gap, 0f), Size(size.width - at - gap, size.height), r,
                        )
                    },
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
                        Share(watched, word("disk-watched"), d.watched)
                        Share(rest, word("disk-not-watched"), d.unwatched)
                    }
                    FilledTonalButton(
                        { send("delete") },
                        ButtonDefaults.shapes(),
                        enabled = d.canDelete && !d.busy,
                        contentPadding = ButtonDefaults.contentPaddingFor(40.dp, hasStartIcon = true),
                    ) {
                        Icon(painterResource(R.drawable.dl_delete_sweep), null, Modifier.size(20.dp))
                        Text(word(if (d.busy) "disk-deleting" else "disk-delete-watched"), Modifier.padding(start = 8.dp))
                    }
                }
            }
        }
    }

    @Composable
    private fun Share(ink: Color, label: String, value: String) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(10.dp).background(ink, CircleShape))
            Text(
                label,
                Modifier.padding(start = 8.dp, end = 8.dp),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodySmall,
            )
            Text(value, style = MaterialTheme.typography.labelLarge.figures())
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Hidden(hidden: List<Triple<Int, String, String>>) {
        var open by remember { mutableStateOf(false) }
        val turn by animateFloatAsState(if (open) 180f else 0f)
        val of = if (open) hidden.size + 1 else 1
        Column(Modifier.animateContentSize(), Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
            SegmentedListItem(
                onClick = { open = !open },
                shapes = ListItemDefaults.segmentedShapes(0, of),
                colors = raised(),
                leadingContent = { Icon(painterResource(R.drawable.menu_visibility_off), null) },
                trailingContent = {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("${hidden.size}", style = MaterialTheme.typography.labelLarge)
                        Icon(painterResource(R.drawable.dl_expand_more), null, Modifier.padding(start = 8.dp).rotate(turn))
                    }
                },
            ) { Text(word("disk-hidden-shows")) }
            if (open) hidden.forEachIndexed { i, (id, title, ledger) ->
                SegmentedListItem(
                    shapes = ListItemDefaults.segmentedShapes(i + 1, of),
                    colors = raised(),
                    supportingContent = { Text(ledger) },
                    trailingContent = { TextButton({ send("unhide", id) }) { Text(word("disk-unhide")) } },
                ) { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
        }
    }

    /** What there is to get, through one of five lenses. */
    private fun LazyGridScope.tiles(l: Lens) {
        wide("get") { Section(word("find-what-to-get"), if (l.tiles.isEmpty()) l.line else "") }
        wide("lenses") { DownloadsGet.Connected(l.lenses, l.lens, Modifier.across()) { send("lens", it) } }
        items(l.tiles.size, contentType = { "tile" }) { i -> Tile(l.tiles[i]) { send("tile", i) } }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Tile(t: Tile, open: () -> Unit) {
        Box(Modifier.fillMaxWidth().aspectRatio(2f / 3f).clip(RoundedCornerShape(18.dp)).clickable(onClick = open)) {
            Poster(t.poster, t.initials, Modifier.fillMaxSize(), RoundedCornerShape(0.dp))
            Column(
                Modifier.align(Alignment.BottomStart).fillMaxWidth()
                    .background(Scrim).padding(start = 10.dp, end = 10.dp, top = 28.dp, bottom = 10.dp),
                Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    t.title,
                    color = Color.White,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.labelLargeEmphasized,
                )
                if (t.ledger.isNotEmpty()) Text(
                    t.ledger,
                    color = when (t.tone) {
                        1 -> MaterialTheme.colorScheme.primaryFixedDim
                        2 -> toneOf(2)
                        3 -> toneOf(4)
                        else -> Color.White.copy(alpha = 0.7f)
                    },
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.labelSmall,
                )
                if (t.cubes.isNotEmpty()) Cubes(t.cubes, 5.dp, 2.dp)
            }
        }
    }

    /** The first download's question: the notification as it will look, then Android's own. */
    @OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Asking() {
        val l = LocalLook.current
        ModalBottomSheet({ send("notify", 0) }, sheetState = rememberModalBottomSheetState(true)) {
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
                Arrangement.spacedBy(12.dp),
            ) {
                Text(word("notify-question-title"), Modifier.padding(horizontal = 8.dp), style = MaterialTheme.typography.headlineSmall)
                Text(
                    word("notify-question-body"),
                    Modifier.padding(horizontal = 8.dp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                )
                Sample(R.drawable.menu_download, l.sampleTitle, l.sampleText, true)
                Sample(R.drawable.menu_done_all, l.sampleReady, word("notify-ready-text"), false)
                Row(Modifier.padding(top = 8.dp), Arrangement.spacedBy(8.dp)) {
                    FilledTonalButton({ send("notify", 0) }, ButtonDefaults.shapes(), Modifier.weight(1f)) { Text(word("notify-not-now")) }
                    Button({ send("notify", 1) }, ButtonDefaults.shapes(), Modifier.weight(1f)) { Text(word("notify-allow")) }
                }
            }
        }
    }

    /** One notification as the shade draws it. */
    @Composable
    private fun Sample(icon: Int, title: String, text: String, bar: Boolean) {
        val c = MaterialTheme.colorScheme
        Surface(Modifier.fillMaxWidth(), CardShape, c.surfaceContainerHighest) {
            Row(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Box(Modifier.size(40.dp).background(c.primaryContainer, CircleShape), Alignment.Center) {
                    Icon(painterResource(icon), null, Modifier.size(20.dp), c.onPrimaryContainer)
                }
                Column {
                    Text(word("notify-card-head"), color = c.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                    Text(title, style = MaterialTheme.typography.titleSmall)
                    Text(text, color = c.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                    if (bar) LinearProgressIndicator({ 0.3f }, Modifier.fillMaxWidth().padding(top = 8.dp))
                }
            }
        }
    }

    /**
     * A field with the real keyboard. The window takes it only while the field is typed in;
     * the rest of the time the app's own keeps the focus, and Back with it.
     */
    @OptIn(ExperimentalLayoutApi::class)
    @Composable
    internal fun Field(
        value: String,
        hint: String,
        modifier: Modifier = Modifier,
        onSearch: () -> Unit,
        onChange: (String) -> Unit,
    ) {
        var typing by remember { mutableStateOf(false) }
        val focus = LocalFocusManager.current
        val keyboard = LocalSoftwareKeyboardController.current
        val front = LocalWindowInfo.current.isWindowFocused
        val view = LocalView.current
        LaunchedEffect(typing, front) { if (typing && front) keyboard?.show() }
        // The keyboard put away, the field is let go of and Back is the app's again.
        val up = WindowInsets.isImeVisible
        var was by remember { mutableStateOf(false) }
        LaunchedEffect(up) {
            if (was && !up) focus.clearFocus()
            was = up
        }
        DisposableEffect(Unit) { onDispose { if (typing) panel?.type(false) } }
        if (typing && Build.VERSION.SDK_INT >= 33) DisposableEffect(view) {
            val back = OnBackInvokedCallback { focus.clearFocus() }
            val to = view.findOnBackInvokedDispatcher()
            to?.registerOnBackInvokedCallback(0, back)
            onDispose { to?.unregisterOnBackInvokedCallback(back) }
        }
        TextField(
            value,
            onChange,
            modifier.fillMaxWidth().onFocusChanged {
                if (it.isFocused != typing) {
                    typing = it.isFocused
                    panel?.type(typing)
                }
            },
            placeholder = { Text(hint, maxLines = 1, overflow = TextOverflow.Ellipsis) },
            leadingIcon = { Icon(painterResource(R.drawable.set_search), null) },
            trailingIcon = if (value.isEmpty()) null else {
                {
                    IconButton({ onChange("") }) { Icon(painterResource(R.drawable.dl_close), word("common-clear")) }
                }
            },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { onSearch() }),
            singleLine = true,
            shape = CircleShape,
            colors = TextFieldDefaults.colors(
                focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
                focusedIndicatorColor = Color.Transparent,
                unfocusedIndicatorColor = Color.Transparent,
            ),
        )
    }
}
