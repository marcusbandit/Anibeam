package com.marcusrosado.anibeam.show

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.layout.height
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.res.painterResource
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.coroutines.flow.distinctUntilChanged

/** What is open over the page. */
internal sealed interface Over {
    data object Status : Over
    data object Score : Over
    data object Notes : Over
    data object More : Over
    data object Match : Over
    data object Dates : Over
    /** The quick fix editor, filled in with the suggestion. */
    data object Fix : Over

    /** The quick fix editor, the suggestion behind Fill in. */
    data object Files : Over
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

    /** The art has scrolled away, so the buttons over it stand on a bar of their own. */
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

    Box(Modifier.fillMaxSize().background(Look.colors.ground)) {
        when {
            show != null -> ShowBody(show, state)
            load is Load.Failed -> Failed((load as Load.Failed).message)
            else -> Waiting()
        }
        TopButtons(Route.Show(series), if (state.scrolled) show?.title else null, onMore = show?.let { { state.over = Over.More } })
        model.note?.let { NoteLine(it, model::unsay, Modifier.align(Alignment.BottomCenter)) }
        if (state.picking && show != null) PickBar(show, state, Modifier.align(Alignment.BottomCenter))
        // The editor covers the page: a phone needs the room, and leaving it asks first
        if (show != null && (state.over == Over.Fix || state.over == Over.Files)) {
            FixEditor(model, state.over == Over.Fix) { state.over = null }
        }
    }
    if (show != null) ShowSheets(show, state)
}

@Composable
private fun ShowBody(show: Show, state: ShowState) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    val open = remember(nav) { { p: Pick -> nav.open(p.owned?.let { Route.Show(it) } ?: Route.Listing(p.anilist)) } }
    val list = rememberLazyListState(initialFirstVisibleItemIndex = 0)
    // Two panes once there is room for both: an open screen either way round, a phone on its side
    val panes = posture.wide || posture.page >= 640.dp
    if (!panes) {
        val bottom = insets.calculateBottomPadding() + if (state.picking) 88.dp else 24.dp
        LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(bottom = bottom)) {
            head(show, state, insets.calculateTopPadding(), uri::openUri)
            episodes(show, state, list, insets.calculateTopPadding() + BAR)
            shelves(show, state, open)
        }
        Rows(show, state, list)
        Scrolled(list, state)
    } else {
        val other = rememberLazyListState()
        // An open screen starts the episodes at the one next up, a row of the past above it
        LaunchedEffect(show.id) {
            val at = show.at ?: return@LaunchedEffect
            if (at > 3 && list.firstVisibleItemIndex == 0) list.scrollToItem((if (show.jumps.isEmpty()) 1 else 2) + at - 1)
        }
        Panes(
            first = { top, bottom ->
                LazyColumn(Modifier.fillMaxSize(), other, PaddingValues(bottom = bottom + 24.dp)) {
                    head(show, state, top, uri::openUri)
                    shelves(show, state, open)
                }
            },
            second = { top, bottom ->
                // Below the buttons, so no row passes under them
                LazyColumn(Modifier.fillMaxSize().padding(top = top + BAR), list, PaddingValues(bottom = bottom + if (state.picking) 88.dp else 24.dp)) {
                    episodes(show, state, list, 0.dp)
                }
                Rows(show, state, list)
            },
        )
        Scrolled(other, state)
    }
}

/** The height of the row of buttons over the page. */
private val BAR = 64.dp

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
            val seen = list.layoutInfo.visibleItemsInfo.mapNotNull { (it.key as? String)?.removePrefix("r")?.toIntOrNull() }
            if (seen.isEmpty()) null else seen.min() to seen.max()
        }.distinctUntilChanged().collect { range ->
            val (first, last) = range ?: return@collect
            state.model.windows.need((first - WINDOW).coerceAtLeast(0), (last + WINDOW).coerceAtMost(show.count - 1))
        }
    }
}

/**
 * The head on one side and the episodes on the other. A seam down the screen is the line
 * between them; one across it puts the head above and the episodes below. Bending the phone
 * moves the panes, and the tree under them stays.
 */
