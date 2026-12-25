package com.marcusrosado.anibeam.show

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SecondaryScrollableTabRow
import androidx.compose.material3.Snackbar
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Busy
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch

/** What is open over the page. */
internal sealed interface Over {
    data object Status : Over
    data object Score : Over
    data object Notes : Over
    data object More : Over
    data object Match : Over
    data object Dates : Over
    data object Fix : Over
    /** One episode's sheet, held by the row it was opened from, so a re-read never swaps it. */
    data class Episode(val row: Row) : Over
}

/** What the page's parts share: the show, its model, and what is open over it. */
@Stable
internal class ShowState(val model: ShowModel) {
    var over by mutableStateOf<Over?>(null)
    var picking by mutableStateOf(false)
    val picked = mutableStateListOf<Long>()
    var unfolded by mutableStateOf(false)

    /** The art has scrolled away, so the bar is solid and names the show. */
    var scrolled by mutableStateOf(false)

    fun stopPicking() {
        picking = false
        picked.clear()
    }
}

/** A series of the library: what it is, how far along you are, and every episode, wherever it is. */
@Composable
fun ShowPage(series: Long) {
    val core = LocalCore.current
    val model = viewModel { ShowModel(core, series) }
    val load by model.page.collectAsStateWithLifecycle()
    val state = remember(model) { ShowState(model) }
    val show = (load as? Load.Ready)?.value
    LaunchedEffect(show) { show?.let(model.windows::reset) }
    BackHandler(state.picking) { state.stopPicking() }

    ShowFrame(
        Route.Show(series), show?.title, state.scrolled,
        actions = { if (show != null) RoundTap(R.drawable.ic_ellipsis, tr("series-more"), { state.over = Over.More }) },
        foot = {
            model.note?.let { NoteLine(it, model::unsay, Modifier.align(Alignment.BottomCenter)) }
            if (state.picking && show != null) PickBar(state, Modifier.align(Alignment.BottomCenter))
        },
    ) {
        when {
            show != null -> ShowBody(show, state)
            load is Load.Failed -> Failed((load as Load.Failed).message)
            else -> Waiting()
        }
    }
    if (show != null) ShowSheets(show, state)
}

/** The bar's own height, under the system's. */
internal val BAR = 64.dp

/**
 * A show's page: its picture to the very top, under a bar that is clear until the picture has
 * scrolled away and then solid with the [title]. [foot] floats at the bottom.
 */
@Composable
internal fun ShowFrame(
    self: Route,
    title: String?,
    scrolled: Boolean,
    actions: @Composable RowScope.() -> Unit,
    foot: @Composable BoxScope.() -> Unit = {},
    body: @Composable () -> Unit,
) {
    Box(Modifier.fillMaxSize()) {
        body()
        ShowBar(self, title, scrolled, actions)
        foot()
    }
}

