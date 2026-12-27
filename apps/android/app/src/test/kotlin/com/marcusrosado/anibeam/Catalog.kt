package com.marcusrosado.anibeam

import java.io.File

/**
 * The words for a test in the JVM, which has no Rust half: the same Fluent files, read as far
 * as their lines go (values, arguments and plurals in English).
 */
class Catalog(dir: File) {
    private val lines = buildMap {
        dir.listFiles { f -> f.extension == "ftl" }!!.forEach { file ->
            var id: String? = null
            file.forEachLine { line ->
                val start = START.matchEntire(line)
                when {
                    start != null -> {
                        id = start.groupValues[1]
                        put(id!!, start.groupValues[2])
                    }
                    line.startsWith(" ") || line.startsWith("}") -> id?.let { put(it, getValue(it) + "\n" + line) }
                    else -> id = null
                }
            }
        }
    }

    fun word(id: String, args: Array<String>, @Suppress("UNUSED_PARAMETER") numbers: Int): String {
        val held = args.toList().chunked(2).associate { it[0] to it[1] }
        var text = lines[id] ?: error("no line $id")
        text = PLURAL.replace(text) { m ->
            val n = held.getValue(m.groupValues[1])
            val cases = CASE.findAll(m.groupValues[2]).associate { it.groupValues[1] to it.groupValues[2].trim() }
            cases[n] ?: cases["one"]?.takeIf { n == "1" } ?: cases.getValue("other")
        }
        return HELD.replace(text) { held.getValue(it.groupValues[1]) }.trim()
    }

    private companion object {
        val START = Regex("""^([a-z][a-z0-9-]*) =\s*(.*)$""")
        val PLURAL = Regex("""\{\s*\${'$'}([a-z_]+) ->((?:[^{}]|\{[^{}]*\})*)\}""")
        val CASE = Regex("""\*?\[(\w+)]((?:[^\[\]\n])*)""")
        val HELD = Regex("""\{\s*\${'$'}([a-z_]+)\s*\}""")
    }
}
