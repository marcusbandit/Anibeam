package com.marcusrosado.anibeam.downloads

import android.Manifest
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.plus
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.ListItemShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SecondaryTabRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Busy
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.Progress
import com.marcusrosado.anibeam.ui.parts.SectionHead
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.parts.stacked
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
 * from watching, never in its way. A tab's first page, and opened over others with a [query]
 * that searches at once, as a show's page asks. Upright the two halves are tabs; with room,
 * bent or on its side they are two panes.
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
    // 0 what is coming, 1 getting more; a search asked for opens on the second
    var tab by rememberSaveable { mutableIntStateOf(if (query.isNotBlank()) 1 else 0) }
    // Kept here, so a list keeps its place as the phone changes how it is held
    val queueList = rememberLazyListState()
    val findList = rememberLazyListState()

    // The queue is read every second only while someone looks
    LifecycleStartEffect(Unit) {
        Downloads.look(true)
        onStopOrDispose { Downloads.look(false) }
    }
    val searching = model.found.isNotEmpty() || model.searching != null || model.field.isNotBlank()

    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    val get: (Sendable?) -> Unit = { to ->
        // The first download on this phone asks to say how far it is
        if (to == null && Build.VERSION.SDK_INT >= 33 && !DownloadService.allowed(context)) {
            ask.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        model.get(to)
    }

    PageFrame(
        tr("dl-title"),
        actions = {
            Pill(
                tr(if (model.wifiOnly) "dl-wifi-only" else "dl-wifi-and-mobile"),
                !model.wifiOnly,
                { if (model.wifiOnly) open = Open.Mobile else model.setWifi(true) },
                Modifier.padding(end = 8.dp),
                icon = R.drawable.ic_wifi,
            )
        },
    ) {
        val posture = LocalPosture.current
        val one = stacked(posture)
        // Where the search shows, Back closes it a step at a time before it leaves the page
        PredictiveBackHandler(searching && (!one || tab == 1)) { progress ->
            try {
                progress.collect { }
                model.back()
            } catch (_: CancellationException) {
            }
        }
        // Upright, Back from getting more goes to what is coming, unless the page was opened to get more
        BackHandler(one && tab == 1 && !searching && query.isBlank()) { tab = 0 }
        val queuePane: @Composable (PaddingValues) -> Unit = { pad ->
            QueuePane(queueLoad, more, pad, model, queueList) { open = it }
        }
        val findPane: @Composable (PaddingValues) -> Unit = { pad ->
            FindPane(model, more, pad, findList, get) { following(more) { open = it } }
        }
        Panes(
            posture, LocalPageInsets.current, Modifier.fillMaxSize(),
            side = { pad ->
                if (one) {
                    Column(Modifier.padding(pad)) {
                        SecondaryTabRow(tab) {
                            listOf("dl-downloading", "app-menu-get").forEachIndexed { i, word ->
                                Tab(tab == i, { tab = i }, Modifier.heightIn(min = 48.dp), text = { Text(tr(word), maxLines = 1) })
                            }
                        }
                        Said(model)
                    }
                } else {
                    queuePane(pad)
                }
            },
            main = { pad ->
                if (one) {
                    val slide = MaterialTheme.motionScheme.defaultSpatialSpec<IntOffset>()
                    AnimatedContent(
                        tab,
                        transitionSpec = {
                            val way = if (targetState > initialState) 1 else -1
                            slideInHorizontally(slide) { it * way } togetherWith slideOutHorizontally(slide) { -it * way }
                        },
                        label = "tab", // i18n: none
                    ) { shown -> if (shown == 0) queuePane(pad) else findPane(pad) }
                } else {
                    Column(Modifier.fillMaxSize()) {
                        Said(model, Modifier.padding(top = pad.calculateTopPadding()))
                        // The note above has already cleared the bar
                        findPane(if (model.said == null) pad else pad.belowTop())
                    }
                }
            },
        )
    }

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

private fun PaddingValues.belowTop() = PaddingValues(
    calculateStartPadding(LayoutDirection.Ltr), 0.dp, calculateEndPadding(LayoutDirection.Ltr), calculateBottomPadding(),
)

/** What the last thing done on the page said, a wrong one in the error's colour. */
@Composable
private fun Said(model: DownloadsModel, modifier: Modifier = Modifier) {
    val note = model.said ?: return
    Text(
        note.text,
        modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp),
        style = MaterialTheme.typography.bodyMedium,
        color = if (note.wrong) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun QueuePane(load: Load<Queue>, more: More?, padding: PaddingValues, model: DownloadsModel, state: LazyListState, onOpen: (Open) -> Unit) {
    LazyColumn(
        Modifier.fillMaxSize(),
        state,
        contentPadding = padding + PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 24.dp),
    ) {
        when (load) {
            is Load.Failed -> item("failed") { Empty(load.message) }
            Load.Waiting -> item("waiting") { Busy() }
            is Load.Ready -> queue(load.value, more, model, onOpen)
        }
    }
}

/** A run of rows as one rounded block: each gets its place's shape and the gap above it. */
private fun <T> LazyListScope.block(rows: List<T>, key: (T) -> Any, type: String, row: @Composable (T, ListItemShapes) -> Unit) =
    itemsIndexed(rows, { _, r -> key(r) }, { _, _ -> type }) { i, r ->
        Box(Modifier.padding(top = if (i > 0) ListItemDefaults.SegmentedGap else 0.dp)) { row(r, ListItemDefaults.segmentedShapes(i, rows.size)) }
    }

private fun LazyListScope.queue(queue: Queue, more: More?, model: DownloadsModel, onOpen: (Open) -> Unit) {
    val going = queue.here.filter { it.state != State.Done }
    val done = queue.here.filter { it.state == State.Done }
    if (queue.held && going.isNotEmpty()) {
        item("held", "note") {
            Text(tr("dl-note-waiting"), Modifier.padding(8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    if (going.isNotEmpty()) {
        item("head-going", "head") { Head(tr("dl-downloading")) }
        block(going, { it.hash }, "row") { row, shapes ->
            DownloadRow(
                row, shapes, { onOpen(Open.Download(row.hash)) },
                onToggle = if (row.state == State.Waiting || row.state == State.Ahead) null else ({
                    model.act(act(if (row.state == State.Paused || row.state == State.Error) "resume" else "pause", "hashes" to listOf(row.hash)))
                }),
            )
        }
    }
    for (computer in queue.computers) {
        if (computer.rows.isEmpty()) continue
        item("head-${computer.id}", "head") { Head(tr("find-on-computer", "name" to computer.name)) }
        block(computer.rows, { "${computer.id} ${it.hash}" }, "row") { row, shapes -> DownloadRow(row, shapes, onOpen = {}, onToggle = null) } // i18n: none
    }
    if (done.isNotEmpty()) {
        item("head-done", "head") {
            Head(tr("dl-finished")) {
                TextButton({ model.act(act("clear", "hashes" to done.map { it.hash })) }, Modifier.heightIn(min = 48.dp)) { Text(tr("common-clear")) }
            }
        }
        block(done, { it.hash }, "row") { row, shapes -> DownloadRow(row, shapes, { onOpen(Open.Download(row.hash)) }, onToggle = null) }
    }
    val storage = more?.storage
    if (storage != null && storage.bytes > 0) {
        item("storage", "storage") { StoragePart(storage, model.free) { onOpen(Open.Storage) } }
    }
    val nothing = going.isEmpty() && done.isEmpty() && queue.computers.all { it.rows.isEmpty() }
    if (nothing) item("nothing", "empty") { Empty(tr("dl-note-nothing")) }
}

/** The name over a run of rows. */
@Composable
private fun Head(title: String, actions: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit = {}) =
    SectionHead(title, Modifier.padding(start = 8.dp, top = 16.dp, bottom = 4.dp), actions)

/** What is followed, the idle half of getting more. */
private fun LazyListScope.following(more: More?, onOpen: (Open) -> Unit) {
    val following = more?.following.orEmpty()
    if (following.isEmpty()) return
    item("head-following", "head") { Head(tr("find-following")) }
    block(following, { "follow ${it.name}" }, "follow") { f, shapes -> FollowRow(f, shapes) { onOpen(Open.Following(f.name)) } } // i18n: none
}

@Composable
private fun StoragePart(storage: Storage, free: Long?, onDelete: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.padding(top = 16.dp)) {
        Head(tr("disk-on-phone")) {
            TextButton(onDelete, Modifier.heightIn(min = 48.dp)) { Text(tr("disk-delete-watched")) }
        }
        Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.large, c.surfaceContainer) {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
                Text(
                    if (free != null) tr("disk-storage-line-free", "used" to bytes(storage.bytes), "free" to bytes(free))
                    else tr("disk-storage-line", "used" to bytes(storage.bytes)),
                    style = MaterialTheme.typography.titleSmall,
                )
                Progress(storage.watched.toFloat() / storage.bytes.coerceAtLeast(1), Modifier.fillMaxWidth(), MaterialTheme.marks.green)
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(tr("common-join-comma", "a" to tr("disk-watched"), "b" to bytes(storage.watched)), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.marks.green)
                    Text(tr("common-join-comma", "a" to tr("disk-not-watched"), "b" to bytes(storage.bytes - storage.watched)), style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
                }
            }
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
                IconTap(R.drawable.ic_minus, tr("dl-roll-fewer"), {
                    model.act(act("ahead", "id" to roll.id, "ahead" to (roll.ahead - 1).coerceAtLeast(1)))
                })
                Text(tr("dl-roll-ahead", "count" to roll.ahead), Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
                IconTap(R.drawable.ic_plus, tr("dl-roll-more-ahead"), {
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
