package com.marcusrosado.anibeam.schedule

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import com.marcusrosado.anibeam.MainActivity
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * A notification when an episode of a show the person follows can be played: a file of it
 * landed here, or on a computer this phone reads. Off until the person turns it on. It waits
 * on the core's own changes, never a timer: a file that lands says so, and the core tells.
 *
 * What was already playable is kept by show and episode, so nothing is said twice, and the
 * first check after the switch goes on says nothing about what was there before it.
 */
object ScheduleNotify {
    private const val PREFS = "schedule" // i18n: none
    private const val ON = "notify" // i18n: none
    private const val SEEN = "seen" // i18n: none
    private const val CHANNEL = "schedule" // i18n: none

    fun on(context: Context): Boolean = prefs(context).getBoolean(ON, false)

    /** Turns it on or off; on, what is playable now is taken as seen. */
    fun set(context: Context, on: Boolean) {
        prefs(context).edit {
            putBoolean(ON, on)
            remove(SEEN)
        }
    }

    /** Whether the phone lets the app post at all; Android 13 asks once. */
    fun allowed(context: Context): Boolean = Build.VERSION.SDK_INT < 33 ||
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private val checking = Mutex()

    /** Follows the core for the life of the process. */
    @OptIn(FlowPreview::class)
    fun watch(context: Context, core: Core) {
        val app = context.applicationContext
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch {
            core.says.filter { it is Said.Series }.debounce(2_000).collect {
                if (on(app)) check(app, core)
                ScheduleWidget.refresh(app)
            }
        }
    }

    /** Reads yesterday and today, and says what became playable since the last read. */
    suspend fun check(context: Context, core: Core) = checking.withLock {
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val days = listOf(today.minusDays(1), today, today.plusDays(1)).map { it.atZone(zone) }
        val schedule = try {
            core.schedule(ScheduleAsk(false, days))
        } catch (_: CoreException) {
            return@withLock
        }
        val ready = schedule.days.flatten()
            .filter { it.state == Schedule.State.Ready && schedule.shows.getOrNull(it.show)?.mine == true }
        val prefs = prefs(context)
        val first = !prefs.contains(SEEN)
        val seen = prefs.getStringSet(SEEN, emptySet()).orEmpty()
        val fresh = ready.filter { key(schedule, it) !in seen }
        // Only what this read holds: an episode leaves the three days once and never comes back
        prefs.edit { putStringSet(SEEN, ready.map { key(schedule, it) }.toSet()) }
        if (first || !allowed(context)) return@withLock
        fresh.forEach { post(context, schedule.shows[it.show], it, key(schedule, it)) }
    }

    private fun key(schedule: Schedule, i: Schedule.Item) =
        "${schedule.shows[i.show].id}:${i.season ?: 1}:${i.episode}" // i18n: none

    private fun post(context: Context, show: Schedule.Show, item: Schedule.Item, key: String) {
        val manager = NotificationManagerCompat.from(context)
        if (Build.VERSION.SDK_INT >= 26) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, tr("schedule-notify-channel"), NotificationManager.IMPORTANCE_DEFAULT),
            )
        }
        val open = PendingIntent.getActivity(
            context,
            0,
            // The data keeps one series' intent apart from another's; ids past 32 bits included
            Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW)
                .setData(Uri.fromParts("anibeam", "series/${show.id}", null)) // i18n: none
                .putExtra(SERIES, show.id).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val note = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_glyph_mono)
            .setContentTitle(show.title)
            .setContentText(episodes(item))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_RECOMMENDATION)
            .build()
        try {
            manager.notify(key, NOTE, note)
        } catch (_: SecurityException) {
            // The permission went away between the check and the post
        }
    }

    /** The extra an opened notification carries: the series to show. */
    const val SERIES = "com.marcusrosado.anibeam.series" // i18n: none
    private const val NOTE = 7
}

/** Where a notification or the widget opened the app: the Schedule tab, and a show over it. */
fun openFrom(nav: Nav, intent: Intent) {
    val series = intent.getLongExtra(ScheduleNotify.SERIES, 0)
    if (series == 0L && intent.getStringExtra(ScheduleWidget.TAB) != ScheduleWidget.SCHEDULE) return
    nav.go(Tab.Schedule)
    if (series != 0L) nav.open(Route.Show(series))
}
