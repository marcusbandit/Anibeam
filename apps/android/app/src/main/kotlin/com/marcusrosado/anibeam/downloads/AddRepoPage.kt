package com.marcusrosado.anibeam.downloads

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.call
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.PageFrame
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.theme.marks
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

/** A source list as its index says, checked against its signature (`EndpointRepoPreview`). */
@Immutable
@Serializable
data class RepoPreview(
    val url: String,
    val name: String,
    val nsfw: Boolean = false,
    val key: String,
    val fingerprint: String,
    val endpoints: List<Offered> = emptyList(),
    val trusted: Boolean = false,
) {
    @Immutable
    @Serializable
    data class Offered(val name: String, val host: String = "")
}

@Serializable
private class Previewed(val preview: RepoPreview)

private sealed interface Step {
    data object Reading : Step
    data class Shown(val preview: RepoPreview) : Step
    data class Refused(val message: String) : Step
    data class Added(val name: String) : Step
}

/**
 * A source list an `anibeam://add-repo` link named: what it is and whose key signs it, and
 * nothing added until the person says Trust.
 */
@Composable
fun AddRepoPage(url: String, refused: String) {
    val core = LocalCore.current
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    var step by rememberSaveable(url, stateSaver = StepSaver) {
        mutableStateOf(if (refused.isNotEmpty()) Step.Refused(tr(refused)) else Step.Reading)
    }
    LaunchedEffect(url) {
        if (step == Step.Reading) step = preview(core, url)
    }
    PageFrame(tr("repos-trust-title")) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(LocalPageInsets.current)
                .padding(horizontal = 24.dp, vertical = 16.dp).widthIn(max = 640.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            when (val now = step) {
                Step.Reading -> Text(tr("common-reading"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                is Step.Refused -> Empty(now.message) { QuietButton(tr("common-close"), nav::back) }
                is Step.Added -> Empty(tr("repos-link-added", "name" to now.name)) { MainButton(tr("common-done"), nav::back) }
                is Step.Shown -> RepoShown(now.preview, onTrust = {
                    scope.launch {
                        step = try {
                            core.call<Unit>("TrustEndpointRepo") {
                                put("url", now.preview.url) // i18n: none
                                put("key", now.preview.key) // i18n: none
                            }
                            // Pinned first, so a list that swapped its key since the preview is
                            // refused here; then its sources go on, as the desktop's Add does
                            core.call<Unit>("AttachEndpointRepo") { put("url", now.preview.url) } // i18n: none
                            Step.Added(now.preview.name)
                        } catch (e: CoreException) {
                            Step.Refused(e.message)
                        }
                    }
                }, onCancel = nav::back)
            }
        }
    }
}

private suspend fun preview(core: Core, url: String): Step = try {
    val p = core.call<Previewed>("AddEndpointRepo") { put("url", url) } // i18n: none
    Step.Shown(p.preview)
} catch (e: CoreException) {
    Step.Refused(e.message)
}

/** What a source list is and whose key signs it, with Trust and Cancel. Onboarding shows it too. */
@Composable
internal fun RepoShown(preview: RepoPreview, onTrust: () -> Unit, onCancel: () -> Unit) {
    val c = MaterialTheme.colorScheme
    Text(preview.name, style = MaterialTheme.typography.headlineSmall, color = c.onSurface)
    Text(preview.url, style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
    Text(
        tr(if (preview.trusted) "repos-preview-trusted" else "repos-preview-line", "count" to preview.endpoints.size),
        style = MaterialTheme.typography.bodyMedium, color = c.onSurface,
    )
    if (preview.endpoints.isNotEmpty()) {
        Text(preview.endpoints.joinToString("  ") { it.name }, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
    }
    Surface(Modifier.fillMaxWidth(), MaterialTheme.shapes.large, c.surfaceContainer) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(4.dp)) {
            Text(tr("repos-fingerprint"), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
            Text(preview.fingerprint, style = MaterialTheme.typography.titleMedium, color = c.onSurface)
        }
    }
    Text(tr("repos-trust-warning"), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.marks.orange)
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), Arrangement.spacedBy(8.dp, Alignment.End)) {
        QuietButton(tr("common-cancel"), onCancel)
        MainButton(tr("repos-trust"), onTrust)
    }
}

/** The page's step, kept across a window made again; a preview is read once more. */
private val StepSaver = androidx.compose.runtime.saveable.Saver<Step, String>(
    save = { s ->
        when (s) {
            is Step.Added -> "a:${s.name}"
            is Step.Refused -> "r:${s.message}"
            else -> ""
        }
    },
    restore = { s ->
        when {
            s.startsWith("a:") -> Step.Added(s.drop(2))
            s.startsWith("r:") -> Step.Refused(s.drop(2))
            else -> Step.Reading
        }
    },
)
