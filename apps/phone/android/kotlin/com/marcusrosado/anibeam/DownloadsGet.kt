package com.marcusrosado.anibeam

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.SuggestionChip
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** The search flow: a show and who has it, and the list of releases. */
internal object DownloadsGet {
    private class Show(o: JSONObject) : Said(o) {
        val title: String = o.getString("title")
        val facts: String = o.getString("facts")
        val poster: String = o.word("poster")
        val library: String = o.getString("library")
        val libraryLabel: String = o.getString("libraryLabel")
        val status: String = o.getString("status")
        val canPlan = o.getBoolean("canPlan")
        val rule: String = o.getString("rule")
        val ruleLine: String = o.getString("ruleLine")
        val ruleAsk: String = o.getString("ruleAsk")
        val busy = o.getBoolean("busy")
        val sources = o.getJSONArray("sources").each(::Source)
        val source = o.getInt("source")
        val rows = o.getJSONArray("rows").each(::Group)
        val dropped: String = o.getString("dropped")
        val plan: String = o.getString("plan")
        val detail: String = o.getString("planDetail")
        val go: String = o.getString("go")
        val canGo = o.getBoolean("canGo")
        val canFollow = o.getBoolean("canFollow")
        val follow = o.getBoolean("follow")
        val canRoll = o.getBoolean("canRoll")
        val rolling = o.getBoolean("rolling")
        val rollLine: String = o.getString("rollLine")
        val canReplace = o.getBoolean("canReplace")
        val replace = o.getBoolean("replace")
        val targets = o.getJSONArray("targets").let { a -> List(a.length(), a::getString) }
        val target = o.getInt("target")
    }

    @Immutable
    private class Source(o: JSONObject) : Said(o) {
        val name: String = o.getString("name")
        val state = o.getInt("state")
        val line: String = o.getString("line")
    }

    @Immutable
    private class Group(o: JSONObject) : Said(o) {
        val label: String = o.getString("label")
        val batch: String = o.getString("batch")
        val meta: String = o.getString("meta")
        val cubes: String = o.getString("cubes")
        val chosen = o.getBoolean("chosen")
    }

    private class Releases(o: JSONObject) : Said(o) {
        val title: String = o.getString("title")
        val count: String = o.getString("count")
        val all: String = o.getString("all")
        val bestFit = o.getBoolean("bestFit")
        val bestLine: String = o.getString("bestLine")
        val canUndo = o.getBoolean("canUndo")
        val groups = o.getJSONArray("groups").each { it.getString("label") to it.getInt("count") }
        val rows = o.getJSONArray("rows").each(::Release)
    }

    @Immutable
    private class Release(o: JSONObject) : Said(o) {
        val title: String = o.getString("title")
        val facts: String = o.getString("facts")
        val note: String = o.getString("note")
        val best = o.getBoolean("best")
        val onDisk = o.getBoolean("onDisk")
        val other: String = o.getString("other")
        val dead = o.getBoolean("dead")
    }

    private var show by mutableStateOf<Show?>(null)
    private var releases by mutableStateOf<Releases?>(null)

    fun show(o: JSONObject): () -> Unit = Show(o).let { { show = it } }

    fun releases(o: JSONObject): () -> Unit = Releases(o).let { { releases = it } }

    private fun send(what: String, a: Int = 0, b: Int = 0, words: String = "") = Downloads.act(what, a, b, 0, words)

