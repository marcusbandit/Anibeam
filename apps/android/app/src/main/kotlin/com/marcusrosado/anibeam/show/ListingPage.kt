package com.marcusrosado.anibeam.show

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Panes
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.stacked
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.flow.distinctUntilChanged

/** A show the library does not have: the same head as one it does, its lists, and what is near it. */
@Composable
fun ListingPage(anilist: Long) {
    val core = LocalCore.current
    val nav = LocalNav.current
    val model = viewModel { ListingModel(core, anilist) }
    val load by model.page.collectAsStateWithLifecycle()
    var over by remember { mutableStateOf<Over?>(null) }
    var scrolled by remember { mutableStateOf(false) }
    val page = (load as? Load.Ready)?.value
    // The library has it after all: its own page, in this one's place
    LaunchedEffect(page?.owned) { page?.owned?.let { nav.swap(Route.Show(it)) } }

    ShowFrame(
        Route.Listing(anilist), page?.title, scrolled, actions = {},
        foot = { model.note?.let { NoteLine(it, model::unsay, Modifier.align(Alignment.BottomCenter)) } },
    ) {
        when {
            page != null -> ListingBody(page, { over = it }, { scrolled = it })
            load is Load.Failed -> Failed((load as Load.Failed).message)
            else -> Waiting()
        }
    }
    if (page != null) {
        when (over) {
            Over.Status -> StatusSheet(page.status, "", { over = null }, model::status)
            Over.Score -> ScoreSheet(page.score, "", { over = null }, model::score)
            else -> Unit
        }
    }
}

@Composable
private fun ListingBody(page: Listing, onOver: (Over) -> Unit, onScrolled: (Boolean) -> Unit) {
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    var unfolded by remember { mutableStateOf(false) }
    val open = remember(nav) { { p: Pick -> nav.open(p.owned?.let { Route.Show(it) } ?: Route.Listing(p.anilist)) } }
    val one = stacked(posture)
    val across = posture.seam?.upright == false
    val list = rememberLazyListState()
    val side = rememberLazyListState()
    val head: LazyListScope.(Dp) -> Unit = { top -> listingHead(page, top, unfolded, { unfolded = !unfolded }, onOver, nav, uri) }
    val shelves: LazyListScope.() -> Unit = {
        if (page.related.isNotEmpty()) item("related", "shelf") { PickShelf(tr("phone-show-related"), page.related, open) }
        if (page.recs.isNotEmpty()) item("recs", "shelf") { PickShelf(tr("phone-show-recommendations"), page.recs, open) }
    }
    // The show on one side, what is near it on the other; held upright, one under the other
    Panes(
        posture, insets, Modifier.fillMaxSize(),
        side = { pad ->
            Box {
                if (!one) {
                    LazyColumn(Modifier.fillMaxSize(), side, PaddingValues(bottom = pad.calculateBottomPadding() + 24.dp)) { head(pad.calculateTopPadding()) }
                }
            }
        },
        main = { pad ->
            val l = LayoutDirection.Ltr
            val lead = if (one || across) 0.dp else pad.calculateTopPadding() + BAR
            LazyColumn(
                Modifier.fillMaxSize().padding(top = lead), list,
                PaddingValues(start = pad.calculateStartPadding(l), end = pad.calculateEndPadding(l), bottom = pad.calculateBottomPadding() + 24.dp),
            ) {
                if (one) head(insets.calculateTopPadding())
                shelves()
            }
        },
    )
    Scrolled(if (one) list else side, onScrolled)
}

@Composable
private fun Scrolled(list: LazyListState, onScrolled: (Boolean) -> Unit) {
    LaunchedEffect(list) {
        snapshotFlow { list.firstVisibleItemIndex > 0 }.distinctUntilChanged().collect(onScrolled)
    }
}

/** The listing's head: art, facts, what to do, and what it is about. */
private fun LazyListScope.listingHead(
    page: Listing,
    top: Dp,
    unfolded: Boolean,
    onUnfold: () -> Unit,
    onOver: (Over) -> Unit,
    nav: Nav,
    uri: UriHandler,
) {
    item("art", "art") {
        Art(if (page.reading) tr("show-reading-anilist") else page.title, page.also, page.poster, page.backdrop, page.logo, top)
    }
    item("facts", "facts") { ListingFacts(page) }
    item("act", "play") {
        Row(Modifier.fillMaxWidth().padding(horizontal = SIDE, vertical = 16.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            MainButton(tr("show-get-episodes"), { nav.open(Route.Downloads(page.query)) }, Modifier.weight(1f).heightIn(min = 56.dp), R.drawable.ic_download)
            page.trailer?.let { t -> QuietButton(tr("show-trailer"), { uri.openUri(t) }, Modifier.heightIn(min = 56.dp), R.drawable.ic_play) }
        }
    }
    item("track", "track") {
        FlowRow(Modifier.fillMaxWidth().padding(horizontal = SIDE), Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Pill(page.status?.let { tr(it.word) } ?: tr("phone-show-add-to-list"), page.status != null, { onOver(Over.Status) })
            Pill(page.score?.let { tr("phone-show-your-score", "score" to score(it)) } ?: tr("show-rate"), page.score != null, { onOver(Over.Score) })
            page.site?.let { s -> Pill(tr("series-open-anilist"), false, { uri.openUri(s) }, icon = R.drawable.ic_external_link) }
        }
    }
    item("about", "about") { About(page.synopsis, page.genres, page.tags, page.also, unfolded, onUnfold) }
}
