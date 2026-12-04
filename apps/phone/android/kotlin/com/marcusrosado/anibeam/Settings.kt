package com.marcusrosado.anibeam

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.json.JSONArray
import org.json.JSONObject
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
        val label: String = o.getString("label")
        val value: String = o.optString("value")
        val on = o.optBoolean("on")
        val warn = o.optBoolean("warn")
        val at = o.optDouble("at", 0.0).toFloat()
        val low = o.optDouble("low", 0.0).toFloat()
        val high = o.optDouble("high", 1.0).toFloat()
        val options = o.optJSONArray("options")?.let { a -> List(a.length(), a::getString) } ?: emptyList()
        val colours = o.optJSONArray("colours")?.let { a -> List(a.length()) { Color(a.getLong(it)) } } ?: emptyList()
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
        val search: String = o.getString("search")
        val found = rows(o.getJSONArray("found"))

        /** Each group with the label over it, if it has one. */
        val groups: List<Pair<String, List<Row>>> = buildList {
            var label = ""
            var group = mutableListOf<Row>()
            fun end() {
                if (group.isNotEmpty()) add(label to group)
                group = mutableListOf()
            }
            for (row in rows(o.getJSONArray("rows"))) {
                if (row.kind == "Head") {
                    end()
                    label = row.label
                } else {
                    group += row
                }
            }
            end()
        }
    }

    private fun rows(a: JSONArray) = List(a.length()) { Row(a.getJSONObject(it)) }

    private val pages = arrayOf(mutableStateOf<Page?>(null), mutableStateOf<Page?>(null))
    private val panels = arrayOfNulls<Panel>(2)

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
            panels[i]?.place(next.x, next.y, next.width, next.height, next.shown)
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
        LaunchedEffect(p.lit) {
            val at = p.groups.indexOfFirst { (label, rows) ->
                label == p.lit || rows.any { it.label == p.lit }
            }
            if (p.lit.isNotEmpty() && at > 0) list.animateScrollToItem(at)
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
                LazyColumn(
                    Modifier.fillMaxSize().padding(space),
                    list,
                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp),
                ) {
                    items(p.groups.size) { i -> Group(p.groups[i].first, p.groups[i].second) }
                }
            }
        }
        if (searching) Search(p) { searching = false }
    }

    @Composable
    private fun Group(label: String, rows: List<Row>) {
        Column(
            Modifier.padding(top = 16.dp),
            verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
        ) {
            if (label.isNotEmpty()) Text(
                label,
                Modifier.padding(start = 16.dp, bottom = 8.dp),
                color = MaterialTheme.colorScheme.primary,
                style = MaterialTheme.typography.titleSmall,
            )
            rows.forEachIndexed { i, row -> Item(row, i, rows.size) }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Item(row: Row, i: Int, of: Int) {
        val shapes = ListItemDefaults.segmentedShapes(i, of)
        val ground = MaterialTheme.colorScheme.surfaceContainerHigh
        when {
            row.kind == "Slider" -> Surface(Modifier.fillMaxWidth(), shapes.shape, ground) { Number(row) }
            row.kind == "Swatches" -> Surface(Modifier.fillMaxWidth(), shapes.shape, ground) { Swatches(row) }
            row.kind == "Choice" -> Surface(Modifier.fillMaxWidth(), shapes.shape, ground) { Choice(row) }
            else -> Line(row, shapes, ground)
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
                "Field", "Ask" -> asking = true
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
        if (asking && row.kind == "Ask") Question(row) { asking = false }
        else if (asking) Typing(row) { asking = false }
    }

    /** A number picked on a slider, sent on at each whole step. */
    @Composable
    private fun Number(row: Row) {
        var at by remember(row.at) { mutableFloatStateOf(row.at) }
        Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 4.dp)) {
            Row {
                Text(row.label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
                Text(row.value, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Slider(
                at,
                onValueChange = {
                    val before = at.roundToInt()
                    at = it
                    if (it.roundToInt() != before) act(row, it.roundToInt().toFloat())
                },
                valueRange = row.low..row.high,
            )
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Choice(row: Row) {
        Column(Modifier.padding(16.dp)) {
            Text(row.label, style = MaterialTheme.typography.bodyLarge)
            Spacer(Modifier.height(12.dp))
            // A long list of words does not fit side by side.
            val lines = if (row.options.size > 3) row.options.indices.chunked(3) else listOf(row.options.indices.toList())
            lines.forEach { line ->
                Row(horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                    line.forEach { i ->
                        ToggleButton(
                            checked = i == row.at.roundToInt(),
                            onCheckedChange = { act(row, i.toFloat()) },
                            modifier = Modifier.weight(1f),
                            shapes = when (i) {
                                line.first() -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                                line.last() -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                                else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                            },
                        ) { Text(row.options[i], maxLines = 1) }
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

    @Composable
    private fun Swatches(row: Row) {
        Column(Modifier.padding(16.dp)) {
            Text(row.label, style = MaterialTheme.typography.bodyLarge)
            Spacer(Modifier.height(12.dp))
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                row.colours.forEachIndexed { i, colour ->
                    val picked = i == row.at.roundToInt()
                    Box(
                        Modifier.size(40.dp).clip(CircleShape)
                            .border(2.dp, if (picked) MaterialTheme.colorScheme.onSurface else Color.Transparent, CircleShape)
                            .clickable { act(row, i.toFloat()) }
                            .padding(5.dp)
                            .background(colour, CircleShape),
                    )
                }
            }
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

    @Composable
    private fun Typing(row: Row, done: () -> Unit) {
        var words by remember { mutableStateOf(row.value) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        AlertDialog(
            onDismissRequest = done,
            title = { Text(row.label) },
            text = {
                OutlinedTextField(
                    words,
                    { words = it },
                    Modifier.focusRequester(focus),
                    placeholder = { Text(row.options[2]) },
                    singleLine = true,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    act(row, words = words.trim())
                    done()
                }) { Text(row.options[0]) }
            },
            dismissButton = { TextButton(onClick = done) { Text(row.options[1]) } },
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
