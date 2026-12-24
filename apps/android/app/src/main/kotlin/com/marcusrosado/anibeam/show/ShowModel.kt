package com.marcusrosado.anibeam.show

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.json
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/** The rows a window holds, as `show.rs` cuts them. */
const val WINDOW = 40

/** The core's own events after which a show's page reads again. */
private val CHANGES = setOf(
    "ProgressSet", "Scored", "Marked", "ListStatusSet", "NotesSet", "MatchApplied", "AiringRefreshed",
    "PreferencesChanged", "ResumePointChanged", "Viewed",
)

/** [read] now, and again whenever [wakes] says so; the newest read only. */
internal fun <T> reading(wakes: Flow<Unit>, read: suspend () -> T): Flow<Load<T>> =
    wakes.onStart { emit(Unit) }.conflate().transform {
        emit(
            try {
                Load.Ready(read())
            } catch (e: CoreException) {
                Load.Failed(e.message)
            } catch (e: kotlinx.serialization.SerializationException) {
                Load.Failed(e.message ?: e.toString())
            } catch (e: IllegalArgumentException) {
                // What a read that does not decode throws besides the above
                Load.Failed(e.message ?: e.toString())
            },
        )
    }

/** The events that end a search or a link's look-up. */
private val JOB_ENDS = setOf("SearchFinished", "LinkResolved", "JobFailed")

/** What a pasted link found: the words, and the target `ApplyMatch` takes. */
@Immutable
data class Found(val text: String, val target: JsonElement)

/** "Found it on AniList, season 2", from the core's `MatchTarget`. */
internal fun foundWord(target: JsonElement): String {
    val (kind, inner) = (target as? JsonObject)?.entries?.firstOrNull() ?: return ""
    return when (kind) {
        "Tvmaze" -> tr("phone-match-found-tvmaze")
        "Tmdb" -> tr("phone-match-found-tmdb")
        "Mal" -> tr("phone-match-found-mal")
        else -> ((inner as? JsonObject)?.get("season") as? JsonPrimitive)?.longOrNull
            ?.let { tr("phone-match-found-anilist-season", "season" to it) } ?: tr("phone-match-found-anilist")
    }
}

/** A provider's name, as the match sheet says it. */
internal fun providerWord(provider: String) = when (provider) {
    "Tvmaze" -> tr("match-tvmaze")
    "Tmdb" -> tr("match-tmdb")
    "Mal" -> tr("tracker-mal")
    else -> tr("tracker-anilist")
}

/** A line at the foot of the page, for a moment: what a write did, and how to take it back. */
@Immutable
data class Note(val text: String, val undo: (() -> Unit)? = null, val at: Long = System.nanoTime(), val settings: Boolean = false)

/** The events that say what each tracker made of a write. */
private val OUTCOMES = setOf("Marked", "ProgressSet", "Scored", "ListStatusSet", "NotesSet")

/**
 * A mark drawn before the core has it: watched up to [target] of [season], [file] pinned to
 * [watched]. It stands until the episode numbered [anchor] reads [watched] in the list itself.
 */
@Immutable
class Pending(val target: Int, val season: Int, val file: Long, val watched: Boolean, val anchor: Int)

/**
 * The desktop's line for a write a tracker turned down, and whether it offers Open settings:
 * a list that did not answer is a connection to check, a refusal says why on its own.
 */
