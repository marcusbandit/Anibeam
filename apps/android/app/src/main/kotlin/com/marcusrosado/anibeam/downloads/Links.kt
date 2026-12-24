package com.marcusrosado.anibeam.downloads

import android.content.Intent
import com.marcusrosado.anibeam.ui.shell.Route
import java.net.URI
import java.net.URLDecoder
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow

/**
 * Links the app is opened by: `anibeam://add-repo?url=...` from a web page, which shows the
 * source list and asks before anything is added, and the notification's way to Downloads.
 */
object Links {
    const val DOWNLOADS = "anibeam://downloads" // i18n: none

    private val pages = Channel<Route>(Channel.BUFFERED)

    /** Pages to open, each once, the first even if it came before the window. */
    val opened: Flow<Route> = pages.receiveAsFlow()

    fun take(intent: Intent?) {
        val link = intent?.dataString ?: return
        route(link)?.let { pages.trySend(it) }
        // Taken: a window made again does not open it twice
        intent.data = null
    }

    fun route(link: String): Route? = when {
        link.startsWith(DOWNLOADS) -> Route.Downloads()
        link.startsWith("anibeam://add-repo") -> repo(link).let { (url, not) -> Route.AddRepo(url, not) } // i18n: none
        else -> com.marcusrosado.anibeam.player.RoomLink.route(link)
    }

    /** What a link says to add, or the id of the words for why it cannot. */
    fun repo(link: String): Pair<String, String> {
        val query = link.substringAfter('?', "")
        // The first url=, as the Slint app read it: a literal plus stays a plus
        val raw = query.split('&').firstOrNull { it.startsWith("url=") }?.removePrefix("url=") // i18n: none
            ?: return "" to "repos-link-no-url" // i18n: none
        val url = runCatching { URLDecoder.decode(raw.replace("+", "%2B"), "UTF-8").trim() }.getOrNull()
            ?: return "" to "repos-link-unreadable" // i18n: none
        if (url.isEmpty()) return "" to "repos-link-no-url" // i18n: none
        val parsed = runCatching { URI(url) }.getOrNull() ?: return "" to "repos-link-unreadable" // i18n: none
        if (!parsed.scheme.equals("https", true)) return "" to "repos-link-not-https" // i18n: none
        if (parsed.host.isNullOrEmpty() || parsed.userInfo != null) return "" to "repos-link-unreadable" // i18n: none
        return url to ""
    }
}
