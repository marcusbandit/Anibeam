package com.marcusrosado.anibeam.schedule

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import java.time.LocalDate

/**
 * The week as a board, as the Slint app lays it out unfolded: a column a day, five in view
 * and more on a wider screen, each with its date and its episodes. Today's column is raised,
 * and the board opens on the day picked.
 */
@Composable
internal fun WeekBoard(
    shown: Shown,
    day: LocalDate,
    today: LocalDate,
    pad: PaddingValues,
    clocks: Clocks,
    clock: Tick,
    open: (Schedule.Show) -> Unit,
    play: (Schedule.Show, Schedule.Item) -> Unit,
) {
    val c = Look.colors
    val s = shown.schedule
    val dates = shown.pick.period.dates
    val row = rememberLazyListState()
    // Opens on the day picked, and follows a day picked in the strip or by Today
    var placed by remember { mutableStateOf(false) }
    LaunchedEffect(shown.pick, day) {
        val i = dates.indexOf(day).coerceAtLeast(0)
        if (placed) row.animateScrollToItem(i) else row.scrollToItem(i)
        placed = true
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val start = pad.calculateStartPadding(LayoutDirection.Ltr) + 16.dp
        val end = pad.calculateEndPadding(LayoutDirection.Ltr) + 16.dp
        val gap = Space.grout
        val column = max(136.dp, (maxWidth - start - end - gap * 4) / 5)
        LazyRow(
            Modifier.fillMaxSize(),
            row,
            PaddingValues(start = start, end = end, top = pad.calculateTopPadding() + 8.dp, bottom = pad.calculateBottomPadding() + 16.dp),
            horizontalArrangement = Arrangement.spacedBy(gap),
        ) {
            itemsIndexed(dates, { _, d -> d.toEpochDay() }) { i, date ->
                val items = s.days.getOrNull(i).orEmpty()
                val here = date == today
                Column(
                    Modifier.width(column).fillMaxHeight().clip(Corner.pane)
                        .then(if (here) Modifier.background(c.surface).border(1.dp, c.lineStrong, Corner.pane) else Modifier)
                        .padding(8.dp),
                    Arrangement.spacedBy(8.dp),
                ) {
                    Row(Modifier.padding(start = 4.dp, top = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                        Text("${date.dayOfMonth}", style = Type.titleLarge, color = if (date < today) c.dim else c.text) // i18n: none
                        Column {
                            Text(
                                clocks.weekdayShort(date), Modifier.semantics { heading() },
                                style = Type.strong, color = if (here) c.accentInk else if (date < today) c.dim else c.text,
                                maxLines = 1, overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                if (items.isEmpty()) tr("cal-nothing") else tr("common-episodes", "count" to items.size),
                                style = Type.ledger, color = c.faint, maxLines = 1,
                            )
                        }
                    }
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                        items.forEach { item ->
                            val show = s.shows.getOrNull(item.show) ?: return@forEach
                            BoardCard(show, item, clocks, clock, { open(show) }, { play(show, item) })
                        }
                    }
                }
            }
            // The shows on air with no date stand after the days, in a column of their own
            val later = s.later.mapNotNull { s.shows.getOrNull(it) }
            if (later.isNotEmpty()) item("undated") { // i18n: none
                Column(Modifier.width(column).fillMaxHeight().padding(8.dp), Arrangement.spacedBy(8.dp)) {
                    Text(
                        tr("home-no-date-yet"), Modifier.padding(start = 4.dp, top = 4.dp).heightIn(min = 40.dp).semantics { heading() },
                        style = Type.strong, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis,
                    )
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                        later.forEach { show ->
                            Row(
                                Modifier.fillMaxWidth().heightIn(min = Space.touch).clip(Corner.row).background(c.raised)
                                    .clickable { open(show) }.padding(8.dp),
                                Arrangement.spacedBy(8.dp),
                            ) {
                                Poster(show.poster, Modifier.width(36.dp))
                                Text(show.title, Modifier.weight(1f), style = Type.ledger.copy(color = c.text), maxLines = 3, overflow = TextOverflow.Ellipsis)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** One episode on the board: its poster and show, the episode, and its time or how it stands. */
@Composable
private fun BoardCard(show: Schedule.Show, item: Schedule.Item, clocks: Clocks, clock: Tick, open: () -> Unit, play: () -> Unit) {
    val c = Look.colors
    val ready = item.state == Schedule.State.Ready
    Column(
        Modifier.fillMaxWidth().heightIn(min = Space.touch).clip(Corner.row).background(c.raised)
            .clickable(onClickLabel = if (ready) tr("common-play") else null) { if (ready) play() else open() }
            .padding(8.dp),
        Arrangement.spacedBy(6.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Poster(show.poster, Modifier.width(36.dp))
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Text(show.title, style = Type.ledger.copy(color = c.text), maxLines = 3, overflow = TextOverflow.Ellipsis)
                Text(episodeLine(item), style = Type.ledger, color = if (item.loading) c.accentInk else c.dim, maxLines = 2)
            }
        }
        val (line, tone) = when (item.state) {
            Schedule.State.Ready -> tr("common-play") to c.accentInk
            Schedule.State.Watched -> tr("phone-watched") to c.dim
            Schedule.State.Missing -> when {
                item.overdue -> airs(item, clocks, clock.now) to c.dim
                item.loading -> clocks.time(item.at) to c.dim
                else -> tr("schedule-not-on-computer") to c.yellow
            }
            Schedule.State.Soon -> (if (item.at - clock.now in 1..86_400) span(item.at - clock.now) else clocks.time(item.at)) to c.text
            Schedule.State.Out -> clocks.time(item.at) to c.dim
        }
        Text(line, style = Type.figure, color = tone, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}