internal fun refusals(outcomes: List<JsonObject>): Pair<String, Boolean>? {
    val bad = outcomes.filter { (it["ok"] as? JsonPrimitive)?.booleanOrNull == false }
    if (bad.isEmpty()) return null
    val line = bad.joinToString("; ") { o ->
        val tracker = tr(if ((o["tracker"] as? JsonPrimitive)?.contentOrNull == "Mal") "tracker-mal" else "tracker-anilist") // i18n: none
        when ((o["reason"] as? JsonPrimitive)?.contentOrNull) {
            null -> tr("series-tracker-refused", "tracker" to tracker)
            "Hidden" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-hidden"))
            "NoMatch" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-no-match"))
            "NotNewer" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-not-newer"))
            "Extra" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-extra"))
            "Unmatched" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-unmatched"))
            "OnDisk" -> tr("series-tracker-refused-why", "tracker" to tracker, "why" to tr("refusal-on-disk"))
            else -> tr("series-tracker-refused", "tracker" to tracker)
        }
    }
    // A list that did not answer gives its own words, and the way to its settings
    val unanswered = bad.filter { it["reason"] == null || it["reason"] is JsonNull }
    if (unanswered.isEmpty()) return line to false
    val said = unanswered.mapNotNull { (it["message"] as? JsonPrimitive)?.contentOrNull?.takeIf(String::isNotBlank) }.joinToString(" ")
    return (if (said.isEmpty()) line else tr("find-join-sentences", "a" to "$line.", "b" to said)) to true
}

/** A call answered `Started` with a job, which says how the line reads. */
private fun JsonElement.started() = (this as? JsonObject)?.containsKey("job") == true

@Stable
class ShowModel(private val core: Core, val series: Long) : ViewModel() {
    private val wakes: Flow<Unit> = core.says
        .filter { said ->
            when (said) {
                is Said.Series -> series in said.ids
                is Said.Event -> said.kind in CHANGES && (said.body["series"] as? JsonPrimitive)?.longOrNull.let { it == null || it == series }
            }
        }
        .map { }

