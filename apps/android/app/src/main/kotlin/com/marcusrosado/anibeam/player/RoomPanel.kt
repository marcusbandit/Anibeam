package com.marcusrosado.anibeam.player

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.downloads.bytes
import com.marcusrosado.anibeam.downloads.span
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Space
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What the name field is open for: the room it starts or joins once the name is in, or the name alone. */
private enum class Pending { Start, Join, Edit }

/**
 * The room, as the desktop's room panel shows it: out of a room, your name, Start a room and a
 * code to join; in one, the invite, what the room watches, who is here and how far along, the
 * host's ready gate and settings, and Leave. [inPlayer] adds the offset, which only means
 * something beside a player the room drives; elsewhere the room's episode opens through [onOpen].
 */
@Composable
internal fun RoomPanel(
    rooms: Rooms,
    inPlayer: Boolean,
    onOpen: (Long) -> Unit,
    modifier: Modifier = Modifier,
    linked: String = "",
) {
    val v by rooms.view.collectAsStateWithLifecycle()
    val room = v.room
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
        if (room == null) Outside(rooms, v, linked) else Inside(rooms, v, room, inPlayer, onOpen)
    }
}

@Composable
private fun Warn(line: String?, color: Color = Look.colors.red) {
    if (!line.isNullOrEmpty()) Text(line, style = Type.body, color = color)
}

// Out of a room

@Composable
private fun Outside(rooms: Rooms, v: RoomView, linked: String) {
    val c = Look.colors
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var code by rememberSaveable(linked) { mutableStateOf(RoomLink.clean(linked)) }
    var pending by rememberSaveable { mutableStateOf<Pending?>(null) }
    // A link that came before there was a name asks for the name, then joins
    var offered by rememberSaveable(linked) { mutableStateOf(false) }
    LaunchedEffect(v.read, v.name, linked) {
        if (!offered && linked.isNotEmpty() && v.read && v.name.isBlank()) {
            offered = true
            pending = Pending.Join
        }
    }
    var name by rememberSaveable(v.name, v.suggestedName) { mutableStateOf(v.name.ifBlank { v.suggestedName }) }
    var nothing by rememberSaveable { mutableStateOf(false) }
    val asking = pending ?: if (v.nameWrong) Pending.Edit else null
    val go: (RoomAsk, Rooms.Busy?) -> Unit = { what, waits ->
        scope.launch {
            val after = rooms.ask(what, waits)
            if (after.error == null) pending = null
        }
    }
    val start: () -> Unit = {
        if (v.name.isBlank()) {
            pending = Pending.Start
        } else {
            go(RoomAsk.Start(v.here), Rooms.Busy.Start)
        }
    }
    val join: (String) -> Unit = { typed ->
        when {
            typed.isEmpty() -> {
                nothing = true
            }
            v.name.isBlank() -> {
                code = typed
                pending = Pending.Join
            }
            else -> go(RoomAsk.Join(typed), Rooms.Busy.Join)
        }
    }

    Warn(v.error)
    // Back closes the name form before it leaves the page
    BackHandler(asking != null) {
        pending = null
        rooms.dismiss()
    }
    if (asking != null) {
        OutlinedTextField(
            name, { name = it }, Modifier.fillMaxWidth(),
            label = { Text(tr("room-panel-name-label")) },
            placeholder = { Text(tr("room-panel-name-placeholder")) },
            singleLine = true,
            textStyle = Type.body,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, imeAction = ImeAction.Done),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            QuietButton(tr("common-cancel"), {
                pending = null
                rooms.dismiss()
            })
            when (asking) {
                Pending.Start -> MainButton(
                    tr(if (rooms.busy == Rooms.Busy.Start) "common-working" else "room-panel-name-start"),
                    { go(RoomAsk.Start(v.here, name), Rooms.Busy.Start) },
                )
                Pending.Join -> MainButton(
                    tr(if (rooms.busy == Rooms.Busy.Join) "common-working" else "room-panel-name-join"),
                    { go(RoomAsk.Join(code, name), Rooms.Busy.Join) },
                )
                Pending.Edit -> MainButton(tr("common-save"), { go(RoomAsk.Name(name), null) })
            }
        }
        return
    }

    if (v.name.isNotBlank()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(tr("room-panel-name-label"), style = Type.ledger, color = c.dim)
                Text(v.name, style = Type.body, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            QuietButton(tr("room-panel-edit-name"), { pending = Pending.Edit })
        }
    }
    MainButton(
        tr(if (rooms.busy == Rooms.Busy.Start) "common-working" else "room-panel-start"),
        start,
        Modifier.fillMaxWidth(),
        icon = R.drawable.ic_users,
    )
    OutlinedTextField(
        code,
        { typed ->
            nothing = false
            // A pasted link or sentence gives up its code; typing keeps to the room's letters
            code = if ('/' in typed || ' ' in typed) RoomLink.codeIn(typed).ifEmpty { RoomLink.clean(typed) } else RoomLink.clean(typed)
        },
        Modifier.fillMaxWidth(),
        label = { Text(tr("room-panel-join-label")) },
        singleLine = true,
        textStyle = Type.body,
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Characters, imeAction = ImeAction.Go),
        keyboardActions = KeyboardActions(onGo = { if (code.length == 6) join(code) }),
    )
    Row(horizontalArrangement = Arrangement.spacedBy(Space.gap), verticalAlignment = Alignment.CenterVertically) {
        if (code.length == 6) {
            QuietButton(tr(if (rooms.busy == Rooms.Busy.Join) "common-working" else "room-panel-join"), { join(code) })
        } else {
            QuietButton(tr("room-panel-paste"), { join(RoomLink.codeIn(pasted(context))) })
        }
        if (nothing) Text(tr("room-panel-paste-none"), style = Type.ledger, color = c.dim)
    }
}

