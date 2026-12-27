package com.marcusrosado.anibeam.downloads

import com.marcusrosado.anibeam.core.tr
import java.util.Locale

private val UNITS = arrayOf("fmt-bytes-kb", "fmt-bytes-mb", "fmt-bytes-gb", "fmt-bytes-tb")

/** A size as people read it: 820 MB, 1.4 GB. Decimal, as storage settings count. */
fun bytes(n: Long): String {
    if (n < 1000) return tr("fmt-bytes-b", "value" to n)
    var v = n / 1000.0
    var u = 0
    while (v >= 1000 && u < UNITS.lastIndex) {
        v /= 1000
        u++
    }
    val shown = if (v >= 100 || u == 0) String.format(Locale.ROOT, "%.0f", v) else String.format(Locale.ROOT, "%.1f", v)
    return tr(UNITS[u], "value" to shown)
}

/** A time left, short: 45s, 12m 05s, 2h 05m, 3d 4h. */
fun span(secs: Long): String = when {
    secs < 60 -> tr("fmt-span-seconds", "s" to secs)
    secs < 3600 -> tr("fmt-span-minutes", "m" to secs / 60, "s" to String.format(Locale.ROOT, "%02d", secs % 60))
    secs < 86_400 -> tr("fmt-span-hours", "h" to secs / 3600, "m" to String.format(Locale.ROOT, "%02d", secs / 60 % 60))
    else -> tr("fmt-span-days", "d" to secs / 86_400, "h" to secs / 3600 % 24)
}

/** An episode number as the show counts it: 3, or 3.5 for a special between. */
fun number(n: Double): String = if (n % 1.0 == 0.0) n.toLong().toString() else n.toString()
