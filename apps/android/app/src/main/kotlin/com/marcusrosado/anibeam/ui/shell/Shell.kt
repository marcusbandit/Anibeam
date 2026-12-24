package com.marcusrosado.anibeam.ui.shell

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import com.marcusrosado.anibeam.activity.ActivityPage
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.discover.DiscoverPage
import com.marcusrosado.anibeam.discover.StatsPage
import com.marcusrosado.anibeam.downloads.AddRepoPage
import com.marcusrosado.anibeam.downloads.DownloadsPage
import com.marcusrosado.anibeam.home.HomePage
import com.marcusrosado.anibeam.info.InfoPage
import com.marcusrosado.anibeam.library.LibraryPage
import com.marcusrosado.anibeam.onboarding.OnboardingPage
import com.marcusrosado.anibeam.player.CastTile
import com.marcusrosado.anibeam.player.PlayerPage
import com.marcusrosado.anibeam.schedule.SchedulePage
import com.marcusrosado.anibeam.settings.SettingsPage
import com.marcusrosado.anibeam.show.ListingPage
import com.marcusrosado.anibeam.show.ShowPage
import com.marcusrosado.anibeam.ui.parts.LocalShared
import com.marcusrosado.anibeam.ui.theme.Look

/** What the system's bars and cutout cover of a page. A page scrolls under it. */
val LocalPageInsets = staticCompositionLocalOf { PaddingValues() }

private val RAIL = 88.dp

/** The app's frame: the bar or the rail, and the page over it. */
@Composable
fun Shell(nav: Nav = rememberNav(), seam: Seam? = null) {
    BoxWithConstraints(Modifier.fillMaxSize().background(Look.colors.ground)) {
        val size = DpSize(maxWidth, maxHeight)
        // The player and the introduction take the whole screen
        val framed = nav.here !is Route.Player && nav.here != Route.Onboarding
        val bars = WindowInsets.systemBars.union(WindowInsets.displayCutout).asPaddingValues()
        val left = bars.calculateLeftPadding(LayoutDirection.Ltr)
        val rail = framed && Posture(size).rail
        val beside = if (rail) RAIL + left else 0.dp
        // The seam in the page's own coordinates, so its first frame is right
        val posture = remember(size, seam, beside) {
            Posture(
                size,
                seam?.let { if (it.upright) it.copy(from = it.from - beside, to = it.to - beside) else it },
                page = size.width - beside,
            )
        }
        val insets = PaddingValues(
            start = if (rail) 0.dp else left,
            top = bars.calculateTopPadding(),
            end = bars.calculateRightPadding(LayoutDirection.Ltr),
            bottom = if (framed && !rail) 0.dp else bars.calculateBottomPadding(),
        )
        CompositionLocalProvider(LocalNav provides nav, LocalPosture provides posture, LocalPageInsets provides insets) {
            Row(Modifier.fillMaxSize()) {
                if (rail) Rail(nav, Modifier.width(beside))
                Column(Modifier.weight(1f)) {
                    Box(Modifier.weight(1f).fillMaxWidth()) { Pages(nav) }
                    CastTile(nav.here)
                    AnimatedVisibility(
                        visible = framed && !posture.rail,
                        enter = expandVertically(tween(180), Alignment.Top),
                        exit = shrinkVertically(tween(180), Alignment.Top),
                    ) { Bar(nav) }
                }
            }
        }
    }
}

@Composable
private fun Pages(nav: Nav) {
    // Every tab's pages stay remembered, and only the shown tab's are drawn, over Home's first
    val tabs = Tab.entries.map { tab ->
        rememberDecoratedNavEntries(
            nav.stacks[tab.ordinal],
            listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberViewModelStoreNavEntryDecorator()),
            // The same show open in two tabs is two pages
            entryProvider = { key -> NavEntry(key, contentKey = "$tab $key") { Page(it) } }, // i18n: none
        )
    }
    val shown = tabs[nav.tab.ordinal]
    // A poster moves from its tile into the page it opens
    SharedTransitionLayout {
        CompositionLocalProvider(LocalShared provides this) {
            NavDisplay(
                entries = if (nav.tab == Tab.Home) shown else tabs[Tab.Home.ordinal].take(1) + shown,
                onBack = nav::back,
                transitionSpec = { arrive },
                popTransitionSpec = { leave },
                predictivePopTransitionSpec = { leave },
            )
        }
    }
}

private val arrive = ContentTransform(
    fadeIn(tween(160)) + scaleIn(tween(200), 0.97f), fadeOut(tween(100)),
)
private val leave = fadeIn(tween(160)) togetherWith fadeOut(tween(140)) + scaleOut(tween(200), 0.94f)

@Composable
private fun Page(key: NavKey) {
    when (val route = key as Route) {
        Route.Home -> HomePage()
        Route.Schedule -> SchedulePage()
        Route.Library -> LibraryPage()
        Route.Discover -> DiscoverPage()
        is Route.Show -> ShowPage(route.series)
        is Route.Listing -> ListingPage(route.anilist)
        Route.Info -> InfoPage()
        is Route.Downloads -> DownloadsPage(route.query)
        is Route.AddRepo -> AddRepoPage(route.url, route.refused)
        is Route.Settings -> SettingsPage(route.section)
        is Route.Stats -> StatsPage(route.year)
        Route.Activity -> ActivityPage()
        is Route.Player -> PlayerPage(route.file)
        Route.Onboarding -> OnboardingPage()
    }
}

@Composable
private fun Bar(nav: Nav) {
    val c = Look.colors
    NavigationBar(containerColor = c.surface) {
        Tab.entries.forEach { tab ->
            val on = nav.tab == tab
            NavigationBarItem(
                selected = on,
                onClick = { nav.go(tab) },
                icon = { Icon(painterResource(if (on) tab.on else tab.icon), null) },
                label = { Text(tr(tab.word)) },
                colors = NavigationBarItemDefaults.colors(
                    selectedIconColor = c.accentInk, selectedTextColor = c.text, indicatorColor = c.accentSoft,
                    unselectedIconColor = c.dim, unselectedTextColor = c.dim,
                ),
            )
        }
    }
}

@Composable
private fun Rail(nav: Nav, modifier: Modifier) {
    val c = Look.colors
    NavigationRail(modifier, containerColor = c.surface) {
        Column(Modifier.weight(1f), Arrangement.Center) {
            Tab.entries.forEach { tab ->
                val on = nav.tab == tab
                NavigationRailItem(
                    selected = on,
                    onClick = { nav.go(tab) },
                    icon = { Icon(painterResource(if (on) tab.on else tab.icon), null) },
                    label = { Text(tr(tab.word)) },
                    colors = NavigationRailItemDefaults.colors(
                        selectedIconColor = c.accentInk, selectedTextColor = c.text, indicatorColor = c.accentSoft,
                        unselectedIconColor = c.dim, unselectedTextColor = c.dim,
                    ),
                )
            }
        }
    }
}
