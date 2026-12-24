package com.marcusrosado.anibeam.show

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Look

/** A show the library does not have: the same head as one it does, its lists, and what is near it. */
@Composable
fun ListingPage(anilist: Long) {
    val core = LocalCore.current
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    val model = viewModel { ListingModel(core, anilist) }
    val load by model.page.collectAsStateWithLifecycle()
    val insets = LocalPageInsets.current
    var over by remember { mutableStateOf<Over?>(null) }
    var unfolded by remember { mutableStateOf(false) }
    val page = (load as? Load.Ready)?.value
    // The library has it after all: its own page, in this one's place
    LaunchedEffect(page?.owned) { page?.owned?.let { nav.swap(Route.Show(it)) } }
    val open = remember(nav) { { p: Pick -> nav.open(p.owned?.let { Route.Show(it) } ?: Route.Listing(p.anilist)) } }

    Box(Modifier.fillMaxSize().background(Look.colors.ground)) {
        when {
            page != null -> {
                val head: LazyListScope.(Dp) -> Unit = { top -> listingHead(page, top, unfolded, { unfolded = !unfolded }, { over = it }, nav, uri) }
                val shelves: LazyListScope.() -> Unit = {
                    if (page.because.isNotEmpty() || page.hidden != null) {
                        item("because", "shelf") {
                            PickShelf(tr("show-because-you-watched"), page.because, open) {
                                page.hidden?.let { Ledger(listOf(it)) }
                            }
                        }
                    }
                    if (page.related.isNotEmpty()) item("related", "shelf") { PickShelf(tr("phone-show-related"), page.related, open) }
                    if (page.recs.isNotEmpty()) item("recs", "shelf") { PickShelf(tr("phone-show-recommendations"), page.recs, open) }
                }
                val posture = LocalPosture.current
                if (!(posture.wide || posture.page >= 640.dp)) {
                    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = insets.calculateBottomPadding() + 24.dp)) {
                        head(insets.calculateTopPadding())
                        shelves()
                    }
                } else {
                    // Unfolded: the show on one side, what is near it on the other
                    Panes(
                        first = { top, bottom -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = bottom + 24.dp)) { head(top) } },
                        second = { top, bottom ->
                            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = top + 8.dp, bottom = bottom + 24.dp)) { shelves() }
                        },
                    )
                }
            }
            load is Load.Failed -> Failed((load as Load.Failed).message)
            else -> Waiting()
        }
        Row(Modifier.fillMaxWidth().padding(top = insets.calculateTopPadding()).padding(8.dp)) {
            BackTo(Route.Listing(anilist))
        }
        model.note?.let { NoteLine(it, model::unsay, Modifier.align(Alignment.BottomCenter)) }
    }
    if (page != null) {
        when (over) {
            Over.Status -> StatusSheet(page.status, "", { over = null }, model::status)
            Over.Score -> ScoreSheet(page.score, "", { over = null }, model::score)
            else -> Unit
        }
    }
}

/** The listing's head: art, facts, what to do, and what it is about. */
private fun LazyListScope.listingHead(
    page: Listing,
    top: Dp,
    unfolded: Boolean,
    onUnfold: () -> Unit,
    onOver: (Over) -> Unit,
    nav: com.marcusrosado.anibeam.ui.shell.Nav,
    uri: androidx.compose.ui.platform.UriHandler,
) {
    item("art", "art") {
        Art(if (page.reading) tr("show-reading-anilist") else page.title, page.also, page.poster, page.backdrop, page.logo, top)
    }
    item("facts", "facts") {
        Column(Modifier.padding(top = 12.dp), Arrangement.spacedBy(6.dp)) {
            Ledger(page.facts)
            Ledger(page.scores)
            page.forecast?.let { Ledger(listOf(it), Look.colors.accentInk) }
            Ledger(listOf(tr("show-not-in-library")))
        }
    }
    item("act", "play") {
        Row(Modifier.fillMaxWidth().padding(16.dp), Arrangement.spacedBy(12.dp)) {
            MainButton(tr("show-get-episodes"), { nav.open(Route.Downloads(page.query)) }, Modifier.weight(1f), R.drawable.ic_download)
            page.trailer?.let { t -> QuietButton(tr("show-trailer"), { uri.openUri(t) }) }
        }
    }
    item("track", "track") {
        FlowRow(Modifier.fillMaxWidth().padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
            Pill(page.status?.let { tr(it.word) } ?: tr("phone-show-add-to-list"), page.status != null, { onOver(Over.Status) })
            Pill(page.score?.let { tr("phone-show-your-score", "score" to score(it)) } ?: tr("show-rate"), page.score != null, { onOver(Over.Score) })
            page.site?.let { s -> Pill(tr("series-open-anilist"), false, { uri.openUri(s) }) }
        }
    }
    item("about", "about") { About(page.synopsis, page.genres, page.tags, page.also, unfolded, onUnfold) }
}
