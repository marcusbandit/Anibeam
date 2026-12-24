package com.marcusrosado.anibeam.settings

import android.content.Context
import android.net.Uri
import android.os.StatFs
import androidx.compose.runtime.Immutable
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.json
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonPrimitive

/** What Settings draws (`rust/src/views/settings.rs`), named as it crosses. */
@Immutable
@Serializable
data class Choices(
    val main: String = "Anilist", // i18n: none
    val anilist: Account = Account(),
    val mal: Account = Account(),
    @SerialName("on_hold") val onHold: Boolean = true,
    @SerialName("on_hold_days") val onHoldDays: Int = 60,
    @SerialName("mark_after") val markAfter: Boolean = true,
    @SerialName("airing_time") val airingTime: Boolean = true,
    val subs: List<String> = emptyList(),
    val audio: List<String> = emptyList(),
    @SerialName("subs_scale") val subsScale: Double = 1.0,
    val styled: String = "ScaleOnly", // i18n: none
    @SerialName("subs_font") val subsFont: String = "",
    @SerialName("subs_bold") val subsBold: Boolean = false,
    @SerialName("subs_colour") val subsColour: String = "#ffffff", // i18n: none
    @SerialName("subs_line") val subsLine: String = "#000000", // i18n: none
    @SerialName("subs_outline") val subsOutline: Double = 1.65,
    @SerialName("subs_shadow") val subsShadow: Double = 0.0,
    @SerialName("subs_box") val subsBox: Double = 0.0,
    /** Top, Middle or Bottom; none for a place set on the desktop. */
    @SerialName("subs_spot") val subsSpot: String? = "Bottom", // i18n: none
    @SerialName("subs_restyled") val subsRestyled: Boolean = false,
    @SerialName("skip_intro") val skipIntro: Boolean = false,
    @SerialName("skip_outro") val skipOutro: Boolean = false,
    val quality: String = "Auto", // i18n: none
    @SerialName("episodes_out") val episodesOut: Boolean = true,
    @SerialName("wifi_only") val wifiOnly: Boolean = true,
    @SerialName("cap_on") val capOn: Boolean = false,
    @SerialName("cap_gb") val capGb: Double = 18.0,
    @SerialName("to_computer") val toComputer: Boolean = false,
    val rolling: Rolling = Rolling(),
    val images: Long = 0,
    @SerialName("image_bytes") val imageBytes: Long = 0,
    val episodes: Long = 0,
    val usage: Boolean = true,
    val language: String = "",
    val languages: List<Language> = emptyList(),
    val nightly: Boolean = false,
    val news: Boolean = false,
) {
    fun account(tracker: String) = if (tracker == "Mal") mal else anilist // i18n: none
}

/** Moving the list kept here up to one tracker, worded (`rust/src/views/settings/lists.rs`). */
@Immutable
@Serializable
data class MoveList(val tracker: String, val title: String, val lead: String, val go: String, val rows: List<MoveRow> = emptyList())

@Immutable
@Serializable
data class MoveRow(val series: Long, val title: String, val here: String, val there: String)

@Serializable
internal data class Moves(val lists: List<MoveList> = emptyList())

@Serializable
internal data class MoveGo(val tracker: String, val series: List<Long>)

@Serializable
internal data class MoveStarted(val line: String)

/** A setting a search found: the section that holds it and its row's name. */
@Immutable
@Serializable
data class SettingHit(val section: String, val label: String)

@Serializable
internal data class FindAsk(val query: String)

@Serializable
internal data class Found(val hits: List<SettingHit> = emptyList())

@Immutable
@Serializable
data class Account(val on: Boolean = false, val name: String? = null, val synced: Long? = null, val can: Boolean = false)

@Immutable
@Serializable
data class Language(val code: String, val name: String)

/** The core's `RollingSettings`, as its own names. */
@Immutable
@Serializable
data class Rolling(
    val big: Boolean = true,
    val ahead: Int = 12,
    val over: Int = 30,
    @SerialName("delete_watched") val deleteWatched: Boolean = true,
    @SerialName("keep_watched") val keepWatched: Int = 1,
)