    private val edge = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 24.dp)

    /** Back to where this was opened from, with what the last thing done said under it. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Top(title: String, note: String) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            FilledTonalIconButton({ Shell.backEnded(true) }, IconButtonDefaults.shapes(), colors = tonal()) {
                Icon(painterResource(R.drawable.set_arrow_back), word("dl-title"))
            }
            Column(Modifier.weight(1f)) {
                if (title.isNotEmpty()) Text(
                    title,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.headlineSmallEmphasized,
                )
                if (note.isNotEmpty()) Text(
                    note,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }

    private fun LazyListScope.said(find: Downloads.Find?) {
        if (find == null) return
        if (find.line.isNotEmpty()) item("line") { Quiet(find.line) }
        if (find.error.isNotEmpty()) item("error") { Trouble(find.error) }
    }

    /** A show: what it is, who has it, what the source picked has, and the plan at its foot. */
    @Composable
    fun ShowPage(find: Downloads.Find?) {
        val s = show ?: return
        val state = remember(s.title) { LazyListState() }
        Column(Modifier.fillMaxSize()) {
            LazyColumn(Modifier.weight(1f), state, edge, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                item("top") { Top("", "") }
                said(find)
                item("head") { Head(s) }
                if (s.rule.isNotEmpty()) item("rule") { Following(s) }
                item("where") { Section(word("find-where")) }
                item("sources") { if (s.sources.isEmpty()) NoSources() else Sources(s.sources, s.source) }
                if (s.rows.isNotEmpty()) {
                    item("has") { Section(word("find-has")) }
                    if (s.library.isNotEmpty()) item("library") {
                        Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp)) {
                            Text(
                                s.libraryLabel,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                style = MaterialTheme.typography.labelLarge,
                            )
                            Cells(s.library, true) {}
                        }
                    }
                    itemsIndexed(s.rows, contentType = { _, _ -> "group" }) { i, g -> Grouped(g, i) }
                }
                if (s.dropped.isNotEmpty()) item("dropped") { Quiet(s.dropped) }
                if (s.rows.isNotEmpty()) item("plan") { Options(s) }
            }
            if (s.rows.isNotEmpty()) Plan(s.plan, s.go, s.canGo && !s.busy)
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Head(s: Show) {
        Row(Modifier.padding(top = 4.dp), Arrangement.spacedBy(16.dp), Alignment.Bottom) {
            Poster(s.poster, "", Modifier.size(112.dp, 168.dp), RoundedCornerShape(24.dp))
            Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp)) {
                Text(
                    s.title,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.headlineSmallEmphasized,
                )
                Text(
                    s.facts,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                )
                if (s.library.isNotEmpty()) Cubes(s.library, 8.dp, 3.dp)
                if (s.status.isNotEmpty()) Tag(s.status, R.drawable.menu_bookmark, lit = true)
                if (s.canPlan) FilledTonalButton(
                    { send("plan") },
                    ButtonDefaults.shapes(),
                    contentPadding = ButtonDefaults.contentPaddingFor(40.dp, hasStartIcon = true),
                ) { Labelled(R.drawable.dl_bookmark_add, word("find-plan-to-watch")) }
            }
        }
    }

    @Composable
    private fun Labelled(icon: Int, text: String) {
        Icon(painterResource(icon), null, Modifier.size(20.dp))
        Text(text, Modifier.padding(start = 8.dp))
    }

    /** What its subscription took, and the way out of it, asked here first. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Following(s: Show) {
        var asking by remember(s.rule) { mutableStateOf(false) }
        val c = MaterialTheme.colorScheme
        Surface(Modifier.fillMaxWidth().padding(top = 8.dp), CardShape, c.secondaryContainer, c.onSecondaryContainer) {
            Column(Modifier.animateContentSize().padding(16.dp), Arrangement.spacedBy(8.dp)) {
                Text(
                    if (asking) s.ruleAsk else word("find-following"),
                    style = MaterialTheme.typography.titleMediumEmphasized,
                )
                Text(if (asking) word("find-unfollow-explain") else s.ruleLine, style = MaterialTheme.typography.bodyMedium)
                if (!asking) FilledTonalButton(
                    { asking = true }, ButtonDefaults.shapes(), enabled = !s.busy,
                    colors = ButtonDefaults.filledTonalButtonColors(c.surfaceContainerHighest, c.onSurface),
                ) { Text(word("find-stop-following")) }
                else {
                    val whole = Modifier.fillMaxWidth()
                    Button({ send("unfollow", 0) }, ButtonDefaults.shapes(), whole, !s.busy) { Text(word("find-stop-keep")) }
                    Button(
                        { send("unfollow", 1) }, ButtonDefaults.shapes(), whole, !s.busy,
                        colors = ButtonDefaults.buttonColors(toneOf(3), Color.Black),
                    ) { Text(word("find-stop-delete")) }
                    TextButton({ asking = false }, ButtonDefaults.shapes(), whole) { Text(word("common-cancel")) }
                }
            }
        }
    }

    @Composable
    private fun NoSources() {
        Column(Modifier.padding(horizontal = 4.dp), Arrangement.spacedBy(8.dp)) {
            Quiet(word("find-no-sites-title"))
            FilledTonalButton({ send("sites") }) { Text(word("find-open-more")) }
        }
    }

    /** Who to ask. Each says how that went, and the one being looked at is lit. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Sources(sources: List<Source>, open: Int) {
        Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
            sources.forEachIndexed { i, s ->
                SegmentedListItem(
                    selected = i == open,
                    onClick = { send("source", i) },
                    shapes = ListItemDefaults.segmentedShapes(i, sources.size),
                    colors = raised(),
                    leadingContent = { State(s.state) },
                    supportingContent = if (s.line.isEmpty()) null else {
                        {
                            Text(
                                s.line,
                                color = if (s.state == 3) toneOf(3) else Color.Unspecified,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    },
                ) { Text(s.name) }
            }
        }
    }

    /** Not asked, asking, answered or failed. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun State(state: Int) {
        Box(Modifier.size(28.dp), Alignment.Center) {
            when (state) {
                0 -> Spacer(Modifier.size(12.dp).border(2.dp, MaterialTheme.colorScheme.outline, CircleShape))
                1 -> LoadingIndicator(Modifier.size(28.dp))
                else -> Spacer(Modifier.size(12.dp).background(toneOf(if (state == 2) 4 else 3), CircleShape))
            }
        }
    }

    /** One group's releases. A tap takes them all, one on a cell just that episode. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Grouped(g: Group, i: Int) {
        val c = MaterialTheme.colorScheme
        val ground by animateColorAsState(if (g.chosen) c.secondaryContainer else c.surfaceContainerHigh)
        Surface(
            { send("row", i) },
            Modifier.fillMaxWidth().stacked(g.batch.isNotEmpty()),
            shape = CardShape,
            color = ground,
            contentColor = if (g.chosen) c.onSecondaryContainer else c.onSurface,
        ) {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(
                            g.label,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.titleMediumEmphasized,
                        )
                        Text(
                            g.meta,
                            color = if (g.chosen) c.onSecondaryContainer else c.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.bodySmall.figures(),
                        )
                    }
                    if (g.batch.isEmpty()) Tag(word("find-episodes-tag"))
                    else Tag(g.batch, R.drawable.dl_stacks, lit = true)
                }
                Cells(g.cubes, false) { send("cube", i, it) }
            }
        }
    }

    private class Turn(private var now: String) {
        private var was = now

        fun to(next: String): String {
            if (next != now) was = now
            now = next
            return was
        }
    }

    /**
     * A cell per episode, as wide as the row. A season's few are numbered and big enough for a
     * thumb, a long show's hundreds shrink. A picked one turns round.
     */
    @Composable
    private fun Cells(codes: String, library: Boolean, tap: (Int) -> Unit) {
        val look = LocalLook.current
        val c = MaterialTheme.colorScheme
        val few = codes.length <= 26
        val gap = if (few) 6.dp else 4.dp
        val least = if (few) 40.dp else if (codes.length <= 100) 30.dp else 18.dp
        val side: Density.(Int) -> Float = { width ->
            val across = perRow(width.toFloat(), least.toPx(), gap.toPx())
            (width - (across - 1) * gap.toPx()) / across
        }
        val measure = rememberTextMeasurer(0)
        val style = MaterialTheme.typography.labelLarge.figures()
        val numbers = remember(codes.length, style) {
            if (library || codes.length > 100) emptyList()
            else List(codes.length) { measure.measure("${it + 1}", style) }
        }
        // What each cell was, and how far it is to what it is.
        val turn = remember { Turn(codes) }
        val was = turn.to(codes)
        val way = remember(codes) { Animatable(if (was == codes) 1f else 0f) }
        LaunchedEffect(way) { way.animateTo(1f, spring(0.7f, 600f)) }
        val tapped by rememberUpdatedState(tap)
        val now by rememberUpdatedState(codes)
        Spacer(
            Modifier.fillMaxWidth().grid(codes.length, gap, side)
                .then(
                    if (library) Modifier else Modifier.pointerInput(codes.length) {
                        detectTapGestures { at ->
                            val step = side(size.width) + gap.toPx()
                            val across = perRow(size.width.toFloat(), step - gap.toPx(), gap.toPx())
                            val i = (at.y / step).toInt() * across + minOf((at.x / step).toInt(), across - 1)
                            if (i < now.length && now[i] != '0') tapped(i)
                        }
                    },
                )
                .drawBehind {
                    val one = side(size.width.toInt())
                    fun ground(code: Char) = when (code) {
                        '1' -> c.onSurface.copy(alpha = 0.1f)
                        '2' -> c.primary
                        '3' -> c.onSurface.copy(alpha = 0.05f)
                        '4' -> look.moving
                        else -> Color.Transparent
                    }
                    squares(codes.length, one, gap.toPx()) { i, at, _ ->
                        if (library) return@squares square(look, codes[i].digitToInt(), at, one)
                        val (a, b) = (was.getOrNull(i) ?: codes[i]) to codes[i]
                        val t = if (a == b) 1f else way.value
                        val flat = minOf(8.dp.toPx(), one / 4)
                        val round = { code: Char -> if (code == '2') one / 2 else flat }
                        val r = CornerRadius((round(a) + (round(b) - round(a)) * t).coerceIn(0f, one / 2))
                        drawRoundRect(lerp(ground(a), ground(b), t.coerceIn(0f, 1f)), at, Size(one, one), r)
                        if (b == '1') {
                            val line = 1.dp.toPx()
                            drawRoundRect(
                                c.onSurface.copy(alpha = 0.32f), at + Offset(line / 2, line / 2),
                                Size(one - line, one - line), r, Stroke(line),
                            )
                        }
                        val number = numbers.getOrNull(i)
                        if (number != null && one >= 28.dp.toPx()) drawText(
                            number,
                            when (b) {
                                '2' -> c.onPrimary
                                '4' -> Color.Black
                                '0' -> c.onSurface.copy(alpha = 0.32f)
                                else -> c.onSurfaceVariant
                            },
                            at + Offset((one - number.size.width) / 2, (one - number.size.height) / 2),
                        )
                    }
                },
        )
    }

    /** What else the plan can do, each only where it applies. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Options(s: Show) {
        val rows = buildList<@Composable (Int, Int) -> Unit> {
            if (s.targets.size > 1) add { i, of -> Target(s.targets, s.target, i, of) }
            if (s.canFollow) add { i, of -> Option(word("find-follow-new"), "", s.follow, i, of) { send("follow", it) } }
            if (s.canRoll) add { i, of -> Option(word("find-roll-title"), s.rollLine, s.rolling, i, of) { send("rolling", it) } }
            if (s.canReplace) add { i, of -> Option(word("find-replace"), "", s.replace, i, of) { send("replace", it) } }
            add { i, of ->
                SegmentedListItem(
                    onClick = { send("every") },
                    shapes = ListItemDefaults.segmentedShapes(i, of),
                    colors = raised(),
                    trailingContent = { Icon(painterResource(R.drawable.set_search), null) },
                ) { Text(word("find-every-release")) }
            }
        }
        Column(Modifier.padding(top = 16.dp), Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
            if (s.detail.isNotEmpty()) Quiet(s.detail, Modifier.padding(bottom = 8.dp))
            rows.forEachIndexed { i, row -> row(i, rows.size) }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Option(label: String, note: String, on: Boolean, i: Int, of: Int, set: (Int) -> Unit) {
        SegmentedListItem(
            onClick = { set(if (on) 0 else 1) },
            shapes = ListItemDefaults.segmentedShapes(i, of),
            colors = raised(),
            supportingContent = if (note.isEmpty()) null else {
                { Text(note) }
            },
            trailingContent = { Switch(on, null) },
        ) { Text(label) }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Target(targets: List<String>, picked: Int, i: Int, of: Int) {
        SegmentedListItem(
            shapes = ListItemDefaults.segmentedShapes(i, of),
            colors = raised(),
            supportingContent = { Targets(targets, picked, Modifier.padding(top = 4.dp)) },
        ) { Text(word("find-download-to")) }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Targets(targets: List<String>, picked: Int, modifier: Modifier = Modifier) =
        Connected(targets, picked, modifier.horizontalScroll(rememberScrollState())) { send("target", it) }

    /** A choice in one row. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    fun Connected(choices: List<String>, picked: Int, modifier: Modifier, pick: (Int) -> Unit) {
        val c = MaterialTheme.colorScheme
        Row(modifier, Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
            choices.forEachIndexed { i, choice ->
                ToggleButton(
                    checked = i == picked,
                    onCheckedChange = { pick(i) },
                    shapes = when (i) {
                        0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                        choices.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                        else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                    },
                    colors = ToggleButtonDefaults.colors(c.surfaceContainerHigh, c.onSurfaceVariant),
                ) { Text(choice, maxLines = 1) }
            }
        }
    }

    /** The plan and what it does, in view while the releases scroll. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Plan(plan: String, go: String, can: Boolean) = Foot {
        val line: @Composable (Modifier) -> Unit = {
            Text(plan, it, maxLines = 3, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium)
        }
        val get: @Composable (Modifier) -> Unit = {
            Button(
                { send("go") }, ButtonDefaults.shapes(), it, can,
                contentPadding = ButtonDefaults.contentPaddingFor(48.dp, hasStartIcon = true),
            ) { Labelled(R.drawable.menu_download, go) }
        }
        BoxWithConstraints {
            if (maxWidth > 520.dp) Row(
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                line(Modifier.weight(1f))
                get(Modifier)
            } else Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                line(Modifier.padding(horizontal = 4.dp))
                get(Modifier.fillMaxWidth())
            }
        }
    }

    @Composable
    private fun Foot(content: @Composable () -> Unit) {
        Surface(
            Modifier.fillMaxWidth(),
            RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
            MaterialTheme.colorScheme.surfaceContainerHighest,
        ) { Box(Modifier.padding(16.dp, 12.dp)) { content() } }
    }

    /** What a search of release names found, and the steps that narrow it. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    fun ReleasesPage(find: Downloads.Find?) {
        val r = releases ?: return
        val s = show
        val state = remember(r.title, r.rows.size, r.bestLine) { LazyListState() }
        var narrow by remember(r.title) { mutableStateOf("") }
        Column(Modifier.fillMaxSize().imePadding()) {
            LazyColumn(Modifier.weight(1f), state, edge, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                item("top") { Top(r.title, r.count) }
                said(find)
                if (r.bestFit || r.canUndo) item("steps") {
                    Row(Modifier.padding(top = 4.dp), Arrangement.spacedBy(8.dp)) {
                        val pad = ButtonDefaults.contentPaddingFor(40.dp, hasStartIcon = true)
                        if (r.bestFit) Button({ send("best") }, ButtonDefaults.shapes(), contentPadding = pad) {
                            Labelled(R.drawable.dl_auto_awesome, word("find-best-fit"))
                        }
                        if (r.canUndo) FilledTonalButton({ send("undo") }, ButtonDefaults.shapes(), contentPadding = pad) {
                            Labelled(R.drawable.dl_undo, word("find-back-step"))
                        }
                    }
                }
                if (r.bestLine.isNotEmpty()) item("best") { Quiet(r.bestLine) }
                if (r.groups.isNotEmpty()) item("groups") {
                    Row(Modifier.across(), Arrangement.spacedBy(8.dp)) {
                        r.groups.forEachIndexed { i, (label, count) ->
                            SuggestionChip({ send("group", i) }, {
                                Text(label)
                                Text(
                                    "$count",
                                    Modifier.padding(start = 6.dp),
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            })
                        }
                    }
                }
                item("narrow") {
                    Downloads.Field(narrow, word("find-narrow-placeholder"), onSearch = { send("narrow", words = narrow) }) {
                        narrow = it
                    }
                }
                if (s != null && s.targets.size > 1) item("targets") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Quiet(word("find-download-to"), Modifier.padding(end = 12.dp))
                        Targets(s.targets, s.target)
                    }
                }
                itemsIndexed(r.rows, contentType = { _, _ -> "release" }) { i, row -> Release(row, i) }
            }
            if (r.rows.isNotEmpty()) Foot {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilledTonalButton({ send("all") }, ButtonDefaults.shapes(), Modifier.weight(1f)) {
                        Text(r.all, maxLines = 1)
                    }
                    Button(
                        { send("subscribe") }, ButtonDefaults.shapes(), Modifier.weight(1f),
                        contentPadding = ButtonDefaults.contentPaddingFor(40.dp, hasStartIcon = true),
                    ) { Labelled(R.drawable.dl_rss_feed, word("find-subscribe")) }
                }
            }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Release(r: Release, i: Int) {
        val c = MaterialTheme.colorScheme
        Surface(
            Modifier.fillMaxWidth(), RoundedCornerShape(20.dp),
            if (r.best) c.secondaryContainer else c.surfaceContainerHigh,
            if (r.best) c.onSecondaryContainer else c.onSurface,
        ) {
            Column(Modifier.padding(start = 16.dp, end = 12.dp, top = 14.dp, bottom = 10.dp), Arrangement.spacedBy(6.dp)) {
                if (r.best || r.onDisk || r.other.isNotEmpty()) Row(
                    Modifier.horizontalScroll(rememberScrollState()),
                    Arrangement.spacedBy(6.dp),
                ) {
                    if (r.best) Tag(word("find-best-fit"), R.drawable.dl_auto_awesome, lit = true)
                    if (r.onDisk) Tag(word("find-on-disk"), dot = toneOf(4))
                    if (r.other.isNotEmpty()) Tag(r.other, dot = c.outline)
                }
                Text(r.title, style = MaterialTheme.typography.bodyMedium)
                if (r.note.isNotEmpty()) Text(r.note, color = toneOf(4), style = MaterialTheme.typography.bodySmall)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        r.facts,
                        Modifier.weight(1f),
                        color = if (r.dead) toneOf(3) else if (r.best) c.onSecondaryContainer else c.onSurfaceVariant,
                        style = MaterialTheme.typography.bodySmall.figures(),
                    )
                    FilledTonalButton(
                        { send("release", i) },
                        ButtonDefaults.shapes(),
                        contentPadding = ButtonDefaults.contentPaddingFor(40.dp, hasStartIcon = true),
                        colors = if (r.best) ButtonDefaults.buttonColors() else ButtonDefaults.filledTonalButtonColors(),
                    ) { Labelled(R.drawable.menu_download, word("find-get")) }
                }
            }
        }
    }
}
