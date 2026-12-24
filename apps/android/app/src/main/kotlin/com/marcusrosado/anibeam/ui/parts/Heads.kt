package com.marcusrosado.anibeam.ui.parts

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type

/** The head of one of the four tabs. Downloads and Settings are one tap away on each, and no more. */
@Composable
fun TabHead(title: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    val nav = LocalNav.current
    Row(modifier.fillMaxWidth().heightIn(min = 64.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            title,
            Modifier.weight(1f).semantics { heading() },
            style = Type.page, color = Look.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        actions()
        IconTap(R.drawable.ic_download, tr("nav-downloads"), { nav.open(Route.Downloads()) })
        IconTap(R.drawable.ic_settings, tr("nav-settings"), { nav.open(Route.Settings()) })
    }
}

/** The head of a page opened over a tab, with the way back. */
@Composable
fun PageHead(title: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    val nav = LocalNav.current
    Row(modifier.fillMaxWidth().heightIn(min = 64.dp), verticalAlignment = Alignment.CenterVertically) {
        IconTap(R.drawable.ic_arrow_left, tr("common-back"), nav::back)
        Text(
            title,
            Modifier.weight(1f).padding(start = 4.dp).semantics { heading() },
            style = Type.section, color = Look.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        actions()
    }
}

/** A section's title inside a page. */
@Composable
fun SectionHead(title: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            title,
            Modifier.weight(1f).semantics { heading() },
            style = Type.section, color = Look.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        actions()
    }
}
