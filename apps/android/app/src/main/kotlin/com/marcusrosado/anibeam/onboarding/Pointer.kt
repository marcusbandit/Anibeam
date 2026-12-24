package com.marcusrosado.anibeam.onboarding

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.core.view
import com.marcusrosado.anibeam.settings.Hosts
import com.marcusrosado.anibeam.ui.parts.Glyph
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.onStart
import kotlinx.serialization.json.JsonObject

/**
 * Home's one quiet pointer to a computer, for somebody who skipped that step: there while
 * no computer is saved, gone the moment one is. Opens onboarding at its computer step.
 */
@Composable
fun ComputerPointer(modifier: Modifier = Modifier) {
    val core = LocalCore.current
    val nav = LocalNav.current
    val due by Intro.due.collectAsStateWithLifecycle()
    val none by produceState(false, core) {
        core.says.filter { it is Said.Event && it.kind == "HostsRead" }.onStart { emit(Said.Series(emptySet())) }.collect {
            value = runCatching { core.view<JsonObject, Hosts>("hosts", JsonObject(emptyMap())).computers.isEmpty() }.getOrDefault(false)
        }
    }
    if (due != false || !none) return
    val c = Look.colors
    Row(
        modifier.fillMaxWidth().clip(Corner.row).background(c.surface)
            .clickable(role = Role.Button) { Intro.open(nav, Step.Computer) }
            .heightIn(min = 52.dp).padding(horizontal = 16.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_monitor, tint = c.dim)
        Text(tr("onb-computer-add"), Modifier.weight(1f), style = Type.strong, color = c.text)
        Glyph(R.drawable.ic_chevron_right, tint = c.faint)
    }
}
