package com.marcusrosado.anibeam.schedule

import android.text.format.DateFormat
import androidx.compose.runtime.Immutable
import com.marcusrosado.anibeam.core.tr
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.TemporalAdjusters
import java.time.temporal.WeekFields
import java.util.Locale

/** A week or a month of days. */
enum class Span { Week, Month }

/**
 * The days on show: a week from the locale's first weekday, or every week a month touches,
 * so its grid is whole. [first] and [last] are both inside.
 */
@Immutable
data class Period(val span: Span, val first: LocalDate, val last: LocalDate) {
    val dates: List<LocalDate> get() = (0..last.toEpochDay() - first.toEpochDay()).map { first.plusDays(it) }

    /** The phone's midnights: where each day starts, then where the last one ends. */
    fun midnights(zone: ZoneId): List<Long> =
        dates.map { it.atStartOfDay(zone).toEpochSecond() } + last.plusDays(1).atStartOfDay(zone).toEpochSecond()

    operator fun contains(date: LocalDate) = date in first..last

    /** The month a month view is of; its first and last rows run into the months beside it. */
    val month: YearMonth get() = YearMonth.from(first.plusDays((last.toEpochDay() - first.toEpochDay()) / 2))

    /** Whether [date] is one of this period's own days, not a neighbour's in a month's edge rows. */
    fun holds(date: LocalDate) = if (span == Span.Month) YearMonth.from(date) == month else date in this

    companion object {
        fun of(span: Span, around: LocalDate, start: DayOfWeek = firstWeekday()): Period {
            val end = start.minus(1)
            return when (span) {
                Span.Week -> around.with(TemporalAdjusters.previousOrSame(start)).let { Period(span, it, it.plusDays(6)) }
                Span.Month -> Period(
                    span,
                    around.withDayOfMonth(1).with(TemporalAdjusters.previousOrSame(start)),
                    around.with(TemporalAdjusters.lastDayOfMonth()).with(TemporalAdjusters.nextOrSame(end)),
                )
            }
        }
    }
}

fun firstWeekday(locale: Locale = Locale.getDefault()): DayOfWeek = WeekFields.of(locale).firstDayOfWeek

fun LocalDate.atZone(zone: ZoneId) = atStartOfDay(zone).toEpochSecond()

fun dateOf(at: Long, zone: ZoneId): LocalDate = Instant.ofEpochSecond(at).atZone(zone).toLocalDate()

/** Dates and times as the phone writes them: its language, and its 12 or 24 hour clock. */
class Clocks(locale: Locale, twentyFour: Boolean, val zone: ZoneId) {
    // Skeletons, not words: Android picks the locale's own order and marks for each
    private val time = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, if (twentyFour) "Hm" else "hm"), locale) // i18n: none
    private val dayTime = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, if (twentyFour) "EEEHm" else "EEEhm"), locale)
    private val day = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "EEEEdMMMM"), locale)
    private val month = DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, "LLLLyyyy"), locale)
    private val weekday = DateTimeFormatter.ofPattern("EEEEE", locale)
    private val weekdayShort = DateTimeFormatter.ofPattern("EEE", locale)

    fun time(at: Long): String = time.format(Instant.ofEpochSecond(at).atZone(zone))

    /** The time, with the weekday when it is not on `today`. */
    fun time(at: Long, today: LocalDate): String = Instant.ofEpochSecond(at).atZone(zone).let {
        if (it.toLocalDate() == today) time.format(it) else dayTime.format(it)
    }

    /** "Today", "Tomorrow", "Yesterday", else the weekday and the date. */
    fun day(date: LocalDate, today: LocalDate): String = when (date.toEpochDay() - today.toEpochDay()) {
        0L -> tr("cal-today")
        1L -> tr("cal-tomorrow")
        -1L -> tr("cal-yesterday")
        else -> day.format(date)
    }

    fun month(date: LocalDate): String = month.format(date)
    fun weekdayLetter(date: LocalDate): String = weekday.format(date)
    fun weekdayShort(date: LocalDate): String = weekdayShort.format(date)
}

private const val MINUTE = 60L
private const val HOUR = 60 * MINUTE
private const val DAY = 24 * HOUR

/** "2d 4h", "4h 12m", "12m 05s", "42s": how long is left. Seconds only inside the last hour. */
fun span(seconds: Long): String {
    val s = seconds.coerceAtLeast(0)
    return when {
        s >= DAY -> tr("fmt-span-days", "d" to s / DAY, "h" to (s % DAY) / HOUR)
        s >= HOUR -> tr("fmt-span-hours", "h" to s / HOUR, "m" to (s % HOUR) / MINUTE)
        s >= MINUTE -> tr("fmt-span-minutes", "m" to s / MINUTE, "s" to "%02d".format(s % MINUTE))
        else -> tr("fmt-span-seconds", "s" to s)
    }
}

/** The episodes, with how they stand while out and not here: downloading, or late to come out. */
fun episodeLine(item: Schedule.Item): String = when {
    item.overdue -> tr("common-join-comma", "a" to episodes(item), "b" to tr("home-tile-not-out"))
    item.state == Schedule.State.Missing && item.loading ->
        tr("common-join-comma", "a" to episodes(item), "b" to tr("home-tile-downloading"))
    else -> episodes(item)
}

/** Out, on no device and not on its way. */
val Schedule.Item.lacking: Boolean get() = state == Schedule.State.Missing && !loading && !overdue

/** An air time, with a mark for a guess; a late one says its day instead when that is not today. */
fun airs(item: Schedule.Item, clocks: Clocks, now: Long): String =
    if (item.overdue) clocks.time(item.at, Instant.ofEpochSecond(now).atZone(clocks.zone).toLocalDate())
    else clocks.time(item.at).let { if (item.guess) tr("schedule-tile-guess", "date" to it) else it }

/** "Episode 5", "Episodes 5 to 7", with the season past the first: "S2 E5". */
fun episodes(item: Schedule.Item): String {
    fun code(e: Int) = item.season?.let { "S$it E$e" } ?: "$e" // i18n: none
    val through = item.through?.takeIf { it > item.episode }
    return if (through != null) tr("phone-episodes-range", "from" to code(item.episode), "to" to code(through))
    else tr("common-episode-n", "n" to code(item.episode))
}
