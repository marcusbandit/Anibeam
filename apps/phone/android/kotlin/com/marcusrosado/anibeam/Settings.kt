package com.marcusrosado.anibeam

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.util.LruCache
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.ceil
import kotlin.math.roundToInt

/**
 * More's pages, as lists of rows Slint describes (`own.slint`, #1698). The index is one pane
 * and the section picked another, side by side on a wide screen. What is done to a row goes
 * back through [Shell.act].
 */
internal object Settings {
    private class Row(o: JSONObject) {
        val id = o.optInt("id", -1)
        val kind: String = o.getString("kind")
        val label: String = o.optString("label")
        val value: String = o.optString("value")
        val on = o.optBoolean("on")
        val switch = o.has("on")
        val warn = o.optBoolean("warn")
        val secret = o.optBoolean("secret")

        /** Said beside the label: a score, "18+", "×3". */
        val tag: String = if (o.isNull("tag")) "" else o.optString("tag")
        val actions = o.optJSONArray("actions")?.let(::rows) ?: emptyList()
        val poster: String = if (o.isNull("poster")) "" else o.optString("poster")
        val seen = o.optJSONArray("seen")?.let { a -> List(a.length(), a::getInt) } ?: emptyList()
        val at = o.optDouble("at", 0.0).toFloat()
        val low = o.optDouble("low", 0.0).toFloat()
        val high = o.optDouble("high", 1.0).toFloat()

        /** The step between two numbers a slider stops at. */
        val step = o.optDouble("step", 0.0).toFloat().let { if (it > 0f) it else 1f }
        val options = o.optJSONArray("options")?.let { a -> List(a.length(), a::getString) } ?: emptyList()
        val colour = Color(o.optLong("colour"))
        val colours = o.optJSONArray("colours")?.let { a -> List(a.length()) { Color(a.getLong(it)) } } ?: emptyList()

        /** It stands between the cards, not in one. */
        val bare = kind == "Buttons" || kind == "Choice" && label.isEmpty()
        val icon = when (o.optString("glyph")) {
            "Person" -> R.drawable.set_person
            "Download" -> R.drawable.menu_download
            "Stream" -> R.drawable.set_smart_display
            "Captions" -> R.drawable.set_closed_caption
            "Sites" -> R.drawable.set_public
            "Wifi" -> R.drawable.set_wifi
            "Computer" -> R.drawable.set_computer
            "Icon" -> R.drawable.set_palette
            "Stats" -> R.drawable.set_monitoring
            "Data" -> R.drawable.set_database
            "Look" -> R.drawable.set_tune
            "Words" -> R.drawable.set_translate
            "Activity" -> R.drawable.set_history
            "About" -> R.drawable.set_info
            else -> 0
        }
    }

    private class Page(o: JSONObject) {
        val shown = o.getBoolean("shown")
        val x = o.getInt("x")
        val y = o.getInt("y")
        val width = o.getInt("width")
        val height = o.getInt("height")
        val title: String = o.getString("title")
        val back = o.getBoolean("back")
        val lit: String = o.getString("lit")
        val open = o.getInt("open")
        val search: String = o.getString("search")
        val found = rows(o.getJSONArray("found"))

        val preview: Boolean
        val typing: Boolean

        /** Every row on a line of its own, the first of a group with the group's label. */
        val lines: List<Line>

        init {
            val rows = rows(o.getJSONArray("rows"))
            preview = rows.any { it.kind == "Preview" }
            typing = rows.any { it.kind == "Field" }
            val keys = mutableSetOf<Int>()
            lines = buildList {
                var label = ""
                var group = mutableListOf<Row>()
                fun end(head: String) {
                    var first = 0
                    group.forEachIndexed { i, row ->
                        if (row.bare) first = i + 1
                        val last = (i..<group.size).firstOrNull { group[it].bare } ?: group.size
                        val key = if (row.id > 0 && keys.add(row.id)) row.id else -1 - size
                        add(Line(key, row, label, i, i - first, last - first))
                    }
                    label = head
                    group = mutableListOf()
                }
                for (row in rows) when (row.kind) {
                    "Head" -> end(row.label)
                    "Preview" -> {}
                    else -> group += row
                }
                end("")
            }
        }
    }

    /** A row, `at` in its group, and `i` of the `of` in its card. */
    private class Line(val key: Int, val row: Row, val head: String, val at: Int, val i: Int, val of: Int)

    private fun rows(a: JSONArray) = List(a.length()) { Row(a.getJSONObject(it)) }

