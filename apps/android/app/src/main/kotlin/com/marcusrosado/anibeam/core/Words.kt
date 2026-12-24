package com.marcusrosado.anibeam.core

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import java.util.concurrent.ConcurrentHashMap
import kotlin.concurrent.thread

/**
 * The words, from the one catalog every Anibeam shares (`i18n/`): `tr("home-continue")`,
 * `tr("library-count-watched", "count" to 3)`. A number picks the plural. Read in a
 * composable, a line follows a change of language by itself.
 */
object Words {
    /** Where a line comes from: the native catalog, or a test's own. Naming [Native] loads the library, so only a read does. */
    @Volatile var source: (id: String, args: Array<String>, numbers: Int) -> String =
        { id, args, numbers -> Native.word(id, args, numbers) }

    private val plain = ConcurrentHashMap<String, String>()
    private var spoken by mutableIntStateOf(0)

    /**
     * Speaks a language: a catalog code or an Android tag. The library loads on a thread of
     * its own, and a line read before it is there waits for it.
     */
    fun speak(locale: String) {
        thread(name = "words") {
            Native.speak(locale)
            changed()
        }
    }

    /** Drops what was read, after the language changed. */
    fun changed() {
        plain.clear()
        spoken++
    }

    fun word(id: String): String {
        spoken
        return plain.getOrPut(id) { source(id, NONE, 0) }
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
