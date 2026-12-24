package com.marcusrosado.anibeam.player

import com.marcusrosado.anibeam.ui.shell.Route
import java.net.URI

/**
 * Room links and codes. A room opens from `anibeam://room/<code>`, as the desktop reads it
 * (`apps/desktop/src/args.rs`), and from the relay's own `https://<relay>/<code>`, the link a
 * room hands out. The code goes to the core as it came: the core cleans it and says when it
 * is no code.
 */
object RoomLink {
    private const val SCHEME = "anibeam://room/" // i18n: none

    /** The relay whose links open the app, as the manifest names it. */
    private const val RELAY = "rooms.anibeam.app" // i18n: none

    /** The room alphabet, as `crates/room/src/code.rs`: no I, O, 0 or 1. */
    private const val ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789" // i18n: none
    private const val LEN = 6
    private const val MAX = 16

    /** The page a room link opens, or null for a link that is not one. */
    fun route(link: String): Route? = code(link)?.let { Route.Room(it) }

    /**
     * The code a link names: `anibeam://room/K7QM2X`, with a query, a fragment or a trailing
     * slash, or the relay's `https://rooms.anibeam.app/K7QM2X`. Up to 16 letters, digits and
     * dashes, as the desktop takes them. Another site's link is none, whatever its path.
     */
    fun code(link: String): String? {
        val text = link.trim()
        val rest = when {
            text.startsWith(SCHEME, ignoreCase = true) -> text.substring(SCHEME.length)
            text.startsWith("https://", ignoreCase = true) -> relayPath(text) ?: return null // i18n: none
            else -> return null
        }
        val code = rest.split('?', '#').first().trimEnd('/')
        val ok = code.isNotEmpty() && code.length <= MAX && code.all { it.isAsciiLetterOrDigit() || it == '-' }
        return if (ok) code else null
    }

    /** A relay link's one path segment, the code, with whatever follows it. */
    private fun relayPath(text: String): String? {
        val uri = runCatching { URI(text) }.getOrNull() ?: return null
        if (!uri.host.equals(RELAY, ignoreCase = true) || uri.userInfo != null || uri.port != -1) return null
        val path = uri.rawPath.orEmpty().trim('/')
        if (path.isEmpty() || '/' in path) return null
        return path
    }

    /**
     * The code in what was copied, as the desktop's code field reads a paste; "" when there is
     * none, so an unrelated word never goes out as one. A room link anywhere in the text, or the
     * whole text as a code with spaces and dashes left out, or a word in a sentence that is one.
     */
    fun codeIn(raw: String): String {
        val text = raw.trim()
        val parts = text.split(Regex("\\s+")) // i18n: none
        fun code(s: String) = if (s.length == LEN && clean(s) == s) s else ""
        for (part in parts) {
            if ('/' !in part) continue
            val path = part.split('?', '#').first().replace(Regex("[^A-Za-z0-9]+$"), "").split('/') // i18n: none
            val found = code(path.last().uppercase())
            if (found.isNotEmpty()) return found
        }
        val whole = code(text.replace(Regex("[ -]"), "").uppercase()) // i18n: none
        if (whole.isNotEmpty()) return whole
        for (part in parts) {
            val word = code(part.replace(Regex("^[^A-Za-z0-9]+|[^A-Za-z0-9]+$"), "")) // i18n: none
            if (word.isNotEmpty()) return word
        }
        return ""
    }

    /** What is typed, as a code: the last part of a path, upper case, room letters only. */
    fun clean(raw: String): String {
        val parts = raw.split('?', '#').first().split('/').filter { it.isNotBlank() }
        val s = parts.lastOrNull()?.uppercase().orEmpty()
        return s.filter { it in ALPHABET }.take(LEN)
    }

    private fun Char.isAsciiLetterOrDigit() = this in 'a'..'z' || this in 'A'..'Z' || this in '0'..'9'
}
