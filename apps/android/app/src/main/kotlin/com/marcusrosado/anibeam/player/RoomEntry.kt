package com.marcusrosado.anibeam.player

import androidx.compose.runtime.Composable
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.settings.Group
import com.marcusrosado.anibeam.settings.LinkRow
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route

/** The way to Watch together with nothing playing yet: a code to join, or a room to start. */
@Composable
internal fun RoomEntry() {
    val nav = LocalNav.current
    Group {
        LinkRow(tr("room-panel-title"), { nav.open(Route.Room()) }, icon = R.drawable.ic_users)
    }
}