/** The computers this phone reads (`rust/src/views/hosts.rs`), each by its address. */
@Immutable
@Serializable
data class Hosts(val computers: List<Computer> = emptyList())

@Immutable
@Serializable
data class Computer(
    val address: String,
    val name: String = "",
    /** `unread`, `online`, `offline`, or `pair` for one that answers this phone once paired. */
    val state: String = "unread", // i18n: none
    val paired: Boolean = false,
    val checked: Long = 0,
    val answered: Long = 0,
    val series: Int = 0,
    val episodes: Int = 0,
    val error: String? = null,
) {
    /** Its name, or its address before it has told one. */
    val title get() = name.ifEmpty { address }
}

/** A newer build for this phone, from GitHub. */
@Immutable
@Serializable
data class Offer(val version: String, val url: String)

@Serializable
private class Started(val job: Long)

@Serializable
private class Update(val update: Offer? = null)

@Serializable
private class Log(val text: String)

@Serializable
private class Summary(
    @SerialName("sources_added") val folders: Long = 0,
    @SerialName("sources_unavailable") val missing: Long = 0,
    @SerialName("series_created") val series: Long = 0,
    @SerialName("matches_applied") val matches: Long = 0,
    @SerialName("views_merged") val views: Long = 0,
    @SerialName("completed_merged") val finished: Long = 0,
    @SerialName("resume_points_merged") val resume: Long = 0,
    @SerialName("accounts_imported") val accounts: Long = 0,
    @SerialName("fixes_applied") val fixes: Long = 0,
)

/** The core's events after which a setting may read otherwise. */
private val CHANGES = setOf(
    "TrackersChanged", "TrackerConnected", "PreferencesChanged", "SettingsChanged", "ImagesCleared", // i18n: none
    "ProgressRefreshed", "ImportFinished", "HostsRead", "ListsMoved", // i18n: none
)

class SettingsModel(private val core: Core, private val app: Context, private val version: String) : ViewModel() {
    private val read = MutableStateFlow<Load<JsonObject>>(Load.Waiting)

    /** Changes sent and not read back yet, laid over the last read so a switch moves at once. */
    private val pending = MutableStateFlow(JsonObject(emptyMap()))

    val choices: StateFlow<Load<Choices>> = combine(read, pending) { r, over ->
        when (r) {
            is Load.Ready -> Load.Ready(json.decodeFromJsonElement<Choices>(JsonObject(r.value + over)))
            is Load.Failed -> r
            Load.Waiting -> Load.Waiting
        }
    }.stateIn(viewModelScope, SharingStarted.Eagerly, Load.Waiting)

    private val hostsRead = MutableStateFlow<Load<Hosts>>(Load.Waiting)
    val hosts: StateFlow<Load<Hosts>> = hostsRead.asStateFlow()

    /** A tracker waiting on its sign-in page, by its job. */
    private val signing = MutableStateFlow<Map<String, Long>>(emptyMap())
    val waiting: StateFlow<Map<String, Long>> = signing.asStateFlow()

    /** Pages to open in the browser: a tracker's sign-in, a download. */
    private val toOpen = MutableSharedFlow<String>(extraBufferCapacity = 4)
    val opens: SharedFlow<String> = toOpen

    /** One line of what just happened, for the section it happened in. */
    private val said = MutableStateFlow<Pair<String, String>?>(null)
    val notice: StateFlow<Pair<String, String>?> = said.asStateFlow()

    private val offered = MutableStateFlow<Load<Offer?>?>(null)
    val update: StateFlow<Load<Offer?>?> = offered.asStateFlow()

    /** What the list kept here would change on each connected tracker it has something for. */
    private val movesRead = MutableStateFlow<List<MoveList>>(emptyList())
    val moves: StateFlow<List<MoveList>> = movesRead.asStateFlow()

    private val freeBytes = MutableStateFlow<Long?>(null)
    val free: StateFlow<Long?> = freeBytes.asStateFlow()

