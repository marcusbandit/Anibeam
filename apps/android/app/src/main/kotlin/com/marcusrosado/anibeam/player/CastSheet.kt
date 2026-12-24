package com.marcusrosado.anibeam.player

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.delay

/** The Cast button in the player's tools, in the accent while a device plays the episode. */
@Composable
internal fun CastButton(shown: Shown, onTap: () -> Unit) {
    val casting = shown.casting
    val name = if (casting != null) tr("player-chrome-casting-to", "device" to casting.device) else tr("player-chrome-cast")
    Box(
        Modifier.size(Space.touch).clip(CircleShape).clickable(onClickLabel = name, role = Role.Button, onClick = onTap),
        Alignment.Center,
    ) {
        Icon(painterResource(R.drawable.ic_cast), name, Modifier.size(24.dp), if (casting != null) Look.colors.accentInk else Look.colors.text)
    }
}

/**
 * The devices to cast to. Opening it asks Android 17 for the local network where the app's
 * target needs that, holds Wi-Fi multicast open and has the core look around; a tap casts,
 * and the first row stops a cast that plays. A refusal leaves a row to ask again, and one
 * that went twice opens the app's settings.
 */
@Composable
internal fun CastSheet(shown: Shown, ask: (Do) -> Unit, close: () -> Unit) {
    val context = LocalContext.current
    var access by remember { mutableStateOf(if (asksLocalNetwork(context)) Access.Asking else Access.Open) }
    var round by remember { mutableIntStateOf(0) }
    var searching by remember { mutableStateOf(true) }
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
        ask(CastFind)
        searching = true
        delay(LOOK_FOR_MS)
        searching = false
    }
    DisposableEffect(Unit) { onDispose { ask(CastDone) } }
    val devices = shown.cast?.devices.orEmpty()
    val title = when {
        devices.isNotEmpty() || access is Access.Refused -> tr("phone-player-cast-to")
        searching -> tr("player-cast-searching")
        else -> tr("player-cast-none")
    }
    Sheet(close, title) {
        shown.casting?.let { c ->
            SheetRow(tr("phone-player-cast-stop", "device" to c.device), {
                ask(CastStop)
                close()
            }, icon = R.drawable.ic_x)
        }
        devices.forEach { d ->
            DeviceRow(d) {
                if (!d.on) ask(CastTo(d.id))
                close()
            }
        }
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
            now == Access.Open && devices.isEmpty() && !searching ->
                SheetRow(tr("player-cast-look-again"), { round++ }, icon = R.drawable.ic_refresh_cw)
        }
    }
}

/** One device: its name, what it is, and a tick at the one that plays. */
@Composable
private fun DeviceRow(d: CastDevice, onTap: () -> Unit) {
    val c = Look.colors
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onTap).heightIn(min = 52.dp).padding(horizontal = 24.dp, vertical = 8.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_cast, tint = if (d.on) c.accentInk else c.dim)
        Text(d.name, Modifier.weight(1f), style = Type.body, color = if (d.on) c.accentInk else c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(d.kind, style = Type.ledger, color = c.dim, maxLines = 1)
        if (d.on) Glyph(R.drawable.ic_check, tint = c.accentInk)
    }
}

/** On the picture while a device plays the episode: where it plays, and what it is doing. */
@Composable
internal fun CastCard(cast: CastShown) {
    val c = Look.colors
    Row(
        Modifier.widthIn(max = 420.dp).padding(Space.grout * 2).glass().padding(20.dp),
        Arrangement.spacedBy(16.dp),
        Alignment.CenterVertically,
    ) {
        Icon(painterResource(R.drawable.ic_cast), null, Modifier.size(32.dp), c.accentInk)
        Column(Modifier.weight(1f, fill = false)) {
            Text(tr("player-cast-playing-on", "device" to cast.device), style = Type.title, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (cast.line.isNotEmpty()) Text(cast.line, style = Type.ledger, color = c.dim, maxLines = 1)
        }
    }
}

/**
 * Over the bar while a cast plays on with the player closed: the way back to the remote,
 * with play and stop at hand. Beside an upright seam it keeps to the right half.
 */
@Composable
fun CastTile(here: Route) {
    if (here is Route.Player || here == Route.Onboarding) return
    val playback = LocalPlayback.current ?: NativePlayback.existing() ?: return
    val shown by playback.shown.collectAsStateWithLifecycle()
    val cast = shown.casting ?: return
    val c = Look.colors
    val nav = LocalNav.current
    val seam = LocalPosture.current.seam
    val insets = LocalPageInsets.current
    val title = tr("player-cast-playing-on", "device" to cast.device)
    Row(
        Modifier.fillMaxWidth()
            .padding(
                start = insets.calculateStartPadding(LayoutDirection.Ltr) + (seam?.takeIf { it.upright }?.to ?: 0.dp),
                end = insets.calculateEndPadding(LayoutDirection.Ltr),
                bottom = insets.calculateBottomPadding(),
            )
            .padding(horizontal = Space.grout, vertical = Space.gap)
            .clip(Corner.pane)
            .background(c.raised)
            .clickable(onClickLabel = title, role = Role.Button) { nav.open(Route.Player(shown.file)) }
            .padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_cast, tint = c.accentInk)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 8.dp)) {
            Text(title, style = Type.strong, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (shown.title.isNotEmpty()) {
                Text(shown.title, style = Type.ledger, color = c.dim, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        IconTap(
            if (shown.paused) R.drawable.ic_play else R.drawable.ic_pause,
            tr(if (shown.paused) "player-chrome-play" else "player-chrome-pause"),
            { playback.ask(Do.Toggle) },
        )
        IconTap(R.drawable.ic_x, tr("phone-player-cast-stop", "device" to cast.device), { playback.ask(CastStop) })
    }
}
