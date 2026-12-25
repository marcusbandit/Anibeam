package com.marcusrosado.anibeam.cast

import android.content.Context
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.onCpu
import com.marcusrosado.anibeam.core.read
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.player.RateAsk
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.launch
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** What the cast pages draw (`rust/src/views/cast.rs`). Every rule behind it is the core's. */
@Immutable
@Serializable
data class CastPanel(
    val linked: Boolean = false,
    val device: String = "",
    val place: String = "",
    val line: String = "",
    val failed: Boolean = false,
    val busy: Boolean = false,
    val playing: Boolean = false,
    val file: Long = 0,
    val series: Long = 0,
    val title: String = "",
    val episode: String = "",
    val poster: String? = null,
    val position: Double = 0.0,
    val duration: Double = 0.0,
    val bands: List<List<Double>> = emptyList(),
    val skip: String? = null,
    val prev: Boolean = false,
    val next: Boolean = false,
    val audio: List<CastTrack> = emptyList(),
    val subtitles: List<CastTrack> = emptyList(),
    @SerialName("subtitles_off") val subtitlesOff: Boolean = false,
    val volume: Double? = null,
    val muted: Boolean = false,
    val devices: List<CastDevice> = emptyList(),
    /** The rewatch question while it is up: true once pressed. */
    val rewatch: Boolean? = null,
    /** The rating prompt once the last episode is marked. */
    val rate: RateAsk? = null,
    /** How a score went, said once. */
    val said: String? = null,
) {
    /** An episode is on the TV, or one was asked for. */
    val holds get() = file != 0L
}

@Immutable
@Serializable
data class CastTrack(val id: Long, val label: String, val on: Boolean = false)

/** A TV in the sheet; [kind] is its model or the word for a TV. */
@Immutable
@Serializable
data class CastDevice(val id: String, val name: String, val kind: String, val on: Boolean = false)

/** An order for the TV; the JSON is what `views::cast::Order` reads. */
sealed class Order(val json: String) {
    /** The order answers one of the questions about the show, which the panel shows. */
    val asks get() = this is Rewatch || this is Rate || this is NotNow

    class Connect(device: String) : Order("""{"connect":{"device":${JsonPrimitive(device)}}}""")
    class Episode(file: Long) : Order("""{"episode":{"file":$file}}""")
    class Seek(to: Double) : Order("""{"seek":{"to":$to}}""")
    class Jump(by: Double) : Order("""{"jump":{"by":$by}}""")
    class Audio(track: Long) : Order("""{"audio":{"track":$track}}""")
    class Subtitles(track: Long?) : Order("""{"subtitles":{"track":$track}}""")
    class Volume(val level: Double) : Order("""{"volume":{"level":$level}}""")
    class Mute(muted: Boolean? = null) : Order(if (muted == null) """{"mute":{}}""" else """{"mute":{"muted":$muted}}""")
    data object Play : Order("\"play\"")
    data object Pause : Order("\"pause\"")
    data object Toggle : Order("\"toggle\"")
    data object Retry : Order("\"retry\"")
    data object Next : Order("\"next\"")
    data object Prev : Order("\"prev\"")
    data object Skip : Order("\"skip\"")
    data object Stop : Order("\"stop\"")
    data object Rewatch : Order("\"rewatch\"")
    /** A score for [series] from the rating prompt; null takes one away. */
    class Rate(series: Long, score: Double?) : Order("""{"rate":{"series":$series,"score":$score}}""")
    data object NotNow : Order("\"not_now\"")
}

/** What an order did: whether the player here gave its episode to the TV, and a line to say. */
@Serializable
class Done(val handed: Boolean = false, val said: String? = null)

/**
 * The link as the app sees it, for the process: the panel, read again whenever the core says
 * the link or the TVs changed, and one worker that gives the TV every order in the order it
 * was made, from the panel, the strip, the notification, a headset and the volume keys alike.
 * Volume levels that pile up while an order is on its way go as the last of them.
 */
class Casting(private val core: Core, private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)) {
    private val now = MutableStateFlow(CastPanel())
    val panel: StateFlow<CastPanel> = now.asStateFlow()

    private val busy = MutableStateFlow(false)

    /** Whether a TV is being linked now: the link may be down between two TVs meanwhile. */
    val linking: StateFlow<Boolean> = busy.asStateFlow()

