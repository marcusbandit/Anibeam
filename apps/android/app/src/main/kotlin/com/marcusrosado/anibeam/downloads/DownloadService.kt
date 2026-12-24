package com.marcusrosado.anibeam.downloads

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.marcusrosado.anibeam.App
import com.marcusrosado.anibeam.MainActivity
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.tr
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.launch

/**
 * Keeps the process up while a download moves on this phone, the screen on or off: one
 * notification with how far it is, Pause, and a tap back into Downloads. It goes the moment
 * nothing moves. Killed, Android starts it again and the engine goes on where its pieces
 * were written down.
 */
class DownloadService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var watching: Job? = null
    private var wake: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Android gives five seconds to say what runs, whatever the intent asks
        val now = (Downloads.queue.value as? Load.Ready)?.value
        front(note(this, now))
        when (intent?.action) {
            PAUSE -> {
                pausedHere = now?.moving.orEmpty().map { it.hash }.toSet()
                pressed("pause", pausedHere.toList())
            }
            // Only what the notification paused: one paused on the page stays paused
            RESUME -> {
                pressed("resume", now?.here.orEmpty().filter { it.state == State.Paused && it.hash in pausedHere }.map { it.hash })
                pausedHere = emptySet()
            }
        }
        if (watching == null) watching = scope.launch { follow() }
        return START_STICKY
    }

    private fun front(note: Notification) {
        val type = if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0
        runCatching { ServiceCompat.startForeground(this, NOTE, note, type) }.onFailure {
            // Refused (the day's time is spent, or the app is in the background): ask no more
            // until the person opens Downloads
            spent = true
            stopSelf()
        }
        lockOn()
    }

    private fun pressed(kind: String, hashes: List<String>) {
        if (hashes.isEmpty()) return
        val core = (application as App).core
        scope.launch(Dispatchers.Default) { runCatching { Downloads.act(core, act(kind, "hashes" to hashes)) } }
    }

    private suspend fun follow() {
        var seen = false
        val since = SystemClock.elapsedRealtime()
        // A queue that stays still after the grace never says so again: look once more then
        scope.launch {
            delay(GRACE + 500)
            val queue = (Downloads.queue.value as? Load.Ready)?.value ?: return@launch
            if (!seen && queue.moving.isEmpty()) quit(queue)
        }
        Downloads.queue.filterIsInstance<Load.Ready<Queue>>().collect { (queue) ->
            if (queue.moving.isEmpty()) {
                // A read from before a download started, or before Resume took, is not the end of it
                if (seen || SystemClock.elapsedRealtime() - since > GRACE) quit(queue)
                return@collect
            }
            seen = true
            notifications()?.notify(NOTE, note(this, queue))
        }
    }

    /** Nothing moves: the notification goes, unless the person paused from it and may resume. */
    private fun quit(queue: Queue) {
        val paused = queue.here.any { it.state == State.Paused && it.hash in pausedHere }
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        if (paused) notifications()?.notify(NOTE, note(this, queue, paused = true))
        stopSelf()
    }

    @SuppressLint("WakelockTimeout")
    private fun lockOn() {
        if (wake == null) {
            wake = getSystemService(PowerManager::class.java)
                ?.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "anibeam:downloads") // i18n: none
                ?.apply { setReferenceCounted(false); acquire(LOCK_FOR) }
        }
        if (wifi == null) {
            @Suppress("DEPRECATION")
            val mode = if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_HIGH_PERF else WifiManager.WIFI_MODE_FULL
            wifi = applicationContext.getSystemService(WifiManager::class.java)
                ?.createWifiLock(mode, "anibeam:downloads") // i18n: none
                ?.apply { setReferenceCounted(false); acquire() }
        }
    }

    // Android 15 gives a dataSync service six hours a day: past that it must stop
    override fun onTimeout(startId: Int, fgsType: Int) {
        spent = true
        stopSelf()
    }

    override fun onDestroy() {
        scope.cancel()
        runCatching { wake?.release() }
        runCatching { wifi?.release() }
        super.onDestroy()
    }

    companion object {
        private const val NOTE = 1
        private const val PAUSE = "com.marcusrosado.anibeam.PAUSE" // i18n: none
        private const val RESUME = "com.marcusrosado.anibeam.RESUME" // i18n: none
        const val CHANNEL = "downloads" // i18n: none
        const val READY = "ready" // i18n: none
        private const val LOCK_FOR = 6 * 60 * 60 * 1000L
        private const val GRACE = 8_000L

        /** What Pause in the notification paused, so the notification stays to resume those. */
        @Volatile private var pausedHere: Set<String> = emptySet()

        /** Android refused or timed the service out; set again when the person opens Downloads. */
        @Volatile var spent = false

        @Volatile private var asked = 0L

        /** Starts the service, once, when something moves. Refused in the background, it is asked again later. */
        fun ensure(context: Context) {
            val now = System.currentTimeMillis()
            if (spent || now - asked < 5_000) return
            asked = now
            runCatching { ContextCompat.startForegroundService(context, Intent(context, DownloadService::class.java)) }
        }

        fun Context.notifications(): NotificationManager? {
            val nm = getSystemService(NotificationManager::class.java) ?: return null
            if (Build.VERSION.SDK_INT >= 26 && nm.getNotificationChannel(CHANNEL) == null) {
                nm.createNotificationChannel(NotificationChannel(CHANNEL, tr("notify-channel-downloads"), NotificationManager.IMPORTANCE_LOW))
                nm.createNotificationChannel(NotificationChannel(READY, tr("notify-channel-ready"), NotificationManager.IMPORTANCE_DEFAULT))
            }
            return nm
        }

        /** Whether a notification would show at all. */
        fun allowed(context: Context) = Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

        /** Opens the app on Downloads. */
        fun opener(context: Context): PendingIntent = PendingIntent.getActivity(
            context, 0,
            Intent(context, MainActivity::class.java).setData(Uri.parse(Links.DOWNLOADS)).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        private fun note(context: Context, queue: Queue?, paused: Boolean = false): Notification {
            context.notifications()
            val moving = if (paused) queue?.here.orEmpty().filter { it.state == State.Paused && it.hash in pausedHere } else queue?.moving.orEmpty()
            val size = moving.sumOf { it.size }
            val got = moving.sumOf { it.size * it.done / 1000 }
            val percent = if (size > 0) (got * 100 / size).toInt() else -1
            val title = when (moving.size) {
                0 -> tr("notify-fallback-title")
                1 -> tr("notify-downloading", "called" to moving[0].title)
                else -> tr("notify-many", "count" to moving.size)
            }
            val text = when {
                paused -> tr("dl-state-paused")
                size == 0L -> tr("notify-starting")
                else -> tr("notify-progress-of", "percent" to percent, "done" to bytes(got), "size" to bytes(size))
            }
            val action = if (paused) RESUME else PAUSE
            val press = Intent(context, DownloadService::class.java).setAction(action)
            val pending = if (Build.VERSION.SDK_INT >= 26) {
                PendingIntent.getForegroundService(context, 1, press, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            } else {
                PendingIntent.getService(context, 1, press, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            }
            return NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(if (paused) android.R.drawable.stat_sys_download_done else android.R.drawable.stat_sys_download)
                .setContentTitle(title)
                .setContentText(text)
                .setOngoing(!paused)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setSilent(true)
                .setCategory(NotificationCompat.CATEGORY_PROGRESS)
                .setContentIntent(opener(context))
                .apply { if (!paused) setProgress(1000, (percent * 10).coerceAtLeast(0), percent < 0) }
                .addAction(0, tr(if (paused) "dl-resume" else "dl-pause"), pending)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .build()
        }
    }
}