@Composable
internal fun Panes(first: @Composable (top: Dp, bottom: Dp) -> Unit, second: @Composable BoxScope.(top: Dp, bottom: Dp) -> Unit) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    val seam = posture.seam
    val across = seam != null && !seam.upright
    val split by animateDpAsState(seam?.from ?: (posture.page * 0.42f).coerceIn(300.dp, 480.dp), tween(320))
    val gap by animateDpAsState(seam?.let { it.to - it.from } ?: 0.dp, tween(320))
    val top = insets.calculateTopPadding()
    val bottom = insets.calculateBottomPadding()
    Layout(
        contents = listOf(
            { Box(Modifier.fillMaxSize()) { first(top, if (across) 0.dp else bottom) } },
            {
                Box(Modifier.fillMaxSize().background(Look.colors.ground)) {
                    second(if (across) 0.dp else top, bottom)
                }
            },
        ),
    ) { (a, b), c ->
        val at = split.roundToPx().coerceIn(0, if (across) c.maxHeight else c.maxWidth)
        val skip = gap.roundToPx()
        if (across) {
            val one = a.first().measure(Constraints.fixed(c.maxWidth, at))
            val two = b.first().measure(Constraints.fixed(c.maxWidth, (c.maxHeight - at - skip).coerceAtLeast(0)))
            layout(c.maxWidth, c.maxHeight) {
                one.place(0, 0)
                two.place(0, at + skip)
            }
        } else {
            val one = a.first().measure(Constraints.fixed(at, c.maxHeight))
            val two = b.first().measure(Constraints.fixed((c.maxWidth - at - skip).coerceAtLeast(0), c.maxHeight))
            layout(c.maxWidth, c.maxHeight) {
                one.place(0, 0)
                two.place(at + skip, 0)
            }
        }
    }
}

/** Back, and the page's other actions, over the art. */
@Composable
private fun TopButtons(self: Route, title: String?, onMore: (() -> Unit)?) {
    val nav = LocalNav.current
    val insets = LocalPageInsets.current
    val c = Look.colors
    val bar by animateColorAsState(if (title != null) c.ground else c.ground.copy(alpha = 0f), tween(200))
    Row(
        Modifier.fillMaxWidth().background(bar).padding(top = insets.calculateTopPadding())
            .padding(start = insets.calculateStartPadding(LayoutDirection.Ltr) + 8.dp, end = insets.calculateEndPadding(LayoutDirection.Ltr) + 8.dp)
            .height(BAR),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BackTo(self)
        Box(Modifier.weight(1f).padding(horizontal = 8.dp)) {
            if (title != null) Text(title, style = Type.title, color = c.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (onMore != null) {
            IconTap(R.drawable.ic_ellipsis, tr("series-more"), onMore, Modifier.clip(CircleShape).background(c.ground.copy(alpha = 0.72f)))
        }
    }
}

/** Back, named for the page it returns to when that is one of the app's own places. */
@Composable
internal fun BackTo(self: Route) {
    val nav = LocalNav.current
    val c = Look.colors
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
    val shape = Modifier.clip(CircleShape).background(c.ground.copy(alpha = 0.72f))
    if (word == null) {
        IconTap(R.drawable.ic_arrow_left, tr("common-back"), nav::back, shape)
        return
    }
    Row(
        shape.heightIn(min = 48.dp).clickable(onClickLabel = tr("common-back"), role = Role.Button, onClick = nav::back)
            .padding(start = 13.dp, end = 18.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        androidx.compose.material3.Icon(painterResource(R.drawable.ic_arrow_left), tr("common-back"), Modifier.size(22.dp), c.text)
        Text(tr(word), style = Type.strong, color = c.text, maxLines = 1)
    }
}

@Composable
internal fun Waiting() {
    // The page's shape before its read lands: the art's room and nothing that moves
    Box(Modifier.fillMaxWidth().heightIn(min = 260.dp).background(Look.colors.surface))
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
    val c = Look.colors
    val insets = LocalPageInsets.current
    Row(
        modifier.padding(bottom = insets.calculateBottomPadding() + 16.dp, start = 16.dp, end = 16.dp)
            .clip(CircleShape).background(c.raised).heightIn(min = 52.dp).padding(start = 20.dp, end = 6.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Text(note.text, Modifier.weight(1f, fill = false), style = Type.body, color = c.text, maxLines = 2)
        val undo = note.undo
        val nav = LocalNav.current
        if (note.settings) {
            QuietButton(tr("action-open-settings"), { onClose(); nav.open(Route.Settings("trackers")) }) // i18n: none
        } else if (undo != null) {
            QuietButton(tr("series-undo"), { onClose(); undo() })
        } else {
            IconTap(R.drawable.ic_x, tr("common-close"), onClose)
        }
    }
}

/** While episodes are being picked to delete: how many, and the one button that does it. */
@Composable
private fun PickBar(show: Show, state: ShowState, modifier: Modifier) {
    val c = Look.colors
    val insets = LocalPageInsets.current
    Row(
        modifier.fillMaxWidth().background(c.surface)
            .padding(bottom = insets.calculateBottomPadding()).padding(horizontal = 16.dp, vertical = 12.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Text(
            tr("phone-series-delete-picked", "count" to state.picked.size),
            Modifier.weight(1f), style = Type.body, color = c.text,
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

internal fun LazyListScope.shelves(show: Show, state: ShowState, open: (Pick) -> Unit) {
    if (show.family) item("family", "shelf") { FamilyShelf(state.model, open) }
    if (show.people.isNotEmpty()) item("people", "shelf") { PeopleShelf(show.people) }
    if (show.recs.isNotEmpty()) item("recs", "shelf") { PickShelf(tr("phone-show-recommendations"), show.recs, open) }
}
