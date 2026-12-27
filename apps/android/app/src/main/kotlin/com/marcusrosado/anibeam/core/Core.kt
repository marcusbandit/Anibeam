package com.marcusrosado.anibeam.core

import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.filterIsInstance
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.withContext
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.decodeFromStream

/** Everything the app asks and hears. The app has [NativeCore]; a screenshot test has its own. */
interface Core {
    /** What the core says, from now on. */
    val says: SharedFlow<Said>

    /** The answer's JSON, or a throw of [CoreException]. Safe from any thread. */
    suspend fun ask(name: String, body: ByteArray): Answer
}

/** JSON bytes with a head to skip, so an answer is decoded where it landed. */
class Answer(val bytes: ByteArray, val from: Int = 0)

/**
 * What the core refused: what happened in a person's words, what to do about it ([next]),
 * the one [fix] a button offers (`retry`, `settings:<section>` or empty), the core's own
 * text for Details, and its error for a page that branches on it.
 */
class CoreException(
    override val message: String,
    val error: JsonElement? = null,
    val next: String = "",
    val fix: String = "",
    val detail: String = "",
) : Exception(message)

@Serializable
private class Refused(val message: String, val error: JsonElement? = null, val next: String = "", val fix: String = "", val detail: String = "")

/** One line from the core (`rust/src/events.rs`). */
sealed interface Said {
    /** These series changed or went. */
    class Series(val ids: Set<Long>) : Said

    /** The core's own event: [kind] is its `EventBody` name and [body] what that holds. */
    class Event(val kind: String, val body: JsonObject, val plain: String?, val job: Job?) : Said

    @Serializable
    class Job(val id: Long, val kind: JsonElement? = null)
}

@Serializable
private class Line(val t: String, val ids: Set<Long> = emptySet(), val event: RawEvent? = null)

@Serializable
private class RawEvent(val body: JsonElement, val plain: String? = null, val job: Said.Job? = null)

@PublishedApi
internal val json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    encodeDefaults = false
}

@OptIn(ExperimentalSerializationApi::class)
@PublishedApi
internal inline fun <reified T> Answer.read(): T =
    json.decodeFromStream(bytes.inputStream(from, bytes.size - from))

/** A read shaped for one screen (`rust/src/views`). */
suspend inline fun <reified A, reified R> Core.view(name: String, ask: A): R =
    onCpu { viewNow(name, ask) }

@PublishedApi
internal suspend inline fun <reified A, reified R> Core.viewNow(name: String, ask: A): R =
    ask(name, json.encodeToString(ask).encodeToByteArray()).read()

/**
 * Where answers are decoded, and where Home keeps its last one. The page tests do both in
 * place, since an idle Compose rule waits for no other thread.
 */
internal var decoder: CoroutineDispatcher = Dispatchers.Default
internal var disk: CoroutineDispatcher = Dispatchers.IO

@PublishedApi
internal suspend fun <T> onCpu(work: suspend () -> T): T = withContext(decoder) { work() }

/**
 * One of the core's own calls (`crates/contract/src/calls.rs`) and what its reply holds:
 * `core.call<Trackers>("GetTrackers")`, `core.call<Unit>("MarkEpisode") { put("series", id) }`.
 * Reply and argument names are the contract's own, in snake case.
 */
suspend inline fun <reified R> Core.call(name: String, noinline args: (JsonObjectBuilder.() -> Unit)? = null): R =
    onCpu {
        val body = callBody(name, args)
        val reply = ask("call", body).read<JsonElement>()
        if (R::class == Unit::class) Unit as R
        else json.decodeFromJsonElement(insideOf(reply))
    }

@PublishedApi
internal fun callBody(name: String, args: (JsonObjectBuilder.() -> Unit)?): ByteArray {
    val call = if (args == null) JsonPrimitive(name) else buildJsonObject { put(name, buildJsonObject(args)) }
    return call.toString().encodeToByteArray()
}

/** `{"Trackers": {...}}` is `{...}`, and a bare `"Ok"` holds nothing. */
@PublishedApi
internal fun insideOf(reply: JsonElement): JsonElement =
    (reply as? JsonObject)?.values?.singleOrNull() ?: JsonObject(emptyMap())

/**
 * [read] now and again each time a series changes, the newest read only. A page that shows
 * a few series names them in [of], and the rest of the library does not wake it.
 */
fun <T> Core.live(of: Set<Long>? = null, read: suspend () -> T): Flow<T> =
    says.filterIsInstance<Said.Series>()
        .transform { if (of == null || it.ids.any(of::contains)) emit(Unit) }
        .onStart { emit(Unit) }
        .conflate()
        .transform { emit(read()) }

/** The process's core. Opening starts with the process, so a first page's ask waits less. */
@OptIn(ExperimentalCoroutinesApi::class)
class NativeCore(private val dir: String) : Core {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    // The core blocks the thread that asks. A few at a time, so a slow provider holds up no read.
    private val lanes = Dispatchers.IO.limitedParallelism(6, "core")

    private val heard = MutableSharedFlow<Said>(
        extraBufferCapacity = 256,
        onBufferOverflow = BufferOverflow.DROP_OLDEST,
    )
    override val says: SharedFlow<Said> = heard.asSharedFlow()

    private val opened: Deferred<Unit> = scope.async {
        Native.open(dir)?.let { throw CoreException(it) }
        Native.listen(object : Native.Sink {
            override fun say(line: ByteArray) {
                heardLine(line)?.let(heard::tryEmit)
            }
        })
    }

    override suspend fun ask(name: String, body: ByteArray): Answer {
        opened.await()
        val bytes = withContext(lanes) { Native.ask(name, body) }
        if (bytes.isNotEmpty() && bytes[0] == 1.toByte()) return Answer(bytes, 1)
        val refused = Answer(bytes, 1).read<Refused>()
        throw CoreException(refused.message, refused.error, refused.next, refused.fix, refused.detail)
    }
}

internal fun heardLine(bytes: ByteArray): Said? {
    val line = runCatching { Answer(bytes).read<Line>() }.getOrNull() ?: return null
    val event = line.event ?: return Said.Series(line.ids)
    // Serde writes a body with fields as {"Name": {...}} and one without as "Name"
    return when (val body = event.body) {
        is JsonObject -> body.entries.first().let { (kind, held) ->
            Said.Event(kind, held as? JsonObject ?: JsonObject(emptyMap()), event.plain, event.job)
        }
        is JsonPrimitive -> Said.Event(body.content, JsonObject(emptyMap()), event.plain, event.job)
        else -> null
    }
}

val LocalCore = staticCompositionLocalOf<Core> { error("no core") } // i18n: none

/** serde's `SystemTime`, as the contract's own records carry their times. */
@Serializable
class Moment(@SerialName("secs_since_epoch") val secs: Long)
