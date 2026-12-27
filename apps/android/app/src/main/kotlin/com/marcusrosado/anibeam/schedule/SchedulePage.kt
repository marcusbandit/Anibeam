package com.marcusrosado.anibeam.schedule

import android.Manifest
import android.os.Build
import android.text.format.DateFormat
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Badge
import androidx.compose.material3.Card
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Busy
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Trouble
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

/** What airs when: a week or a month of days, and every episode on its day. */
@Composable
fun SchedulePage() {
    val core = LocalCore.current
    val nav = LocalNav.current
    val model = viewModel { ScheduleModel(core) }
    val load by model.page.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val locale = LocalConfiguration.current.locales[0]
    val clocks = remember(locale) { Clocks(locale, DateFormat.is24HourFormat(context), ZoneId.systemDefault()) }
    val clock = rememberTick(load)
    val today = dateOf(clock.now, clocks.zone)
    val shown = (load as? Load.Ready)?.value
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val rows = remember(shown, today) { shown?.let { lay(it, today) } }
    var jumping by remember { mutableStateOf(false) }

    fun open(show: Schedule.Show) {
        when {
            show.id != 0L -> nav.open(Route.Show(show.id))
            show.anilist != 0L -> nav.open(Route.Listing(show.anilist))
        }
    }

    // A day picked moves the list to it; the list scrolled by hand moves the pick
    fun jump(date: LocalDate) {
        model.goTo(date)
        // The board follows the day by itself; the list, not on screen, catches up when Days comes back
        if (model.board && model.pick.period.span == Span.Week) return
        val at = rows?.takeIf { date in it.pick.period }?.heads?.get(date) ?: return
        scope.launch {
            jumping = true
            try { list.animateScrollToItem(at) } finally { jumping = false }
        }
    }
    LaunchedEffect(rows?.pick, model.board) {
        val r = rows ?: return@LaunchedEffect
        if (model.board && r.pick.period.span == Span.Week) return@LaunchedEffect
        r.heads[model.day]?.let { list.scrollToItem(it) } ?: list.scrollToItem(0)
    }
    LaunchedEffect(rows) {
        val r = rows ?: return@LaunchedEffect
        snapshotFlow { list.firstVisibleItemIndex }.distinctUntilChanged().collect { i ->
            if (!jumping && list.isScrollInProgress) r.dateAt(i)?.let { model.day = it }
        }
    }

    PageFrame(tr("nav-schedule"), actions = { Bell() }) {
        val posture = LocalPosture.current
        Panes(posture, LocalPageInsets.current, Modifier.fillMaxSize(), side = { pad ->
            Column(
                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(pad).padding(horizontal = 16.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                // The board is offered unfolded; once on, it stays whatever the phone does, so a fold never swaps the page
                Controls(model, clocks, today, posture.wide || model.board, ::jump)
                val counts = remember(shown, model.pick) { shown?.takeIf { it.pick == model.pick }?.let { counts(it) } }
                if (model.pick.period.span == Span.Week) WeekStrip(model.pick.period, model.day, today, counts, clocks, ::jump)
                else MonthGrid(model.pick.period, model.day, today, counts, clocks, ::jump)
                val next = shown?.schedule?.let { s -> s.next?.let { n -> s.shows.getOrNull(n.show)?.let { Line.Next(it, n) } } }
                if (next != null && next.item.at > clock.now) NextUp(next, clocks, clock) { show -> open(show) }
                Spacer(Modifier.height(8.dp))
            }
        }) { pad ->
            val get = { show: Schedule.Show -> nav.open(Route.Downloads(show.query ?: show.title)) }
            val play = { show: Schedule.Show, item: Schedule.Item ->
                scope.launch {
                    val file = model.file(show.id, item)
                    if (file != null) nav.open(Route.Player(file)) else nav.open(Route.Show(show.id))
                }
                Unit
            }
            val week = shown?.takeIf { model.board && it.pick == model.pick && it.pick.period.span == Span.Week }
            if (week != null) WeekBoard(week, model.day, today, pad, clocks, clock, ::open, play)
            else DayList(load, rows, list, pad, clocks, clock, today, model.pick.all, open = ::open, get = get, play = play, retry = model::retry, jump = ::jump)
        }
    }
}

/** The switch for a notification when an episode of a followed show can be played. */
@Composable
private fun Bell() {
    val context = LocalContext.current
    var on by remember { mutableStateOf(ScheduleNotify.on(context)) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        on = granted
        ScheduleNotify.set(context, granted)
    }
    IconToggleButton(on, { want ->
        if (want && !ScheduleNotify.allowed(context) && Build.VERSION.SDK_INT >= 33) {
            ask.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
            on = want
            ScheduleNotify.set(context, want)
        }
    }, Modifier.size(48.dp)) {
        Icon(painterResource(if (on) R.drawable.ic_bell else R.drawable.ic_bell_off), tr("schedule-notify"), Modifier.size(22.dp))
    }
}

/** Unix seconds now, ticking each second inside the last hour of a countdown and each half minute otherwise. */
@Stable
class Tick(start: Long) {
    var now by mutableLongStateOf(start)
}

@Composable
private fun rememberTick(load: Load<Shown>): Tick {
    val tick = remember { Tick(System.currentTimeMillis() / 1000) }
    val next = (load as? Load.Ready)?.value?.schedule?.next?.at
    LaunchedEffect(next) {
        while (true) {
            tick.now = System.currentTimeMillis() / 1000
            val left = (next ?: Long.MAX_VALUE) - tick.now
            delay(if (left in 0..3_600) 1_000 else 30_000)
        }
    }
    return tick
}

@Composable
private fun Controls(model: ScheduleModel, clocks: Clocks, today: LocalDate, boardable: Boolean, jump: (LocalDate) -> Unit) {
    val pick = model.pick
    Choices(listOf(false to tr("schedule-mine"), true to tr("schedule-everything")), pick.all, model::everything, Modifier.fillMaxWidth())
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
        Choices(listOf(Span.Week to tr("cal-week"), Span.Month to tr("schedule-month")), pick.period.span, model::span, Modifier.weight(1f))
        if (boardable && pick.period.span == Span.Week) {
            Choices(listOf(false to tr("cal-days"), true to tr("schedule-board")), model.board, { model.board = it }, Modifier.weight(1f))
        }
    }
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            clocks.month(if (pick.period.span == Span.Month) pick.period.month.atDay(1) else model.day),
            Modifier.weight(1f).padding(start = 4.dp).semantics { heading() },
            style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        if (today !in pick.period || model.day != today) {
            TextButton({ jump(today) }, Modifier.heightIn(min = 48.dp)) { Text(tr("cal-today"), maxLines = 1) }
        }
        // Nothing over the page sets a content colour, so the glyphs take the text's
        IconTap(R.drawable.ic_chevron_left, tr("feed-earlier"), { model.move(-1) }, tint = MaterialTheme.colorScheme.onSurface)
        IconTap(R.drawable.ic_chevron_right, tr("schedule-later"), { model.move(1) }, tint = MaterialTheme.colorScheme.onSurface)
    }
}

