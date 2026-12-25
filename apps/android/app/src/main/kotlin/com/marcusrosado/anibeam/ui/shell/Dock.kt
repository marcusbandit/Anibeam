package com.marcusrosado.anibeam.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ShortNavigationBar
import androidx.compose.material3.ShortNavigationBarItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.WideNavigationRail
import androidx.compose.material3.WideNavigationRailItem
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.home.Home
import com.marcusrosado.anibeam.ui.parts.MenuButton

/** The tab bar's height, and the room it keeps round itself. A page pads its end by both. */
private val BAR = 64.dp
private val AROUND = 12.dp
val DOCK = BAR + AROUND * 2

/** The rail's own width, beside the cutout. */
val RAIL = 96.dp

/** What Play in the bar goes on with. */
class Resume(val file: Long, val begun: Boolean)

fun Home?.resume() = this?.go?.firstOrNull()?.let { Resume(it.file, it.at != null) }

/**
 * The tab bar, floating over the page's end: the picked tabs in a pill, and Play beside it.
 * Held down, it opens Edit tabs. Home has Play of its own, so the button leaves it there.
 */
@Composable
fun Dock(nav: Nav, tabs: List<Tab>, resume: Resume?, below: Dp, onEdit: () -> Unit, modifier: Modifier = Modifier) {
    val ground = MaterialTheme.colorScheme.surface
    Row(
        modifier.fillMaxWidth()
            .drawWithCache {
                val fade = Brush.verticalGradient(0f to ground.copy(alpha = 0f), 0.6f to ground.copy(alpha = 0.92f), 1f to ground)
                onDrawBehind { drawRect(fade) }
            }
            .padding(start = 16.dp, end = 16.dp, top = AROUND, bottom = AROUND + below),
        Arrangement.Center,
        Alignment.CenterVertically,
    ) {
        Surface(
            Modifier.weight(1f, fill = false).widthIn(max = 440.dp),
            shape = CircleShape,
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            shadowElevation = 6.dp,
        ) {
            ShortNavigationBar(
                Modifier.held(onEdit).height(BAR).padding(horizontal = 6.dp),
                containerColor = Color.Transparent,
                windowInsets = WindowInsets(0),
            ) {
                tabs.forEach { tab ->
                    val on = nav.tab == tab
                    ShortNavigationBarItem(
                        selected = on,
                        onClick = { nav.go(tab) },
                        icon = { Icon(painterResource(if (on) tab.on else tab.icon), null, Modifier.size(22.dp)) },
                        label = { Text(tr(tab.word), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    )
                }
            }
        }
        val spatial = MaterialTheme.motionScheme.defaultSpatialSpec<androidx.compose.ui.unit.IntSize>()
        AnimatedVisibility(
            resume != null && nav.tab != Tab.Home,
            enter = expandHorizontally(spatial, clip = false) + fadeIn(),
            exit = shrinkHorizontally(spatial, clip = false) + fadeOut(),
        ) { PlayButton(nav, resume, Modifier.padding(start = AROUND)) }
    }
}

@Composable
private fun PlayButton(nav: Nav, resume: Resume?, modifier: Modifier = Modifier) =
    FloatingActionButton({ resume?.let { nav.open(Route.Player(it.file)) } }, modifier.size(BAR), CircleShape) {
        Icon(painterResource(R.drawable.ic_play), tr(if (resume?.begun == true) "dl-resume" else "common-play"), Modifier.size(24.dp))
    }

/** The same tabs down the side, where the screen is wider than it is tall or has room for two panes. */
@Composable
fun Rail(nav: Nav, tabs: List<Tab>, resume: Resume?, posture: Posture, insets: WindowInsets, menu: () -> Unit, onEdit: () -> Unit, modifier: Modifier = Modifier) {
    // A seam across leaves the rail its upper half, which has no room for Play
    val across = posture.seam?.upright == false
    WideNavigationRail(
        modifier.held(onEdit),
        header = {
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
                MenuButton(menu, Modifier.padding(end = 4.dp))
                AnimatedVisibility(resume != null && nav.tab != Tab.Home && !posture.short && !across) { PlayButton(nav, resume, Modifier.padding(top = 4.dp)) }
            }
        },
        windowInsets = insets,
        contentPadding = PaddingValues(top = if (posture.short) 8.dp else 12.dp, bottom = 8.dp),
    ) {
        tabs.forEach { tab ->
            val on = nav.tab == tab
            WideNavigationRailItem(
                selected = on,
                onClick = { nav.go(tab) },
                icon = { Icon(painterResource(if (on) tab.on else tab.icon), null, Modifier.size(22.dp)) },
                label = { Text(tr(tab.word), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                railExpanded = false,
            )
        }
    }
}

/** Held down anywhere on it, [then], and the tab under the finger is not tapped as well. */
@Composable
private fun Modifier.held(then: () -> Unit): Modifier {
    val hand = LocalHapticFeedback.current
    val act by rememberUpdatedState(then)
    return pointerInput(Unit) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            // Null once the time is out with the finger still down
            val ended = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                waitForUpOrCancellation(PointerEventPass.Initial)
                true
            }
            if (ended != null) return@awaitEachGesture
            hand.performHapticFeedback(HapticFeedbackType.LongPress)
            act()
            do {
                val e = awaitPointerEvent(PointerEventPass.Initial)
                e.changes.forEach { it.consume() }
            } while (e.changes.any { it.pressed && !it.changedToUp() })
        }
    }
}
