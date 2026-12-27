package com.marcusrosado.anibeam.onboarding

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.TextButton
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.downloads.RepoPreview
import com.marcusrosado.anibeam.downloads.RepoShown
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.theme.marks
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.put

/** Where adding a source stands, from typing its address to the line saying what it added. */
@Immutable
sealed interface Adding {
    /** Nothing asked, the last try's [error], or the line of what the last one [added]. */
    data class Typing(val error: String? = null, val added: String? = null) : Adding

    /** The address is being read. */
    data object Asking : Adding

    /** A source list read and checked, waiting for Trust. */
    data class Shown(val preview: RepoPreview) : Adding
}

/** The sources as the core keeps them (`EndpointCatalog`), as much as the step reads. */
@Serializable
private class Catalog(val installed: List<Installed> = emptyList(), val offered: List<Offered> = emptyList()) {
    @Serializable
    class Installed(
        @SerialName("install_id") val id: String, // i18n: none
        @SerialName("repo_url") val repo: String = "", // i18n: none
    )

    @Serializable
    class Offered(
        @SerialName("repo_url") val repo: String, // i18n: none
        val name: String,
        val auth: JsonArray = JsonArray(emptyList()),
        val nsfw: Boolean = false,
        val installed: String? = null,
    )
}

@Serializable
private class Listed(val catalog: Catalog)

/** What a search asks (`PhoneSearchSources`): the sources on, and those saved before source lists. */
@Serializable
private class Searched(val sources: List<On> = emptyList()) {
    @Serializable
    class On(val enabled: Boolean = false)
}

@Serializable
private class Previewed(val preview: RepoPreview)

/**
 * The sources step's asks: an RSS search feed by its address alone (`AddCustomEndpoint`), or
 * a source list read, shown with its key, and on Trust pinned and turned on, as the Downloads
 * page's link does (`AddEndpointRepo`, `TrustEndpointRepo`, `AttachEndpointRepo`).
 */
class SourcesModel(private val core: Core) : ViewModel() {
    private val now = MutableStateFlow<Adding>(Adding.Typing())
    val adding: StateFlow<Adding> = now.asStateFlow()

    private val count = MutableStateFlow(0)

    /** How many sources a search asks now. */
    val ready: StateFlow<Int> = count.asStateFlow()

    /** The first count, dropped once an add answers with a newer one. */
    private val first = viewModelScope.launch { recount() }

    /** The add being asked, stopped when the other kind is picked or another starts. */
    private var job: Job? = null

    /** Adds the feed at [typed], named after its host as the desktop names it. */
    fun feed(typed: String) {
        val url = typed.trim()
        if (url.isEmpty() || now.value == Adding.Asking) return
        val name = HOST.find(url)?.groupValues?.get(1)?.removePrefix("www.") ?: "RSS" // i18n: none
        act {
            core.call<Unit>("AddCustomEndpoint") { // i18n: none
                put("name", name) // i18n: none
                put("url", url) // i18n: none
                put("credentials", JsonArray(emptyList())) // i18n: none
            }
            counted()
            now.value = Adding.Typing(added = tr("onboarding-search-rss-added", "name" to name))
        }
    }

    /** Reads the source list at [typed] and shows it; nothing is saved before Trust. */
    fun list(typed: String) {
        val url = typed.trim()
        if (url.isEmpty() || now.value == Adding.Asking) return
        act { now.value = Adding.Shown(core.call<Previewed>("AddEndpointRepo") { put("url", url) }.preview) } // i18n: none
    }

    /** Pins the shown list's key, then turns on what it offers, and says what that was. */
    fun trust() {
        val p = (now.value as? Adding.Shown)?.preview ?: return
        act {
            // Pinned first, so a list that swapped its key since the preview is refused here.
            // What was on before is left out of the line.
            val before = core.call<Listed>("TrustEndpointRepo") { // i18n: none
                put("url", p.url) // i18n: none
                put("key", p.key) // i18n: none
            }.catalog.installed.mapTo(HashSet()) { it.id }
            val c = core.call<Listed>("AttachEndpointRepo") { put("url", p.url) }.catalog // i18n: none
            counted()
            val mine = { repo: String -> repo.equals(p.url, ignoreCase = true) }
            val on = c.installed.count { mine(it.repo) && it.id !in before }
            val waiting = c.offered.filter { mine(it.repo) && it.installed == null && it.auth.isNotEmpty() && (p.nsfw || !it.nsfw) }
            val line = if (on > 0) tr("source-attach-added", "name" to p.name, "count" to on) else tr("source-attach-added-none", "name" to p.name)
            val asks = if (waiting.isEmpty()) "" else " " + tr("source-attach-waiting", "names" to waiting.joinToString(", ") { it.name }, "count" to waiting.size)
            now.value = Adding.Typing(added = line + asks)
        }
    }

