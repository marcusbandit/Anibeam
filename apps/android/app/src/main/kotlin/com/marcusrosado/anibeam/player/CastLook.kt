package com.marcusrosado.anibeam.player

import android.content.Context
import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper

/**
 * How long the core looks for devices once asked (`crates/playback/src/cast/mod.rs`: six
 * seconds of mDNS beside four of SSDP), and so how long Wi-Fi multicast stays open for it.
 */
internal const val LOOK_FOR_MS = 10_000L

/**
 * Wi-Fi multicast, held open while the core looks for devices. Android's Wi-Fi drops packets
 * sent to a multicast group unless an app holds a [WifiManager.MulticastLock], and mDNS answers
 * come to one; the core's own sockets listen, in this process, so the lock is held from here.
 * It goes [LOOK_FOR_MS] after the last look began, sheet open or not, since the look runs on
 * in the core and what it finds shows the next time the sheet opens.
 */
internal object Multicast {
    private var lock: WifiManager.MulticastLock? = null
    private val main by lazy { Handler(Looper.getMainLooper()) }
    private val letGo = Runnable { release() }

    /** Holds multicast open for the next [LOOK_FOR_MS]. Called on the main thread. */
    fun open(context: Context) {
        val held = lock ?: runCatching {
            context.applicationContext.getSystemService(WifiManager::class.java)
                ?.createMulticastLock("anibeam-cast") // i18n: none
                ?.apply { setReferenceCounted(false) }
        }.getOrNull().also { lock = it }
        // Without CHANGE_WIFI_MULTICAST_STATE, or without Wi-Fi, the look goes on without it
        runCatching { held?.acquire() }
        main.removeCallbacks(letGo)
        main.postDelayed(letGo, LOOK_FOR_MS)
    }

    /** Whether multicast is held open now. */
    val held: Boolean get() = lock?.isHeld == true

    fun release() {
        main.removeCallbacks(letGo)
        runCatching { lock?.takeIf { it.isHeld }?.release() }
    }
}

/**
 * Android 17's permission for the local network (`Manifest.permission.ACCESS_LOCAL_NETWORK`,
 * in the Nearby devices group). An app that targets 37 or later must hold it for mDNS, SSDP
 * and every connection to a device on the Wi-Fi; below that INTERNET grants it, and the
 * docs say not to declare or ask for it. This app targets 36, so nothing is asked yet; the
 * manifest gains the line when the target moves to 37.
 * https://developer.android.com/privacy-and-security/local-network-permission
 */
internal const val LOCAL_NETWORK = "android.permission.ACCESS_LOCAL_NETWORK" // i18n: none

/** The first Android with [LOCAL_NETWORK]. */
private const val ANDROID_17 = 37

/** Whether casting has to ask for [LOCAL_NETWORK] first: a phone and a target of 17 or later, and no grant. */
internal fun asksLocalNetwork(sdk: Int, target: Int, granted: Boolean): Boolean =
    sdk >= ANDROID_17 && target >= ANDROID_17 && !granted

internal fun asksLocalNetwork(context: Context): Boolean = asksLocalNetwork(
    Build.VERSION.SDK_INT,
    context.applicationInfo.targetSdkVersion,
    context.checkSelfPermission(LOCAL_NETWORK) == PackageManager.PERMISSION_GRANTED,
)

/** Where the device sheet stands with the local network: open, asking, or refused [times]. */
internal sealed interface Access {
    data object Open : Access
    data object Asking : Access
    data class Refused(val times: Int) : Access
}

/** Where one more refusal leaves it. */
internal fun Access.refused(): Access = Access.Refused(((this as? Access.Refused)?.times ?: 0) + 1)

/**
 * Whether a second ask after [this] goes to the app's settings instead: Android shows its own
 * prompt again after one refusal, and after two only Settings can grant it.
 */
internal val Access.toSettings: Boolean get() = this is Access.Refused && times >= 2
