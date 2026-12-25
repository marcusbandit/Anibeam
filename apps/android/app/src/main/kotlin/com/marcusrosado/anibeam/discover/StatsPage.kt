package com.marcusrosado.anibeam.discover

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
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
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.PageBar
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Trouble
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import java.text.NumberFormat
import java.time.LocalDate
import java.time.ZoneId
import kotlin.math.roundToInt
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.transform

/** The thirteen local midnights that open each month of [year] and the next January, and the offset of its first day. */
internal fun statsAsk(year: Int, zone: ZoneId = ZoneId.systemDefault()): StatsAsk {
    val first = LocalDate.of(year, 1, 1)
    val starts = (0L..12L).map { first.plusMonths(it).atStartOfDay(zone).toEpochSecond() }
    val offset = zone.rules.getOffset(first.atStartOfDay(zone).toInstant()).totalSeconds
    return StatsAsk(year, offset, starts)
}

class StatsModel(private val core: Core, first: Int) : ViewModel() {
    var year by mutableIntStateOf(if (first > 0) first else LocalDate.now().year)
    private var attempt by mutableIntStateOf(0)

    fun retry() {
        attempt++
    }

    /** The year, read again once a burst of finished episodes settles, as the desktop reads it. */
    @OptIn(ExperimentalCoroutinesApi::class, FlowPreview::class)
    val page: StateFlow<Load<Year>> = snapshotFlow { attempt to year }
        .flatMapLatest { (_, y) ->
            core.says.filter { it is Said.Series }.debounce(1_500).map { }.onStart { emit(Unit) }.conflate()
                .transform {
                    emit(
                        try {
                            Load.Ready(core.view<StatsAsk, Year>("discover-stats", statsAsk(y)))
                        } catch (e: CoreException) {
                            Load.Failed.of(e)
                        },
                    )
                }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)
}

/** Hours from minutes, whole from ten up, as the desktop rounds them. */
private fun hours(minutes: Long): Double {
    val h = minutes / 60.0
    return if (h >= 10) h.roundToInt().toDouble() else (h * 10).roundToInt() / 10.0
}

private fun num(n: Double): String = NumberFormat.getInstance().apply { maximumFractionDigits = 1 }.format(n)

private val MONTHS = listOf("jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec") // i18n: none

/** A season the core names by its code, "Fall 2025", said in the app's language. */
private fun seasonName(name: String): String {
    val parts = name.split(" ")
    return if (parts.size == 2) tr("airing-season", "season" to parts[0], "year" to parts[1]) else name
}

/**
 * A year of watching, a step in from the lists: the four big numbers, the months, the scores,
 * the genres, studios and seasons, and the shows watched most. Upright on a phone it is one
 * column; with room, or across a seam, the numbers and the rankings each get a pane.
 */
@Composable
fun StatsPage(first: Int) {
    val core = LocalCore.current
    // The year picked outlives the process, as the desktop keeps it in the page's props
    var picked by rememberSaveable { mutableIntStateOf(first) }
    val model = viewModel { StatsModel(core, picked) }
    val load by model.page.collectAsStateWithLifecycle()
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val read = (load as? Load.Ready)?.value

    val head: @Composable () -> Unit = {
        PageBar(tr("stats-title"))
        Years(read, model.year) { model.year = it; picked = it }
    }
    val body: @Composable (Boolean) -> Unit = { side ->
        when (val l = load) {
            Load.Waiting -> Unit
            is Load.Failed -> Trouble(l, model::retry)
            is Load.Ready -> {
                val y = l.value
                when {
                    y.years.isEmpty() -> if (side) NoYear()
                    side -> Numbers(y)
                    else -> Rankings(y)
                }
            }
        }
    }

    if (stacked(posture)) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(insets).padding(horizontal = 16.dp)) {
            head()
            body(true)
            if (read?.years?.isNotEmpty() == true) {
                Spacer(Modifier.height(28.dp))
                body(false)
            }
            Spacer(Modifier.height(24.dp))
        }
    } else {
        Panes(posture, insets, Modifier.fillMaxSize(), side = { pad ->
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(pad).padding(horizontal = 16.dp)) {
                head()
                body(true)
                Spacer(Modifier.height(24.dp))
            }
        }) { pad ->
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(pad).padding(horizontal = 16.dp)) {
                Spacer(Modifier.height(16.dp))
                body(false)
                Spacer(Modifier.height(24.dp))
            }
        }
    }
}

