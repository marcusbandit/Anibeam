package com.marcusrosado.anibeam.player

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import kotlinx.coroutines.launch

/**
 * The room's buttons among the player's tools: the room, and while the room drives this
 * player, Stop following the room or Re-sync.
 */
@Composable
internal fun RoomTool() {
    val rooms = rememberRooms()
    val v by rooms.view.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val room = v.room
    if (room != null && room.driving) {
        if (room.detached) {
            ChromeButton(R.drawable.ic_refresh_cw, tr("player-room-resync"), onTap = { scope.launch { rooms.ask(RoomAsk.Resync) } })
        } else {
            ChromeButton(R.drawable.ic_unlink, tr("player-room-detach"), onTap = { scope.launch { rooms.ask(RoomAsk.Detach) } })
        }
    }
    val name = if (room != null) tr("player-chrome-room", "count" to room.members.size) else tr("room-panel-title")
    Box {
        ChromeButton(R.drawable.ic_users, name, onTap = { rooms.panel = true })
        // In a room: a dot on the button, as the rail's on the desktop
        if (room != null) {
            Box(
                Modifier.align(Alignment.TopEnd).padding(10.dp).size(8.dp).clip(CircleShape)
                    .background(if (room.lost) Look.colors.yellow else Look.colors.accent),
            )
        }
    }
}

/**
 * The room over the player: its sheet, the host's ready gate while the sheet is shut, and the
 * room's next episode, which this player takes over in place as the desktop's does.
 */
@Composable
internal fun RoomLayer(shown: Shown, ask: (Do) -> Unit) {
    val rooms = rememberRooms()
    val v by rooms.view.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val file by rememberUpdatedState(shown.file)
    val asks by rememberUpdatedState(ask)
    LaunchedEffect(rooms) {
        rooms.opens.collect { f ->
            if (f != file) {
                rooms.panel = false
                asks(Do.Open(f))
            }
        }
    }
    // A player gone back to from another page takes over the room's episode now
    LaunchedEffect(rooms.waiting) {
        val f = rooms.waiting ?: return@LaunchedEffect
        rooms.waiting = null
        if (f != file) asks(Do.Open(f))
    }
    DisposableEffect(rooms) { onDispose { rooms.panel = false } }
    val go: (RoomAsk) -> Unit = { what -> scope.launch { rooms.ask(what) } }
    val gate = v.room?.gate
    if (gate != null && !rooms.panel) {
        // On the picture, or on the controls' half of a bent screen: never across the seam
        val seam = LocalPosture.current.seam
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val half = when {
                seam == null -> Modifier.fillMaxSize()
                seam.upright -> Modifier.offset(x = seam.to).width(maxWidth - seam.to).fillMaxHeight()
                else -> Modifier.offset(y = seam.to).height(maxHeight - seam.to).fillMaxWidth()
            }
            Box(half.padding(Space.grout * 2), Alignment.Center) {
                GatePane(gate, go, Modifier.widthIn(max = 420.dp).glass())
            }
        }
    }
    if (rooms.panel) {
        LaunchedEffect(Unit) { rooms.ask(RoomAsk.Read) }
        Sheet({ rooms.panel = false }, tr("room-panel-title")) {
            RoomPanel(rooms, inPlayer = true, onOpen = { asks(Do.Open(it)) }, modifier = Modifier.padding(horizontal = 24.dp))
        }
    }
}
