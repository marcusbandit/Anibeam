package com.marcusrosado.anibeam.activity

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.schedule.Clocks
import com.marcusrosado.anibeam.schedule.dateOf
import com.marcusrosado.anibeam.ui.parts.Busy
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Trouble
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

/** A line of the log, or a folded run of identical ones (`views/activity.rs`). */
@Immutable
@Serializable
data class LogRow(val key: Long, val at: Long, val level: Int = 0, val msg: String, val count: Int = 1, val fold: Long? = null)

@Immutable
@Serializable
data class Log(val rows: List<LogRow> = emptyList(), val any: Boolean = false)

@Serializable
data class ActivityAsk(val problems: Boolean, val open: List<Long>)

class ActivityModel(private val core: Core) : ViewModel() {
    var problems by mutableStateOf(false)
    var open by mutableStateOf(emptySet<Long>())
        private set
    private var attempt by mutableIntStateOf(0)

    fun retry() {
        attempt++
    }

    fun toggle(run: Long) {
        open = if (run in open) open - run else open + run
    }

    /** Why Clear did not work, until the next try. */
    var failed by mutableStateOf<String?>(null)
        private set

    /** The log, read again as lines come, at most twice a second. */
    @OptIn(ExperimentalCoroutinesApi::class)
    val page: StateFlow<Load<Log>> = snapshotFlow { Triple(attempt, problems, open) }
        .flatMapLatest { (_, p, o) ->
            // Progress and torrent reads come several times a second and are never lines
            core.says.filter { it is Said.Event && !it.plain.isNullOrEmpty() }.map { }.onStart { emit(Unit) }.conflate()
                .transform {
                    emit(
                        try {
                            Load.Ready(core.view<ActivityAsk, Log>("activity", ActivityAsk(p, o.toList())))
                        } catch (e: CoreException) {
                            Load.Failed(e.message)
                        },
                    )
                    delay(500)
                }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    fun clear() {
        viewModelScope.launch {
            failed = try {
                core.call<Unit>("ClearEvents")
                null
            } catch (e: CoreException) {
                e.message
            }
            open = emptySet()
            attempt++
        }
    }
}

/** A strftime pattern from the catalog (`activity-time-today`) as java.time reads it. */
internal fun strf(p: String): String {
    val out = StringBuilder()
    val lit = StringBuilder()
    fun flush() {
        if (lit.isNotEmpty()) out.append('\'').append(lit.toString().replace("'", "''")).append('\'')
        lit.clear()
    }
    var i = 0
    while (i < p.length) {
        if (p[i] != '%' || i + 1 >= p.length) {
            lit.append(p[i++])
            continue
        }
        var j = i + 1
        val pad = p[j] != '-'
        if (!pad) j++
        val f = when (p.getOrNull(j)) {
            'H' -> if (pad) "HH" else "H"
            'k' -> "H"
            'l' -> "h"
            'I' -> if (pad) "hh" else "h"
            'M' -> "mm"
            'S' -> "ss"
            'p' -> "a"
            'd' -> if (pad) "dd" else "d"
            'e' -> "d"
            'm' -> if (pad) "MM" else "M"
            'b' -> "MMM"
            'B' -> "MMMM"
            'a' -> "EEE"
            'A' -> "EEEE"
            'Y' -> "yyyy"
            'y' -> "yy"
            '%' -> { lit.append('%'); null }
            // Kept as written, so a pattern this does not know shows where it went wrong
            else -> { lit.append(p, i, (j + 1).coerceAtMost(p.length)); null }
        }
        if (f != null) {
            flush()
            out.append(f)
        }
        i = j + 1
    }
    flush()
    return out.toString()
}

/** Today's lines say the time; older ones the day too, so yesterday's error does not read as fresh. */
internal fun stamp(at: Long, zone: ZoneId = ZoneId.systemDefault(), today: LocalDate = LocalDate.now(zone)): String {
    val t = Instant.ofEpochSecond(at).atZone(zone)
    val id = if (t.toLocalDate() == today) "activity-time-today" else "activity-time-other"
    return DateTimeFormatter.ofPattern(strf(tr(id)), Locale.getDefault()).format(t)
}

/** A row as one line of text, for Copy. */
internal fun line(r: LogRow, today: LocalDate = LocalDate.now()): String =
    stamp(r.at, today = today) + "  " + r.msg + if (r.count > 1) "  ×${r.count}" else "" // i18n: none

private fun copy(context: Context, text: String) {
    context.getSystemService(ClipboardManager::class.java)?.setPrimaryClip(ClipData.newPlainText(tr("more-activity"), text))
}

/** A line's time of day alone, under the heading that names its day. */
private fun clockOf(at: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    DateTimeFormatter.ofPattern(strf(tr("activity-time-today")), Locale.getDefault()).format(Instant.ofEpochSecond(at).atZone(zone))

/**
 * What Anibeam did, newest first: the core's own log in plain words, Everything or only
 * Problems, a day under each heading and runs of the same line folded into one row. A tap
 * opens a run or copies a line; Copy takes every row shown, and Clear asks a second tap before
 * it empties the log.
 */
@Composable
fun ActivityPage() {
    val core = LocalCore.current
    val model = viewModel { ActivityModel(core) }
    val load by model.page.collectAsStateWithLifecycle()
    val rows = (load as? Load.Ready)?.value?.rows.orEmpty()
    // Past midnight, the lines of the day before say their day
    val today by produceState(LocalDate.now()) {
        while (true) {
            delay(60_000)
            value = LocalDate.now()
        }
    }
    val context = LocalContext.current
    val locale = LocalConfiguration.current.locales[0]
    val clocks = remember(locale) { Clocks(locale, DateFormat.is24HourFormat(context), ZoneId.systemDefault()) }
    val days = remember(rows) { rows.groupBy { dateOf(it.at, clocks.zone) }.toList() }

    PageFrame(tr("more-activity"), actions = { Actions(model, rows, today) }) {
        val posture = LocalPosture.current
        val insets = LocalPageInsets.current
        val list: LazyListScope.() -> Unit = {
            when (val l = load) {
                Load.Waiting -> item("wait", "wait") { Busy() } // i18n: none
                is Load.Failed -> item("failed", "failed") { Trouble(l, model::retry) } // i18n: none
                is Load.Ready -> {
                    if (l.value.rows.isEmpty()) {
                        item("empty", "empty") { Empty(tr(if (model.problems && l.value.any) "activity-no-problems" else "activity-nothing-yet")) } // i18n: none
                    }
                    days.forEach { (date, lines) ->
                        stickyHeader("d${date.toEpochDay()}", "head") { DayHead(clocks.day(date, today)) } // i18n: none
                        itemsIndexed(lines, { _, r -> r.key }, { _, _ -> "line" }) { i, r -> LogLine(r, i, lines.size, today, model) } // i18n: none
                    }
                }
            }
        }
        if (stacked(posture)) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = insets.plus(PaddingValues(16.dp, 0.dp, 16.dp, 24.dp))) {
                item("kinds", "kinds") { Filters(model) } // i18n: none
                list()
            }
        } else {
            Panes(posture, insets, Modifier.fillMaxSize(), side = { pad ->
                Column(Modifier.fillMaxSize().padding(pad).padding(horizontal = 16.dp)) { Filters(model) }
            }) { pad ->
                LazyColumn(Modifier.fillMaxSize(), contentPadding = pad.plus(PaddingValues(16.dp, 0.dp, 16.dp, 24.dp))) { list() }
            }
        }
    }
}

