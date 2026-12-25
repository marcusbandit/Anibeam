package com.marcusrosado.anibeam.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.BuildConfig
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.theme.marks
import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/** The connection check as `rust/src/views/netcheck.rs` shapes it. */
@Immutable
@Serializable
data class NetReport(val summary: String = "", val failed: Int = 0, val rows: List<NetRow> = emptyList(), val text: String = "")

@Immutable
@Serializable
data class NetRow(val name: String, val detail: String = "", val ok: Boolean = false)

@Serializable
private class NetAsk(val version: String)

/** Where the check is: running, its last report, and what the last tap said. */
@Immutable
data class NetState(val checking: Boolean = false, val report: NetReport? = null, val said: String? = null)

class NetCheckModel(private val core: Core, private val version: String) : ViewModel() {
    private val now = MutableStateFlow(NetState())
    val state: StateFlow<NetState> = now.asStateFlow()

    /**
     * Runs the check off the main thread. A tap while one runs, here or from a page that was
     * left, does nothing: the native ask holds a lane until it answers, cancelled or not.
     */
    fun run() {
        if (now.value.checking || !running.compareAndSet(false, true)) return
        now.update { it.copy(checking = true, said = null) }
        viewModelScope.launch {
            val next = try {
                withContext(NonCancellable) {
                    try {
                        NetState(report = core.view<NetAsk, NetReport>("settings-netcheck", NetAsk(version)))
                    } finally {
                        running.set(false)
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // A check that could not run says why, and keeps the last report
                now.value.copy(checking = false, said = e.message ?: e.toString())
            }
            now.value = next
        }
    }

    /** Puts the whole report on the clipboard. */
    fun copy(context: Context) {
        val text = now.value.report?.text ?: return
        val clip = context.getSystemService(ClipboardManager::class.java) ?: return
        clip.setPrimaryClip(ClipData.newPlainText("Anibeam connection check", text)) // i18n: none
        // Android 13 and later say so themselves
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) now.update { it.copy(said = tr("more-check-copied")) }
    }

    private companion object {
        /** One check at a time in the process, whichever page started it. */
        val running = AtomicBoolean(false)
    }
}

/** Settings' connection check: one line per step, pass or fail, and the report to copy. */
@Composable
internal fun NetCheckGroup() {
    val core = LocalCore.current
    val model = viewModel { NetCheckModel(core, BuildConfig.VERSION_NAME) }
    val now by model.state.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val report = now.report
    Group(tr("more-connection")) {
        LinkRow(
            if (now.checking) tr("common-checking") else tr("more-set-check"),
            model::run,
            value = report?.summary?.takeUnless { now.checking },
            icon = R.drawable.ic_wifi,
            chevron = !now.checking,
        )
        // The last run's lines would read as this one's
        if (!now.checking) report?.rows?.forEach { CheckLine(it) }
        if (report != null && report.rows.isNotEmpty() && !now.checking) {
            LinkRow(tr("more-check-copy"), { model.copy(context) }, chevron = false)
        }
    }
    Notice(now.said)
}

@Composable
private fun CheckLine(row: NetRow) {
    val c = MaterialTheme.colorScheme
    val state = if (row.ok) tr("more-check-pass") else tr("more-check-fail")
    Row(
        Modifier.fillMaxWidth().background(c.surfaceContainer).heightIn(min = 56.dp)
            .semantics(mergeDescendants = true) { stateDescription = state }
            .padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(14.dp),
        Alignment.Top,
    ) {
        // A tick or a cross as well as the colour, for eyes that do not tell them apart
        Glyph(if (row.ok) R.drawable.ic_check else R.drawable.ic_x, tint = if (row.ok) MaterialTheme.marks.green else c.error)
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(row.name, style = MaterialTheme.typography.bodyMedium, color = c.onSurface)
            if (row.detail.isNotEmpty()) Text(row.detail, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant)
        }
    }
}
