package com.marcusrosado.anibeam.player

import android.view.Surface

/** The player's half of the Rust library (`rust/src/player/jni.rs`). Only [NativePlayback] calls it. */
internal object PlayerNative {
    init {
        System.loadLibrary("anibeam")
    }

    /** Hears the player, on its own threads. */
    interface Sink {
        /** What the page shows, as JSON (`rust/src/player/shown.rs`). */
        fun shown(json: ByteArray)

        /** Where it plays, and how far ahead it holds, in seconds. */
        fun at(position: Double, cached: Double)
    }

    @JvmStatic external fun listen(sink: Sink)

    /** A debug build only: mpv's log level may then come from `adb shell setprop debug.anibeam.mpv`. */
    @JvmStatic external fun debugBuild()

    /** Android's default network changed, what it costs did, or Android validated it ([ready]). */
    @JvmStatic external fun network(metered: Boolean, ready: Boolean)

    /** mpv draws into [surface] from now on. */
    @JvmStatic external fun attach(surface: Surface, width: Int, height: Int)

    @JvmStatic external fun resize(width: Int, height: Int)

    /** mpv lets go of the Surface before this returns. */
    @JvmStatic external fun detach()
}
