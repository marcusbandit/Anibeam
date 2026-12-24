package com.marcusrosado.anibeam.schedule

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.text.format.DateFormat
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.lazy.LazyColumn
import androidx.glance.appwidget.lazy.items
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.updateAll
import androidx.glance.background
import androidx.glance.color.ColorProvider
import androidx.glance.layout.Alignment
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider as Ink
import com.marcusrosado.anibeam.App
import com.marcusrosado.anibeam.MainActivity
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamLight
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/** Today on the home screen: what of the person's shows airs, at what time, and what plays. */
class ScheduleWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val schedule = try {
            (context.applicationContext as App).core
                .schedule(ScheduleAsk(false, listOf(today.atZone(zone), today.plusDays(1).atZone(zone))))
        } catch (_: CoreException) {
            null
        }
        val clocks = Clocks(context.resources.configuration.locales[0], DateFormat.is24HourFormat(context), zone)
        val open = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW).putExtra(TAB, SCHEDULE)
        provideContent { Today(schedule, clocks, open) }
    }

    companion object {
        /** The extra that opens the app on a tab, and the Schedule tab's name in it. */
        const val TAB = "com.marcusrosado.anibeam.tab" // i18n: none
        const val SCHEDULE = "schedule" // i18n: none

        private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

        /** Draws every placed widget again, after something it shows changed. */
        fun refresh(context: Context, then: () -> Unit = {}) {
            scope.launch {
                try {
                    ScheduleWidget().updateAll(context)
                } catch (_: Exception) {
                    // No widget placed, or the host went away; the next change draws it
                } finally {
                    then()
                }
            }
        }
    }
}

class ScheduleWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget = ScheduleWidget()

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        when (intent.action) {
            AppWidgetManager.ACTION_APPWIDGET_DISABLED -> return
            MIDNIGHT, Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED -> {
                val done = goAsync()
                ScheduleWidget.refresh(context) { done.finish() }
            }
        }
        midnight(context)
    }

    override fun onDisabled(context: Context) {
        super.onDisabled(context)
        alarms(context).cancel(wake(context))
    }

    /** Today changes at midnight: one inexact alarm a day redraws it, and asks for the next. */
    private fun midnight(context: Context) {
        val zone = ZoneId.systemDefault()
        val at = LocalDate.now(zone).plusDays(1).atZone(zone) * 1000 + 60_000
        alarms(context).set(AlarmManager.RTC, at, wake(context))
    }

    private fun alarms(context: Context) = context.getSystemService(AlarmManager::class.java)

    private fun wake(context: Context) = PendingIntent.getBroadcast(
        context,
        0,
        Intent(context, ScheduleWidgetReceiver::class.java).setAction(MIDNIGHT),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private companion object {
        const val MIDNIGHT = "com.marcusrosado.anibeam.schedule.MIDNIGHT" // i18n: none
    }
}

private fun ink(day: Color, night: Color): Ink = ColorProvider(day, night)

private val ground = ink(AnibeamLight.surface, AnibeamDark.surface)
private val text = ink(AnibeamLight.text, AnibeamDark.text)
private val dim = ink(AnibeamLight.dim, AnibeamDark.dim)
private val accent = ink(AnibeamLight.accentInk, AnibeamDark.accentInk)
private val warn = ink(AnibeamLight.yellow, AnibeamDark.yellow)

@Composable
private fun Today(schedule: Schedule?, clocks: Clocks, open: Intent) {
    val items = schedule?.days?.firstOrNull().orEmpty().filter { schedule?.shows?.getOrNull(it.show)?.mine == true }
    Column(
        GlanceModifier.fillMaxSize().background(ground).cornerRadius(18.dp).padding(14.dp)
            .clickable(actionStartActivity(open)),
    ) {
        Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(tr("cal-today"), GlanceModifier.defaultWeight(), TextStyle(text, 18.sp, FontWeight.Medium))
            Image(ImageProvider(R.drawable.ic_glyph_mono), null, GlanceModifier.size(18.dp))
        }
        Spacer(GlanceModifier.size(8.dp))
        if (schedule == null) {
            // The read was refused: say nothing rather than that nothing airs
        } else if (items.isEmpty()) {
            Text(tr("cal-nothing-today"), style = TextStyle(dim, 14.sp))
        } else {
            LazyColumn {
                items(items, { it.at * 31 + it.show }) { item ->
                    val show = schedule!!.shows[item.show]
                    Row(GlanceModifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            clocks.time(item.at).let { if (item.guess) tr("schedule-tile-guess", "date" to it) else it },
                            GlanceModifier.width(64.dp),
                            TextStyle(if (item.state == Schedule.State.Soon) text else dim, 13.sp),
                        )
                        Column(GlanceModifier.defaultWeight()) {
                            Text(show.title, style = TextStyle(text, 14.sp, FontWeight.Medium), maxLines = 1)
                            Text(
                                if (item.state == Schedule.State.Missing) tr("schedule-not-on-computer") else episodes(item),
                                style = TextStyle(if (item.state == Schedule.State.Missing) warn else dim, 12.sp),
                                maxLines = 1,
                            )
                        }
                        if (item.state == Schedule.State.Ready) {
                            Image(ImageProvider(R.drawable.ic_play), tr("common-play"), GlanceModifier.size(18.dp), colorFilter = androidx.glance.ColorFilter.tint(accent))
                        }
                    }
                }
            }
        }
    }
}