    private val pages = arrayOf(mutableStateOf<Page?>(null), mutableStateOf<Page?>(null))
    private val panels = arrayOfNulls<Panel>(2)

    private val posters = LruCache<String, ImageBitmap>(60)

    /** What the subtitles look like, as mpv drew them. */
    internal var preview by mutableStateOf<ImageBitmap?>(null)

    fun show(activity: Activity, json: String) {
        val o = JSONObject(json)
        val next = Page(o)
        val i = o.getInt("pane")
        activity.runOnUiThread {
            pages[i].value = next
            if (panels[i]?.activity !== activity) {
                panels[i]?.close()
                panels[i] = Panel(activity, "Anibeam settings $i") {
                    Shell.Themed { pages[i].value?.let { key(it.title) { Page(it) } } }
                }
            }
            panels[i]?.place(next.x, next.y, next.width, next.height, next.shown, next.typing)
        }
    }

    private fun act(row: Row, at: Float = 0f, words: String = "") = Shell.act(row.id, at, words)

    @OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Page(p: Page) {
        val bar = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
        val none = WindowInsets(0, 0, 0, 0)
        val list = rememberLazyListState()
        var searching by remember { mutableStateOf(false) }
        // The setting the search landed on, for as long as it is lit.
        var lit by remember { mutableIntStateOf(0) }
        LaunchedEffect(p.lit) {
            val line = p.lines.indexOfFirst { it.row.label == p.lit || it.at == 0 && it.head == p.lit }
            if (p.lit.isEmpty() || line < 0) return@LaunchedEffect
            lit = p.lines[line].key
            list.animateScrollToItem(line)
            delay(1600)
            lit = 0
        }
        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
            Scaffold(
                Modifier.nestedScroll(bar.nestedScrollConnection).graphicsLayer {
                    val scale = 1f - 0.06f * Shell.way
                    scaleX = scale
                    scaleY = scale
                },
                contentWindowInsets = none,
                topBar = {
                    LargeFlexibleTopAppBar(
                        title = { Text(p.title) },
                        navigationIcon = {
                            if (p.back) IconButton(onClick = { Shell.backEnded(true) }) {
                                Icon(painterResource(R.drawable.set_arrow_back), null)
                            }
                        },
                        actions = {
                            if (p.search.isNotEmpty()) IconButton(onClick = { searching = true }) {
                                Icon(painterResource(R.drawable.set_search), p.search)
                            }
                        },
                        windowInsets = none,
                        scrollBehavior = bar,
                    )
                },
            ) { space ->
                Column(Modifier.fillMaxSize().padding(space).imePadding()) {
                    if (p.preview) Preview(with(LocalDensity.current) { (p.height * 0.4f).toDp() })
                    LazyColumn(
                        Modifier.weight(1f),
                        list,
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp),
                    ) {
                        items(p.lines.size, { p.lines[it].key }) { Item(p.lines[it], p.lines[it].key == lit || p.open >= 0 && p.lines[it].row.id == p.open) }
                    }
                }
            }
        }
        if (searching) Search(p) { searching = false }
    }

    @Composable
    private fun Preview(most: Dp) {
        val drawn = preview ?: return
        Image(
            drawn,
            null,
            Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp).heightIn(max = most).fillMaxWidth().wrapContentWidth()
                .aspectRatio(drawn.width / drawn.height.toFloat())
                .clip(MaterialTheme.shapes.large),
        )
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Item(line: Line, lit: Boolean) {
        val row = line.row
        val shapes = ListItemDefaults.segmentedShapes(line.i, line.of)
        val colours = MaterialTheme.colorScheme
        val ground by animateColorAsState(if (lit) colours.secondaryContainer else colours.surfaceContainerHigh)
        Column(Modifier.padding(top = if (line.at == 0) 16.dp else ListItemDefaults.SegmentedGap)) {
            if (line.at == 0 && line.head.isNotEmpty()) Text(
                line.head,
                Modifier.padding(start = 16.dp, bottom = 8.dp),
                color = colours.primary,
                style = MaterialTheme.typography.titleSmall,
            )
            if (row.bare) return@Column if (row.kind == "Buttons") Buttons(row) else Choice(row)
            val content: (@Composable () -> Unit)? = when (row.kind) {
                "Slider" -> { { Number(row) } }
                "Choice" -> { { Choice(row) } }
                "Field" -> { { Typing(row) } }
                "Colour" -> { { Paint(row) } }
                "Icons" -> { { Icons(row) } }
                "Site" -> { { Site(row) } }
                "Show" -> { { Show(row) } }
                "Log" -> { { Logged(row) } }
                else -> null
            }
            if (content == null) Line(row, shapes, ground)
            else Surface(Modifier.fillMaxWidth(), shapes.shape, ground, content = content)
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Line(
        row: Row,
        shapes: ListItemShapes,
        ground: Color,
    ) {
        var asking by remember { mutableStateOf(false) }
        val tap = {
            when (row.kind) {
                "Toggle" -> act(row, if (row.on) 0f else 1f)
                "Ask" -> asking = true
                else -> act(row)
            }
        }
        SegmentedListItem(
            onClick = tap,
            shapes = shapes,
            enabled = row.kind != "Fact",
            colors = ListItemDefaults.segmentedColors(
                containerColor = ground,
                disabledContainerColor = ground,
                disabledContentColor = MaterialTheme.colorScheme.onSurface,
                disabledSupportingContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
            ),
            leadingContent = when {
                row.icon != 0 -> {
                    { Icon(painterResource(row.icon), null) }
                }
                row.colours.size == 3 -> {
                    { Sample(row.colours) }
                }
                else -> null
            },
            trailingContent = when {
                row.kind == "Toggle" -> {
                    { Switch(row.on, onCheckedChange = null) }
                }
                row.warn -> {
                    { Box(Modifier.size(8.dp).background(MaterialTheme.colorScheme.error, CircleShape)) }
                }
                row.on -> {
                    { Icon(painterResource(R.drawable.menu_check), null) }
                }
                else -> null
            },
            supportingContent = if (row.value.isEmpty()) null else {
                { Text(row.value) }
            },
        ) { Text(row.label) }
        if (asking) Question(row) { asking = false }
    }

    /** A number picked on a slider, sent on at each step. */
    @Composable
    private fun Number(row: Row) {
        fun stepped(v: Float) = row.low + ((v - row.low) / row.step).roundToInt() * row.step
        // Where the finger has it, until what was sent comes back.
        var held by remember { mutableStateOf<Float?>(null) }
        var dragging by remember { mutableStateOf(false) }
        LaunchedEffect(row.at) { if (!dragging) held = null }
        val at = held ?: row.at
        Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp)) {
            Row {
                Text(row.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                Text(
                    row.options.getOrNull(at.roundToInt()) ?: row.value,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Slider(
                at,
                onValueChange = {
                    val before = stepped(at)
                    dragging = true
                    held = it
                    if (stepped(it) != before) act(row, stepped(it))
                },
                onValueChangeFinished = {
                    dragging = false
                    held = held?.let(::stepped)
                },
                valueRange = row.low..row.high,
                steps = (row.options.size - 2).coerceAtLeast(0),
            )
        }
    }

    /** Side by side when every option fits on the one line, and a list otherwise. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Choice(row: Row) {
        val measurer = rememberTextMeasurer()
        val style = MaterialTheme.typography.labelLarge
        val longest = with(LocalDensity.current) {
            row.options.maxOf { measurer.measure(it, style).size.width }.toDp()
        }
        val picked = row.at.roundToInt()
        BoxWithConstraints {
            val edge = if (row.bare) 0.dp else 16.dp
            val each = (maxWidth - edge * 2) / row.options.size - ButtonGroupDefaults.ConnectedSpaceBetween
            if (longest + 32.dp <= each) Column(Modifier.padding(edge)) {
                if (row.label.isNotEmpty()) {
                    Text(row.label, style = MaterialTheme.typography.bodyLarge)
                    Spacer(Modifier.height(12.dp))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                    row.options.forEachIndexed { i, option ->
                        ToggleButton(
                            checked = i == picked,
                            onCheckedChange = { act(row, i.toFloat()) },
                            modifier = Modifier.weight(1f),
                            shapes = when (i) {
                                0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                                row.options.lastIndex -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                                else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                            },
                            contentPadding = PaddingValues(horizontal = 12.dp),
                        ) { Text(option, maxLines = 1, style = style) }
                    }
                }
            } else Column(Modifier.padding(top = 16.dp, bottom = 8.dp).selectableGroup()) {
                Text(row.label, Modifier.padding(horizontal = 16.dp), style = MaterialTheme.typography.bodyLarge)
                Spacer(Modifier.height(8.dp))
                row.options.forEachIndexed { i, option ->
                    Row(
                        Modifier.fillMaxWidth()
                            .selectable(i == picked, role = Role.RadioButton) { act(row, i.toFloat()) }
                            .heightIn(min = 48.dp).padding(horizontal = 16.dp),
                        Arrangement.spacedBy(16.dp),
                        Alignment.CenterVertically,
                    ) {
                        RadioButton(i == picked, onClick = null)
                        Text(option, style = MaterialTheme.typography.bodyLarge)
                    }
                }
            }
        }
    }

    /** Typed in place. What comes back is what was sent, unless it changed somewhere else. */
    @Composable
    private fun Typing(row: Row) {
        var words by rememberSaveable { mutableStateOf(row.value) }
        val sent = remember { mutableListOf<String>() }
        LaunchedEffect(row.value) {
            val i = sent.indexOf(row.value)
            if (i >= 0) sent.subList(0, i + 1).clear()
            else if (!row.secret) words = row.value
        }
        OutlinedTextField(
            words,
            {
                words = it
                sent += it
                act(row, words = it)
            },
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 12.dp),
            label = { Text(row.label) },
            placeholder = row.options.firstOrNull()?.let { { Text(it) } },
            isError = row.warn,
            singleLine = true,
            visualTransformation = if (row.secret) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(
                autoCorrectEnabled = false,
                keyboardType = if (row.secret) KeyboardType.Password else KeyboardType.Uri,
            ),
        )
    }

    @Composable
    private fun Buttons(row: Row) {
        val focus = LocalFocusManager.current
        Row(
            Modifier.fillMaxWidth().padding(vertical = 12.dp),
            Arrangement.spacedBy(8.dp, Alignment.End),
        ) {
            row.options.forEachIndexed { i, label ->
                val tap = {
                    focus.clearFocus()
                    Shell.act(row.id + i, 0f, "")
                }
                if (i == row.options.lastIndex) Button(tap, enabled = !row.on) { Text(label) }
                else OutlinedButton(tap, enabled = !row.on) { Text(label) }
            }
        }
    }

    /** A colour, with the picker under it once it is tapped. */
    @Composable
    private fun Paint(row: Row) {
        var open by rememberSaveable { mutableStateOf(false) }
        val view = remember { BringIntoViewRequester() }
        val scope = rememberCoroutineScope()
        val tap: () -> Unit = {
            open = !open
            if (open) scope.launch {
                delay(350)
                view.bringIntoView()
            }
        }
        Column(Modifier.bringIntoViewRequester(view)) {
            Row(
                Modifier.fillMaxWidth().clickable(onClick = tap).padding(16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(row.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                Box(
                    Modifier.size(32.dp).background(row.colour, CircleShape)
                        .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape),
                )
            }
            AnimatedVisibility(open) { Picker(row) }
        }
    }

    @Composable
    private fun Picker(row: Row) {
        fun parts(c: Color) = FloatArray(3).also { android.graphics.Color.colorToHSV(c.toArgb(), it) }
        var hsv by remember { mutableStateOf(parts(row.colour)) }
        // Black and grey have no hue, so what is picked here stays as picked.
        LaunchedEffect(row.colour) {
            if (android.graphics.Color.HSVToColor(hsv) != row.colour.toArgb()) hsv = parts(row.colour)
        }
        fun pick(next: FloatArray) {
            hsv = next
            act(row, words = "#%06X".format(android.graphics.Color.HSVToColor(next) and 0xFFFFFF))
        }
        val hue = Color.hsv(hsv[0].coerceIn(0f, 360f), 1f, 1f)
        Column(
            Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            Box(
                Modifier.fillMaxWidth().height(160.dp).clip(MaterialTheme.shapes.medium)
                    .background(Brush.horizontalGradient(listOf(Color.White, hue)))
                    .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
                    .held { x, y -> pick(floatArrayOf(hsv[0], x, 1f - y)) }
                    .drawBehind { knob(Offset(hsv[1] * size.width, (1f - hsv[2]) * size.height)) },
            )
            Box(
                Modifier.fillMaxWidth().height(32.dp).clip(CircleShape)
                    .background(Brush.horizontalGradient(List(7) { Color.hsv(it * 60f, 1f, 1f) }))
                    .held { x, _ -> pick(floatArrayOf(x * 360f, hsv[1], hsv[2])) }
                    .drawBehind { knob(Offset(hsv[0] / 360f * size.width, size.height / 2)) },
            )
        }
    }

    private fun DrawScope.knob(at: Offset) {
        val r = 10.dp.toPx()
        val inside = Offset(at.x.coerceIn(r, size.width - r), at.y.coerceIn(r, size.height - r))
        drawCircle(Color.Black, r, inside, style = Stroke(4.dp.toPx()))
        drawCircle(Color.White, r, inside, style = Stroke(2.dp.toPx()))
    }

    /** Where in it the finger is, 0 to 1 both ways, kept from the list around it. */
    @Composable
    private fun Modifier.held(at: (Float, Float) -> Unit): Modifier {
        val now by rememberUpdatedState(at)
        return pointerInput(Unit) {
            awaitEachGesture {
                var finger: PointerInputChange? = awaitFirstDown()
                while (finger != null && finger.pressed) {
                    finger.consume()
                    val (x, y) = finger.position
                    now((x / size.width).coerceIn(0f, 1f), (y / size.height).coerceIn(0f, 1f))
                    val id = finger.id
                    finger = awaitPointerEvent().changes.firstOrNull { it.id == id }
                }
            }
        }
    }

    /** The launcher icons as the launcher shows them. */
    @Composable
    private fun Icons(row: Row) {
        val context = LocalContext.current
        val icons = remember {
            listOf(R.mipmap.ic_launcher, R.mipmap.ic_launcher_dark, R.mipmap.ic_launcher_line).map {
                val drawn = Bitmap.createBitmap(192, 192, Bitmap.Config.ARGB_8888)
                context.getDrawable(it)?.run {
                    setBounds(0, 0, 192, 192)
                    draw(Canvas(drawn))
                }
                drawn.asImageBitmap()
            }
        }
        Column(Modifier.padding(16.dp)) {
            Text(row.label, style = MaterialTheme.typography.bodyLarge)
            Spacer(Modifier.height(12.dp))
            Row(Modifier.fillMaxWidth().selectableGroup()) {
                icons.forEachIndexed { i, icon ->
                    val picked = i == row.at.roundToInt()
                    Column(
                        Modifier.weight(1f).clip(MaterialTheme.shapes.large)
                            .background(if (picked) MaterialTheme.colorScheme.secondaryContainer else Color.Transparent)
                            .selectable(picked, role = Role.RadioButton) { act(row, i.toFloat()) }
                            .padding(vertical = 12.dp),
                        Arrangement.spacedBy(8.dp),
                        Alignment.CenterHorizontally,
                    ) {
                        Image(icon, null, Modifier.size(56.dp))
                        Text(row.options[i], style = MaterialTheme.typography.labelLarge)
                    }
                }
            }
        }
    }

    /** A theme's ground, with its text and its accent on it. */
    @Composable
    private fun Sample(colours: List<Color>) {
        Row(
            Modifier.size(48.dp, 32.dp)
                .background(colours[0], CircleShape)
                .border(1.dp, MaterialTheme.colorScheme.outlineVariant, CircleShape),
            Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
            Alignment.CenterVertically,
        ) {
            colours.drop(1).forEach { Box(Modifier.size(12.dp).background(it, CircleShape)) }
        }
    }

    /** A site or a source list, with what can be done to it under it once it is tapped. */
    @Composable
    private fun Site(row: Row) {
        var open by remember { mutableStateOf(false) }
        Column(Modifier.clickable(row.actions.isNotEmpty()) { open = !open }) {
            Row(
                Modifier.fillMaxWidth().padding(16.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(row.label, style = MaterialTheme.typography.bodyLarge)
                        if (row.tag.isNotEmpty()) Text(
                            row.tag,
                            color = MaterialTheme.colorScheme.error,
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                    Text(
                        row.value,
                        color = if (row.warn) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                if (row.options.isNotEmpty()) Button({ act(row) }) { Text(row.options[0]) }
                else if (row.switch) Switch(row.on, { act(row, if (it) 1f else 0f) })
            }
            AnimatedVisibility(open && row.actions.isNotEmpty()) {
                FlowRow(
                    Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 12.dp),
                    Arrangement.spacedBy(8.dp),
                ) {
                    row.actions.forEach {
                        OutlinedButton({
                            open = false
                            act(it)
                        }) { Text(it.label) }
                    }
                }
            }
        }
    }

    /** A show's day: its poster, what happened and how far it got. */
    @Composable
    private fun Show(row: Row) {
        val poster by produceState<ImageBitmap?>(posters.get(row.poster), row.poster) {
            if (value == null && row.poster.isNotEmpty()) value = withContext(Dispatchers.IO) {
                BitmapFactory.decodeFile(row.poster, BitmapFactory.Options().apply { inSampleSize = 2 })?.asImageBitmap()
            }?.also { posters.put(row.poster, it) }
        }
        val colours = MaterialTheme.colorScheme
        Row(Modifier.clickable { act(row) }.padding(12.dp), Arrangement.spacedBy(16.dp)) {
            Box(Modifier.size(52.dp, 78.dp).clip(MaterialTheme.shapes.small).background(colours.surfaceVariant)) {
                poster?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
            }
            Column(
                Modifier.weight(1f).heightIn(min = 78.dp),
                Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        row.label,
                        Modifier.weight(1f),
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        style = MaterialTheme.typography.bodyLarge,
                    )
                    if (row.tag.isNotEmpty()) Text("\u2605 ${row.tag}", color = colours.primary)
                }
                Text(row.value, color = colours.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
                if (row.seen.isNotEmpty() && row.high > 0) Spacer(
                    Modifier.padding(top = 6.dp).fillMaxWidth().height(4.dp).drawBehind {
                        episodes(row, colours.primary, colours.onSurface)
                    },
                )
            }
        }
    }

    /** The episodes seen before, this day's and the rest, some to a cell in a long show. */
    private fun DrawScope.episodes(row: Row, seen: Color, rest: Color) {
        val fold = ceil(row.high / 40).toInt().coerceAtLeast(1)
        val cells = ceil(row.high / fold).toInt()
        val gap = 2.dp.toPx()
        val wide = (size.width + gap) / cells - gap
        repeat(cells) { i ->
            val these = i * fold + 1..(i + 1) * fold
            drawRoundRect(
                when {
                    row.seen.any { it in these } -> seen
                    these.first <= row.seen.last() -> seen.copy(alpha = 0.45f)
                    else -> rest.copy(alpha = 0.14f)
                },
                Offset(i * (wide + gap), 0f),
                Size(wide, size.height),
                CornerRadius(size.height / 2),
            )
        }
    }

    @Composable
    private fun Logged(row: Row) {
        val colours = MaterialTheme.colorScheme
        Column(Modifier.fillMaxWidth().clickable { act(row) }.padding(horizontal = 16.dp, vertical = 10.dp)) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                Text(row.value, color = colours.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
                Text(row.tag, color = colours.primary, style = MaterialTheme.typography.labelMedium)
            }
            Text(
                row.label,
                color = if (row.warn) colours.error else colours.onSurface,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }

    @Composable
    private fun Question(row: Row, done: () -> Unit) {
        AlertDialog(
            onDismissRequest = done,
            title = { Text(row.options[0]) },
            confirmButton = {
                TextButton(onClick = {
                    act(row)
                    done()
                }) { Text(row.options[1], color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = { TextButton(onClick = done) { Text(row.options[2]) } },
        )
    }

    /** Every setting by name, over the whole screen as Android's own Settings does it. */
    @OptIn(ExperimentalMaterial3Api::class)
    @Composable
    private fun Search(p: Page, done: () -> Unit) {
        var query by remember { mutableStateOf("") }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        LaunchedEffect(query) { Shell.act(99, 0f, query) }
        Dialog(done, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
            Surface(Modifier.fillMaxSize()) {
                Column(Modifier.safeDrawingPadding()) {
                    SearchBarDefaults.InputField(
                        query = query,
                        onQueryChange = { query = it },
                        onSearch = {},
                        expanded = true,
                        onExpandedChange = { if (!it) done() },
                        modifier = Modifier.fillMaxWidth().focusRequester(focus),
                        placeholder = { Text(p.search) },
                        leadingIcon = {
                            IconButton(onClick = done) { Icon(painterResource(R.drawable.set_arrow_back), null) }
                        },
                    )
                    LazyColumn(contentPadding = PaddingValues(horizontal = 16.dp)) {
                        items(p.found.size) { i ->
                            Box(Modifier.padding(bottom = ListItemDefaults.SegmentedGap)) {
                                Found(p.found[i], i, p.found.size, done)
                            }
                        }
                    }
                }
            }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Found(row: Row, i: Int, of: Int, done: () -> Unit) {
        SegmentedListItem(
            onClick = {
                act(row)
                done()
            },
            shapes = ListItemDefaults.segmentedShapes(i, of),
            colors = ListItemDefaults.segmentedColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            ),
            supportingContent = { Text(row.value) },
        ) { Text(row.label) }
    }
}