private fun pasted(context: Context): String {
    val clip = context.getSystemService(ClipboardManager::class.java)?.primaryClip ?: return ""
    if (clip.itemCount == 0) return ""
    return clip.getItemAt(0).coerceToText(context)?.toString().orEmpty()
}

private fun copy(context: Context, text: String) {
    context.getSystemService(ClipboardManager::class.java)
        ?.setPrimaryClip(ClipData.newPlainText(tr("room-panel-title"), text))
}

// In a room

@Composable
private fun Inside(rooms: Rooms, v: RoomView, room: InRoom, inPlayer: Boolean, onOpen: (Long) -> Unit) {
    val c = Look.colors
    val scope = rememberCoroutineScope()
    val go: (RoomAsk) -> Unit = { what -> scope.launch { rooms.ask(what) } }

    if (room.lost) Warn(tr("room-panel-reconnecting"), c.yellow)
    Warn(v.error)
    Warn(room.failed)
    Invite(room)
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(room.watching, style = Type.title, color = c.text)
        if (room.people.isNotEmpty()) Text(room.people, style = Type.ledger, color = c.dim)
    }
    val file = room.file
    if (!inPlayer && file != null) MainButton(tr("room-panel-open-episode"), { onOpen(file) }, icon = R.drawable.ic_play)
    room.gate?.let { GatePane(it, go) }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        room.members.forEach { p -> Member(p, room, go) }
    }
    if (room.host) {
        Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            Text(tr("room-panel-control"), style = Type.strong, color = c.dim)
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                Pill(tr("room-panel-control-everyone"), !room.hostOnly, { go(RoomAsk.Control(false)) })
                Pill(tr("room-panel-control-host"), room.hostOnly, { go(RoomAsk.Control(true)) })
            }
        }
    }
    if (inPlayer && room.driving) Offset(room, go)
    Leave(room, go)
}