    private val refused = MutableSharedFlow<String>(extraBufferCapacity = 4, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    /** Why an order did not go through, or how a score went, in a person's words. */
    val said: SharedFlow<String> = refused.asSharedFlow()

    private val started = AtomicLong()
    private var shown = 0L

    private class Sent(val order: Order, val then: ((Result<Done>) -> Unit)?)

    private val orders = Channel<Sent>(Channel.UNLIMITED)

    init {
        scope.launch {
            core.says
                .filter { it is Said.Event && it.kind in CHANGES }
                .onEach { lost(it as Said.Event) }
                .transform { emit(Unit) }
                .onStart { emit(Unit) }
                .conflate()
                .collect { read("cast") } // i18n: none
        }
        scope.launch { work() }
    }

    /** A link that ended with an error says why: the panel it leaves cannot. */
    private fun lost(e: Said.Event) {
        if (e.kind != "CastLinkChanged") return // i18n: none
        val link = e.body["link"] // i18n: none
        if (link != null && link !is JsonNull) return
        (e.body["error"] as? JsonPrimitive)?.contentOrNull?.let { refused.tryEmit(it) } // i18n: none
    }

    /** Asks the network for TVs; what turns up comes in [panel]. */
    fun look() {
        scope.launch { read("cast.look") } // i18n: none
    }

    /** Gives the TV [order] after those before it; [then] hears how it went, on a worker thread. */
    fun send(order: Order, then: ((Result<Done>) -> Unit)? = null) {
        orders.trySend(Sent(order, then))
    }

    /** Plays [file] on the TV when one is linked, and says whether it did. */
    fun play(file: Long): Boolean {
        if (!now.value.linked) return false
        send(Order.Episode(file))
        return true
    }

    private suspend fun work() {
        var held: Sent? = null
        while (true) {
            val sent = held ?: orders.receiveCatching().getOrNull() ?: return
            held = null
            // A volume drag sends only where it stands once the order before it is through
            if (sent.order is Order.Volume) {
                val after = orders.tryReceive().getOrNull()
                if (after != null) {
                    held = after
                    if (after.order is Order.Volume) continue
                }
            }
            val connect = sent.order is Order.Connect
            // A switch from one TV to another ends the first link before the second answers
            val switching = connect && now.value.linked
            if (connect) busy.value = true
            val done = runCatching { onCpu { core.ask("cast.do", sent.order.json.encodeToByteArray()).read<Done>() } } // i18n: none
            if (connect) busy.value = false
            done.exceptionOrNull()?.let { e ->
                if (e is CancellationException) throw e
                // The panel a failed switch leaves takes its sheet with it, so the refusal goes out here
                if (sent.then == null || switching) refused.tryEmit(e.message.orEmpty())
            }
            done.getOrNull()?.said?.let { refused.tryEmit(it) }
            sent.then?.invoke(done)
            // What the questions show changes with no word from the TV; a rewatch's check goes
            // a moment after it shows
            if (sent.order.asks) {
                read("cast") // i18n: none
                if (sent.order is Order.Rewatch) {
                    scope.launch {
                        delay(CHECK_MS)
                        read("cast") // i18n: none
                    }
                }
            }
        }
    }

    private suspend fun read(name: String) {
        // Reads go from the events, the worker and a timer at once: one started later wins
        val n = started.incrementAndGet()
        try {
            val panel = core.view<Unit, CastPanel>(name, Unit)
            synchronized(started) {
                if (n > shown) {
                    shown = n
                    now.value = panel
                }
            }
            // Said once whichever read carries it
            panel.said?.let { refused.tryEmit(it) }
        } catch (e: CancellationException) {
            throw e
        } catch (_: CoreException) {
            // A core without casting, or a test's, has nothing linked
        }
    }

    companion object {
        /** The core's events after which the panel reads again. */
        private val CHANGES = setOf("CastLinkChanged", "CastDevicesChanged", "Marked", "Scored") // i18n: none

        /** A pressed rewatch shows its check this long, and a little (`views::cast::CHECK_FOR`). */
        private const val CHECK_MS = 1_000L

        @Volatile private var made: Casting? = null

        /** The process's link, which the notification follows with no window open. */
        fun of(core: Core, context: Context): Casting = made ?: synchronized(this) {
            made ?: Casting(core).also {
                made = it
                CastService.follow(context.applicationContext, it)
            }
        }

        /** The process's link once [of] made it, for a service that starts without a page. */
        fun existing(): Casting? = made
    }
}

/** The app's [Casting]; a screenshot test provides one over its own core. */
val LocalCasting = staticCompositionLocalOf<Casting?> { null }
