package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.downloads.bytes
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.put

/** What Delete episodes takes off this phone (`views::remove::Plan`). */
@Immutable
@Serializable
data class DeletePlan(
    val title: String = "",
    val film: Boolean = false,
    val files: List<Long> = emptyList(),
    val episodes: Int = 0,
    val bytes: Long = 0,
    val folder: String = "",
)

@Serializable
private data class PlanAsk(val series: Long)

/**
 * A poster held down: what can be done to the show without opening it. Get episodes looks
 * for it in Downloads; Delete episodes asks first, naming how many go, how much and from
 * where. [more] adds the page's own rows under them. [onSaid] hears what was done.
 *
 * The delete runs on [scope], the page's: the menu leaves the screen as it starts.
 */
@Composable
fun ShowMenu(
    series: Long,
    title: String,
    onClose: () -> Unit,
    scope: CoroutineScope,
    onSaid: (String) -> Unit = {},
    more: @Composable ColumnScope.(close: () -> Unit) -> Unit = {},
) {
    val core = LocalCore.current
    val nav = LocalNav.current
    var plan by remember(series) { mutableStateOf<DeletePlan?>(null) }
    var asking by remember(series) { mutableStateOf(false) }
    LaunchedEffect(series) {
        plan = runCatching { core.view<PlanAsk, DeletePlan>("remove", PlanAsk(series)) }.getOrNull() // i18n: none
    }
    val p = plan
    if (asking && p != null) {
        val what = tr("frame-delete-files", "count" to p.episodes, "kind" to p.kind, "watched" to "no") // i18n: none
        // Back or a tap beside it goes back a step, to the menu, with nothing deleted
        Sheet({ asking = false }, tr("frame-delete-heading", "what" to what, "title" to p.title.ifEmpty { title })) {
            Text(tr("series-delete-note"), Modifier.padding(horizontal = 24.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(
                tr("lib-delete-from", "size" to bytes(p.bytes), "folder" to p.folder),
                Modifier.padding(24.dp, 8.dp, 24.dp, 8.dp), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            SheetRow(tr("series-delete-button", "count" to p.episodes), {
                onClose()
                scope.launch {
                    val said = try {
                        core.call<Unit>("DeleteEpisodes") { // i18n: none
                            put("series", series) // i18n: none
                            put("files", JsonArray(p.files.map(::JsonPrimitive))) // i18n: none
                        }
                        tr("lib-deleted", "what" to what, "title" to p.title.ifEmpty { title })
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        e.message?.takeIf { it.isNotBlank() } ?: tr("downloads-error-unknown")
                    }
                    onSaid(said)
                }
            }, icon = R.drawable.ic_trash_2, danger = true)
            SheetRow(tr("common-cancel"), { asking = false })
        }
        return
    }
    Sheet(onClose, title) {
        SheetRow(tr("app-menu-get"), { onClose(); nav.open(Route.Downloads(title)) }, icon = R.drawable.ic_download)
        if (p != null && p.files.isNotEmpty()) {
            SheetRow(tr("app-menu-delete"), { asking = true }, icon = R.drawable.ic_trash_2, danger = true)
        }
        more(onClose)
    }
}

private val DeletePlan.kind get() = if (film) "film" else "episode" // i18n: none