    /** Back to the address, as from a list not trusted or the other kind picked. */
    fun again() {
        job?.cancel()
        now.value = Adding.Typing()
    }

    /** Counted again after an add, the first count no longer wanted. */
    private suspend fun counted() {
        first.cancel()
        recount()
    }

    private suspend fun recount() {
        try {
            count.value = core.call<Searched>("PhoneSearchSources").sources.count { it.enabled } // i18n: none
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // Not counted: the step still goes on by Skip
        }
    }

    private fun act(work: suspend () -> Unit) {
        job?.cancel()
        now.value = Adding.Asking
        job = viewModelScope.launch {
            try {
                work()
            } catch (e: CancellationException) {
                throw e
            } catch (e: CoreException) {
                now.value = Adding.Typing(error = e.message)
            } catch (e: Exception) {
                // A reply of another shape: said, not a crash in the middle of onboarding
                now.value = Adding.Typing(error = tr("common-retry"))
            }
        }
    }

    private companion object {
        val HOST = Regex("^https?://(?:[^/@?#]*@)?([^/:?#]+)", RegexOption.IGNORE_CASE) // i18n: none
    }
}

/** The sources step's headline, how many a search asks now, and the terms the sources are under. */
@Composable
internal fun SourcesShown(model: SourcesModel) {
    val ready by model.ready.collectAsStateWithLifecycle()
    val uri = LocalUriHandler.current
    Title(tr("onboarding-search-title"))
    if (ready > 0) Text(tr("onboarding-search-ready", "count" to ready), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.primary)
    // Anibeam ships no source, which the terms say
    TextButton({ runCatching { uri.openUri(TERMS) } }, Modifier.heightIn(min = 48.dp)) {
        Text(tr("onboarding-search-terms-note"), style = MaterialTheme.typography.bodyMedium.copy(textDecoration = TextDecoration.Underline))
    }
}

/**
 * A search source: an RSS feed's address, or a source list checked by its key before it is
 * trusted.
 */
@Composable
internal fun SourcesAsked(model: SourcesModel) {
    val adding by model.adding.collectAsStateWithLifecycle()
    // 0 an RSS feed, 1 a source list, as the desktop's switch
    var kind by rememberSaveable { mutableIntStateOf(0) }
    var typed by rememberSaveable { mutableStateOf("") }
    val uri = LocalUriHandler.current
    val c = MaterialTheme.colorScheme
    LaunchedEffect(adding) { if ((adding as? Adding.Typing)?.added != null) typed = "" }
    when (val step = adding) {
        is Adding.Shown -> RepoShown(step.preview, onTrust = model::trust, onCancel = model::again)
        is Adding.Typing, Adding.Asking -> {
            val words = listOf("onboarding-search-tab-rss", "onboarding-search-tab-list")
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)) {
                words.forEachIndexed { i, word ->
                    ToggleButton(
                        kind == i,
                        {
                            if (kind != i) {
                                kind = i
                                typed = ""
                                model.again()
                            }
                        },
                        Modifier.weight(1f).semantics { role = Role.RadioButton },
                        shapes = if (i == 0) ButtonGroupDefaults.connectedLeadingButtonShapes() else ButtonGroupDefaults.connectedTrailingButtonShapes(),
                    ) { Text(tr(word), maxLines = 1) }
                }
            }
            val asking = step == Adding.Asking
            val add = { if (kind == 0) model.feed(typed) else model.list(typed) }
            AddressField(
                typed,
                { typed = it },
                if (kind == 0) "https://example.com/rss?q={query}" else tr("source-attach-placeholder"), // i18n: none
                !asking,
                add,
            )
            (step as? Adding.Typing)?.error?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = c.error) }
            (step as? Adding.Typing)?.added?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.marks.green) }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                QuietButton(
                    tr(if (asking) "endpoint-repos-panel-checking" else "endpoint-repos-panel-add"),
                    { if (!asking && typed.isNotBlank()) add() },
                    icon = R.drawable.ic_plus,
                )
                if (kind == 1) TextButton({ runCatching { uri.openUri(WIKI) } }, Modifier.heightIn(min = 48.dp)) { Text(tr("source-attach-what")) }
            }
        }
    }
}

private const val TERMS = "https://anibeam.app/terms/" // i18n: none
private const val WIKI = "https://anibeam.app/wiki/sources/" // i18n: none
