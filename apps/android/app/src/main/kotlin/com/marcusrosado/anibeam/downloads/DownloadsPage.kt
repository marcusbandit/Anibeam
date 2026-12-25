package com.marcusrosado.anibeam.downloads

import android.Manifest
import android.os.Build
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.PageBar
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.marks
import kotlin.coroutines.cancellation.CancellationException

/** What a sheet on the page is open on. */
private sealed interface Open {
    data class Download(val hash: String) : Open
    data class Following(val name: String) : Open
    data object Storage : Open
    data object Mobile : Open
}

/**
 * What is downloading here and on the owner's computers, and getting more: one step away
 * from watching, never in its way. [query] searches at once, as a show's page asks.
 */
@Composable
fun DownloadsPage(query: String) {
    val core = LocalCore.current
    val nav = LocalNav.current
    val context = LocalContext.current
    val model = viewModel { DownloadsModel(core, query, if (Downloads.running) Downloads.prefs else null, context.filesDir) }
    val queueLoad by model.queue.collectAsStateWithLifecycle()
    val moreLoad by model.more.collectAsStateWithLifecycle()
    val queue = queueLoad.ready
    val more = moreLoad.ready
    var open by rememberSaveable(stateSaver = OpenSaver) { mutableStateOf<Open?>(null) }
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val lay = posture.lay()

    // The queue is read every second only while someone looks
    LifecycleStartEffect(Unit) {
        Downloads.look(true)
        onStopOrDispose { Downloads.look(false) }
    }
    val searching = model.found.isNotEmpty() || model.searching != null || model.field.isNotBlank()
    // Back closes the search a step at a time before it leaves the page
    PredictiveBackHandler(searching) { progress ->
        try {
            progress.collect { }
            model.back()
        } catch (_: CancellationException) {
        }
    }

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    val get: (Sendable?) -> Unit = { to ->
        // The first download on this phone asks to say how far it is
        if (to == null && Build.VERSION.SDK_INT >= 33 && !DownloadService.allowed(context)) {
            ask.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        model.get(to)
    }

    // Unfolded, what is followed and the storage sit beside the queue while the search is idle,
    // and under it while the search pane is in use
    val restBeside = lay == Lay.Side && !searching && more != null && more.sources != 0
    Panes(
        posture = posture,
        open = searching,
        field = FIELD,
        modifier = Modifier.fillMaxSize(),
        head = {
            Head(model, insets.of(lay, 0)) { if (model.wifiOnly) open = Open.Mobile else model.setWifi(true) }
        },
        queue = {
            QueuePane(queueLoad, more, insets.of(lay, 1), model, rest = !restBeside, onOpen = { open = it })
        },
        find = {
            FindPane(model, more, insets.of(lay, 2), lay, get) {
                if (restBeside) rest(more, model) { open = it }
            }
        },
    )

    when (val now = open) {
        is Open.Download -> {
            val row = queue?.here?.firstOrNull { it.hash == now.hash }
            if (row == null) open = null else DownloadSheet(row, model, onClose = { open = null }, onShow = { id ->
                open = null
                nav.open(Route.Show(id))
            })
        }
        is Open.Following -> {
            val follow = more?.following?.firstOrNull { it.name == now.name }
            if (follow == null) open = null else FollowSheet(follow, model) { open = null }
        }
        Open.Storage -> more?.let { StorageSheet(it.storage, model) { open = null } }
        Open.Mobile -> Sheet({ open = null }, tr("app-mobile-title")) {
            SheetRow(tr("app-mobile-keep"), { open = null }, R.drawable.ic_wifi, on = true)
            SheetRow(tr("app-mobile-use"), {
                model.setWifi(false)
                open = null
            })
        }
        null -> Unit
    }
}

/** The height of the search field's row, which a column shows of the search while it is closed. */
private val FIELD = 72.dp

@Composable
private fun Head(model: DownloadsModel, padding: PaddingValues, onWifi: () -> Unit) {
    Column(Modifier.padding(padding).padding(horizontal = 4.dp)) {
        PageBar(tr("dl-title")) {
            Pill(
                tr(if (model.wifiOnly) "dl-wifi-only" else "dl-wifi-and-mobile"),
                !model.wifiOnly,
                onWifi,
                Modifier.padding(end = 8.dp),
                icon = R.drawable.ic_wifi,
            )
        }
        model.said?.let { note ->
            Text(
                note.text,
                Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, bottom = 8.dp),
                style = MaterialTheme.typography.bodyMedium,
                color = if (note.wrong) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun QueuePane(load: Load<Queue>, more: More?, padding: PaddingValues, model: DownloadsModel, rest: Boolean, onOpen: (Open) -> Unit) {
    val queue = load.ready
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = padding + PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp),
    ) {
        when (load) {
            is Load.Failed -> item("failed") { Empty(load.message) }
            Load.Waiting -> Unit
            is Load.Ready -> queue(load.value, more, model, rest, onOpen)
        }
    }
}

private fun LazyListScope.queue(queue: Queue, more: More?, model: DownloadsModel, rest: Boolean, onOpen: (Open) -> Unit) {
    val going = queue.here.filter { it.state != State.Done }
    val done = queue.here.filter { it.state == State.Done }
    if (queue.held && going.isNotEmpty()) {
        item("held", "note") {
            Text(tr("dl-note-waiting"), Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    if (going.isNotEmpty()) {
        item("head-going", "head") { SectionHead(tr("dl-downloading")) }
        items(going, { it.hash }, { "row" }) { row ->
            DownloadRow(
                row, { onOpen(Open.Download(row.hash)) },
                onToggle = if (row.state == State.Waiting || row.state == State.Ahead) null else ({
                    model.act(act(if (row.state == State.Paused || row.state == State.Error) "resume" else "pause", "hashes" to listOf(row.hash)))
                }),
            )
        }
    }
    for (computer in queue.computers) {
        if (computer.rows.isEmpty()) continue
        item("head-${computer.id}", "head") { SectionHead(tr("find-on-computer", "name" to computer.name)) }
        items(computer.rows, { "${computer.id} ${it.hash}" }, { "row" }) { row -> // i18n: none
            DownloadRow(row, onOpen = {}, onToggle = null)
        }
    }
    if (done.isNotEmpty()) {
        item("head-done", "head") {
            SectionHead(tr("dl-finished")) {
                QuietButton(tr("common-clear"), { model.act(act("clear", "hashes" to done.map { it.hash })) })
            }
        }
        items(done, { it.hash }, { "row" }) { row -> DownloadRow(row, { onOpen(Open.Download(row.hash)) }, onToggle = null) }
    }
    if (rest) rest(more, model, onOpen)
    val following = if (rest) more?.following.orEmpty() else emptyList()
    val nothing = going.isEmpty() && done.isEmpty() && queue.computers.all { it.rows.isEmpty() } && following.isEmpty()
    if (nothing) item("nothing", "empty") { Empty(tr("dl-note-nothing")) }
}

/** What is followed and the storage it takes; under the queue in a column, beside it on a wide screen. */
private fun LazyListScope.rest(more: More?, model: DownloadsModel, onOpen: (Open) -> Unit) {
    val following = more?.following.orEmpty()
    if (following.isNotEmpty()) {
        item("head-following", "head") { SectionHead(tr("find-following")) }
        items(following, { "follow ${it.name}" }, { "follow" }) { f -> FollowRow(f) { onOpen(Open.Following(f.name)) } } // i18n: none
    }
    val storage = more?.storage
    if (storage != null && storage.bytes > 0) {
        item("storage", "storage") { StoragePart(storage, model.free) { onOpen(Open.Storage) } }
    }
}

@Composable
private fun StoragePart(storage: Storage, free: Long?, onDelete: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.padding(top = 16.dp), Arrangement.spacedBy(8.dp)) {
        SectionHead(tr("disk-on-phone")) {
            QuietButton(tr("disk-delete-watched"), onDelete, icon = R.drawable.ic_trash)
        }
        Text(
            if (free != null) tr("disk-storage-line-free", "used" to bytes(storage.bytes), "free" to bytes(free))
            else tr("disk-storage-line", "used" to bytes(storage.bytes)),
            style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant,
        )
        Bar((storage.watched * 1000 / storage.bytes.coerceAtLeast(1)).toInt(), MaterialTheme.marks.green)
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(tr("common-join-comma", "a" to tr("disk-watched"), "b" to bytes(storage.watched)), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.marks.green)
            Text(tr("common-join-comma", "a" to tr("disk-not-watched"), "b" to bytes(storage.bytes - storage.watched)), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
        }
    }
}

@Composable
private fun DownloadSheet(row: Row, model: DownloadsModel, onClose: () -> Unit, onShow: (Long) -> Unit) {
    val hashes = listOf(row.hash)
    fun then(kind: String, vararg more: Pair<String, Any>) {
        model.act(act(kind, *more))
        onClose()
    }
    Sheet(onClose, row.title) {
        Text(row.line(), Modifier.padding(horizontal = 24.dp, vertical = 4.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        when (row.state) {
            State.Down, State.Peers, State.Check -> SheetRow(tr("dl-pause"), { then("pause", "hashes" to hashes) }, R.drawable.ic_pause)
            State.Paused -> SheetRow(tr("dl-resume"), { then("resume", "hashes" to hashes) }, R.drawable.ic_play)
            State.Error -> SheetRow(tr("common-retry"), { then("resume", "hashes" to hashes) }, R.drawable.ic_rotate_cw)
            State.Waiting, State.Ahead, State.Done -> Unit
        }
        row.series?.let { id -> SheetRow(tr("dl-open-show"), { onShow(id) }, R.drawable.ic_chevron_right) }
        row.roll?.let { roll ->
            val left = (roll.total - roll.through).coerceAtLeast(0)
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                com.marcusrosado.anibeam.ui.parts.IconTap(R.drawable.ic_minus, tr("dl-roll-fewer"), {
                    model.act(act("ahead", "id" to roll.id, "ahead" to (roll.ahead - 1).coerceAtLeast(1)))
                })
                Text(tr("dl-roll-ahead", "count" to roll.ahead), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
                com.marcusrosado.anibeam.ui.parts.IconTap(R.drawable.ic_plus, tr("dl-roll-more-ahead"), {
                    model.act(act("ahead", "id" to roll.id, "ahead" to roll.ahead + 1))
                })
            }
            if (left > 0) {
                val count = minOf(roll.ahead.toLong(), left)
                SheetRow(tr("dl-roll-more", "count" to count), { then("roll-more", "id" to roll.id, "count" to count) }, R.drawable.ic_download)
                SheetRow(tr("dl-roll-all"), { then("roll-all", "id" to roll.id) }, R.drawable.ic_download)
            }
        }
        if (row.state == State.Done) {
            SheetRow(tr("common-clear"), { then("clear", "hashes" to hashes) }, R.drawable.ic_check)
        } else {
            SheetRow(tr("dl-cancel"), { then("cancel", "hashes" to hashes) }, R.drawable.ic_x, danger = true)
        }
    }
}

@Composable
private fun FollowSheet(follow: Follow, model: DownloadsModel, onClose: () -> Unit) {
    Sheet(onClose, tr("find-stop-following-ask", "name" to follow.title)) {
        SheetRow(tr("find-stop-keep"), {
            model.act(act("unfollow", "name" to follow.name, "files" to false)) { tr("find-unfollowed-kept", "name" to follow.title) }
            onClose()
        }, R.drawable.ic_rss)
        SheetRow(tr("find-stop-delete"), {
            model.act(act("unfollow", "name" to follow.name, "files" to true)) { done ->
                if (done.removed > 0) tr("find-unfollowed-deleted", "name" to follow.title, "count" to done.removed)
                else tr("find-unfollowed-none-deleted", "name" to follow.title)
            }
            onClose()
        }, R.drawable.ic_trash, danger = true)
    }
}

@Composable
private fun StorageSheet(storage: Storage, model: DownloadsModel, onClose: () -> Unit) {
    val deleted: (Done) -> String = { done ->
        if (done.episodes == 0L) tr("disk-nothing-watched") else tr("disk-deleted", "count" to done.episodes, "size" to bytes(done.bytes))
    }
    Sheet(onClose, tr("disk-delete-watched")) {
        SheetRow(
            tr("common-join-comma", "a" to tr("disk-every-watched"), "b" to bytes(storage.watched)),
            { model.act(act("delete-watched", "finished" to false), deleted); onClose() },
            R.drawable.ic_trash, danger = storage.watched > 0,
        )
        if (storage.finished > 0) {
            SheetRow(
                tr("disk-every-finished"),
                { model.act(act("delete-watched", "finished" to true), deleted); onClose() },
                R.drawable.ic_trash, danger = true,
            )
        }
    }
}

/** A sheet left open stays open when the page is made again. */
private val OpenSaver = androidx.compose.runtime.saveable.Saver<Open?, String>(
    save = { open ->
        when (open) {
            is Open.Download -> "d:${open.hash}"
            is Open.Following -> "f:${open.name}"
            Open.Storage -> "s"
            Open.Mobile -> "m"
            null -> ""
        }
    },
    restore = { s ->
        when {
            s.startsWith("d:") -> Open.Download(s.drop(2))
            s.startsWith("f:") -> Open.Following(s.drop(2))
            s == "s" -> Open.Storage
            s == "m" -> Open.Mobile
            else -> null
        }
    },
)
