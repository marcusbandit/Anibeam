package com.marcusrosado.anibeam.ui.shell

import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DismissibleDrawerSheet
import androidx.compose.material3.DismissibleNavigationDrawer
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.scene.Scene
import androidx.navigation3.ui.NavDisplay
import com.marcusrosado.anibeam.activity.ActivityPage
import com.marcusrosado.anibeam.cast.CastPage
import com.marcusrosado.anibeam.cast.CastStrip
import com.marcusrosado.anibeam.cast.rememberCasting
import com.marcusrosado.anibeam.cast.toPanel
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.ready
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.discover.DiscoverPage
import com.marcusrosado.anibeam.discover.StatsPage
import com.marcusrosado.anibeam.downloads.AddRepoPage
import com.marcusrosado.anibeam.downloads.DownloadsPage
import com.marcusrosado.anibeam.home.HomeModel
import com.marcusrosado.anibeam.home.HomePage
import com.marcusrosado.anibeam.home.LocalHome
import com.marcusrosado.anibeam.info.InfoPage
import com.marcusrosado.anibeam.library.LibraryPage
import com.marcusrosado.anibeam.onboarding.OnboardingPage
import com.marcusrosado.anibeam.player.PlayerPage
import com.marcusrosado.anibeam.schedule.SchedulePage
import com.marcusrosado.anibeam.settings.SettingsPage
import com.marcusrosado.anibeam.show.ListingPage
import com.marcusrosado.anibeam.show.ShowPage
import com.marcusrosado.anibeam.ui.parts.LocalShared
import java.io.File
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

/** What the system's bars, the cutout and the tab bar cover of a page. A page scrolls under it. */
val LocalPageInsets = staticCompositionLocalOf { PaddingValues() }

/** Whether the page is its tab's first, with the side menu at its corner and not a way back. */
val LocalAtRoot = staticCompositionLocalOf { false }

/** Opens the side menu. None where the rail holds the button. */
val LocalMenu = staticCompositionLocalOf<(() -> Unit)?> { null }

/** How far the page and the menu lean with a back gesture that has not let go. */
private val LEAN = 40.dp

/**
 * The app's frame: the side menu the page slides off, the tab bar floating over it or the
 * rail beside it, and the pages.
 */