/** The code, hidden until asked so a shared screen does not give it away, and the ways to hand it on. */
@Composable
private fun Invite(room: InRoom) {
    val c = Look.colors
    val context = LocalContext.current
    var shown by rememberSaveable(room.code) { mutableStateOf(false) }
    var said by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(said) {
        if (said != null) {
            delay(2_000)
            said = null
        }
    }
    Column(
        Modifier.fillMaxWidth().clip(Corner.pane).background(c.raised).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(tr("room-panel-code-label"), style = Type.ledger, color = c.dim)
                Text(if (shown) room.code else "•".repeat(room.code.length), style = Type.titleLarge, color = c.text) // i18n: none
            }
            IconTap(
                if (shown) R.drawable.ic_eye_off else R.drawable.ic_eye,
                tr(if (shown) "room-panel-hide-code" else "room-panel-show-code"),
                { shown = !shown },
            )
            IconTap(R.drawable.ic_copy, tr("room-panel-copy-code"), {
                copy(context, room.code)
                said = tr("room-panel-code-copied")
            })
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap), verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            QuietButton(tr("room-panel-copy"), {
                copy(context, room.link)
                said = tr("room-panel-link-copied")
            }, icon = R.drawable.ic_copy)
            QuietButton(tr("phone-room-share"), { share(context, room.link) }, icon = R.drawable.ic_share)
        }
        said?.let { Text(it, style = Type.ledger, color = c.dim) }
    }
}

private fun share(context: Context, link: String) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link) // i18n: none
    runCatching { context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}

/** The host's ready gate: how many have the episode open, and whether to start without the rest. */
@Composable
internal fun GatePane(gate: GateView, go: (RoomAsk) -> Unit, modifier: Modifier = Modifier) {
    val c = Look.colors
    Column(
        modifier.fillMaxWidth().clip(Corner.pane).background(c.raised).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Text(gate.line, style = Type.strong, color = c.text)
        Bar(if (gate.total > 0) gate.ready.toFloat() / gate.total else 0f, c.accent)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.gap), verticalArrangement = Arrangement.spacedBy(Space.gap)) {
            MainButton(tr("room-gate-start"), { go(RoomAsk.Gate(false)) })
            if (gate.waiting) {
                Box(Modifier.height(Space.touch), Alignment.Center) {
                    Text(tr("room-gate-waiting"), style = Type.body, color = c.dim)
                }
            } else {
                QuietButton(tr("room-gate-wait"), { go(RoomAsk.Gate(true)) })
            }
        }
    }
}

@Composable
private fun Bar(part: Float, color: Color) {
    val c = Look.colors
    Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(c.lineStrong)) {
        Box(Modifier.fillMaxWidth(part.coerceIn(0f, 1f)).fillMaxHeight().clip(CircleShape).background(color))
    }
}

/** A person's colour, one of seven in the order the desktop draws them. */
@Composable
private fun hueOf(index: Int): Color {
    val c = Look.colors
    return listOf(c.blue, c.orange, c.green, c.purple, c.yellow, c.cyan, c.red)[index.mod(7)]
}

@Composable
private fun lookOf(look: PersonLook): Color {
    val c = Look.colors
    return when (look) {
        PersonLook.Ready -> c.green
        PersonLook.Busy -> c.dim
        PersonLook.Missing -> c.yellow
        PersonLook.Downloading -> c.accentInk
        PersonLook.Failed -> c.red
    }
}

