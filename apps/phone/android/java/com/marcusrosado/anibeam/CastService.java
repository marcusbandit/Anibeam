package com.marcusrosado.anibeam;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.VolumeProvider;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The linked TV in the notification shade and on the lock screen, with its buttons, its bar
 * and the phone's volume keys. As a foreground service it also keeps this phone awake enough
 * to send the episode while its screen is off. It holds no state of its own: Rust sends what
 * to show as one JSON object (`cast::Remote`), and every button goes back through
 * {@link #pressed}, which it registers before the first {@link #show}.
 */
public final class CastService extends Service {
    private static final String CHANNEL = "cast";
    private static final int ID = 2;
    private static final int VOLUME_STEPS = 20;
    /** A paused TV may be left for the night; the link does not hold the phone awake for it. */
    private static final long HOLD_PAUSED = 10 * 60 * 1000L;
    /** ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE. */
    private static final int CONNECTED_DEVICE = 1 << 4;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    /** The last thing Rust said, null once the link has ended. Read on the main thread. */
    private static JSONObject shown;
    private static CastService running;

    private MediaSession session;
    private VolumeProvider volume;
    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock wifi;
    private String posterPath = "";
    private Bitmap poster;
    private String metadata = "";

    /** A button: "play", "pause", "next", "prev", "seek", "by", "volume" or "stop". */
    static native void pressed(String what, long value);

    /** Shows `json`, starting the service with the first. Any thread. */
    public static void show(final Context context, String json) throws JSONException {
        final JSONObject next = new JSONObject(json);
        MAIN.post(new Runnable() {
            @Override
            public void run() {
                shown = next;
                if (running != null) {
                    running.apply();
                    return;
                }
                try {
                    context.startForegroundService(new Intent(context, CastService.class));
                } catch (RuntimeException e) {
                    // Android 12 and later refuse one from the background; the next change
                    // with the app open starts it.
                    android.util.Log.i("AnibeamCore", "the cast service did not start: " + e);
                }
            }
        });
    }

    /** The link ended. Any thread. */
    public static void end(final Context context) {
        MAIN.post(new Runnable() {
            @Override
            public void run() {
                shown = null;
                // One still starting stops itself once it is in the foreground, as it must be.
                if (running != null) context.stopService(new Intent(context, CastService.class));
            }
        });
    }

    @Override
    public void onCreate() {
        session = new MediaSession(this, "anibeam-cast");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                pressed("play", 0);
            }

            @Override
            public void onPause() {
                pressed("pause", 0);
            }

            @Override
            public void onSkipToNext() {
                pressed("next", 0);
            }

            @Override
            public void onSkipToPrevious() {
                pressed("prev", 0);
            }

            @Override
            public void onSeekTo(long to) {
                pressed("seek", to);
            }

            @Override
            public void onFastForward() {
                pressed("by", 10000);
            }

            @Override
            public void onRewind() {
                pressed("by", -10000);
            }

            @Override
            public void onStop() {
                pressed("stop", 0);
            }
        });
        PowerManager power = (PowerManager) getSystemService(Context.POWER_SERVICE);
        awake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "anibeam:cast");
        awake.setReferenceCounted(false);
        WifiManager manager = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        // WIFI_MODE_FULL_HIGH_PERF: the radio does not doze between the TV's requests.
        wifi = manager.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "anibeam:cast");
        wifi.setReferenceCounted(false);
        running = this;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String button = intent != null ? intent.getAction() : null;
        if (button != null) pressed(button, 0);
        apply();
        if (shown == null) stopSelf();
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        running = null;
        awake.release();
        wifi.release();
        session.setActive(false);
        session.release();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** Brings the session, the holds and the notification in step with `shown`. */
    private void apply() {
        JSONObject s = shown != null ? shown : new JSONObject();
        boolean playing = s.optBoolean("playing");
        boolean busy = s.optBoolean("busy");
        hold(playing || busy);
        readPoster(s.isNull("poster") ? "" : s.optString("poster"));
        describe(s);
        state(s, playing, busy);
        volume(s.optInt("volume", -1));
        session.setActive(shown != null);

        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(
                CHANNEL, s.optString("channel", "Casting"), NotificationManager.IMPORTANCE_LOW));
        Notification n = notification(s, playing || busy);
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(ID, n, CONNECTED_DEVICE);
        } else {
            startForeground(ID, n);
        }
    }

    private void hold(boolean sending) {
        if (sending) {
            awake.acquire();
            wifi.acquire();
        } else {
            awake.acquire(HOLD_PAUSED);
            wifi.release();
        }
    }

    private void readPoster(String path) {
        if (path.equals(posterPath)) return;
        posterPath = path;
        poster = path.isEmpty() ? null : BitmapFactory.decodeFile(path);
    }

    private void describe(JSONObject s) {
        String now = s.optString("title") + "\n" + s.optString("episode") + "\n" + s.optString("place")
                + "\n" + s.optLong("duration") + "\n" + posterPath;
        // Set again only when it changed: the shade redraws the poster with each.
        if (now.equals(metadata)) return;
        metadata = now;
        MediaMetadata.Builder b = new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, s.optString("title"))
                .putString(MediaMetadata.METADATA_KEY_ARTIST, line(s))
                .putLong(MediaMetadata.METADATA_KEY_DURATION, s.optLong("duration"));
        if (poster != null) b.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, poster);
        session.setMetadata(b.build());
    }

    private static String line(JSONObject s) {
        String episode = s.optString("episode");
        return episode.isEmpty() ? s.optString("place") : episode;
    }

    private void state(JSONObject s, boolean playing, boolean busy) {
        long can = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_STOP | PlaybackState.ACTION_FAST_FORWARD | PlaybackState.ACTION_REWIND;
        if (s.optLong("duration") > 0) can |= PlaybackState.ACTION_SEEK_TO;
        if (s.optBoolean("prev")) can |= PlaybackState.ACTION_SKIP_TO_PREVIOUS;
        if (s.optBoolean("next")) can |= PlaybackState.ACTION_SKIP_TO_NEXT;
        int state = busy ? PlaybackState.STATE_BUFFERING
                : playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED;
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(can)
                .setState(state, s.optLong("position"), playing ? 1f : 0f)
                .build());
    }

    /** The phone's volume keys move the TV's volume, where the TV lets them. */
    private void volume(int percent) {
        int step = Math.round(percent * VOLUME_STEPS / 100f);
        if (percent < 0) {
            if (volume != null) session.setPlaybackToLocal(
                    new android.media.AudioAttributes.Builder()
                            .setUsage(android.media.AudioAttributes.USAGE_MEDIA).build());
            volume = null;
        } else if (volume == null) {
            volume = new VolumeProvider(VolumeProvider.VOLUME_CONTROL_ABSOLUTE, VOLUME_STEPS, step) {
                @Override
                public void onSetVolumeTo(int to) {
                    set(to);
                }

                @Override
                public void onAdjustVolume(int by) {
                    if (by != 0) set(getCurrentVolume() + by);
                }

                private void set(int to) {
                    int at = Math.max(0, Math.min(VOLUME_STEPS, to));
                    // At once, so holding the key counts on from here and not from the TV.
                    setCurrentVolume(at);
                    pressed("volume", at * 100L / VOLUME_STEPS);
                }
            };
            session.setPlaybackToRemote(volume);
        } else if (volume.getCurrentVolume() != step) {
            volume.setCurrentVolume(step);
        }
    }

    private Notification notification(JSONObject s, boolean playing) {
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (open == null) open = new Intent();
        open.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED);
        Notification.MediaStyle style = new Notification.MediaStyle().setMediaSession(session.getSessionToken());
        Notification.Builder b = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(getResources().getIdentifier("ic_cast", "drawable", getPackageName()))
                .setContentTitle(s.optString("title"))
                .setContentText(line(s))
                .setSubText(s.optString("place"))
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setContentIntent(PendingIntent.getActivity(this, 0, open, FLAGS));
        if (poster != null) b.setLargeIcon(poster);
        // Android 13 and later draw the session's own buttons; these are for the ones before.
        if (s.optLong("duration") > 0) {
            int play = 0;
            if (s.optBoolean("prev")) {
                b.addAction(button(s, "prev", android.R.drawable.ic_media_previous));
                play = 1;
            }
            b.addAction(playing ? button(s, "pause", android.R.drawable.ic_media_pause)
                    : button(s, "play", android.R.drawable.ic_media_play));
            if (s.optBoolean("next")) b.addAction(button(s, "next", android.R.drawable.ic_media_next));
            style.setShowActionsInCompactView(play);
        }
        return b.setStyle(style).build();
    }

    /** PendingIntent.FLAG_IMMUTABLE is 1 << 26, spelled out as in TorrentService. */
    private static final int FLAGS = PendingIntent.FLAG_UPDATE_CURRENT | (1 << 26);

    private Notification.Action button(JSONObject s, String what, int icon) {
        JSONObject words = s.optJSONObject("words");
        String name = words != null ? words.optString(what) : "";
        Intent press = new Intent(this, CastService.class).setAction(what);
        PendingIntent sent = PendingIntent.getService(this, 0, press, FLAGS);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), name, sent).build();
    }
}
