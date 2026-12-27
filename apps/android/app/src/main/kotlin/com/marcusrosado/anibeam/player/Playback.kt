package com.marcusrosado.anibeam.player

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.view.Surface
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.read
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** What the player page shows (`rust/src/player/shown.rs`). Every rule behind it is the core's. */
@Immutable
@Serializable
data class Shown(
    val file: Long = 0,
    val waiting: Boolean = false,
    val title: String = "",
    val episode: String = "",
    val duration: Double = 0.0,
    val paused: Boolean = false,
    val buffering: Boolean = false,
    val replay: Boolean = false,
    val error: String? = null,
    val prev: Boolean = false,
    val next: Boolean = false,
    @SerialName("next_up") val nextUp: NextUp? = null,
    val skip: String? = null,
    val bands: List<List<Double>> = emptyList(),
    val chapters: List<Double> = emptyList(),
    val notice: Notice? = null,
    val audio: List<TrackRow> = emptyList(),
    val subtitles: List<TrackRow> = emptyList(),
    @SerialName("subtitles_off") val subtitlesOff: Boolean = false,
    val speed: Double = 1.0,
    val holding: Boolean = false,
    @SerialName("subtitle_delay") val subtitleDelay: Double = 0.0,
    @SerialName("audio_delay") val audioDelay: Double = 0.0,
    @SerialName("can_mark") val canMark: Boolean = false,
    @SerialName("chapter_titles") val chapterTitles: List<String> = emptyList(),
    @SerialName("sub_size") val subSize: Double = 1.0,
    val fill: Boolean = false,
    @SerialName("sleep_minutes") val sleepMinutes: Int = 0,
    @SerialName("sleep_end") val sleepEnd: Boolean = false,
    /** The rewatch question while it is up: true once pressed. */
    val rewatch: Boolean? = null,
    /** The rating prompt once the last episode is marked. */
    val rate: RateAsk? = null,
)

/** The show the rating prompt asks about; [title] only when another show is on by now. */
@Immutable
@Serializable
data class RateAsk(val series: Long, val title: String = "")

@Immutable
@Serializable
data class NextUp(val label: String, val counting: Boolean = false)

@Immutable
@Serializable
data class Notice(val line: String, val undo: String? = null)

/** Where it plays and how far ahead it holds, in seconds. */
@Immutable
data class At(val position: Double = 0.0, val cached: Double = 0.0)

/** What the page asks; the JSON is what `rust/src/player/mod.rs` reads. */
sealed class Do(val json: String) {
    /** For the page numbered [page]: the same episode already playing goes on for it. */
    class Open(val file: Long, page: Long = 0) : Do("""{"open":{"file":$file,"page":$page}}""")
    class Seek(to: Double) : Do("""{"seek":{"to":$to}}""")
    class Jump(by: Double) : Do("""{"jump":{"by":$by}}""")
    /** The page numbered [page] went; a page that went after the next opened closes nothing. */
    class Close(page: Long) : Do("""{"close":{"page":$page}}""")
    data object Toggle : Do("\"toggle\"")
    data object Skip : Do("\"skip\"")
    data object Undo : Do("\"undo\"")
    data object Next : Do("\"next\"")
    data object Prev : Do("\"prev\"")
    data object Stay : Do("\"stay\"")
    data object Replay : Do("\"replay\"")
    data object Rewatch : Do("\"rewatch\"")
    /** A score for [series] from the rating prompt; null takes one away. */
    class Rate(series: Long, score: Double?) : Do("""{"rate":{"series":$series,"score":$score}}""")
    data object NotNow : Do("\"not_now\"")
    /** The score sheet opened from the rating prompt, or closed: the prompt waits for it. */
    class Rating(open: Boolean) : Do("""{"rating":{"open":$open}}""")
}

/** The player as a page sees it: what to show, where it is, and a Surface to draw on. */
interface Playback {
    val shown: StateFlow<Shown>
    val at: StateFlow<At>

    /** Asks in the order made, never waited on. An open answers at once and opens behind it. */
    fun ask(what: Do)

    fun attach(surface: Surface, width: Int, height: Int)
    fun resize(width: Int, height: Int)
    fun detach()
}

/** The app's [Playback] is [NativePlayback]; a screenshot test provides its own. */
val LocalPlayback = staticCompositionLocalOf<Playback?> { null }

/** The process's player, over the Rust one. */
class NativePlayback private constructor(private val core: Core) : Playback {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val asks = Channel<Do>(Channel.UNLIMITED)
    private val shownNow = MutableStateFlow(Shown())
    private val atNow = MutableStateFlow(At())
    override val shown: StateFlow<Shown> = shownNow.asStateFlow()
    override val at: StateFlow<At> = atNow.asStateFlow()

    init {
        if (BuildConfig.DEBUG) PlayerNative.debugBuild()
        PlayerNative.listen(object : PlayerNative.Sink {
            override fun shown(json: ByteArray) {
                runCatching { Answer(json).read<Shown>() }.onSuccess { shownNow.value = it }
            }

            override fun at(position: Double, cached: Double) {
                atNow.value = At(position, cached)
            }
        })
        scope.launch {
            for (what in asks) send(what)
        }
    }

    override fun ask(what: Do) {
        val moves = what is Do.Open && what.file != shownNow.value.file
        if (moves || what is Do.Replay || what is Do.Next || what is Do.Prev) atNow.value = At()
        asks.trySend(what)
    }

    private suspend fun send(what: Do) {
        try {
            core.ask("player", what.json.encodeToByteArray())
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // The player says what went wrong in what it shows, and the next ask still goes
        }
    }

    override fun attach(surface: Surface, width: Int, height: Int) = PlayerNative.attach(surface, width, height)
    override fun resize(width: Int, height: Int) = PlayerNative.resize(width, height)
    override fun detach() = PlayerNative.detach()

    companion object {
        @Volatile private var made: NativePlayback? = null

        fun of(core: Core, context: Context): NativePlayback = made ?: synchronized(this) {
            made ?: NativePlayback(core).also {
                made = it
                watchNetwork(context.applicationContext)
            }
        }

        /**
         * Tells the player when a network takes over, whether it costs data, and when Android
         * has validated it, so a stream reads ahead less on mobile data and one that broke
         * tries again as soon as the new network carries traffic.
         */
        private fun watchNetwork(context: Context) {
            val net = context.getSystemService(ConnectivityManager::class.java) ?: return
            val callback = object : ConnectivityManager.NetworkCallback() {
                private var last: Triple<Network, Boolean, Boolean>? = null

                override fun onCapabilitiesChanged(network: Network, caps: NetworkCapabilities) {
                    val free = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ||
                        (Build.VERSION.SDK_INT >= 30 && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_TEMPORARILY_NOT_METERED))
                    val ready = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                    val now = Triple(network, !free, ready)
                    // The same network again, as its signal changes, is no news
                    if (now == last) return
                    last = now
                    PlayerNative.network(!free, ready)
                }
            }
            runCatching { net.registerDefaultNetworkCallback(callback) }
        }
    }
}
