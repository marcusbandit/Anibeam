package com.marcusrosado.anibeam.schedule

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.view
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.Flow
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
import kotlinx.coroutines.launch

/** What the tab shows: whose shows, and which days. */
@Immutable
data class Pick(val all: Boolean, val period: Period)

/** A read and the pick it answers, so a list never lays one week's days over another's. */
@Immutable
data class Shown(val pick: Pick, val schedule: Schedule)

/** The core's events besides a series' change that move the schedule. */
private val WAKES = setOf("AiringNowRefreshed", "WatchingRefreshed", "TrackerConnected") // i18n: none

class ScheduleModel(
    private val core: Core,
    private val zone: ZoneId = ZoneId.systemDefault(),
    today: LocalDate = LocalDate.now(zone),
) : ViewModel() {
    var pick by mutableStateOf(Pick(false, Period.of(Span.Week, today)))
        private set

    private var attempt by mutableIntStateOf(0)

    /** Reads again after a refusal. */
    fun retry() {
        attempt++
    }

    /** The day the strip marks and the list is at. */
    var day by mutableStateOf(today)

    /** The week as a board of day columns rather than a list of days, once picked unfolded. */
    var board by mutableStateOf(false)

    fun everything(all: Boolean) {
        pick = pick.copy(all = all)
    }

    fun span(span: Span) {
        pick = pick.copy(period = Period.of(span, day))
    }

    /** A week or a month on, or back with a negative [by]. */
    fun move(by: Long) {
        val p = pick.period
        val to = if (p.span == Span.Week) day.plusWeeks(by) else p.month.plusMonths(by).atDay(1).let { first ->
            if (YearMonth.from(day) == p.month) first.withDayOfMonth(minOf(day.dayOfMonth, first.lengthOfMonth())) else first
        }
        day = to
        pick = pick.copy(period = Period.of(p.span, to))
    }

    fun goTo(date: LocalDate) {
        day = date
        if (!pick.period.holds(date)) pick = pick.copy(period = Period.of(pick.period.span, date))
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    val page: StateFlow<Load<Shown>> = snapshotFlow { attempt to pick }
        .flatMapLatest { (_, pick) ->
            changes().transform {
                emit(
                    try {
                        Load.Ready(Shown(pick, core.schedule(ScheduleAsk(pick.all, pick.period.midnights(zone)))))
                    } catch (e: CoreException) {
                        Load.Failed(e.message)
                    },
                )
            }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    /** Now, then after each burst of changes that can move what airs or what is here. */
    @OptIn(FlowPreview::class)
    private fun changes(): Flow<Unit> = core.says
        .filter { it is Said.Series || (it is Said.Event && it.kind in WAKES) }
        .debounce(250)
        .map { }
        .onStart { emit(Unit) }
        .conflate()

    init {
        // The season on air is read again when it is older than half an hour; the core decides
        viewModelScope.launch {
            try {
                core.call<Unit>("RefreshAiringNow") {
                    put("season", kotlinx.serialization.json.JsonPrimitive("Now"))
                    put("force", kotlinx.serialization.json.JsonPrimitive(false))
                }
            } catch (_: CoreException) {
                // Offline, or AniList refused: the cached season stands
            }
        }
    }

    /** The file that plays an episode, or null when none can. */
    suspend fun file(series: Long, item: Schedule.Item): Long? = try {
        core.view<FileAsk, PlayFile>("schedule-file", FileAsk(series, item.episode, item.season)).file
    } catch (_: CoreException) {
        null
    }
}
