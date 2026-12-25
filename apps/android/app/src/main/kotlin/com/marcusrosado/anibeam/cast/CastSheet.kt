package com.marcusrosado.anibeam.cast

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import kotlinx.coroutines.delay

/**
 * How long the core looks for TVs once asked (`crates/playback/src/cast/mod.rs`: six seconds
 * of mDNS beside four of SSDP), and so how long Wi-Fi multicast stays open for it.
 */
internal const val LOOK_FOR_MS = 10_000L

private val main = Handler(Looper.getMainLooper())

/**
 * Wi-Fi multicast, held open while the core looks for TVs. Android's Wi-Fi drops packets
 * sent to a multicast group unless an app holds a [WifiManager.MulticastLock], and mDNS
 * answers come to one; the core's sockets listen in this process, so the lock is held from
 * here. It goes [LOOK_FOR_MS] after the last look began, sheet open or not, since the look
 * runs on in the core and what it finds shows the next time the sheet opens.
 */
internal object Multicast {
    private var lock: WifiManager.MulticastLock? = null
    private val letGo = Runnable { release() }

    /** Holds multicast open for the next [LOOK_FOR_MS]. On the main thread. */
    fun open(context: Context) {
        val held = lock ?: runCatching {
            context.applicationContext.getSystemService(WifiManager::class.java)
                ?.createMulticastLock("anibeam-cast") // i18n: none
                ?.apply { setReferenceCounted(false) }
        }.getOrNull().also { lock = it }
        // Without Wi-Fi the look goes on without it
        runCatching { held?.acquire() }
        main.removeCallbacks(letGo)
        main.postDelayed(letGo, LOOK_FOR_MS)
    }

    fun release() {
        main.removeCallbacks(letGo)
        runCatching { lock?.takeIf { it.isHeld }?.release() }
    }
}

/**
 * Android 17's permission for the local network, in the Nearby devices group. An app that
 * targets 37 or later must hold it for mDNS, SSDP and every connection to a device on the
 * Wi-Fi; below that INTERNET grants it and the docs say not to ask. This app targets 36, so
 * nothing is asked yet; the manifest gains the line when the target moves to 37.
 * https://developer.android.com/privacy-and-security/local-network-permission
 */
internal const val LOCAL_NETWORK = "android.permission.ACCESS_LOCAL_NETWORK" // i18n: none

private const val ANDROID_17 = 37

/** Whether casting has to ask for [LOCAL_NETWORK] first: Android 17, a target of 17 or later, and no grant. */
internal fun asksLocalNetwork(sdk: Int, target: Int, granted: Boolean): Boolean =
    sdk >= ANDROID_17 && target >= ANDROID_17 && !granted

private fun asksLocalNetwork(context: Context): Boolean = asksLocalNetwork(
    Build.VERSION.SDK_INT,
    context.applicationInfo.targetSdkVersion,
    context.checkSelfPermission(LOCAL_NETWORK) == PackageManager.PERMISSION_GRANTED,
)

/** Where the sheet stands with the local network: open, asking, or refused [times]. */
internal sealed interface Access {
    data object Open : Access
    data object Asking : Access
    data class Refused(val times: Int) : Access
}

internal fun Access.refused(): Access = Access.Refused(((this as? Access.Refused)?.times ?: 0) + 1)

/** After two refusals Android shows no prompt again, and only the app's settings can grant it. */
internal val Access.toSettings: Boolean get() = this is Access.Refused && times >= 2

/**
 * The TVs to cast to. Opening it asks for the local network where the app's target needs
 * that, holds Wi-Fi multicast open and has the core look around. A tap links the TV: the
 * row turns busy until the TV answered, then [onLinked] hears whether the player gave its
 * episode along; a TV that does not answer says why here. While linked the first row stops
 * casting.
 */
@Composable
fun CastSheet(casting: Casting, panel: CastPanel, onClose: () -> Unit, onLinked: (handed: Boolean) -> Unit) {
    val context = LocalContext.current
    var access by remember { mutableStateOf(if (asksLocalNetwork(context)) Access.Asking else Access.Open) }
    var round by remember { mutableIntStateOf(0) }
    var looking by remember { mutableStateOf(true) }
    var linking by remember { mutableStateOf<String?>(null) }
    var refusal by remember { mutableStateOf<String?>(null) }
    val linked by rememberUpdatedState(onLinked)
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        access = if (ok) Access.Open else access.refused()
    }
    LaunchedEffect(Unit) {
        if (access == Access.Asking) permission.launch(LOCAL_NETWORK)
    }
    // Back from the app's settings with the permission given
    LifecycleResumeEffect(Unit) {
        if (access is Access.Refused && !asksLocalNetwork(context)) access = Access.Open
        onPauseOrDispose { }
    }
    LaunchedEffect(access, round) {
        if (access != Access.Open) return@LaunchedEffect
        Multicast.open(context)
        casting.look()
        looking = true
        delay(LOOK_FOR_MS)
        looking = false
    }
    DisposableEffect(Unit) { onDispose { Multicast.release() } }
    val devices = panel.devices
    val title = when {
        devices.isNotEmpty() || access is Access.Refused -> tr("phone-player-cast-to")
        looking -> tr("player-cast-searching")
        else -> tr("player-cast-none")
    }
    Sheet(onClose, title) {
        if (panel.linked) SheetRow(tr("phone-cast-stop"), {
            casting.send(Order.Stop)
            onClose()
        }, icon = R.drawable.ic_x)
        devices.forEach { d ->
            DeviceRow(d, busy = linking == d.id) {
                if (linking != null) return@DeviceRow
                refusal = null
                linking = d.id
                casting.send(Order.Connect(d.id)) { done ->
                    // On the main thread even once the sheet went, as the page still has to move
                    main.post {
                        done.onSuccess { linked(it.handed) }.onFailure { refusal = it.message }
                        linking = null
                    }
                }
            }
        }
        refusal?.let { Text(it, Modifier.padding(24.dp, 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error) }
        val now = access
        when {
            now is Access.Refused -> SheetRow(tr("player-cast-allow"), {
                if (now.toSettings) {
                    val app = Uri.fromParts("package", context.packageName, null) // i18n: none
                    runCatching { context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                } else {
                    permission.launch(LOCAL_NETWORK)
                }
            }, icon = R.drawable.ic_wifi)
            now == Access.Open && !looking -> SheetRow(tr("player-cast-look-again"), { round++ }, icon = R.drawable.ic_refresh_cw)
        }
    }
}

/** One TV: its name, what it is, a tick at the linked one, and a wait while it answers. */
@Composable
private fun DeviceRow(d: CastDevice, busy: Boolean, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    ListItem(
        onClick = onTap,
        modifier = Modifier.semantics { if (d.on) selected = true },
        leadingContent = { Glyph(R.drawable.ic_cast, tint = if (d.on) c.primary else c.onSurfaceVariant) },
        supportingContent = { Text(d.kind, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        trailingContent = when {
            busy -> ({ LoadingIndicator(Modifier.size(24.dp)) })
            d.on -> ({ Glyph(R.drawable.ic_check, tint = c.primary) })
            else -> null
        },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent, contentColor = if (d.on) c.primary else c.onSurface),
        contentPadding = PaddingValues(horizontal = 24.dp, vertical = 8.dp),
    ) { Text(d.name, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}
