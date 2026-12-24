package com.marcusrosado.anibeam.schedule

import android.Manifest
import android.os.Build
import android.text.format.DateFormat
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.TabHead
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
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

    val posture = LocalPosture.current
    Panes(posture, LocalPageInsets.current, Modifier.fillMaxSize(), side = { pad ->
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(pad).padding(horizontal = 16.dp),
        ) {
            TabHead(tr("nav-schedule")) { Bell() }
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

/** The switch for a notification when an episode of a followed show can be played. */
@Composable
private fun Bell() {
    val context = LocalContext.current
    var on by remember { mutableStateOf(ScheduleNotify.on(context)) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        on = granted
        ScheduleNotify.set(context, granted)
    }
    val tint = if (on) Look.colors.accentInk else Look.colors.text
    Box(
        Modifier.size(Space.touch).clip(CircleShape).toggleable(on, role = Role.Switch) { want ->
            if (want && !ScheduleNotify.allowed(context) && Build.VERSION.SDK_INT >= 33) {
                ask.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                on = want
                ScheduleNotify.set(context, want)
            }
        }.semantics { contentDescription = tr("schedule-notify") },
        Alignment.Center,
    ) { Glyph(if (on) R.drawable.ic_bell else R.drawable.ic_bell_off, tint = tint) }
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
    Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Pill(tr("schedule-mine"), !pick.all, { model.everything(false) })
        Pill(tr("schedule-everything"), pick.all, { model.everything(true) })
    }
    Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Pill(tr("cal-week"), pick.period.span == Span.Week, { model.span(Span.Week) })
        Pill(tr("schedule-month"), pick.period.span == Span.Month, { model.span(Span.Month) })
        if (today !in pick.period || model.day != today) Pill(tr("cal-today"), false, { jump(today) })
    }
    if (boardable && pick.period.span == Span.Week) {
        Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Pill(tr("cal-days"), !model.board, { model.board = false })
            Pill(tr("schedule-board"), model.board, { model.board = true })
        }
    }
    Row(Modifier.fillMaxWidth().heightIn(min = Space.touch), verticalAlignment = Alignment.CenterVertically) {
        Text(
            clocks.month(if (pick.period.span == Span.Month) pick.period.month.atDay(1) else model.day),
            Modifier.weight(1f).semantics { heading() },
            style = Type.titleLarge, color = Look.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        IconTap(R.drawable.ic_chevron_left, tr("feed-earlier"), { model.move(-1) })
        IconTap(R.drawable.ic_chevron_right, tr("schedule-later"), { model.move(1) })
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

@Composable
private fun Dots(count: Count?, modifier: Modifier = Modifier) {
    val c = Look.colors
    Row(modifier.height(6.dp), Arrangement.spacedBy(3.dp)) {
        val n = minOf(count?.all ?: 0, 3)
        repeat(n) { i ->
            Box(Modifier.size(5.dp).background(if (i < (count?.mine ?: 0)) c.accentInk else c.faint, CircleShape))
        }
    }
}

@Composable
private fun WeekStrip(
    period: Period, day: LocalDate, today: LocalDate, counts: Map<LocalDate, Count>?, clocks: Clocks, pick: (LocalDate) -> Unit,
) {
    val c = Look.colors
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        period.dates.forEach { date ->
            val on = date == day
            Column(
                Modifier.weight(1f).clip(Corner.row)
                    .background(if (on) c.accentSoft else Color.Transparent)
                    .clickable(role = Role.Tab, onClickLabel = clocks.day(date, today)) { pick(date) }
                    .semantics { selected = on }
                    .heightIn(min = 68.dp).padding(vertical = 8.dp),
                Arrangement.spacedBy(4.dp),
                Alignment.CenterHorizontally,
            ) {
                val ink = when {
                    on -> c.accentInk
                    date == today -> c.accentInk
                    date < today -> c.dim
                    else -> c.text
                }
                Text(clocks.weekdayShort(date), style = Type.ledger, color = if (on) c.accentInk else c.dim, maxLines = 1)
                Text("${date.dayOfMonth}", style = Type.strong, color = ink) // i18n: none
                Dots(counts?.get(date))
            }
        }
    }
}

@Composable
private fun MonthGrid(
    period: Period, day: LocalDate, today: LocalDate, counts: Map<LocalDate, Count>?, clocks: Clocks, pick: (LocalDate) -> Unit,
) {
    val c = Look.colors
    val month = period.month.month
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
        Row(Modifier.fillMaxWidth()) {
            period.dates.take(7).forEach {
                Text(clocks.weekdayShort(it), Modifier.weight(1f), style = Type.ledger, color = c.dim, textAlign = TextAlign.Center, maxLines = 1)
            }
        }
        period.dates.chunked(7).forEach { week ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2.dp)) {
                week.forEach { date ->
                    val on = date == day
                    val inside = date.month == month
                    Column(
                        Modifier.weight(1f).clip(Corner.row)
                            .background(if (on) c.accentSoft else Color.Transparent)
                            .clickable(role = Role.Tab, onClickLabel = clocks.day(date, today)) { pick(date) }
                            .semantics { selected = on }
                            .heightIn(min = Space.touch).padding(vertical = 6.dp),
                        Arrangement.spacedBy(3.dp),
                        Alignment.CenterHorizontally,
                    ) {
                        Text(
                            "${date.dayOfMonth}", // i18n: none
                            style = if (date == today) Type.strong else Type.body,
                            color = when {
                                on || date == today -> c.accentInk
                                !inside -> c.faint
                                date < today -> c.dim
                                else -> c.text
                            },
                        )
                        Dots(counts?.get(date))
                    }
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

    data class Episode(val show: Schedule.Show, val item: Schedule.Item) : Line {
        override val key get() = "${item.show} ${item.episode} ${item.at}" // i18n: none
    }

    /** The heading over the shows on air with no date. */
    data object Undated : Line {
        override val key get() = "undated" // i18n: none
    }

    data class Later(val show: Schedule.Show) : Line {
        override val key get() = "later ${show.id} ${show.anilist}" // i18n: none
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
        day.forEach { item -> s.shows.getOrNull(item.show)?.let { lines += Line.Episode(it, item) } }
    }
    val later = s.later.mapNotNull { s.shows.getOrNull(it) }.map { Line.Later(it) }
    val undated = if (later.isEmpty()) emptyList() else listOf(Line.Undated) + later
    // With nothing airing only the shows with no date are listed, so no day has a place to scroll to
    if (lines.none { it is Line.Episode }) return Rows(shown.pick, undated, emptyMap())
    return Rows(shown.pick, lines + undated, heads)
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
    val c = Look.colors
    if (load is Load.Failed) {
        Box(Modifier.fillMaxSize().padding(pad)) {
            Empty(load.message) { QuietButton(tr("common-retry"), retry) }
        }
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
        if (rows != null && rows.lines.none { it is Line.Episode }) {
            val week = rows.pick.period.span == Span.Week
            item("nothing", "empty") { // i18n: none
                Empty(tr(if (week) "cal-note-none" else "schedule-nothing-month"))
            }
        }
        val lines = rows?.lines.orEmpty()
        lines.forEach { line ->
            when (line) {
                is Line.Next -> Unit
                is Line.Head -> stickyHeader(line.key, "head") { // i18n: none
                    Text(
                        clocks.day(line.date, today),
                        Modifier.fillMaxWidth().background(c.ground).heightIn(min = Space.touch)
                            .padding(top = 12.dp, bottom = 4.dp).semantics { heading() },
                        style = Type.strong,
                        color = if (line.date == today) c.accentInk else c.text,
                    )
                }
                is Line.Quiet -> item(line.key, "quiet") { // i18n: none
                    Column(Modifier.padding(vertical = 8.dp), Arrangement.spacedBy(8.dp)) {
                        Text(
                            tr(
                                when (line.date.toEpochDay() - today.toEpochDay()) {
                                    0L -> "cal-nothing-today"
                                    1L -> "cal-nothing-tomorrow"
                                    -1L -> "cal-nothing-aired-yesterday"
                                    else -> if (line.date < today) "cal-nothing-aired-that-day" else "cal-nothing-that-day"
                                },
                            ),
                            style = Type.body, color = c.dim,
                        )
                        val next = line.next
                        // "Next airing" only points ahead, never at an episode already out
                        if (next != null && next >= today && line.title != null) QuietButton(tr("cal-next-airing", "title" to line.title), { jump(next) })
                    }
                }
                is Line.Episode -> item(line.key, "episode") { // i18n: none
                    EpisodeRow(line, all, clocks, clock, open, get, play)
                }
                Line.Undated -> item(line.key, "head") { // i18n: none
                    Text(
                        tr("home-no-date-yet"),
                        Modifier.fillMaxWidth().heightIn(min = Space.touch).padding(top = 20.dp, bottom = 4.dp).semantics { heading() },
                        style = Type.strong,
                        color = c.text,
                    )
                }
                is Line.Later -> item(line.key, "later") { // i18n: none
                    Row(
                        Modifier.fillMaxWidth().clip(Corner.row).clickable { open(line.show) }.heightIn(min = 64.dp).padding(vertical = 6.dp),
                        Arrangement.spacedBy(12.dp),
                        Alignment.CenterVertically,
                    ) {
                        Poster(line.show.poster, Modifier.width(36.dp))
                        Text(line.show.title, Modifier.weight(1f), style = Type.title, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
        }
    }
}

@Composable
private fun NextUp(line: Line.Next, clocks: Clocks, clock: Tick, open: (Schedule.Show) -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 4.dp).clip(Corner.pane).background(c.surface)
            .clickable { open(line.show) }.padding(12.dp),
        Arrangement.spacedBy(14.dp),
        Alignment.CenterVertically,
    ) {
        Poster(line.show.poster, Modifier.width(52.dp))
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(tr("cal-next"), style = Type.ledger, color = c.accentInk)
            Text(line.show.title, style = Type.title, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(episodes(line.item), style = Type.ledger, color = c.dim, maxLines = 1)
        }
        Column(horizontalAlignment = Alignment.End) {
            Countdown(line.item.at - clock.now)
            Text(when1(line.item, clocks), style = Type.figure, color = c.dim, modifier = Modifier.padding(top = 4.dp))
        }
    }
}

/** The time to an episode, as the desktop draws it everywhere: a small pill in the accent. */
@Composable
private fun Countdown(seconds: Long) {
    val c = Look.colors
    Text(
        span(seconds), style = Type.figure, color = c.onAccent, maxLines = 1,
        modifier = Modifier.clip(CircleShape).background(c.accent).padding(horizontal = 8.dp, vertical = 2.dp),
    )
}

/** An air time, with a mark for a guess. */
private fun when1(item: Schedule.Item, clocks: Clocks): String =
    clocks.time(item.at).let { if (item.guess) tr("schedule-tile-guess", "date" to it) else it }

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
    val c = Look.colors
    val (show, item) = line
    val out = item.state != Schedule.State.Soon
    Row(
        Modifier.fillMaxWidth().clip(Corner.row).clickable { open(show) }.heightIn(min = 76.dp).padding(vertical = 6.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Text(
            when1(item, clocks),
            Modifier.width(88.dp),
            style = Type.figure.copy(fontSize = 13.sp),
            color = if (out) c.dim else c.text,
            maxLines = 1,
            softWrap = false,
        )
        Box {
            Poster(show.poster, Modifier.width(44.dp))
            if (all && show.mine) Box(Modifier.align(Alignment.TopEnd).padding(3.dp).size(7.dp).background(c.accent, CircleShape))
        }
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(show.title, style = Type.title, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(episodes(item), style = Type.ledger, color = c.dim, maxLines = 1)
            if (item.state == Schedule.State.Missing) {
                Text(tr("schedule-not-on-computer"), style = Type.ledger, color = c.yellow, maxLines = 1)
            }
        }
        when (item.state) {
            Schedule.State.Ready -> Box(
                Modifier.size(Space.touch).clip(CircleShape).background(c.accent)
                    .clickable(onClickLabel = tr("common-play"), role = Role.Button) { play(show, item) }
                    // A glyph alone, so the button says what it does
                    .semantics { contentDescription = tr("common-play") },
                Alignment.Center,
            ) { Glyph(R.drawable.ic_play, tint = c.onAccent) }
            Schedule.State.Watched -> Box(Modifier.size(Space.touch), Alignment.Center) {
                Glyph(R.drawable.ic_check, tint = c.dim)
            }
            Schedule.State.Soon -> if (item.at - clock.now in 1..86_400) {
                Countdown(item.at - clock.now)
            }
            // Out, on no device and not on its way: off to Downloads, searching for the show
            Schedule.State.Missing, Schedule.State.Out -> if (!show.far && !item.loading) {
                QuietButton(tr("cal-get"), { get(show) })
            }
        }
    }
}
