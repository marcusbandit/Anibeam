package com.marcusrosado.anibeam.core

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlin.concurrent.thread
import kotlinx.serialization.Serializable

/**
 * The words, from the one catalog every Anibeam shares (`i18n/`): `tr("home-continue")`,
 * `tr("library-count-watched", "count" to 3)`. A number picks the plural. Read in a
 * composable, a line follows a change of language by itself.
 */
object Words {
    /** Where a line comes from: the native catalog, or a test's own. Naming [Native] loads the library, so only a read does. */
    @Volatile var source: (id: String, args: Array<String>, numbers: Int) -> String =
        { id, args, numbers -> Native.word(id, args, numbers) }

    // A new map a language: a line read as it changes lands in the old one, which nothing reads
    @Volatile private var plain = ConcurrentHashMap<String, String>()
    private var spoken by mutableIntStateOf(0)

    /**
     * Speaks the language picked in the app, kept in `language.json` since the Slint app, or
     * the [phone]'s own, an Android tag. With [ownPick] off, from Android 13, the app's language
     * is Android's and already in [phone]. The library loads on a thread of its own, and a line
     * read before it is there waits for it.
     */
    fun speak(files: File, phone: String, ownPick: Boolean = true) {
        thread(name = "words") {
            val picked = if (!ownPick) Result.success("") else runCatching { json.decodeFromString<Pick>(File(files, "language.json").readText()).pick }
            Native.speak(picked.getOrDefault("").ifEmpty { phone })
            changed()
        }
    }

    /** A catalog code, or empty to follow the phone. */
    @Serializable
    private class Pick(val pick: String = "")

    /** Drops what was read, after the language changed. */
    fun changed() {
        plain = ConcurrentHashMap()
        spoken++
    }

    fun word(id: String): String {
        spoken
        val held = plain
        return held[id] ?: source(id, NONE, 0).also { held[id] = it }
    }

    fun word(id: String, args: Array<out Pair<String, Any>>): String {
        spoken
        var numbers = 0
        val flat = Array(args.size * 2) { i ->
            val (name, value) = args[i / 2]
            if (i % 2 == 0) name else value.toString().also { if (value is Number) numbers = numbers or (1 shl i / 2) }
        }
        return source(id, flat, numbers)
    }

    private val NONE = emptyArray<String>()
}

fun tr(id: String): String = Words.word(id)

fun tr(id: String, vararg args: Pair<String, Any>): String = Words.word(id, args)
