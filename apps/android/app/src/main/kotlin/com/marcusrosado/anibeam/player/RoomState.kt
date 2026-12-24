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

    enum class Busy { Start, Join }

    /** Does [what] and shows the room after it. A read keeps the last refusal on show. */
    suspend fun ask(what: RoomAsk, waits: Busy? = null): RoomView {
        if (waits != null) busy = waits
        val was = held.value
        val now = try {
            onCpu { core.ask("room", what.json.encodeToByteArray()).read<RoomView>() }.copy(read = true) // i18n: none
        } catch (e: CoreException) {
            was.copy(error = e.message, read = true)
        } finally {
            if (waits != null) busy = null
        }
        val shown = if (what == RoomAsk.Read && now.error == null) now.copy(error = was.error, nameWrong = was.nameWrong) else now
        held.value = shown
        return shown
    }

    /** Forgets the refusal on show. */
    fun dismiss() {
        held.value = held.value.copy(error = null, nameWrong = false)
    }

    /** Reads the room again each time the core says it changed. One follower at a time. */
    suspend fun follow() {
        if (!following.tryLock()) return
        try {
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
        } finally {
            following.unlock()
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
        rooms.opens.collect { file -> if (nav.here !is Route.Player) nav.open(Route.Player(file)) }
    }
}
