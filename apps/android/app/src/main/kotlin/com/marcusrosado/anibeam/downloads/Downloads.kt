package com.marcusrosado.anibeam.downloads

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.view
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch
import kotlinx.coroutines.selects.onTimeout
import kotlinx.coroutines.selects.select
import kotlinx.serialization.json.JsonObject

/**
 * The phone's downloads for the life of the process, whether a page shows them or not: the
 * one read of the queue the page and the notification share, the hold for Wi-Fi, and the
 * service that keeps the process up while something moves.
 *
 * The queue is read once a second while the page looks or something moves, and twice a
 * minute otherwise, when only a subscription can start something. A change the core says
 * reads it at once.
 */
object Downloads {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val read = MutableStateFlow<Load<Queue>>(Load.Waiting)
    val queue: StateFlow<Load<Queue>> = read.asStateFlow()

    private val wake = Channel<Unit>(Channel.CONFLATED)
    @Volatile private var looking = 0
    @Volatile private var started = false

    /** Started with the process; a test's app is not. */
    val running get() = started

    lateinit var prefs: Prefs
        private set

    /** Whether the person's network costs nothing per byte, as Android last said. */
    private val free = MutableStateFlow<Boolean?>(null)

    /** Starts with the process. A second call does nothing. */
    @Synchronized
    fun start(context: Context, core: Core) {
        if (started) return
        started = true
        val app = context.applicationContext
        prefs = Prefs(File(app.filesDir, "phone.json"))
        watchNetwork(app)
        scope.launch { hold(core) }
        scope.launch { poll(app, core) }
        scope.launch {
            core.says.collect { said ->
                if (said is Said.Series || (said is Said.Event && said.kind.contains(WAKES))) poke()
            }
        }
    }

    /** A page that shows the queue is open, or closed again. */
    fun look(on: Boolean) {
        looking += if (on) 1 else -1
        // In the foreground again, Android lets the service start again
        if (on) {
            DownloadService.spent = false
            // Settings writes the same file
            if (running) choice.value = prefs.wifiOnly
        }
        poke()
    }

    /** Reads the queue now, after a button or a change. */
    fun poke() {
        wake.trySend(Unit)
    }

    /** Wi-Fi only was turned on or off. */
    fun wifiOnly(on: Boolean) {
        prefs.setWifiOnly(on)
        choice.value = on
    }

    /** Wi-Fi only as the person last set it, so a change sends the hold again. */
    private val choice = MutableStateFlow(true)

    private suspend fun hold(core: Core) {
        choice.value = prefs.wifiOnly
        // The engine starts held, so nothing downloads until this says otherwise
        combine(free, choice) { free, wifiOnly -> wifiOnly && free != true }.collectLatest { held ->
            while (true) {
                try {
                    core.view<JsonObject, Done>("downloads.do", act("hold", "held" to held))
                    poke()
                    break
                } catch (_: CoreException) {
                    // The core may still be opening: again in a moment
                    delay(HOLD_AGAIN)
                }
            }
        }
    }

    private fun watchNetwork(context: Context) {
        val net = context.getSystemService(ConnectivityManager::class.java) ?: return
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                free.value = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ||
                    (Build.VERSION.SDK_INT >= 30 && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_TEMPORARILY_NOT_METERED))
            }

            override fun onLost(network: Network) {
                free.value = false
            }
        }
        runCatching { net.registerDefaultNetworkCallback(callback) }
        // Until the first answer, what the network is now
        free.value = net.activeNetwork?.let(net::getNetworkCapabilities)
            ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ?: false
    }

    private suspend fun poll(context: Context, core: Core) {
        val ready = Ready(context)
        while (true) {
            val now = try {
                Load.Ready(core.view<JsonObject, Queue>("downloads", JsonObject(emptyMap())))
            } catch (e: CoreException) {
                Load.Failed(e.message)
            }
            if (now != read.value) read.value = now
            val queue = now.let { (it as? Load.Ready)?.value }
            if (queue != null) {
                ready.see(queue.here)
                if (queue.moving.isNotEmpty()) DownloadService.ensure(context)
            }
            val moving = queue?.moving?.isNotEmpty() == true
            val wait = if (looking > 0 || moving) FAST else SLOW
            select {
                wake.onReceive { }
                onTimeout(wait) { }
            }
            // Many changes in a beat read once
            delay(BEAT)
        }
    }

    /** One of the page's buttons, then the queue read again. */
    suspend fun act(core: Core, body: JsonObject): Done =
        core.view<JsonObject, Done>("downloads.do", body).also { poke() }

    private const val FAST = 1_000L
    private const val SLOW = 30_000L
    private const val BEAT = 60L
    private const val HOLD_AGAIN = 2_000L

    /** The core's events that can mean a download started or stopped. */
    private val WAKES = Regex("Torrent|Download|Subscri|Roll") // i18n: none
}

/** A `downloads.do` body: `act("pause", "hashes" to listOf(hash))`. */
fun act(kind: String, vararg fields: Pair<String, Any>): JsonObject = JsonObject(
    buildMap {
        put("do", kotlinx.serialization.json.JsonPrimitive(kind)) // i18n: none
        fields.forEach { (k, v) ->
            put(
                k,
                when (v) {
                    is Boolean -> kotlinx.serialization.json.JsonPrimitive(v)
                    is Number -> kotlinx.serialization.json.JsonPrimitive(v)
                    is String -> kotlinx.serialization.json.JsonPrimitive(v)
                    is List<*> -> kotlinx.serialization.json.JsonArray(v.map { kotlinx.serialization.json.JsonPrimitive(it.toString()) })
                    else -> error("no json for $v") // i18n: none
                },
            )
        }
    },
)