@Composable
fun Shell(nav: Nav = rememberNav(), seam: Seam? = null) {
    val core = LocalCore.current
    val context = LocalContext.current
    val model = viewModel { HomeModel(core, File(context.cacheDir, "home.json")) } // i18n: none
    val load by model.page.collectAsStateWithLifecycle()
    val home = load.ready
    val tabs = barTabs()
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    var editing by rememberSaveable { mutableStateOf(false) }
    val lean = remember { Animatable(0f) }

    val casting = rememberCasting()
    val cast by casting.panel.collectAsStateWithLifecycle()
    // While a TV is linked, an episode picked anywhere plays there
    SideEffect { nav.toTv = casting::play }
    val snacks = remember { SnackbarHostState() }
    LaunchedEffect(casting) { casting.said.collect { snacks.showSnackbar(it) } }

    val c = MaterialTheme.colorScheme
    BoxWithConstraints(Modifier.fillMaxSize().background(c.surfaceContainerLow)) {
        val size = DpSize(maxWidth, maxHeight)
        // The player and the introduction take the whole screen
        val framed = nav.here !is Route.Player && nav.here != Route.Onboarding
        val cover = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        val bars = cover.asPaddingValues()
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
            bottom = bars.calculateBottomPadding(),
        )
        // The menu ends at a seam down the middle, so the page left showing is the other half
        val menuW = if (seam?.upright == true) seam.from else min(size.width - 64.dp, 328.dp + left)
        val menuPx = with(LocalDensity.current) { menuW.roundToPx() }
        // How far out the menu is, 0 to 1. Shut is under a pixel, however the width rounded
        val out = { drawer.currentOffset.let { if (it.isNaN() || it <= 1f - menuPx) 0f else (1f + it / menuPx).coerceIn(0f, 1f) } }
        val showing by remember(drawer, menuPx) { derivedStateOf { out() > 0f || drawer.targetValue == DrawerValue.Open } }
        val close: () -> Unit = { scope.launch { drawer.close() } }
        val open: () -> Unit = { scope.launch { drawer.open() } }

        DismissibleNavigationDrawer(
            drawerState = drawer,
            gesturesEnabled = framed && (nav.atRoot || showing),
            drawerContent = {
                DismissibleDrawerSheet(
                    Modifier.width(menuW).fillMaxHeight().graphicsLayer { translationX = -lean.value * LEAN.toPx() },
                    drawerContainerColor = c.surfaceContainerLow,
                    windowInsets = WindowInsets(left = left, top = bars.calculateTopPadding(), bottom = bars.calculateBottomPadding()),
                ) {
                    if (showing) SideMenu(nav, home, Posture(size, seam), bars.calculateTopPadding(), { editing = true }, close)
                }
            },
        ) {
            Box(
                Modifier.fillMaxSize().graphicsLayer {
                    translationX = -lean.value * LEAN.toPx()
                    val far = out()
                    clip = far > 0f
                    shape = RoundedCornerShape((28 * far).dp)
                }.background(c.surface),
            ) {
                CompositionLocalProvider(
                    LocalNav provides nav, LocalPosture provides posture, LocalHome provides model,
                    LocalMenu provides if (rail) null else open,
                ) {
                    // Under an open menu the page is only a way back to itself
                    Row(if (drawer.isOpen) Modifier.fillMaxSize().clearAndSetSemantics {} else Modifier.fillMaxSize()) {
                        if (rail) Rail(nav, tabs, home.resume(), posture, WindowInsets(left = left, top = bars.calculateTopPadding(), bottom = bars.calculateBottomPadding()), open, { editing = true }, Modifier.width(beside))
                        Box(Modifier.weight(1f).fillMaxHeight()) {
                            val docked = framed && !rail && nav.atRoot && !WindowInsets.isImeVisible
                            val stripped = cast.linked && framed && nav.here != Route.Cast && !WindowInsets.isImeVisible
                            Pages(nav, insets, dock = !rail, strip = if (stripped) STRIP else 0.dp)
                            androidx.compose.animation.AnimatedVisibility(
                                visible = stripped,
                                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth(),
                                enter = slideInVertically(MaterialTheme.motionScheme.defaultSpatialSpec()) { it } + fadeIn(),
                                exit = slideOutVertically(MaterialTheme.motionScheme.fastSpatialSpec()) { it } + fadeOut(),
                            ) {
                                // Over the tabs where they float, and beside an upright seam on its right half
                                val past = posture.seam?.takeIf { it.upright }?.to ?: 0.dp
                                val under = bars.calculateBottomPadding() + if (docked) DOCK else 0.dp
                                Box(Modifier.fillMaxWidth().padding(start = insets.calculateStartPadding(LayoutDirection.Ltr) + past, end = insets.calculateEndPadding(LayoutDirection.Ltr), bottom = under), Alignment.Center) {
                                    CastStrip(cast, casting::send, onOpen = { toPanel(nav) }, Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
                                }
                            }
                            androidx.compose.animation.AnimatedVisibility(
                                visible = docked,
                                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth(),
                                enter = slideInVertically(MaterialTheme.motionScheme.defaultSpatialSpec()) { it } + fadeIn(),
                                exit = slideOutVertically(MaterialTheme.motionScheme.fastSpatialSpec()) { it } + fadeOut(),
                            ) { Dock(nav, tabs, home.resume(), bars.calculateBottomPadding(), { editing = true }) }
                            SnackbarHost(
                                snacks,
                                Modifier.align(Alignment.BottomCenter).padding(bottom = bars.calculateBottomPadding() + (if (docked) DOCK else 0.dp) + (if (stripped) STRIP else 0.dp)),
                            )
                        }
                    }
                }
                if (showing) {
                    val name = tr("action-close")
                    Spacer(
                        Modifier.fillMaxSize().drawBehind { drawRect(c.scrim, alpha = 0.32f * out()) }
                            .semantics { contentDescription = name }
                            .clickable(interactionSource = null, indication = null, onClick = close),
                    )
                }
                // Composed after the pages, so back closes the menu and moves nothing under it
                if (drawer.isOpen) {
                    PredictiveBackHandler { gesture ->
                        try {
                            gesture.collect { lean.snapTo(it.progress) }
                            close()
                        } catch (e: CancellationException) {
                            scope.launch { lean.animateTo(0f) }
                            throw e
                        }
                        // This handler goes with the menu, and the pages must still come back up straight
                        scope.launch { lean.animateTo(0f) }
                    }
                }
            }
        }
        if (editing) CompositionLocalProvider(LocalPosture provides Posture(size, seam)) { EditTabs { editing = false } }
    }
}