/** How many episodes air each day, and how many of them are the person's own. */
@Immutable
data class Count(val all: Int, val mine: Int)

private fun counts(shown: Shown): Map<LocalDate, Count> {
    val dates = shown.pick.period.dates
    return dates.indices.associate { i ->
        val day = shown.schedule.days.getOrNull(i).orEmpty()
        dates[i] to Count(day.size, day.count { shown.schedule.shows.getOrNull(it.show)?.mine == true })
    }
}

/** A day with episodes: a dot, in the accent when one of them is the person's own. */
@Composable
private fun Mark(count: Count?, on: Boolean) {
    val c = MaterialTheme.colorScheme
    if (count == null || count.all == 0) {
        Spacer(Modifier.size(6.dp))
        return
    }
    val mine = count.mine > 0
    Badge(containerColor = if (on) c.onPrimary.copy(alpha = if (mine) 1f else 0.6f) else if (mine) c.primary else c.outline)
}

/**
 * One day of the calendar, a surface to pick. The picked day is filled with the accent and
 * today is ringed by it.
 */
@Composable
private fun DayCell(
    date: LocalDate,
    on: Boolean,
    today: LocalDate,
    inside: Boolean,
    count: Count?,
    label: String,
    height: Dp,
    pick: (LocalDate) -> Unit,
    modifier: Modifier = Modifier,
    weekday: String? = null,
) {
    val c = MaterialTheme.colorScheme
    val here = date == today
    Surface(
        selected = on,
        onClick = { pick(date) },
        modifier = modifier.height(height).semantics { contentDescription = label },
        shape = CircleShape,
        color = if (on) c.primary else Color.Transparent,
        contentColor = when {
            on -> c.onPrimary
            here -> c.primary
            !inside -> c.outline
            date < today -> c.onSurfaceVariant
            else -> c.onSurface
        },
        border = if (here && !on) BorderStroke(1.dp, c.primary) else null,
    ) {
        Column(Modifier.fillMaxSize(), Arrangement.spacedBy(3.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
            if (weekday != null) Text(weekday, style = MaterialTheme.typography.labelMedium, maxLines = 1)
            Text(
                "${date.dayOfMonth}", // i18n: none
                style = if (here || on) MaterialTheme.typography.titleSmall else MaterialTheme.typography.bodyMedium,
            )
            Mark(count, on)
        }
    }
}

@Composable
private fun WeekStrip(
    period: Period, day: LocalDate, today: LocalDate, counts: Map<LocalDate, Count>?, clocks: Clocks, pick: (LocalDate) -> Unit,
) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        period.dates.forEach { date ->
            DayCell(
                date, date == day, today, true, counts?.get(date), clocks.day(date, today), 76.dp, pick,
                Modifier.weight(1f), weekday = clocks.weekdayShort(date),
            )
        }
    }
}