    /** A window came from a newer list than the head: the head is read again to match it. */
    private val stale = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    val page: StateFlow<Load<Show>> = reading(merge(wakes, stale)) { core.view<ShowAsk, Show>("show", ShowAsk(series)) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    val windows = Windows(viewModelScope, { stale.tryEmit(Unit) }, { settle() }) { from ->
        core.view<RowsAsk, Rows>("show-rows", RowsAsk(series, from, WINDOW))
    }

    var note by mutableStateOf<Note?>(null)
        private set

    private var noteJob: Job? = null

    fun say(text: String, settings: Boolean = false, undo: (() -> Unit)? = null) {
        note = Note(text, undo, settings = settings)
        noteJob?.cancel()
        noteJob = viewModelScope.launch {
            delay(8_000)
            note = null
        }
    }

    fun unsay() {
        note = null
    }

    init {
        // The schedule is asked again when the page opens, as the desktop's does
        viewModelScope.launch {
            try {
                core.call<JsonElement>("RefreshAiring") { put("series", series) }
            } catch (_: CoreException) {
                // A schedule that cannot be asked leaves the page as it was read
            }
        }
    }

    /** Runs a call off the page; a refusal is the line at the foot. */
    /** Writes sent and not yet answered, so a walk through several shows can wait on them. */
    var working by mutableIntStateOf(0)
        private set

    private fun act(name: String, done: (JsonElement) -> Unit = {}, args: JsonObjectBuilder.() -> Unit) {
        working++
        viewModelScope.launch {
            try {
                done(core.call<JsonElement>(name) { put("series", series); args() })
            } catch (e: CoreException) {
                say(e.message)
            } finally {
                working--
            }
        }
    }

    /** The mark the page draws before the core has it; it stands until the list carries it. */
    var pending by mutableStateOf<Pending?>(null)
        private set

    /**
     * The desktop's cube: a watched episode marks it and every one after it unwatched, any
     * other marks it and every one before it watched. A move of more than one says so, with
     * a way back.
     */
    fun mark(row: Row, before: Int?) {
        val (number, season) = row.mark ?: return
        val target = if (row.seen) number - 1 else number
        // Drawn at once; a failed call or a tracker's refusal takes it back
        val mine = Pending(target, season, row.file, !row.seen, number)
        pending = mine
        progress(mine, before)
    }

    /** Row [i] as the page draws it: with a mark not yet read back, as that mark leaves it. */
    fun shown(i: Int): Row? {
        val row = windows.row(i) ?: return null
        val p = pending ?: return row
        val (number, season) = row.mark ?: return row
        if (season != p.season) return row
        val seen = if (p.file > 0 && row.file == p.file) p.watched else number <= p.target
        return if (seen == row.seen) row else row.copy(seen = seen, cube = null)
    }

    /** The list read back carries the mark: the page draws the list as it is again. */
    private fun settle() {
        val p = pending ?: return
        val anchor = windows.find { r -> r.mark?.let { m -> m[0] == p.anchor && m[1] == p.season } == true } ?: return
        if (anchor.seen == p.watched) pending = null
    }

    private fun progress(mine: Pending, before: Int?) {
        val target = mine.target
        val season = mine.season
        viewModelScope.launch {
            try {
                core.call<JsonElement>("SetProgress") {
                    put("series", series)
                    put("progress", target)
                    put("season", season)
                }
                if (before != null && kotlin.math.abs(target - before) > 1) {
                    val text = if (target > before) tr("mark-watched-up-to", "episode" to target)
                    else tr("mark-unwatched-from", "episode" to target + 1)
                    say(text) {
                        // Back up keeps the last one watched, back down the first one after
                        val back = if (before > target) Pending(before, season, 0, true, before) else Pending(before, season, 0, false, before + 1)
                        pending = back
                        progress(back, null)
                    }
                }
            } catch (e: CoreException) {
                // Only this mark's own drawing goes, never a later one
                if (pending === mine) pending = null
                say(e.message)
            }
        }
    }

    fun status(status: Status) = act("SetListStatus", { reply ->
        val word = tr(status.word)
        say(if (reply.started()) tr("phone-show-moving-to", "label" to word) else tr("phone-show-moved-to", "label" to word))
    }) { put("status", status.name) }

    // A score kept on this phone says so at once; one a tracker takes is said when it answers
    fun score(score: Double?) = act("SetScore", { reply ->
        if (!reply.started()) say(tr(if (score == null) "show-score-cleared" else "show-score-saved"))
    }) { if (score == null) put("score", JsonNull) else put("score", score) }

    fun notes(text: String) = act("SetSeriesNotes", {
        say(tr(if (text.isBlank()) "show-notes-clearing" else "show-notes-saving"))
    }) { put("notes", text) }

    fun stopRewatch() = act("StopRewatch", {
        say(tr("phone-show-moved-to", "label" to tr(Status.Completed.word)))
    }) {}

    fun hide(hidden: Boolean, title: String): Unit = act("SetHidden", {
        say(tr(if (hidden) "series-hidden-toast" else "series-unhidden-toast", "title" to title)) { hide(!hidden, title) }
    }) { put("hidden", hidden) }

    fun logo(logo: Boolean?) = act("SetSeriesLogo") { if (logo == null) put("logo", JsonNull) else put("logo", logo) }

    fun refresh() = act("RefreshSeries") {}

    fun rescan() = act("RescanSeries", { say(tr("show-rescan-started")) }) {}

    fun forget(done: () -> Unit) = act("ForgetSeries", { done() }) {}

    /** The files as the quick fix editor reads them, while it is open. */
    val files = mutableStateOf<Load<Files>?>(null)

    fun readFiles() {
        files.value = Load.Waiting
        viewModelScope.launch {
            files.value = try {
                Load.Ready(core.view<FilesAsk, Files>("show-files", FilesAsk(series)))
            } catch (e: CoreException) {
                Load.Failed(e.message)
            }
        }
    }

    /** Sends the editor's fixes; [done] has the core's words when it refused them, else null. */
    fun applyFixes(fixes: JsonArray, done: (String?) -> Unit) {
        viewModelScope.launch {
            try {
                core.call<JsonElement>("FixFiles") {
                    put("series", series)
                    put("fixes", fixes)
                }
                say(tr("show-rescan-started"))
                done(null)
            } catch (e: CoreException) {
                done(e.message)
            }
        }
    }

    /** The episodes and dates sheet, as its last tap left it; null while it opens. */
    val dates = MutableStateFlow<Dates?>(null)

    /** The sheet's saving, so a second Save waits for the first. */
    val savingDates = MutableStateFlow(false)

    private var datesTurn: kotlinx.coroutines.Job? = null

    /**
     * One tap on the dates sheet, to the draft in Rust. Taps run in order, each after the one
     * before, so a quick second tap never lands on a sheet the first has not drawn.
     */
    fun dates(act: String, ep: Int? = null, text: String? = null, onSaved: () -> Unit = {}) {
        if (act == "save" && savingDates.value) return
        if (act == "save") savingDates.value = true
        if (act == "open") dates.value = null
        val before = datesTurn
        datesTurn = viewModelScope.launch {
            before?.join()
            try {
                val now = core.view<DatesAsk, Dates>("show-dates", DatesAsk(series, act, ep, text))
                if (now.saved != null) {
                    dates.value = null
                    say(now.saved)
                    onSaved()
                } else {
                    dates.value = now
                }
            } catch (e: CoreException) {
                // A sheet that could not open still says why, with its way out
                dates.value = (dates.value ?: Dates()).copy(error = e.message)
            } finally {
                if (act == "save") savingDates.value = false
            }
        }
    }

    fun delete(files: List<Long>) = act("DeleteEpisodes") { put("files", JsonArray(files.map(::JsonPrimitive))) }

    fun clearMatch() = act("ClearMatch", { say(tr("match-cleared")) }) {}

    fun applyMatch(hit: Hit) = applyTarget(
        buildJsonObject {
            put(
                hit.provider,
                buildJsonObject {
                    put("id", hit.id)
                    if (hit.provider == "Anilist") put("season", JsonNull)
                    if (hit.provider == "Tmdb") put("kind", if (hit.format == "MOVIE") "Movie" else "Tv")
                },
            )
        },
    )

    /** A match the core's own words name: a hit, or what a pasted link found. */
    fun applyTarget(target: JsonElement) = act("ApplyMatch", { say(tr("match-applied")) }) { put("target", target) }

    /** Every folder the library does not know yet, looked up again on its own. */
    fun autoMatch() {
        working++
        viewModelScope.launch {
            try {
                core.call<JsonElement>("AutoMatch")
                say(tr("match-auto-looking"))
            } catch (e: CoreException) {
                say(e.message)
            } finally {
                working--
            }
        }
    }

    /** The hits of the last search, as they land. */
    val hits = MutableStateFlow<Load<List<Hit>>?>(null)

    /** What the last pasted link found, as words and as the target Apply sends. */
    val link = MutableStateFlow<Load<Found>?>(null)

    private var searching: Long? = null
    private var resolving: Long? = null

    /** A search or a look-up that ended before its call answered with the job, by job. */
    private val finished = LinkedHashMap<Long, Said.Event>()

    private fun hitsOf(body: JsonObject) =
        body["results"]?.jsonArray.orEmpty().mapNotNull { runCatching { json.decodeFromJsonElement<Hit>(it) }.getOrNull() }

    /** Why a job failed, in the words the core gave, or that the provider said nothing. */
    private fun why(said: Said.Event, provider: String): String =
        said.plain
            // `CoreError` comes tagged by its variant: {"Provider": {"message": ...}}
            ?: ((said.body["error"] as? JsonObject)?.values?.firstOrNull() as? JsonObject)
                ?.let { it["message"] as? JsonPrimitive }?.contentOrNull
            ?: tr("match-provider-silent", "provider" to providerWord(provider))

    /** The provider a pasted link is from, for when its look-up fails without words. */
    private fun linkProvider(url: String) = when {
        "myanimelist" in url -> "Mal" // i18n: none
        "tvmaze" in url || "imdb" in url -> "Tvmaze" // i18n: none
        "themoviedb" in url -> "Tmdb" // i18n: none
        else -> "Anilist" // i18n: none
    }

    private var resolvingUrl = ""

    private var asked = "Anilist" // i18n: none

    private fun land(said: Said.Event) {
        val job = said.job?.id
        when (job) {
            searching -> {
                searching = null
                hits.value = if (said.kind == "JobFailed") Load.Failed(why(said, asked)) else Load.Ready(hitsOf(said.body))
            }
            resolving -> {
                resolving = null
                link.value = when (said.kind) {
                    "LinkResolved" -> said.body["target"]?.let { Load.Ready(Found(foundWord(it), it)) }
                        ?: Load.Failed(why(said, linkProvider(resolvingUrl)))
                    else -> Load.Failed(why(said, linkProvider(resolvingUrl)))
                }
            }
        }
    }

    init {
        viewModelScope.launch {
            core.says.collect { said ->
                // What each tracker made of a write, said out loud when one turned it down
                if (said is Said.Event && said.kind in OUTCOMES && (said.body["series"] as? JsonPrimitive)?.longOrNull == series) {
                    val outcomes = (said.body["outcomes"] as? JsonArray).orEmpty().mapNotNull { it as? JsonObject }
                    val refused = refusals(outcomes)
                    if (refused != null) {
                        // A mark a tracker turned down is not drawn as taken
                        if (said.kind == "ProgressSet" || said.kind == "Marked") pending = null
                        say(refused.first, settings = refused.second)
                    } else if (said.kind == "Scored") {
                        // The score the tracker took, said once it has
                        say(tr(if (said.body["score"] == null || said.body["score"] is JsonNull) "show-score-cleared" else "show-score-saved"))
                    }
                    return@collect
                }
                if (said !is Said.Event || said.kind !in JOB_ENDS) return@collect
                val job = said.job?.id ?: return@collect
                if (job == searching || job == resolving) {
                    land(said)
                } else {
                    finished[job] = said
                    if (finished.size > 8) finished.remove(finished.keys.first())
                }
            }
        }
    }

    fun search(provider: String, query: String) {
        if (query.trim().length < 2) return
        asked = provider
        hits.value = Load.Waiting
        viewModelScope.launch {
            try {
                val reply = core.call<JsonObject>("SearchProvider") {
                    put("provider", provider)
                    put("query", query.trim())
                    put("limit", 12)
                }
                searching = (reply["job"] as? JsonPrimitive)?.longOrNull
                finished.remove(searching)?.let(::land)
            } catch (e: CoreException) {
                hits.value = Load.Failed(e.message)
            }
        }
    }

    /** Looks a pasted AniList, MyAnimeList, TVmaze, TMDB or IMDb link up. */
    fun resolve(url: String) {
        if (url.isBlank()) return
        link.value = Load.Waiting
        resolvingUrl = url.trim()
        viewModelScope.launch {
            try {
                val reply = core.call<JsonObject>("ResolveLink") { put("url", url.trim()) }
                resolving = (reply["job"] as? JsonPrimitive)?.longOrNull
                finished.remove(resolving)?.let(::land)
            } catch (e: CoreException) {
                link.value = Load.Failed(e.message)
            }
        }
    }

    /** The match sheet opens fresh. */
    fun forgetLookups() {
        hits.value = null
        link.value = null
        searching = null
        resolving = null
    }

    /** The franchise, read once the shelf comes into view and again while the crawl walks it. */
    val family = MutableStateFlow<Family?>(null)
    private var familyJob: Job? = null

    fun wantFamily() {
        if (familyJob != null) return
        familyJob = viewModelScope.launch {
            val graph = core.says.filter { it is Said.Event && (it.kind == "GraphChanged" || it.kind == "CrawlFinished") }.map { }
            launch {
                while (true) {
                    val read = runCatching { core.view<ShowAsk, Family>("show-family", ShowAsk(series)) }.getOrNull()
                    if (read != null) family.value = read
                    if (read?.filling == false) break
                    delay(4_000)
                }
            }
            graph.collect { runCatching { core.view<ShowAsk, Family>("show-family", ShowAsk(series)) }.getOrNull()?.let { family.value = it } }
        }
    }
}

/**
 * The rows of a long list, a window at a time. The page says which rows it is about to draw
 * ([need]); a window read for an older list is shown until the new one lands, so nothing
 * blinks when the list changes under it.
 */
@Stable
class Windows(
    private val scope: CoroutineScope,
    private val onNewer: () -> Unit = {},
    private val onRows: () -> Unit = {},
    private val load: suspend (from: Int) -> Rows,
) {
    private class Held(val rev: Long, val rows: List<Row>)

    private val held = mutableStateMapOf<Int, Held>()
    private val asking = HashSet<Int>()
    private var rev by mutableLongStateOf(0L)


    /** How many windows have been read past the one that came with the head, for the numbers. */
    var reads = 0
        private set

    /** The list as the head last said it, its first window included. */
    fun reset(show: Show) {
        if (show.rev != rev) {
            rev = show.rev
            reads = 0
        }
        held[0] = Held(show.rev, show.rows)
        onRows()
    }

    /** The first row held that [match] picks, from any window read. */
    fun find(match: (Row) -> Boolean): Row? = held.values.firstNotNullOfOrNull { it.rows.firstOrNull(match) }

    fun row(i: Int): Row? = held[i / WINDOW]?.rows?.getOrNull(i % WINDOW)

    /** Reads the windows of rows [first] to [last] that are missing or older than the list. */
    fun need(first: Int, last: Int) {
        if (last < first) return
        for (w in first / WINDOW..last / WINDOW) {
            val have = held[w]
            if (have != null && have.rev == rev) continue
            if (!asking.add(w)) continue
            scope.launch {
                try {
                    var got: Rows
                    do {
                        // The list moved on while this window was on its way: ask again for the new one
                        val asked = rev
                        got = load(w * WINDOW)
                        reads++
                    } while (got.rev != rev && rev != asked)
                    held[w] = Held(got.rev, got.rows)
                    onRows()
                    if (got.rev != rev) onNewer()
                } catch (_: CoreException) {
                } catch (_: kotlinx.serialization.SerializationException) {
                } finally {
                    asking.remove(w)
                }
            }
        }
    }
}

@Stable
class ListingModel(private val core: Core, val anilist: Long) : ViewModel() {
    fun unsay() {
        note = null
    }

    private val wakes: Flow<Unit> = core.says
        .filter { it is Said.Event && (it.kind == "ShowPageRead" || it.kind == "RecommendedRefreshed" || it.kind == "ListStatusSet" || it.kind == "Scored") }
        .map { }

    val page: StateFlow<Load<Listing>> = reading(wakes) { core.view<ListingAsk, Listing>("listing", ListingAsk(anilist)) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), Load.Waiting)

    var note by mutableStateOf<Note?>(null)
        private set

    private fun act(name: String, line: String, args: JsonObjectBuilder.() -> Unit) {
        viewModelScope.launch {
            note = try {
                core.call<JsonElement>(name) { put("anilist_id", anilist); args() }
                Note(line)
            } catch (e: CoreException) {
                Note(e.message)
            }
            delay(8_000)
            note = null
        }
    }

    fun status(status: Status) = act("SetShowListStatus", tr("phone-show-moving-to", "label" to tr(status.word))) {
        put("status", status.name)
    }

    fun score(score: Double?) = act("SetShowScore", tr(if (score == null) "show-score-cleared" else "show-score-saved")) {
        put("score", score ?: 0.0)
    }
}
