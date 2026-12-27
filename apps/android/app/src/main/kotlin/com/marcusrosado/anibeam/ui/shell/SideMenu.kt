package com.marcusrosado.anibeam.ui.shell

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.NavigationDrawerItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.downloads.Downloads
import com.marcusrosado.anibeam.home.Home
import com.marcusrosado.anibeam.home.said
import com.marcusrosado.anibeam.ui.parts.IconTap

/** As many shows as the menu offers to go on with. */
private const val RECENT = 5

/**
 * The side menu: every place there is, what you were watching, and Settings at its foot. On
 * a screen bent across, the places keep above the seam and the rest below it.
 */
@Composable
fun ColumnScope.SideMenu(nav: Nav, home: Home?, posture: Posture, top: Dp, onEdit: () -> Unit, close: () -> Unit) {
    val seam = posture.seam?.takeIf { !it.upright }
    val go = { to: () -> Unit -> close(); to() }
    val c = MaterialTheme.colorScheme
    // On its side the phone is too short for a foot that stays, and it all scrolls as one
    val whole = if (posture.short) Modifier.weight(1f).verticalScroll(rememberScrollState()) else Modifier.weight(1f)
    Column(whole) {
        val room by animateDpAsState(seam?.let { it.from - top } ?: (posture.size.height * 0.68f), label = "places") // i18n: none
        val places = when {
            posture.short -> Modifier
            seam != null -> Modifier.height(room).verticalScroll(rememberScrollState())
            else -> Modifier.heightIn(max = room).verticalScroll(rememberScrollState())
        }
        Column(places.padding(horizontal = 12.dp)) {
            Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    tr("app-title"), Modifier.weight(1f).semantics { heading() },
                    style = MaterialTheme.typography.headlineMedium, color = c.onSurface, maxLines = 1,
                )
                IconTap(R.drawable.ic_pencil, tr("nav-edit-tabs"), { go(onEdit) }, tint = c.onSurfaceVariant)
            }
            // The count is read every second while the menu is out
            LifecycleStartEffect(Unit) {
                Downloads.look(true)
                onStopOrDispose { Downloads.look(false) }
            }
            val queue by Downloads.queue.collectAsStateWithLifecycle()
            val coming = queue.ready?.moving?.size ?: 0
            Tab.entries.forEach { tab ->
                Entry(tr(tab.word), nav.tab == tab, tab.icon, tab.on, { go { nav.go(tab) } }) {
                    if (tab == Tab.Downloads && coming > 0) Text("$coming") // i18n: none
                }
            }
        }
        if (seam != null) Spacer(Modifier.height(seam.to - seam.from))
        val rest = if (posture.short) Modifier else Modifier.weight(1f).verticalScroll(rememberScrollState())
        Column(rest.padding(horizontal = 12.dp, vertical = 8.dp)) {
            val watching = home?.go.orEmpty().take(RECENT)
            if (home != null && watching.isNotEmpty()) {
                Text(
                    tr("home-continue"), Modifier.padding(start = 16.dp, top = 8.dp, bottom = 4.dp).semantics { heading() },
                    style = MaterialTheme.typography.titleSmall, color = c.onSurfaceVariant,
                )
                watching.forEach { g -> Going(home, g) { go { nav.open(Route.Player(g.file)) } } }
            }
        }
        if (posture.short) Foot(home, c.onSurfaceVariant) { go { nav.open(Route.Settings()) } }
    }
    if (!posture.short) {
        HorizontalDivider()
        Foot(home, c.onSurfaceVariant) { go { nav.open(Route.Settings()) } }
    }
}

@Composable
private fun Entry(word: String, on: Boolean, icon: Int, onIcon: Int, onTap: () -> Unit, badge: @Composable () -> Unit = {}) =
    NavigationDrawerItem(
        label = { Text(word, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        selected = on,
        onClick = onTap,
        icon = { Icon(painterResource(if (on) onIcon else icon), null, Modifier.size(22.dp)) },
        badge = badge,
        colors = NavigationDrawerItemDefaults.colors(unselectedContainerColor = Color.Transparent),
    )

/** A show to go on with: a tap plays it. */
@Composable
private fun Going(home: Home, g: Home.Go, onTap: () -> Unit) {
    val card = home.card(g.id)
    ListItem(
        onClick = onTap,
        leadingContent = {
            AsyncImage(
                g.still ?: g.art ?: card?.poster, null,
                Modifier.width(64.dp).aspectRatio(16f / 9f).clip(MaterialTheme.shapes.small),
                contentScale = ContentScale.Crop,
            )
        },
        supportingContent = { Text(said(g), maxLines = 1, overflow = TextOverflow.Ellipsis) },
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
    ) { Text(card?.title.orEmpty(), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

/** Settings, and a computer that does not answer. */
@Composable
private fun Foot(home: Home?, quiet: Color, onSettings: () -> Unit) {
    Column(Modifier.padding(12.dp)) {
        val away = home?.computers?.away.orEmpty()
        if (away.isNotEmpty()) {
            Text(
                if (away.size == 1) tr("home-computer-away", "device" to away[0]) else tr("home-computers-away", "count" to away.size),
                Modifier.padding(horizontal = 16.dp, vertical = 6.dp), style = MaterialTheme.typography.bodySmall, color = quiet,
            )
        }
        Entry(tr("nav-settings"), false, R.drawable.ic_settings, R.drawable.ic_settings, onSettings)
    }
}