/** Copy every row shown, and Clear, which asks a second tap before it empties the log. */
@Composable
private fun Actions(model: ActivityModel, rows: List<LogRow>, today: LocalDate) {
    val context = LocalContext.current
    var copied by remember { mutableIntStateOf(0) }
    var armed by remember { mutableIntStateOf(0) }
    LaunchedEffect(copied) {
        if (copied > 0) {
            delay(1_500)
            copied = 0
        }
    }
    LaunchedEffect(armed) {
        if (armed > 0) {
            delay(3_000)
            armed = 0
        }
    }
    if (rows.isEmpty()) return
    TextButton({
        copy(context, rows.joinToString("\n") { line(it, today) })
        copied++
    }, Modifier.heightIn(min = 48.dp)) { Text(tr(if (copied > 0) "activity-copied" else "common-copy"), maxLines = 1) }
    TextButton(
        {
            if (armed > 0) {
                armed = 0
                model.clear()
            } else {
                armed++
            }
        },
        Modifier.heightIn(min = 48.dp).padding(end = 4.dp),
        colors = if (armed > 0) ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error) else ButtonDefaults.textButtonColors(),
    ) { Text(tr(if (armed > 0) "activity-clear-every-line" else "common-clear"), maxLines = 1) }
}

@Composable
private fun Filters(model: ActivityModel) {
    Column(Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Pill(tr("activity-everything"), !model.problems, { model.problems = false })
            Pill(tr("activity-problems"), model.problems, { model.problems = true })
        }
        model.failed?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error) }
    }
}

@Composable
private fun DayHead(text: String) {
    Text(
        text,
        Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surface).padding(start = 8.dp, top = 16.dp, bottom = 8.dp).semantics { heading() },
        style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

/** One row of a day's group: its time, its words in the colour of how bad it was, and a run's count. */
@Composable
private fun LogLine(r: LogRow, at: Int, of: Int, today: LocalDate, model: ActivityModel) {
    val c = MaterialTheme.colorScheme
    val context = LocalContext.current
    val run = r.count > 1
    val tint = when (r.level) {
        2 -> c.error
        1 -> MaterialTheme.marks.yellow
        else -> c.onSurface
    }
    SegmentedListItem(
        onClick = { if (run) model.toggle(r.key) else copy(context, line(r, today)) },
        shapes = ListItemDefaults.segmentedShapes(at, of),
        // A shade up from the page, so a day's rows read as one group
        colors = ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
        modifier = Modifier.padding(bottom = if (at < of - 1) ListItemDefaults.SegmentedGap else 0.dp),
        onLongClick = { copy(context, line(r, today)) },
        verticalAlignment = Alignment.CenterVertically,
        overlineContent = { Text(clockOf(r.at)) },
        trailingContent = if (run || r.fold != null) ({
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                if (run) Text("×${r.count}", style = MaterialTheme.typography.labelLarge, color = c.onSurfaceVariant) // i18n: none
                r.fold?.let { key -> QuietButton(tr("activity-fold"), { model.toggle(key) }) }
            }
        }) else null,
    ) { Text(r.msg, color = tint) }
}
