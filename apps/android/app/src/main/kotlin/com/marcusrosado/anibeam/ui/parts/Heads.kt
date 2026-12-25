package com.marcusrosado.anibeam.ui.parts

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.shell.LocalAtRoot
import com.marcusrosado.anibeam.ui.shell.LocalMenu
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture

/** The bar's own height, under the system's. */
private val BAR = 64.dp

/**
 * A page under its bar: the way out, the [title] and the page's [actions]. The bar stays as
 * the page scrolls, and a line comes in under it. [content] is given the insets and the
 * posture of the room below the bar, so it lays itself out as if that were the page.
 */
@Composable
fun PageFrame(
    title: String,
    modifier: Modifier = Modifier,
    actions: @Composable RowScope.() -> Unit = {},
    snacks: SnackbarHostState? = null,
    content: @Composable () -> Unit,
) {
    val insets = LocalPageInsets.current
    val posture = LocalPosture.current
    val start = insets.calculateStartPadding(LayoutDirection.Ltr)
    val end = insets.calculateEndPadding(LayoutDirection.Ltr)
    val top = insets.calculateTopPadding()
    val under = remember(insets) { PaddingValues(start, 0.dp, end, insets.calculateBottomPadding()) }
    val room = remember(posture, top) { posture.below(top + BAR) }
    val scroll = TopAppBarDefaults.pinnedScrollBehavior()
    Column(modifier.fillMaxSize().nestedScroll(scroll.nestedScrollConnection)) {
        val plain = MaterialTheme.colorScheme.surface
        TopAppBar(
            title = { Named(title) },
            navigationIcon = { WayOut() },
            actions = actions,
            expandedHeight = BAR,
            windowInsets = WindowInsets(start, top, end, 0.dp),
            colors = TopAppBarDefaults.topAppBarColors(containerColor = plain, scrolledContainerColor = plain),
            scrollBehavior = scroll,
        )
        val line by animateFloatAsState(if (scroll.state.overlappedFraction > 0.01f) 1f else 0f, label = "line") // i18n: none
        HorizontalDivider(Modifier.alpha(line))
        Box(Modifier.weight(1f).fillMaxWidth()) {
            CompositionLocalProvider(LocalPageInsets provides under, LocalPosture provides room, content = content)
            if (snacks != null) SnackbarHost(snacks, Modifier.align(Alignment.BottomCenter).padding(under))
        }
    }
}

/** The bar alone, for a page that scrolls it with the rest or holds it in one pane. */
@Composable
fun PageBar(title: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) =
    TopAppBar(
        title = { Named(title) },
        modifier = modifier,
        navigationIcon = { WayOut() },
        actions = actions,
        windowInsets = WindowInsets(0),
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.surface),
    )

@Composable
private fun Named(title: String) = Text(
    title, Modifier.semantics { heading() },
    style = if (LocalAtRoot.current) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.titleLarge,
    maxLines = 1, overflow = TextOverflow.Ellipsis,
)

/** The way out of a page: the side menu from the first page of a tab, back from one opened over it. */
@Composable
fun WayOut() {
    val nav = LocalNav.current
    val menu = LocalMenu.current
    when {
        !LocalAtRoot.current -> IconTap(R.drawable.ic_arrow_left, tr("common-back"), nav::back)
        menu != null -> MenuButton(menu)
    }
}

/** The round button that opens the side menu. */
@Composable
fun MenuButton(onTap: () -> Unit, modifier: Modifier = Modifier) =
    FilledTonalIconButton(
        onTap, IconButtonDefaults.shapes(), modifier.padding(start = 8.dp, end = 4.dp).size(44.dp),
        colors = IconButtonDefaults.filledTonalIconButtonColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh, contentColor = MaterialTheme.colorScheme.onSurface,
        ),
    ) { Icon(painterResource(R.drawable.ic_menu), tr("nav-menu"), Modifier.size(22.dp)) }

/** A section's title inside a page. */
@Composable
fun SectionHead(title: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(
            title,
            Modifier.weight(1f).semantics { heading() },
            style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        actions()
    }
}