    init {
        viewModelScope.launch {
            core.says
                .filter { it is Said.Series || it is Said.Event && it.kind in CHANGES }
                .onStart { emit(Said.Series(emptySet())) }
                .conflate()
                .collect { reread() }
        }
        viewModelScope.launch {
            core.says.collect { heard -> if (heard is Said.Event) hear(heard) }
        }
        viewModelScope.launch {
            freeBytes.value = withContext(Dispatchers.IO) { runCatching { StatFs(app.filesDir.path).availableBytes }.getOrNull() }
        }
    }

    private suspend fun reread() {
        read.value = try {
            Load.Ready(core.view<Ask, JsonObject>("settings", Ask(version)))
        } catch (e: CoreException) {
            Load.Failed(e.message)
        }
        hostsRead.value = try {
            Load.Ready(core.view<JsonObject, Hosts>("hosts", JsonObject(emptyMap())))
        } catch (e: CoreException) {
            Load.Failed(e.message)
        }
        }
        movesRead.value = try {
            core.view<JsonObject, Moves>("settings-moves", JsonObject(emptyMap())).lists
        } catch (_: CoreException) {
            emptyList()
        }
    }

    @Serializable
    private class Ask(val version: String)

    private fun hear(e: Said.Event) {
        when (e.kind) {
            "AuthUrlReady" -> e.body["open_url"]?.jsonPrimitive?.content?.let { toOpen.tryEmit(it) }
            "TrackerConnected" -> e.body["tracker"]?.jsonPrimitive?.content?.let { t -> signing.update { it - t } }
            "ListsMoved" -> {
                val site = if (e.body["tracker"]?.jsonPrimitive?.content == "Mal") tr("tracker-mal") else tr("tracker-anilist") // i18n: none
                val moved = e.body["moved"]?.jsonPrimitive?.content?.toIntOrNull() ?: 0
                val failed = e.body["failed"]?.jsonPrimitive?.content?.toIntOrNull() ?: 0
                when {
                    failed > 0 -> tell(Section.Trackers, tr("move-failed", "count" to failed, "site" to site))
                    moved > 0 -> tell(Section.Trackers, tr("move-moved", "count" to moved, "site" to site))
                }
            }
            "JobFailed", "JobCancelled" -> {
                val job = e.job?.id ?: return
                val failed = signing.value.entries.firstOrNull { it.value == job }
                if (failed == null) {
                    // A sign-in can end before its start has answered with the job
                    endedEarly[job] = if (e.kind == "JobFailed") e.plain ?: tr("connect-did-not-finish") else null
                    if (endedEarly.size > 16) endedEarly.remove(endedEarly.keys.first())
                    return
                }
                signing.update { it - failed.key }
                if (e.kind == "JobFailed") tell(Section.Trackers, e.plain ?: tr("connect-did-not-finish"))
            }
        }
    }

    /** Jobs that ended before anything here knew them, and why, heard on the main thread. */
    private val endedEarly = mutableMapOf<Long, String?>()

    private fun tell(section: Section, line: String) {
        said.value = section.key to line
    }

    /** Changes the named choices, as `settings-set` takes them. */
    fun set(vararg change: Pair<String, Any?>) {
        val patch = JsonObject(change.associate { (k, v) -> k to jsonOf(v) })
        pending.update { JsonObject(it + patch) }
        viewModelScope.launch {
            // In the order they were made, so a later change is never overtaken by an earlier one
            changing.withLock {
                try {
                    core.view<JsonObject, JsonElement>("settings-set", patch)
                } catch (e: CoreException) {
                    said.value = "" to e.message
                }
                reread()
            }
            pending.update { now -> JsonObject(now.filterNot { (k, v) -> patch[k] == v }) }
        }
    }

    private val changing = Mutex()

    private fun jsonOf(v: Any?): JsonElement = when (v) {
        null -> JsonNull
        is Boolean -> JsonPrimitive(v)
        is Number -> JsonPrimitive(v)
        is String -> JsonPrimitive(v)
        is Rolling -> json.encodeToJsonElement(v)
        is List<*> -> json.encodeToJsonElement(v.map { it.toString() })
        else -> error("no setting holds $v") // i18n: none
    }

    /**
     * Runs a call and says what went wrong under [section], if anything did. One that [keeps]
     * goes on after the page is left, as a backup the person is waiting for.
     */
    private fun act(section: Section, keeps: Boolean = false, work: suspend () -> Unit) {
        viewModelScope.launch(if (keeps) NonCancellable else EmptyCoroutineContext) {
            try {
                work()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // A file the person picked can be gone or refused too, not only a call
                tell(section, (e as? CoreException)?.message ?: tr("common-retry"))
            }
        }
    }

    fun signIn(tracker: String) = act(Section.Trackers) {
        val job = core.call<Started>("ConnectTracker") { put("tracker", JsonPrimitive(tracker)) }.job
        if (job in endedEarly) endedEarly.remove(job)?.let { tell(Section.Trackers, it) }
        else signing.update { it + (tracker to job) }
    }

    fun signOut(tracker: String) = act(Section.Trackers) {
        core.call<Unit>("DisconnectTracker") { put("tracker", JsonPrimitive(tracker)) }
        reread()
    }

    fun main(tracker: String) = act(Section.Trackers) {
        core.call<Unit>("SetMainTracker") { put("tracker", JsonPrimitive(tracker)) }
        reread()
    }

    fun sync() = act(Section.Trackers) {
        core.call<Unit>("RefreshProgress") { put("tracker", JsonNull) }
        tell(Section.Trackers, tr("settings-accounts-syncing"))
    }

    fun clearImages() = act(Section.Storage) {
        core.call<Started>("ClearImages")
    }

    fun forget(address: String) = act(Section.Computers) {
        hostsRead.value = Load.Ready(core.view<JsonObject, Hosts>("hosts.forget", buildJsonObject { put("address", JsonPrimitive(address)) }))
    }

    /** Reads every computer again now. */
    fun tryNow() = act(Section.Computers) {
        hostsRead.value = Load.Ready(core.view<JsonObject, Hosts>("hosts.try", JsonObject(emptyMap())))
    }

    /** A backup through the core, written where the person picked. */
    fun backUp(to: Uri, private: Boolean) = act(Section.Backup, keeps = true) {
        val tmp = File(app.cacheDir, "backup.json")
        try {
            withContext(Dispatchers.IO) { tmp.delete() }
            jobDone("ExportFinished") {
                core.call<Started>("Export") {
                    put("path", JsonPrimitive(tmp.path))
                    put("private", JsonPrimitive(private))
                }.job
            }
            withContext(Dispatchers.IO) {
                val out = app.contentResolver.openOutputStream(to, "wt") ?: throw CoreException(tr("common-retry"))
                out.use { o -> tmp.inputStream().use { it.copyTo(o) } }
            }
        } finally {
            // A private backup holds sign-ins, so it never stays behind
            withContext(NonCancellable + Dispatchers.IO) { tmp.delete() }
        }
        tell(Section.Backup, tr("backup-done"))
    }

    fun restore(from: Uri) = act(Section.Backup, keeps = true) {
        val tmp = File(app.cacheDir, "restore.json")
        val done = try {
            withContext(Dispatchers.IO) {
                val input = app.contentResolver.openInputStream(from) ?: throw CoreException(tr("common-retry"))
                input.use { i -> tmp.outputStream().use { i.copyTo(it) } }
            }
            jobDone("ImportFinished") {
                core.call<Started>("Import") { put("path", JsonPrimitive(tmp.path)) }.job
            }
        } finally {
            withContext(NonCancellable + Dispatchers.IO) { tmp.delete() }
        }
        val summary = done.body["summary"]?.let { json.decodeFromJsonElement<Summary>(it) } ?: Summary()
        tell(Section.Backup, summaryLine(summary))
    }

    private fun summaryLine(s: Summary): String {
        val parts = buildList {
            if (s.folders > 0) add(tr("backup-sum-folders", "count" to s.folders))
            if (s.series > 0) add(tr("backup-sum-series", "count" to s.series))
            if (s.matches > 0) add(tr("backup-sum-matches", "count" to s.matches))
            if (s.views > 0 || s.finished > 0) add(tr("backup-sum-views", "views" to s.views, "episodes" to s.finished))
            if (s.resume > 0) add(tr("backup-sum-resume", "count" to s.resume))
            if (s.accounts > 0) add(tr("backup-sum-accounts", "count" to s.accounts))
        }
        val line = if (parts.isEmpty()) tr("settings-data-restore-finished") else tr("backup-sum-list", "items" to parts.joinToString(tr("backup-sum-sep")))
        val more = listOfNotNull(
            s.fixes.takeIf { it > 0 }?.let { tr("backup-sum-fixes", "count" to it) },
            s.missing.takeIf { it > 0 }?.let { tr("backup-sum-missing", "count" to it) },
        )
        return (listOf(line) + more).joinToString(" ")
    }

    /** Starts a job and waits for its [event], or says why it failed. Events are heard before it starts. */
    private suspend fun jobDone(event: String, start: suspend () -> Long): Said.Event = coroutineScope {
        // Everything heard is kept until the job's id is known, so an end heard early still counts
        val heard = Channel<Said.Event>(Channel.UNLIMITED)
        // A child of the caller, so it hears on while a backup outlives the page
        val listening = launch(start = CoroutineStart.UNDISPATCHED) {
            core.says.collect { e -> if (e is Said.Event && (e.kind == event || e.kind == "JobFailed")) heard.trySend(e) }
        }
        try {
            val job = start()
            val e = withTimeoutOrNull(120_000) {
                var e: Said.Event
                do e = heard.receive() while (e.job?.id.let { it != null && it != job })
                e
            } ?: throw CoreException(tr("common-retry"))
            if (e.kind == "JobFailed") throw CoreException(e.plain ?: e.body.toString())
            e
        } finally {
            listening.cancel()
        }
    }

    /** The activity log, as a text file where the person picked. */
    fun saveLog(to: Uri) = act(Section.About) {
        val log = core.view<JsonObject, Log>("log", JsonObject(emptyMap()))
        withContext(Dispatchers.IO) {
            val out = app.contentResolver.openOutputStream(to, "wt") ?: throw CoreException(tr("common-retry"))
            out.use { it.write(log.text.encodeToByteArray()) }
        }
        tell(Section.About, tr("settings-log-saved"))
    }

    fun checkUpdate(nightly: Boolean) {
        offered.value = Load.Waiting
        viewModelScope.launch {
            offered.value = try {
                Load.Ready(
                    core.call<Update>("CheckPhoneUpdate") {
                        put("current", JsonPrimitive(version))
                        put("nightly", JsonPrimitive(nightly))
                    }.update,
                )
            } catch (e: CoreException) {
                Load.Failed(e.message)
            }
        }
    }

    fun open(url: String) {
        toOpen.tryEmit(url)
    }

    /** Sends what the list kept here holds for [list]'s shows up to its tracker: the one write that does. */
    fun moveUp(list: MoveList) = act(Section.Trackers) {
        val started = core.view<MoveGo, MoveStarted>("settings-move", MoveGo(list.tracker, list.rows.map { it.series }))
        tell(Section.Trackers, started.line)
    }

    fun readNotes() = set("read_notes" to version)

    /** The settings a search finds, those it names first; none for a refused one. */
    suspend fun find(query: String): List<SettingHit> = try {
        core.view<FindAsk, Found>("settings-find", FindAsk(query)).hits
    } catch (_: CoreException) {
        emptyList()
    }

    /**
     * Speaks [code], or the phone's language for none. From Android 13 the app's language is
     * Android's own, which its settings page changes too, so the app's file then holds none.
     */
    fun speak(context: Context, code: String) = act(Section.Appearance) {
        val perApp = Device.perAppLanguage
        core.view<JsonObject, JsonElement>("settings-set", buildJsonObject { put("language", JsonPrimitive(if (perApp) "" else code)) })
        // Android tells the app of a new language only when its own list changes, and the Slint
        // app's pick can have been the language in use, so speak the new one now either way
        Words.speak(app.filesDir, (if (perApp) code else "").ifEmpty { app.resources.configuration.locales[0].toLanguageTag() }, ownPick = !perApp)
        if (perApp) Device.setAppLanguage(context, code)
        reread()
    }
}