@Composable
private fun MonthGrid(
    period: Period, day: LocalDate, today: LocalDate, counts: Map<LocalDate, Count>?, clocks: Clocks, pick: (LocalDate) -> Unit,
) {
    val c = MaterialTheme.colorScheme
    val month = period.month.month
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
            period.dates.take(7).forEach {
                Text(
                    clocks.weekdayShort(it), Modifier.weight(1f).padding(vertical = 4.dp),
                    style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant, textAlign = TextAlign.Center, maxLines = 1,
                )
            }
        }
        period.dates.chunked(7).forEach { week ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
                week.forEach { date ->
                    DayCell(date, date == day, today, date.month == month, counts?.get(date), clocks.day(date, today), 48.dp, pick, Modifier.weight(1f))
                }
            }
        }
    }
}

/** The list's rows, worked out once a read: what each line is, and where each day starts. */
@Immutable
class Rows(val pick: Pick, val lines: List<Line>, val heads: Map<LocalDate, Int>) {
    fun dateAt(index: Int): LocalDate? {
        var best: LocalDate? = null
        for ((date, at) in heads) if (at <= index && (best == null || at > heads.getValue(best))) best = date
        return best
    }
}

@Immutable
sealed interface Line {
    val key: Any

    data class Next(val show: Schedule.Show, val item: Schedule.Item) : Line {
        override val key get() = "next" // i18n: none
    }

    data class Head(val date: LocalDate, val count: Int) : Line {
        override val key get() = date.toEpochDay()
    }

    /** A day with nothing on it, and the next day of the period that has something, with its first show. */
    data class Quiet(val date: LocalDate, val next: LocalDate? = null, val title: String? = null) : Line {
        override val key get() = "q${date.toEpochDay()}" // i18n: none
    }

    /** An episode, the [at]th of the [of] its day holds, so the day's rows group as one. */
    data class Episode(val show: Schedule.Show, val item: Schedule.Item, val at: Int = 0, val of: Int = 1) : Line {
        override val key get() = "${item.show} ${item.episode} ${item.at}" // i18n: none
    }
}