/** One row: who, where they are with the episode, and what can be done about it. */
@Composable
private fun Member(p: RoomPerson, room: InRoom, go: (RoomAsk) -> Unit) {
    val c = Look.colors
    var choosing by rememberSaveable(p.id) { mutableStateOf(false) }
    var removing by rememberSaveable(p.id) { mutableStateOf(false) }
    BackHandler(choosing || removing) {
        choosing = false
        removing = false
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp), Arrangement.spacedBy(Space.gap)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            val hue = hueOf(p.hue)
            Box(
                Modifier.size(36.dp).clip(CircleShape).background(hue.copy(alpha = 0.18f)),
                Alignment.Center,
            ) { Text(p.initial, style = Type.strong, color = hue) }
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(p.name, Modifier.weight(1f, fill = false), style = Type.body, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (p.you) Text(tr("room-panel-you"), style = Type.ledger, color = c.dim)
                    if (p.host) {
                        Glyph(R.drawable.ic_crown, Modifier.size(16.dp), c.yellow)
                        Text(tr("room-panel-host"), style = Type.ledger, color = c.dim)
                    }
                }
                p.state?.let { Text(it, style = Type.ledger, color = lookOf(p.look)) }
            }
            when {
                p.offer -> MainButton(
                    tr(if (p.retry) "common-retry" else "room-panel-get-media"),
                    {
                        if (room.asksMore) {
                            choosing = !choosing
                        } else {
                            go(RoomAsk.Fetch())
                        }
                    },
                )
                p.later -> QuietButton(tr("room-panel-more-episodes"), { choosing = !choosing })
                p.removable -> IconTap(R.drawable.ic_x, tr("room-panel-remove"), { removing = true }, tint = c.dim)
            }
        }
        p.done?.let { done ->
            Column(Modifier.padding(start = 48.dp), Arrangement.spacedBy(4.dp)) {
                Bar(done.toFloat(), c.accent)
                val speed = p.speed?.let { tr("room-panel-speed", "speed" to bytes(it)) }
                val left = p.eta?.let { tr("room-panel-left", "time" to span(it)) }
                val line = when {
                    speed != null && left != null -> tr("room-panel-speed-left", "speed" to speed, "left" to left)
                    else -> speed ?: left
                }
                line?.let { Text(it, style = Type.figure, color = c.dim) }
                listOfNotNull(p.route, p.peers).takeIf { it.isNotEmpty() }?.let {
                    Text(it.joinToString(" · "), style = Type.ledger, color = c.dim) // i18n: none
                }
            }
        }
        if (choosing) {
            // Get episode on a numbered episode asks how much of the show; More episodes, how much more
            val choices = if (p.offer) RoomMore.entries else RoomMore.entries.filter { it.later.isNotEmpty() }
            FlowRow(
                Modifier.padding(start = 48.dp),
                horizontalArrangement = Arrangement.spacedBy(Space.gap),
                verticalArrangement = Arrangement.spacedBy(Space.gap),
            ) {
                choices.forEach { more ->
                    QuietButton(tr(if (p.offer) more.word else more.later), {
                        choosing = false
                        go(if (p.offer) RoomAsk.Fetch(more) else RoomAsk.GetMore(more))
                    })
                }
            }
        }
        if (removing) {
            Column(Modifier.padding(start = 48.dp), Arrangement.spacedBy(Space.gap)) {
                Text(tr("room-panel-remove-question", "name" to p.name), style = Type.body, color = c.text)
                Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
                    QuietButton(tr("common-cancel"), { removing = false })
                    MainButton(tr("common-remove"), {
                        removing = false
                        go(RoomAsk.Kick(p.id))
                    })
                }
            }
        }
    }
}

/** How far this copy runs from the host's, and what the openings suggest. */
@Composable
private fun Offset(room: InRoom, go: (RoomAsk) -> Unit) {
    val c = Look.colors
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("room-panel-offset"), Modifier.weight(1f), style = Type.body, color = c.text)
            IconTap(R.drawable.ic_minus, tr("room-panel-offset-earlier"), { go(RoomAsk.Offset(-0.5)) })
            Text(room.offset, Modifier.padding(horizontal = 4.dp), style = Type.figure, color = c.text)
            IconTap(R.drawable.ic_plus, tr("room-panel-offset-later"), { go(RoomAsk.Offset(0.5)) })
        }
        room.suggested?.let { s ->
            Row(horizontalArrangement = Arrangement.spacedBy(Space.gap), verticalAlignment = Alignment.CenterVertically) {
                Text(s.line, Modifier.weight(1f), style = Type.ledger, color = c.dim)
                if (s.differs) QuietButton(tr("room-panel-use-suggested"), { go(RoomAsk.OffsetTo(s.offset)) })
            }
        }
    }
}

/** Leave; the host's asks first while others are here, since the role goes to one of them. */
@Composable
private fun Leave(room: InRoom, go: (RoomAsk) -> Unit) {
    val c = Look.colors
    var asking by rememberSaveable(room.code) { mutableStateOf(false) }
    BackHandler(asking) { asking = false }
    if (!asking) {
        QuietButton(tr("room-panel-leave"), {
            if (room.leaveAsks) {
                asking = true
            } else {
                go(RoomAsk.Leave)
            }
        }, icon = R.drawable.ic_log_out)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(Space.gap)) {
        Text(tr("room-panel-leave-question"), style = Type.body, color = c.text)
        Row(horizontalArrangement = Arrangement.spacedBy(Space.gap)) {
            QuietButton(tr("room-panel-leave-stay"), { asking = false })
            MainButton(tr("room-panel-leave-confirm"), {
                asking = false
                go(RoomAsk.Leave)
            })
        }
    }
}
