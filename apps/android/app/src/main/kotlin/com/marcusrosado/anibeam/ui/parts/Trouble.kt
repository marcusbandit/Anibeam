package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route

/**
 * A read the core refused, as the desktop shows it: what happened, what to do about it, the
 * one fix a button offers, and the core's own words a tap away under Details. [retry] runs
 * the read again; a Settings fix opens the section that holds it.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Trouble(failed: Load.Failed, retry: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    val nav = LocalNav.current
    // A new refusal opens with its Details shut
    var open by rememberSaveable(failed.message, failed.detail) { mutableStateOf(false) }
    // The core's text is worth a tap only when it says more than the plain words
    val detail = failed.detail.takeIf { it.isNotBlank() && it != failed.message }
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 48.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterHorizontally,
    ) {
        Text(failed.message, style = MaterialTheme.typography.headlineSmall, color = c.onSurface, textAlign = TextAlign.Center)
        if (failed.next.isNotBlank()) Text(failed.next, style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant, textAlign = TextAlign.Center)
        FlowRow(
            Modifier.padding(top = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val section = failed.fix.removePrefix("settings:").takeIf { failed.fix.startsWith("settings:") }
            if (section != null) MainButton(tr("action-open-settings"), { nav.open(Route.Settings(section)) })
            // The core says when asking again cannot help (a refusal, an unsupported feature); a
            // failure it did not word keeps Try again
            val worded = failed.detail.isNotBlank()
            if (failed.fix.isNotEmpty() || !worded) QuietButton(tr("common-retry"), retry)
            if (detail != null) {
                QuietButton(tr(if (open) "error-line-hide-details" else "error-line-details"), { open = !open })
            }
        }
        if (open && detail != null) {
            SelectionContainer { Text(detail, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, textAlign = TextAlign.Center) }
        }
    }
}