/** A week shows every day; a month only its own days that hold something, and today. */
private fun lay(shown: Shown, today: LocalDate): Rows {
    val s = shown.schedule
    val lines = ArrayList<Line>()
    val heads = HashMap<LocalDate, Int>()
    val period = shown.pick.period
    val month = if (period.span == Span.Month) period.month.month else null
    val dates = period.dates
    period.dates.forEachIndexed { i, date ->
        val day = s.days.getOrNull(i).orEmpty()
        if (month != null && (date.month != month || (day.isEmpty() && date != today))) return@forEachIndexed
        heads[date] = lines.size
        lines += Line.Head(date, day.size)
        if (day.isEmpty()) {
            // An empty day points at the next one with something, as the Slint calendar does
            val at = (i + 1 until dates.size).firstOrNull { s.days.getOrNull(it).orEmpty().isNotEmpty() }
            val first = at?.let { s.days[it].first() }?.let { s.shows.getOrNull(it.show) }
            lines += Line.Quiet(date, at?.let { dates[it] }, first?.title)
        }
        val known = day.mapNotNull { item -> s.shows.getOrNull(item.show)?.let { it to item } }
        known.forEachIndexed { k, (show, item) -> lines += Line.Episode(show, item, k, known.size) }
    }
    return Rows(shown.pick, lines, heads)
}