/** The years to pick from, once there is more than one. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Years(read: Year?, year: Int, pick: (Int) -> Unit) {
    val choices = read?.choices.orEmpty()
    if (choices.size <= 1) return
    FlowRow(
        Modifier.padding(bottom = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        choices.forEach { y -> Pill(y.toString(), y == year, { pick(y) }) }
    }
}

@Composable
private fun NoYear() {
    val nav = LocalNav.current
    Empty(tr("stats-empty-title"), Modifier.padding(top = 32.dp)) {
        QuietButton(tr("stats-open-library"), { nav.go(Tab.Library) })
    }
}

/** The four big numbers, the months and the scores. */
@Composable
private fun Numbers(y: Year) {
    val cells = listOf(
        num(hours(y.minutes)) to tr("stats-hours-watched"),
        y.episodes.toString() to tr("stats-episodes-label", "count" to y.episodes),
        y.seriesCompleted.toString() to tr("stats-series-finished"),
        (y.busiest?.let { tr("stats-month-${MONTHS[it]}") } ?: tr("stats-none")) to tr("stats-busiest-month"),
    )
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        cells.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { (value, label) -> Figure(value, label, Modifier.weight(1f)) }
            }
        }
    }
    Spacer(Modifier.height(28.dp))
    Heading(tr("stats-by-month"))
    Bars(
        y.months.map { it.minutes.toFloat() },
        (1..12).map { tr("stats-month-letter-$it") },
        (0..11).map { i ->
            val h = tr("stats-month-hours", "hours" to num(hours(y.months.getOrNull(i)?.minutes ?: 0)))
            tr("common-join-comma", "a" to tr("stats-month-${MONTHS[i]}"), "b" to h)
        },
    )
    if (y.scores.any { it.series > 0 }) {
        Spacer(Modifier.height(28.dp))
        Heading(tr("stats-score-distribution"))
        val counts = (1..10).map { s -> y.scores.firstOrNull { it.score == s }?.series ?: 0 }
        Bars(counts.map { it.toFloat() }, (1..10).map { it.toString() }, (1..10).map { s -> tr("common-join-comma", "a" to s, "b" to counts[s - 1]) })
        y.averageScore?.let {
            Text(tr("stats-average-score", "score" to num(it)), Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun Figure(value: String, label: String, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Column(modifier.clip(MaterialTheme.shapes.large).background(c.surfaceContainerHighest).padding(16.dp)) {
        Text(value, style = MaterialTheme.typography.titleLarge, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(label, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun Heading(text: String) {
    Text(text, Modifier.padding(bottom = 12.dp).semantics { heading() }, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
}

/** A bar for each value, its label under it; the tallest fills the height. */
@Composable
private fun Bars(values: List<Float>, labels: List<String>, said: List<String>) {
    val c = MaterialTheme.colorScheme
    val most = values.maxOrNull()?.takeIf { it > 0f } ?: 1f
    Row(Modifier.fillMaxWidth().height(120.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        values.forEachIndexed { i, v ->
            Column(
                Modifier.weight(1f).fillMaxHeight().semantics { contentDescription = said[i] },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Bottom,
            ) {
                Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.BottomCenter) {
                    val share = v / most
                    if (share > 0f) Box(
                        Modifier.fillMaxWidth().fillMaxHeight(share.coerceAtLeast(0.03f)).clip(MaterialTheme.shapes.extraSmall)
                            .background(if (v == most) c.primary else c.outlineVariant),
                    )
                }
                Text(labels[i], Modifier.padding(top = 4.dp), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant, maxLines = 1, textAlign = TextAlign.Center)
            }
        }
    }
}

/** The genres, studios and seasons ranked, and the shows watched most. */
@Composable
private fun Rankings(y: Year) {
    val nav = LocalNav.current
    if (y.topSeries.isNotEmpty()) {
        Heading(tr("stats-most-watched"))
        LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            items(y.topSeries, { it.series }) { s ->
                Column(Modifier.width(104.dp).clip(MaterialTheme.shapes.medium).clickable { nav.open(Route.Show(s.series)) }) {
                    Poster(s.poster)
                    Spacer(Modifier.height(4.dp))
                    Text(s.title, style = MaterialTheme.typography.bodySmall.copy(color = MaterialTheme.colorScheme.onSurface), maxLines = 2, minLines = 2, overflow = TextOverflow.Ellipsis)
                    Text(tr("stats-ranked-episodes", "count" to s.episodes), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                }
            }
        }
        Spacer(Modifier.height(28.dp))
    }
    Ranked(tr("stats-top-genres"), y.genres) { it }
    Ranked(tr("stats-top-studios"), y.studios) { it }
    Ranked(tr("stats-seasons-watched"), y.seasons, ::seasonName)
}

/** A ranked list, each row with its episodes and a bar for its share of the first. */
@Composable
private fun Ranked(title: String, rows: List<StatCount>, name: (String) -> String) {
    if (rows.isEmpty()) return
    val c = MaterialTheme.colorScheme
    val most = rows.maxOf { it.episodes }.coerceAtLeast(1)
    Heading(title)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        rows.take(5).forEach { r ->
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(name(r.name), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(tr("stats-ranked-episodes", "count" to r.episodes), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
                }
                Spacer(Modifier.height(4.dp))
                Box(Modifier.fillMaxWidth().height(4.dp).clip(MaterialTheme.shapes.extraSmall).background(c.outlineVariant)) {
                    Box(Modifier.fillMaxWidth(r.episodes.toFloat() / most).fillMaxHeight().clip(MaterialTheme.shapes.extraSmall).background(c.primary))
                }
            }
        }
    }
    Spacer(Modifier.height(28.dp))
}
