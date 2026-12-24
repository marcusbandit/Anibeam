package com.marcusrosado.anibeam.player

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.onCpu
import com.marcusrosado.anibeam.core.read
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import java.util.WeakHashMap
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull

/**
 * The room, one for the app: the Watch together page and the player's sheet show the same.
 * Every ask answers with the room after it, and the core's room events read it again.
 */
@Stable
class Rooms private constructor(private val core: Core) {
    private val held = MutableStateFlow(RoomView())
    val view: StateFlow<RoomView> = held.asStateFlow()

    /** Which of Start and Join waits on the relay, which takes a few seconds. */
    var busy by mutableStateOf<Busy?>(null)
        private set

    /** The player's room sheet is open. */
    var panel by mutableStateOf(false)

    private val found = MutableSharedFlow<Long>(extraBufferCapacity = 4)

    /** The room's episode as this library has it: a file to open. */
    val opens: SharedFlow<Long> = found.asSharedFlow()

    private val following = Mutex()

    /** How many answers have been shown, so a read that a newer ask overtook is dropped. */
    @Volatile private var written = 0L

    /** A file of the room's to open in the player, once the player is back on top. */
    var waiting by mutableStateOf<Long?>(null)

    enum class Busy { Start, Join }

    /** Does [what] and shows the room after it. A read keeps the last refusal on show. */
    suspend fun ask(what: RoomAsk, waits: Busy? = null): RoomView {
        if (waits != null) busy = waits
        val from = written
        var refused: String? = null
        val answer = try {
            onCpu { core.ask("room", what.json.encodeToByteArray()).read<RoomView>() }.copy(read = true) // i18n: none
        } catch (e: CoreException) {
            refused = e.message
            null
        } finally {
            if (waits != null) busy = null
        }
        // Merged with what shows now, not with what showed when the ask went out
        val was = held.value
        val reading = what == RoomAsk.Read
        if (reading && written != from) return was
        val shown = when {
            answer == null -> was.copy(error = refused, read = true)
            reading && answer.error == null -> answer.copy(error = was.error, nameWrong = was.nameWrong)
            else -> answer
        }
        written++
        held.value = shown
        return shown
    }

    /** Forgets the refusal on show. */
    fun dismiss() {
        held.value = held.value.copy(error = null, nameWrong = false)
    }

    /**
     * Reads the room again each time the core says it changed. One follower at a time; another
     * waits and takes over when the first one's page goes.
     */
    suspend fun follow() {
        following.withLock {
            core.says.collect { said ->
                if (said !is Said.Event) return@collect
                when (said.kind) {
                    "RoomChanged" -> ask(RoomAsk.Read) // i18n: none
                    "RoomEpisode" -> { // i18n: none
                        (said.body["file"] as? JsonPrimitive)?.longOrNull?.let { found.emit(it) } // i18n: none
                        ask(RoomAsk.Read)
                    }
                }
            }
        }
    }

    companion object {
        private val made = WeakHashMap<Core, Rooms>()

        fun of(core: Core): Rooms = synchronized(made) { made.getOrPut(core) { Rooms(core) } }
    }
}

@Composable
fun rememberRooms(): Rooms {
    val core = LocalCore.current
    return remember(core) { Rooms.of(core) }
}

/**
 * The room's episode opens wherever the person is, as on the desktop: the player takes it
 * over itself (`RoomLayer`), any other page opens the player on it.
 */
@Composable
fun RoomFollow(nav: Nav) {
    val rooms = rememberRooms()
    LaunchedEffect(rooms) { rooms.follow() }
    LaunchedEffect(rooms, nav) {
        rooms.opens.collect { file -> openRoomEpisode(nav, rooms, file) }
    }
}

/**
 * Opens the room's [file]. The player on top takes it over itself; a player further down
 * the tab is gone back to and takes it over there, so Back never finds an older episode
 * under it; with no player, it opens.
 */
internal fun openRoomEpisode(nav: Nav, rooms: Rooms, file: Long) {
    if (nav.here is Route.Player) return
    val stack = nav.stacks[nav.tab.ordinal]
    val at = stack.indexOfLast { it is Route.Player }
    if (at < 0) {
        nav.open(Route.Player(file))
        return
    }
    while (stack.lastIndex > at) nav.back()
    rooms.waiting = file
}