@Composable
private fun DayList(
    load: Load<Shown>,
    rows: Rows?,
    list: LazyListState,
    pad: PaddingValues,
    clocks: Clocks,
    clock: Tick,
    today: LocalDate,
    all: Boolean,
    open: (Schedule.Show) -> Unit,
    get: (Schedule.Show) -> Unit,
    play: (Schedule.Show, Schedule.Item) -> Unit,
    retry: () -> Unit,
    jump: (LocalDate) -> Unit,
) {
    val c = MaterialTheme.colorScheme
    if (load is Load.Failed) {
        Box(Modifier.fillMaxSize().padding(pad)) { Trouble(load, retry) }
        return
    }
    LazyColumn(
        Modifier.fillMaxSize(),
        list,
        PaddingValues(
            start = pad.calculateStartPadding(LayoutDirection.Ltr) + 16.dp,
            end = pad.calculateEndPadding(LayoutDirection.Ltr) + 16.dp,
            top = pad.calculateTopPadding(),
            bottom = pad.calculateBottomPadding() + 24.dp,
        ),
    ) {
        if (load is Load.Waiting) {
            item("wait", "wait") { Busy() } // i18n: none
            return@LazyColumn
        }
        if (rows != null && rows.lines.none { it is Line.Episode }) {
            val week = rows.pick.period.span == Span.Week
            item("nothing", "empty") { // i18n: none
                Empty(tr(if (week) "cal-note-none" else "schedule-nothing-month"))
            }
            return@LazyColumn
        }
        val lines = rows?.lines.orEmpty()
        lines.forEach { line ->
            when (line) {
                is Line.Next -> Unit
                is Line.Head -> stickyHeader(line.key, "head") { // i18n: none
                    Text(
                        clocks.day(line.date, today),
                        Modifier.fillMaxWidth().background(c.surface).padding(start = 8.dp, top = 16.dp, bottom = 8.dp).semantics { heading() },
                        style = MaterialTheme.typography.titleSmall,
                        color = if (line.date == today) c.primary else c.onSurfaceVariant,
                    )
                }
                is Line.Quiet -> item(line.key, "quiet") { // i18n: none
                    Column(Modifier.padding(start = 8.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
                        Text(
                            tr(
                                when (line.date.toEpochDay() - today.toEpochDay()) {
                                    0L -> "cal-nothing-today"
                                    1L -> "cal-nothing-tomorrow"
                                    -1L -> "cal-nothing-aired-yesterday"
                                    else -> if (line.date < today) "cal-nothing-aired-that-day" else "cal-nothing-that-day"
                                },
                            ),
                            style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant,
                        )
                        val next = line.next
                        // "Next airing" only points ahead, never at an episode already out
                        if (next != null && next >= today && line.title != null) QuietButton(tr("cal-next-airing", "title" to line.title), { jump(next) })
                    }
                }
                is Line.Episode -> item(line.key, "episode") { // i18n: none
                    EpisodeRow(line, all, clocks, clock, open, get, play)
                }
            }
        }
    }
}

@Composable
private fun NextUp(line: Line.Next, clocks: Clocks, clock: Tick, open: (Schedule.Show) -> Unit) {
    val c = MaterialTheme.colorScheme
    Card({ open(line.show) }, Modifier.fillMaxWidth().padding(top = 8.dp), shape = MaterialTheme.shapes.extraLarge) {
        Row(Modifier.padding(12.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Poster(line.show.poster, Modifier.width(52.dp))
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Text(tr("cal-next"), style = MaterialTheme.typography.labelMedium, color = c.primary)
                Text(line.show.title, style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(episodes(line.item), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1)
            }
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Countdown(line.item.at - clock.now)
                Text(airs(line.item, clocks, clock.now), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            }
        }
    }
}

/** The time to an episode, as the desktop draws it everywhere: a small pill in the accent. */
@Composable
internal fun Countdown(seconds: Long) {
    Surface(shape = CircleShape, color = MaterialTheme.colorScheme.primaryContainer) {
        Text(span(seconds), Modifier.padding(horizontal = 10.dp, vertical = 3.dp), style = MaterialTheme.typography.labelMedium, maxLines = 1)
    }
}

@Composable
private fun EpisodeRow(
    line: Line.Episode,
    all: Boolean,
    clocks: Clocks,
    clock: Tick,
    open: (Schedule.Show) -> Unit,
    get: (Schedule.Show) -> Unit,
    play: (Schedule.Show, Schedule.Item) -> Unit,
) {
    val c = MaterialTheme.colorScheme
    val (show, item) = line
    val out = item.state != Schedule.State.Soon
    SegmentedListItem(
        onClick = { open(show) },
        shapes = ListItemDefaults.segmentedShapes(line.at, line.of),
        // A shade up from the page, so a day's rows read as one group
        colors = ListItemDefaults.segmentedColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
        modifier = Modifier.padding(bottom = if (line.at < line.of - 1) ListItemDefaults.SegmentedGap else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
        leadingContent = {
            Box(Modifier.width(44.dp)) {
                Poster(show.poster)
                if (all && show.mine) Badge(Modifier.align(Alignment.TopEnd).padding(4.dp), containerColor = c.primary)
            }
        },
        overlineContent = {
            Text(
                airs(item, clocks, clock.now),
                color = if (out) c.onSurfaceVariant else c.primary,
                // A late one's weekday and time may not fit on one line
                maxLines = if (item.overdue) 2 else 1,
                softWrap = item.overdue,
            )
        },
        supportingContent = {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(episodeLine(item), color = if (item.loading) c.primary else c.onSurfaceVariant, maxLines = 1)
                if (item.lacking) Text(tr("schedule-not-on-computer"), color = MaterialTheme.marks.yellow, maxLines = 1)
            }
        },
        trailingContent = {
            when (item.state) {
                Schedule.State.Ready -> FilledIconButton({ play(show, item) }, IconButtonDefaults.shapes(), Modifier.size(48.dp)) {
                    Icon(painterResource(R.drawable.ic_play), tr("common-play"), Modifier.size(22.dp))
                }
                Schedule.State.Watched -> Box(Modifier.size(48.dp), Alignment.Center) { Glyph(R.drawable.ic_check) }
                Schedule.State.Soon -> if (item.at - clock.now in 1..86_400) Countdown(item.at - clock.now)
                // Out, on no device and not on its way: off to Downloads, searching for the show
                Schedule.State.Missing, Schedule.State.Out -> if (!show.far && !item.loading && !item.overdue) {
                    QuietButton(tr("cal-get"), { get(show) })
                }
            }
        },
    ) {
        Text(show.title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}