@Composable
private fun ShowBar(self: Route, title: String?, solid: Boolean, actions: @Composable RowScope.() -> Unit) {
    val insets = LocalPageInsets.current
    val seam = LocalPosture.current.seam
    val c = MaterialTheme.colorScheme
    val fill by animateColorAsState(if (solid) c.surface else c.surface.copy(alpha = 0f), MaterialTheme.motionScheme.defaultEffectsSpec(), label = "bar") // i18n: none
    val shown by animateFloatAsState(if (solid && title != null) 1f else 0f, MaterialTheme.motionScheme.defaultEffectsSpec(), label = "title") // i18n: none
    val density = LocalDensity.current
    var back by remember { mutableStateOf(0.dp) }
    val l = LayoutDirection.Ltr
    TopAppBar(
        title = {
            if (title != null && shown > 0f) {
                // Beside a seam down the middle the name stays on the left page
                val room = seam?.takeIf { it.upright }?.let { Modifier.widthIn(max = (it.from - back - 24.dp).coerceAtLeast(0.dp)) } ?: Modifier
                Text(title, room.graphicsLayer { alpha = shown }, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        },
        navigationIcon = { Box(Modifier.onSizeChanged { back = with(density) { it.width.toDp() } }) { BackTo(self) } },
        actions = actions,
        expandedHeight = BAR,
        windowInsets = WindowInsets(insets.calculateStartPadding(l), insets.calculateTopPadding(), insets.calculateEndPadding(l), 0.dp),
        colors = TopAppBarDefaults.topAppBarColors(containerColor = fill, scrolledContainerColor = fill),
    )
}

/** The colours of the bar's round buttons: one surface over any picture. */
@Composable
private fun roundColors() = IconButtonDefaults.filledTonalIconButtonColors(
    containerColor = MaterialTheme.colorScheme.surfaceContainerHigh, contentColor = MaterialTheme.colorScheme.onSurface,
)

/** A round tonal button in the bar, readable over any picture. */
@Composable
internal fun RoundTap(@DrawableRes icon: Int, name: String, onTap: () -> Unit) =
    FilledTonalIconButton(onTap, IconButtonDefaults.shapes(), Modifier.padding(horizontal = 4.dp).size(44.dp), colors = roundColors()) {
        Icon(painterResource(icon), name, Modifier.size(22.dp))
    }

/** Back, named for the page it returns to when that is one of the app's own places. */
@Composable
internal fun BackTo(self: Route) {
    val nav = LocalNav.current
    val stack = nav.stacks[nav.tab.ordinal]
    // The page below this one, not below the top: during a predictive back both pages show
    val at = stack.lastIndexOf(self).takeIf { it >= 0 } ?: stack.size - 1
    val word = when (stack.getOrNull(at - 1)) {
        Route.Home -> "series-back-home" // i18n: none
        Route.Library -> "series-back-library" // i18n: none
        Route.Schedule -> "series-back-calendar" // i18n: none
        is Route.Downloads -> "series-back-downloads" // i18n: none
        else -> null
    }
    Box(Modifier.padding(start = 8.dp)) {
        if (word == null) {
            RoundTap(R.drawable.ic_arrow_left, tr("common-back"), nav::back)
        } else {
            val round = roundColors()
            FilledTonalButton(
                nav::back, ButtonDefaults.shapes(), Modifier.padding(horizontal = 4.dp).heightIn(min = 44.dp),
                colors = ButtonDefaults.filledTonalButtonColors(round.containerColor, round.contentColor),
                contentPadding = ButtonDefaults.ButtonWithIconContentPadding,
            ) {
                Icon(painterResource(R.drawable.ic_arrow_left), tr("common-back"), Modifier.size(ButtonDefaults.IconSize))
                Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                Text(tr(word), maxLines = 1)
            }
        }
    }
}

@Composable
private fun ShowBody(show: Show, state: ShowState) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    val open = remember(nav) { { p: Pick -> nav.open(p.owned?.let { Route.Show(it) } ?: Route.Listing(p.anilist)) } }
    val one = stacked(posture)
    val across = posture.seam?.upright == false
    val top = insets.calculateTopPadding()
    val list = rememberLazyListState()
    val side = rememberLazyListState()
    // Two panes start the episodes at the one next up, a row of the past above it
    LaunchedEffect(show.id, one) {
        val at = show.at ?: return@LaunchedEffect
        if (!one && at > 3 && list.firstVisibleItemIndex == 0) list.scrollToItem((if (show.jumps.isEmpty()) 1 else 2) + at - 1)
    }
    Panes(
        posture, insets, Modifier.fillMaxSize(),
        side = { pad ->
            // Held upright the head goes in with the episodes, and this pane folds away
            Box {
                if (!one) {
                    LazyColumn(Modifier.fillMaxSize(), side, PaddingValues(bottom = pad.calculateBottomPadding() + 24.dp)) {
                        head(show, state, pad.calculateTopPadding(), uri::openUri)
                        shelves(show, state, open)
                    }
                }
            }
        },
        main = { pad ->
            // Beside the head the episodes start under the bar; below a seam across, at its edge
            val lead = if (one || across) 0.dp else pad.calculateTopPadding() + BAR
            val under = if (one) top + BAR else 0.dp
            val l = LayoutDirection.Ltr
            Box(Modifier.fillMaxSize()) {
                LazyColumn(
                    Modifier.fillMaxSize().padding(top = lead), list,
                    PaddingValues(
                        start = pad.calculateStartPadding(l), end = pad.calculateEndPadding(l),
                        top = if (across) 8.dp else 0.dp,
                        bottom = pad.calculateBottomPadding() + if (state.picking) 96.dp else 24.dp,
                    ),
                ) {
                    if (one) head(show, state, top, uri::openUri)
                    episodes(show, state, list, under)
                    if (one) shelves(show, state, open)
                }
                Pinned(show, list, under, Modifier.padding(top = lead + under))
                Rows(show, state, list)
            }
        },
    )
    Scrolled(if (one) list else side, state)
}

/** Whether [list] has carried the art away. */
@Composable
private fun Scrolled(list: LazyListState, state: ShowState) {
    LaunchedEffect(list) {
        snapshotFlow { list.firstVisibleItemIndex > 0 }.distinctUntilChanged().collect { state.scrolled = it }
    }
}

/** Reads the windows of rows the list is about to draw, a window ahead each way. */
@Composable
private fun Rows(show: Show, state: ShowState, list: LazyListState) {
    LaunchedEffect(list, show.rev) {
        snapshotFlow {
            val seen = list.layoutInfo.visibleItemsInfo.mapNotNull { rowOf(it.key) }
            if (seen.isEmpty()) null else seen.min() to seen.max()
        }.distinctUntilChanged().collect { range ->
            val (first, last) = range ?: return@collect
            state.model.windows.need((first - WINDOW).coerceAtLeast(0), (last + WINDOW).coerceAtMost(show.count - 1))
        }
    }
}

/** The row number behind an episode's list key. */
internal fun rowOf(key: Any): Int? = (key as? String)?.takeIf { it.startsWith("r") }?.drop(1)?.toIntOrNull()

/** How tall the seasons' tabs are. */
private val TABS = 48.dp

/**
 * The seasons, held under the bar once their place in the list has scrolled under it, so the
 * way to another season is always at hand. [under] is how far down the list the bar reaches.
 */
@Composable
private fun Pinned(show: Show, list: LazyListState, under: Dp, modifier: Modifier) {
    if (show.jumps.isEmpty()) return
    val px = with(LocalDensity.current) { under.roundToPx() }
    val stuck by remember(list, px) {
        derivedStateOf {
            val items = list.layoutInfo.visibleItemsInfo
            val own = items.firstOrNull { it.key == JUMPS }
            if (own != null) own.offset < px else items.any { rowOf(it.key) != null }
        }
    }
    if (stuck) Jumps(show, list, under, modifier)
}

/** The seasons as tabs: the one on screen picked, a tap goes to the start of another. */
@Composable
internal fun Jumps(show: Show, list: LazyListState, under: Dp, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val px = with(density) { (under + TABS).roundToPx() }
    // Only a new part under the tabs draws them again, not every pixel of scroll
    val current by remember(show.jumps, list, px) {
        derivedStateOf {
            val first = list.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { item ->
                rowOf(item.key)?.takeIf { item.offset + item.size > px }
            } ?: 0
            show.jumps.indexOfLast { it.row <= first }.coerceAtLeast(0)
        }
    }
    SecondaryScrollableTabRow(current, modifier.fillMaxWidth().height(TABS), edgePadding = 16.dp) {
        show.jumps.forEachIndexed { i, jump ->
            Tab(
                selected = i == current,
                onClick = {
                    // The list's own index of the row: what comes before the rows, plus the row
                    val before = list.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { item -> rowOf(item.key)?.let { item.index - it } }
                        ?: list.layoutInfo.visibleItemsInfo.firstOrNull { it.key == JUMPS }?.let { it.index + 1 }
                    if (before != null) {
                        scope.launch {
                            list.scrollToItem(before + jump.row)
                            // Its head lands under the tabs, not behind them
                            list.scrollBy(-px.toFloat())
                        }
                    }
                },
                text = { Text(jump.label, maxLines = 1) },
            )
        }
    }
}

@Composable
internal fun Waiting() {
    // The page's shape before its read lands: the art's room, and the wait under it
    Column(Modifier.fillMaxWidth()) {
        Surface(Modifier.fillMaxWidth().height(LocalPageInsets.current.calculateTopPadding() + ART), color = MaterialTheme.colorScheme.surfaceContainer) {}
        Busy()
    }
}

/** Why the page could not be read, with the way back, on one side of a seam. */
@Composable
internal fun Failed(message: String) {
    val nav = LocalNav.current
    val seam = LocalPosture.current.seam
    val half = when {
        seam == null -> Modifier.fillMaxSize()
        seam.upright -> Modifier.fillMaxSize().padding(start = seam.to)
        else -> Modifier.fillMaxWidth().height(seam.from)
    }
    Box(half.padding(LocalPageInsets.current), Alignment.Center) {
        Empty(message) { QuietButton(tr("common-back"), nav::back) }
    }
}

/** What a write did, with its Undo, at the foot of the page. */
@Composable
internal fun NoteLine(note: Note, onClose: () -> Unit, modifier: Modifier = Modifier) {
    val insets = LocalPageInsets.current
    val nav = LocalNav.current
    val undo = note.undo
    Snackbar(
        modifier.widthIn(max = 560.dp).padding(bottom = insets.calculateBottomPadding() + 16.dp, start = 16.dp, end = 16.dp),
        action = when {
            note.settings -> ({ TextButton({ onClose(); nav.open(Route.Settings("trackers")) }) { Text(tr("action-open-settings")) } }) // i18n: none
            undo != null -> ({ TextButton({ onClose(); undo() }) { Text(tr("series-undo")) } })
            else -> null
        },
        dismissAction = if (note.settings || undo != null) null else ({ IconTap(R.drawable.ic_x, tr("common-close"), onClose) }),
    ) { Text(note.text, maxLines = 2, overflow = TextOverflow.Ellipsis) }
}

/** While episodes are being picked to delete: how many, and the one button that does it. */
@Composable
private fun PickBar(state: ShowState, modifier: Modifier) {
    val insets = LocalPageInsets.current
    Surface(modifier.fillMaxWidth(), color = MaterialTheme.colorScheme.surfaceContainerHigh, shape = MaterialTheme.shapes.extraLarge.copy(bottomStart = MaterialTheme.shapes.extraSmall.bottomStart, bottomEnd = MaterialTheme.shapes.extraSmall.bottomEnd)) {
        Row(
            Modifier.padding(bottom = insets.calculateBottomPadding()).padding(horizontal = 20.dp, vertical = 16.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Text(
                tr("phone-series-delete-picked", "count" to state.picked.size),
                Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurface,
            )
            QuietButton(tr("common-cancel"), state::stopPicking)
            if (state.picked.isNotEmpty()) {
                MainButton(tr("series-delete-button", "count" to state.picked.size), {
                    state.model.delete(state.picked.toList())
                    state.stopPicking()
                })
            }
        }
    }
}

internal fun LazyListScope.shelves(show: Show, state: ShowState, open: (Pick) -> Unit) {
    if (show.family) item("family", "shelf") { FamilyShelf(state.model, open) }
    if (show.people.isNotEmpty()) item("people", "shelf") { PeopleShelf(show.people) }
    if (show.recs.isNotEmpty()) item("recs", "shelf") { PickShelf(tr("phone-show-recommendations"), show.recs, open) }
}
