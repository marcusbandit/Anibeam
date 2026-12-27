package com.marcusrosado.anibeam.library

import com.marcusrosado.anibeam.core.tr
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.max

/** How the shells word times and counts on a tile, as the desktop's `format.rs` does. */
object Said {
    /** "2d 5h", "4h 12m", "12m", never under a minute. */
    fun countdown(secs: Long): String {
        val t = max(0L, secs)
        val d = t / 86400
        val h = t % 86400 / 3600
        val m = t % 3600 / 60
        return when {
            d > 0 -> tr("card-countdown-days", "days" to d, "hours" to h)
            h > 0 -> tr("card-countdown-hours", "hours" to h, "minutes" to m)
            else -> tr("card-countdown-minutes", "minutes" to max(1L, m))
        }
    }

    /** "3h ago". */
    fun ago(secs: Long): String {
        val s = max(0L, secs)
        return when {
            s < 3600 -> tr("home-ago-minutes", "count" to max(1L, s / 60))
            s < 172800 -> tr("home-ago-hours", "count" to s / 3600)
            else -> tr("home-ago-days", "count" to s / 86400)
        }
    }

    /** "3 of 12", "3 of 12+", "3 watched". */
    fun watched(watched: Int, total: Int?, estimate: Boolean): String = when {
        total == null || total <= 0 -> tr("card-watched", "watched" to watched)
        estimate -> tr("card-watched-of-estimate", "watched" to watched, "total" to total)
        else -> tr("card-watched-of", "watched" to watched, "total" to total)
    }

    /** "12 episodes", or "Film". */
    fun files(film: Boolean, episodes: Int): String =
        if (film) tr("series-film") else tr("common-episodes", "count" to episodes)

    /** "EP 5", "S2 EP 5". */
    fun episode(number: Double, season: Int?): String {
        val n = if (number % 1.0 == 0.0) number.toLong().toString() else number.toString()
        return if (season != null && season > 1) tr("home-card-episode-season", "season" to season, "number" to n)
        else tr("home-card-episode", "number" to n)
    }

    /** A time in one of the catalog's Qt patterns (`home-day-time-format`), in the phone's zone. */
    fun at(secs: Long, patternId: String, zone: ZoneId = ZoneId.systemDefault()): String =
        DateTimeFormatter.ofPattern(qt(tr(patternId)), Locale.getDefault())
            .format(Instant.ofEpochSecond(secs).atZone(zone))

    /** A season label as the core writes it, "Fall 2025", in the app's language. */
    fun season(label: String): String {
        val m = SEASON.matchEntire(label) ?: return label
        return tr("airing-season", "season" to m.groupValues[1], "year" to m.groupValues[2])
    }

    /** A Qt date pattern as java.time reads it: `ddd` and `dddd` are weekdays there. */
    internal fun qt(p: String): String = p.replace("dddd", "EEEE").replace("ddd", "EEE")

    private val SEASON = Regex("""(Winter|Spring|Summer|Fall) (\d{4})""") // i18n: none
}
