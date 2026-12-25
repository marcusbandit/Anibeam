package com.marcusrosado.anibeam.cast

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.MediaMetadata
import android.media.VolumeProvider
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import androidx.core.app.ServiceCompat
import com.marcusrosado.anibeam.MainActivity
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/**
 * The linked TV in the notification shade and on the lock screen, with its buttons, its bar,
 * a headset's buttons and the phone's volume keys. As a foreground service of the connected
 * device kind, with the CPU and the Wi-Fi held awake while the TV plays, it keeps this phone
 * sending the episode with its screen off. It holds nothing of its own: it shows what
 * [Casting] reads, and every button is an order to it.
 */
class CastService : Service() {
    private lateinit var session: MediaSession
    private var volume: VolumeProvider? = null
    private lateinit var awake: PowerManager.WakeLock
    private lateinit var wifi: WifiManager.WifiLock
    private var described = ""
    private var told: Told? = null
    private var stuckSince: Long? = null
    private val unstuck = Runnable { runCatching { wifi.release() } }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        session = MediaSession(this, "anibeam-cast").apply { // i18n: none
            setCallback(object : MediaSession.Callback() {
                override fun onPlay() = order(Order.Play)
                override fun onPause() = order(Order.Pause)
                override fun onSkipToNext() = order(Order.Next)
                override fun onSkipToPrevious() = order(Order.Prev)
                override fun onSeekTo(pos: Long) = order(Order.Seek(pos / 1000.0))
                override fun onFastForward() = order(Order.Jump(10.0))
                override fun onRewind() = order(Order.Jump(-10.0))
                override fun onStop() = order(Order.Stop)
            })
        }
        awake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "anibeam:cast") // i18n: none
            .apply { setReferenceCounted(false) }
        // High performance: the radio does not doze between the TV's requests
        @Suppress("DEPRECATION")
        wifi = applicationContext.getSystemService(WifiManager::class.java).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "anibeam:cast") // i18n: none
            .apply { setReferenceCounted(false) }
        running = this
        starting = false
        heard()
    }

    /**
     * Android hands headset buttons only to an app it has heard play, and a TV's sound is not
     * this phone's: a quarter second of silence makes the session the one the buttons go to.
     */
    private fun heard() = runCatching {
        val frames = 11_025
        val track = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build())
            .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(44_100).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
            .setTransferMode(AudioTrack.MODE_STATIC)
            .setBufferSizeInBytes(frames * 2)
            .build()
        track.write(ShortArray(frames), 0, frames)
        track.play()
        Handler(Looper.getMainLooper()).postDelayed({ runCatching { track.stop() }; track.release() }, 400)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Android gives five seconds to be in the foreground, whatever the intent asks
        apply(shown)
        when (intent?.action) {
            PLAY -> order(Order.Play)
            PAUSE -> order(Order.Pause)
            NEXT -> order(Order.Next)
            PREV -> order(Order.Prev)
        }
        if (!shown.linked) stop()
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        running = null
        main.removeCallbacks(unstuck)
        awake.release()
        wifi.release()
        session.isActive = false
        session.release()
        super.onDestroy()
    }

    /** The poster came: everything is said again with it. */
    private fun redraw() {
        described = ""
        told = null
        if (shown.linked) apply(shown)
    }

    private fun order(order: Order) {
        Casting.existing()?.send(order)
    }

    private fun stop() {
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    /** Brings the session, the holds and the notification in step with [p]. */
    private fun apply(p: CastPanel) {
        // A TV stuck opening, switched off at the wall say, holds the phone for a while only
        val clock = SystemClock.elapsedRealtime()
        stuckSince = if (p.busy && !p.playing) stuckSince ?: clock else null
        val stuckLeft = stuckSince?.let { HOLD_BUSY - (clock - it) }
        main.removeCallbacks(unstuck)
        if (p.playing) {
            awake.acquire()
            wifi.acquire()
        } else if (stuckLeft != null && stuckLeft > 0) {
            awake.acquire(stuckLeft)
            wifi.acquire()
            main.postDelayed(unstuck, stuckLeft)
        } else if (stuckLeft != null) {
            awake.release()
            wifi.release()
        } else {
            // A paused TV may be left for the night; the link does not hold the phone awake for it
            awake.acquire(HOLD_PAUSED)
            wifi.release()
        }
        val now = Told(p, SystemClock.elapsedRealtime())
        // Android counts a playing episode's seconds itself; only news goes to it
        if (told?.follows(now) == true) return
        told = now
        describe(p)
        state(p)
        volume(p)
        session.isActive = p.linked
        val channel = NotificationChannel(CHANNEL, tr("nav-cast"), NotificationManager.IMPORTANCE_LOW)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        ServiceCompat.startForeground(this, ID, notification(p), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
    }

    private fun describe(p: CastPanel) {
        val now = listOf(p.title, p.episode, p.place, p.duration, p.poster).joinToString("\n")
        // Set again only when it changed: the shade redraws the poster with each
        if (now == described) return
        described = now
        val b = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, p.title.ifEmpty { p.place })
            .putString(MediaMetadata.METADATA_KEY_ARTIST, p.episode.ifEmpty { p.place })
            .putLong(MediaMetadata.METADATA_KEY_DURATION, (p.duration * 1000).toLong())
        poster?.let { b.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
        session.setMetadata(b.build())
    }

    private fun state(p: CastPanel) {
        var can = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_STOP or PlaybackState.ACTION_FAST_FORWARD or PlaybackState.ACTION_REWIND
        if (p.duration > 0) can = can or PlaybackState.ACTION_SEEK_TO
        if (p.prev) can = can or PlaybackState.ACTION_SKIP_TO_PREVIOUS
        if (p.next) can = can or PlaybackState.ACTION_SKIP_TO_NEXT
        val state = when {
            p.busy -> PlaybackState.STATE_BUFFERING
            p.playing -> PlaybackState.STATE_PLAYING
            else -> PlaybackState.STATE_PAUSED
        }
        session.setPlaybackState(
            PlaybackState.Builder().setActions(can).setState(state, (p.position * 1000).toLong(), if (p.playing) 1f else 0f).build(),
        )
    }

    /** The volume keys move the TV's volume, where the TV lets them. */
    private fun volume(p: CastPanel) {
        val level = p.volume
        if (level == null) {
            if (volume != null) session.setPlaybackToLocal(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
            volume = null
            return
        }
        val step = (level * STEPS).roundToInt()
        val held = volume
        if (held == null) {
            volume = object : VolumeProvider(VOLUME_CONTROL_ABSOLUTE, STEPS, step) {
                override fun onSetVolumeTo(volume: Int) = set(volume)
                override fun onAdjustVolume(direction: Int) {
                    if (direction != 0) set(currentVolume + direction)
                }

                private fun set(to: Int) {
                    val at = to.coerceIn(0, STEPS)
                    // At once, so a key held down counts on from here and not from the TV
                    currentVolume = at
                    order(Order.Volume(at.toDouble() / STEPS))
                }
            }.also(session::setPlaybackToRemote)
        } else if (held.currentVolume != step) {
            held.currentVolume = step
        }
    }

    private fun notification(p: CastPanel): Notification {
        val open = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java).setAction(OPEN).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            FLAGS,
        )
        val style = Notification.MediaStyle().setMediaSession(session.sessionToken)
        val b = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_cast)
            .setContentTitle(p.title.ifEmpty { p.place })
            .setContentText(p.episode.ifEmpty { p.line })
            .setSubText(p.place)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setContentIntent(open)
        poster?.let(b::setLargeIcon)
        // Android 13 and later draw the session's own buttons; these are for the ones before
        if (p.holds) {
            var at = 0
            if (p.prev) {
                b.addAction(button(PREV, android.R.drawable.ic_media_previous, tr("phone-cast-previous")))
                at = 1
            }
            b.addAction(
                if (p.playing || p.busy) button(PAUSE, android.R.drawable.ic_media_pause, tr("phone-cast-pause"))
                else button(PLAY, android.R.drawable.ic_media_play, tr("common-play")),
            )
            if (p.next) b.addAction(button(NEXT, android.R.drawable.ic_media_next, tr("phone-cast-next")))
            style.setShowActionsInCompactView(at)
        }
        return b.setStyle(style).build()
    }

    private fun button(action: String, icon: Int, name: String): Notification.Action {
        val press = PendingIntent.getService(this, action.hashCode(), Intent(this, CastService::class.java).setAction(action), FLAGS)
        return Notification.Action.Builder(Icon.createWithResource(this, icon), name, press).build()
    }

    /** What was last shown and when, so a playing episode's ticking position is no news. */
    private class Told(val p: CastPanel, val at: Long) {
        fun follows(now: Told): Boolean {
            val ran = if (p.playing) (now.at - at) / 1000.0 else 0.0
            return now.p.copy(position = p.position) == p && abs(now.p.position - (p.position + ran)) < 1.5
        }
    }

    companion object {
        private const val CHANNEL = "cast" // i18n: none
        private const val ID = 3
        private const val STEPS = 20
        private const val HOLD_PAUSED = 10 * 60 * 1000L
        /** How long a TV that keeps opening or buffering holds the phone awake. */
        private const val HOLD_BUSY = 2 * 60 * 1000L
        private const val FLAGS = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

        /** The intent a tap on the notification opens the app with: the panel. */
        const val OPEN = "com.marcusrosado.anibeam.CAST" // i18n: none
        private const val PLAY = "play" // i18n: none
        private const val PAUSE = "pause" // i18n: none
        private const val NEXT = "next" // i18n: none
        private const val PREV = "prev" // i18n: none

        private val main = Handler(Looper.getMainLooper())

        /** A poster read at no more than [ART] across: the notification goes over binder whole. */
        private fun small(path: String): Bitmap? {
            val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(path, size)
            var step = 1
            while (maxOf(size.outWidth, size.outHeight) / step > ART) step *= 2
            return BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = step })
        }

        private const val ART = 512

        /** What the link shows, and its poster. Read and written on the main thread. */
        private var shown = CastPanel()
        private var poster: Bitmap? = null
        private var running: CastService? = null
        private var starting = false

        /** Shows [casting]'s link from now on, starting the service with the link and ending it with it. */
        internal fun follow(context: Context, casting: Casting) {
            val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
            // The poster is read off the main thread, once per file
            scope.launch {
                casting.panel.map { it.poster }.distinctUntilChanged().collect { path ->
                    val read = path?.let { runCatching { small(it) }.getOrNull() }
                    main.post {
                        poster = read
                        running?.redraw()
                    }
                }
            }
            scope.launch {
                casting.panel.collect { p ->
                    main.post {
                        shown = p
                        when {
                            running != null && p.linked -> running?.apply(p)
                            running != null -> running?.stop()
                            p.linked && !starting -> starting = start(context)
                        }
                    }
                }
            }
        }

        /** Whether Android took the start. From the background it refuses; the next change tries again. */
        private fun start(context: Context): Boolean = try {
            context.startForegroundService(Intent(context, CastService::class.java))
            true
        } catch (_: RuntimeException) {
            false
        }
    }
}
