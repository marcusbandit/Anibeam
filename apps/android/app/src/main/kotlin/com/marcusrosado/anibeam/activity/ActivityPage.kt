package com.marcusrosado.anibeam.activity

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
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
import androidx.compose.ui.platform.LocalContext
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
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.PageHead
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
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

/**
 * What Anibeam did, newest first: the core's own log in plain words, Everything or only
 * Problems, runs of the same line folded into one row. A tap opens a run or copies a line;
 * Copy takes every row shown, and Clear asks a second tap before it empties the log.
 */
@Composable
fun ActivityPage() {
    val core = LocalCore.current
    val model = viewModel { ActivityModel(core) }
    val load by model.page.collectAsStateWithLifecycle()
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val rows = (load as? Load.Ready)?.value?.rows.orEmpty()
    // Past midnight, the lines of the day before say their day
    val today by produceState(LocalDate.now()) {
        while (true) {
            delay(60_000)
            value = LocalDate.now()
        }
    }

    val head: @Composable () -> Unit = {
        PageHead(tr("more-activity"))
        Controls(model, rows, today)
    }
    val list: LazyListScope.() -> Unit = {
        when (val l = load) {
            Load.Waiting -> Unit
            is Load.Failed -> item { Empty(l.message) { QuietButton(tr("common-retry"), model::retry) } }
            is Load.Ready -> {
                if (l.value.rows.isEmpty()) {
                    item { Empty(tr(if (model.problems && l.value.any) "activity-no-problems" else "activity-nothing-yet")) }
                }
                items(l.value.rows, key = { it.key }) { r -> LogLine(r, today, model) }
            }
        }
        item { Spacer(Modifier.height(24.dp)) }
    }

    if (stacked(posture)) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = insets) {
            item { Column(Modifier.padding(horizontal = 16.dp)) { head() } }
            list()
        }
    } else {
        Panes(posture, insets, Modifier.fillMaxSize(), side = { pad ->
            Column(Modifier.fillMaxSize().padding(pad).padding(horizontal = 16.dp)) { head() }
        }) { pad ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = pad) {
                item { Spacer(Modifier.height(16.dp)) }
                list()
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Controls(model: ActivityModel, rows: List<LogRow>, today: LocalDate) {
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
    FlowRow(
        Modifier.fillMaxWidth().padding(bottom = Space.gap),
        horizontalArrangement = Arrangement.spacedBy(Space.gap),
        verticalArrangement = Arrangement.spacedBy(Space.gap),
    ) {
        Pill(tr("activity-everything"), !model.problems, { model.problems = false })
        Pill(tr("activity-problems"), model.problems, { model.problems = true })
        Spacer(Modifier.weight(1f))
        if (rows.isNotEmpty()) {
            QuietButton(tr(if (copied > 0) "activity-copied" else "common-copy"), {
                copy(context, rows.joinToString("\n") { line(it, today) })
                copied++
            })
            QuietButton(tr(if (armed > 0) "activity-clear-every-line" else "common-clear"), {
                if (armed > 0) {
                    armed = 0
                    model.clear()
                } else {
                    armed++
                }
            })
        }
    }
    model.failed?.let { Text(it, style = Type.body, color = Look.colors.red, modifier = Modifier.padding(bottom = Space.gap)) }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun LogLine(r: LogRow, today: LocalDate, model: ActivityModel) {
    val c = Look.colors
    val context = LocalContext.current
    val run = r.count > 1
    val tint = when (r.level) {
        2 -> c.red
        1 -> c.yellow
        else -> c.text
    }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = Space.touch)
            .combinedClickable(
                onClick = { if (run) model.toggle(r.key) else copy(context, line(r, today)) },
                onLongClick = { copy(context, line(r, today)) },
            )
            .padding(PaddingValues(horizontal = 16.dp, vertical = 6.dp)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(stamp(r.at, today = today), style = Type.ledger, color = c.dim)
        Spacer(Modifier.width(Space.grout))
        Text(r.msg, style = Type.body, color = tint, modifier = Modifier.weight(1f))
        if (run) {
            Spacer(Modifier.width(Space.gap))
            Text("×${r.count}", style = Type.ledger, color = c.dim) // i18n: none
        }
        r.fold?.let { key ->
            Spacer(Modifier.width(Space.gap))
            QuietButton(tr("activity-fold"), { model.toggle(key) })
        }
    }
}
