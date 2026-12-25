package com.marcusrosado.anibeam.schedule

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Poster
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.LocalDate

/**
 * The week as a board, as the Slint app lays it out unfolded: a column a day, five in view
 * and more on a wider screen, each with its date and its episodes. Today's date is filled
 * with the accent, and the board opens on the day picked.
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
    val c = MaterialTheme.colorScheme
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
        val gap = 12.dp
        val column = max(136.dp, (maxWidth - start - end - gap * 4) / 5)
        LazyRow(
            Modifier.fillMaxSize(),
            row,
            PaddingValues(start = start, end = end, top = pad.calculateTopPadding() + 8.dp),
            horizontalArrangement = Arrangement.spacedBy(gap),
        ) {
            itemsIndexed(dates, { _, d -> d.toEpochDay() }, { _, _ -> "day" }) { i, date -> // i18n: none
                val items = s.days.getOrNull(i).orEmpty()
                val here = date == today
                val past = date < today
                Column(Modifier.width(column).fillMaxHeight(), Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.padding(start = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                        Surface(
                            Modifier.size(44.dp), shape = CircleShape,
                            color = if (here) c.primary else c.surfaceContainerHigh,
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Text("${date.dayOfMonth}", style = MaterialTheme.typography.titleMedium) // i18n: none
                            }
                        }
                        Column {
                            Text(
                                clocks.weekdayShort(date), Modifier.semantics { heading() },
                                style = MaterialTheme.typography.titleSmall, color = if (here) c.primary else if (past) c.onSurfaceVariant else c.onSurface,
                                maxLines = 1, overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                if (items.isEmpty()) tr("cal-nothing") else tr("common-episodes", "count" to items.size),
                                style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1,
                            )
                        }
                    }
                    Column(
                        Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = pad.calculateBottomPadding() + 16.dp),
                        Arrangement.spacedBy(8.dp),
                    ) {
                        items.forEach { item ->
                            val show = s.shows.getOrNull(item.show) ?: return@forEach
                            BoardCard(show, item, clocks, clock, { open(show) }, { play(show, item) })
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
    val c = MaterialTheme.colorScheme
    val ready = item.state == Schedule.State.Ready
    Card({ if (ready) play() else open() }, Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Column(Modifier.padding(10.dp), Arrangement.spacedBy(8.dp)) {
            // The title has the card's width to itself, so a narrow column never breaks a word
            Text(show.title, style = MaterialTheme.typography.titleSmall, color = c.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Poster(show.poster, Modifier.width(32.dp))
                Text(episodeLine(item), Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = if (item.loading) c.primary else c.onSurfaceVariant, maxLines = 3)
            }
            val (line, tone) = when (item.state) {
                Schedule.State.Ready -> tr("common-play") to c.primary
                Schedule.State.Watched -> tr("phone-watched") to c.onSurfaceVariant
                Schedule.State.Missing -> when {
                    item.overdue -> airs(item, clocks, clock.now) to c.onSurfaceVariant
                    item.loading -> clocks.time(item.at) to c.onSurfaceVariant
                    else -> tr("schedule-not-on-computer") to MaterialTheme.marks.yellow
                }
                Schedule.State.Soon -> (if (item.at - clock.now in 1..86_400) span(item.at - clock.now) else clocks.time(item.at)) to c.onSurface
                Schedule.State.Out -> clocks.time(item.at) to c.onSurfaceVariant
            }
            Text(line, style = MaterialTheme.typography.labelMedium, color = tone, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}