/** What the cast strip takes at a page's foot, its margin included. */
private val STRIP = 80.dp

@Composable
private fun Pages(nav: Nav, insets: PaddingValues, dock: Boolean, strip: Dp) {
    val l = LayoutDirection.Ltr
    val bottom = insets.calculateBottomPadding() + strip
    val plain = PaddingValues(insets.calculateStartPadding(l), insets.calculateTopPadding(), insets.calculateEndPadding(l), bottom)
    val over = PaddingValues(insets.calculateStartPadding(l), insets.calculateTopPadding(), insets.calculateEndPadding(l), bottom + DOCK)
    // A remembered page keeps the lambda it was made with, so it reads these as they are now: the
    // bars differ between a foldable's two screens
    val first by rememberUpdatedState(if (dock) over else plain)
    val opened by rememberUpdatedState(plain)
    // Every tab's pages stay remembered, and only the shown tab's are drawn, over Home's first
    val tabs = Tab.entries.map { tab ->
        rememberDecoratedNavEntries(
            nav.stacks[tab.ordinal],
            listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberViewModelStoreNavEntryDecorator()),
            // The same show open in two tabs is two pages
            entryProvider = { key ->
                val root = key == tab.route
                NavEntry(key, contentKey = "$tab $key", metadata = mapOf(ROOT to root)) { // i18n: none
                    CompositionLocalProvider(LocalAtRoot provides root, LocalPageInsets provides if (root) first else opened) {
                        // A page covers the one it slides over
                        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) { Page(it) }
                    }
                }
            },
        )
    }
    val shown = tabs[nav.tab.ordinal]
    // A poster moves from its tile into the page it opens
    SharedTransitionLayout {
        CompositionLocalProvider(LocalShared provides this) {
            NavDisplay(
                entries = if (nav.tab == Tab.Home) shown else tabs[Tab.Home.ordinal].take(1) + shown,
                onBack = nav::back,
                transitionSpec = { if (targetState.root) across else arrive },
                popTransitionSpec = { if (initialState.root) across else leave },
                predictivePopTransitionSpec = { if (initialState.root) across else leave },
            )
        }
    }
}

private const val ROOT = "root" // i18n: none
private val Scene<NavKey>.root get() = entries.last().metadata[ROOT] == true

private val slide = spring(Spring.DampingRatioNoBouncy, 500f, IntOffset(1, 1))

/** From tab to tab: one fades through to the next. */
private val across = fadeIn(tween(180, 60)) + scaleIn(tween(240, 60), 0.96f) togetherWith fadeOut(tween(90))

/** A page opened comes in from the side, over the one it leaves, and goes the way it came. */
private val arrive = slideInHorizontally(slide) { it } togetherWith slideOutHorizontally(slide) { -it / 4 } + fadeOut(tween(260))
private val leave = ContentTransform(
    slideInHorizontally(slide) { -it / 4 } + fadeIn(tween(200)), slideOutHorizontally(slide) { it }, targetContentZIndex = -1f,
)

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
        Route.Cast -> CastPage()
        Route.Onboarding -> OnboardingPage()
    }
}
