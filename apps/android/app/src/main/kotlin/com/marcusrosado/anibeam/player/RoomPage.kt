package com.marcusrosado.anibeam.player

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.PageHead
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Space

/**
 * Watch together, away from the player: start a room before anything plays, join one by its
 * code, or come here from a room link. A link with a name already saved joins at once, as the
 * desktop does; without one, the page asks for the name first.
 */
@Composable
fun RoomPage(code: String = "") {
    val rooms = rememberRooms()
    val v by rooms.view.collectAsStateWithLifecycle()
    val nav = LocalNav.current
    LaunchedEffect(rooms) { rooms.follow() }
    LaunchedEffect(rooms) { rooms.ask(RoomAsk.Read) }
    // Decided once, at the first read: with a name saved the link joins now; without one the
    // panel asks for it and joins itself, and a name saved by that try joins nothing more
    var joined by rememberSaveable(code) { mutableStateOf(false) }
    LaunchedEffect(v.read, code) {
        if (joined || code.isEmpty() || !v.read) return@LaunchedEffect
        joined = true
        if (v.name.isNotBlank() && !v.room?.code.equals(code, ignoreCase = true)) {
            rooms.ask(RoomAsk.Join(code), Rooms.Busy.Join)
        }
    }
    Box(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(LocalPageInsets.current),
        Alignment.TopCenter,
    ) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = Space.grout).padding(bottom = 24.dp)) {
            PageHead(tr("room-panel-title"))
            RoomPanel(rooms, inPlayer = false, onOpen = { nav.open(Route.Player(it)) }, linked = code)
        }
    }
}
