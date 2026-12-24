package com.marcusrosado.anibeam.show

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.Empty
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.parts.SheetRow
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
import kotlin.math.roundToInt

/** The longest note a tracker takes, as the desktop holds it. */
private const val NOTE_LIMIT = 2000

private val PAD = Modifier.padding(horizontal = 24.dp)

/** Whatever is open over the Show page. */
@Composable
internal fun ShowSheets(show: Show, state: ShowState) {
    val close = { state.over = null }
    val model = state.model
    when (val over = state.over) {
        null -> Unit
        Over.Status -> StatusSheet(show.track.status, show.track.home, close) { model.status(it) }
        Over.Score -> ScoreSheet(show.track.score, show.track.home, close, model::score)
        Over.Notes -> NotesSheet(show.track.notes, close, model::notes)
        Over.More -> MoreSheet(show, state, close)
        Over.Match -> MatchSheet(show, model, close)
        Over.Count -> CountSheet(show.countSet, close, model::count)
        is Over.Episode -> EpisodeSheet(show, state, over.index, close)
    }
}

/** The list a show is on, one of six, where it goes said under them. */
@Composable
internal fun StatusSheet(now: Status?, home: String, onClose: () -> Unit, onPick: (Status) -> Unit) {
    Sheet(onClose) {
        Status.entries.forEach { s ->
            SheetRow(tr(s.word), { if (s != now) onPick(s); onClose() }, on = s == now)
        }
        if (home.isNotEmpty()) Text(home, PAD.padding(top = 8.dp), style = Type.ledger, color = Look.colors.dim)
    }
}

/** A score out of ten, a tenth at a time. */
@Composable
internal fun ScoreSheet(now: Double?, home: String, onClose: () -> Unit, onSave: (Double?) -> Unit) {
    val c = Look.colors
    var tenths by remember { mutableDoubleStateOf(((now ?: 8.0) * 10).roundToInt().toDouble()) }
    Sheet(onClose, tr("show-rate")) {
        Row(PAD.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            IconTap(R.drawable.ic_chevron_down, "-0.1", { tenths = (tenths - 1).coerceAtLeast(0.0) })
            Text(
                score(tenths / 10), Modifier.weight(1f), style = Type.page, color = c.text,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
            IconTap(R.drawable.ic_chevron_right, "+0.1", { tenths = (tenths + 1).coerceAtMost(100.0) })
        }
        Slider(
            tenths.toFloat(), { tenths = it.roundToInt().toDouble() }, PAD.fillMaxWidth(), valueRange = 0f..100f,
            colors = SliderDefaults.colors(thumbColor = c.accent, activeTrackColor = c.accent, inactiveTrackColor = c.raised),
        )
        if (home.isNotEmpty()) Text(home, PAD, style = Type.ledger, color = c.dim)
        Row(PAD.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(12.dp, Alignment.End)) {
            if (now != null) QuietButton(tr("action-clear"), { onSave(null); onClose() })
            MainButton(tr("common-save"), { onSave(tenths / 10); onClose() })
        }
    }
}

@Composable
private fun NotesSheet(now: String, onClose: () -> Unit, onSave: (String) -> Unit) {
    var text by rememberSaveable { mutableStateOf(now) }
    val over = text.length - NOTE_LIMIT
    Sheet(onClose, tr("show-notes-title")) {
        OutlinedTextField(
            text, { text = it }, PAD.fillMaxWidth().heightIn(min = 160.dp),
            placeholder = { Text(tr("show-notes-placeholder"), style = Type.body) },
            textStyle = Type.body,
        )
        if (over > 0) Text(tr("show-notes-over", "count" to over), PAD.padding(top = 8.dp), style = Type.ledger, color = Look.colors.red)
        Row(PAD.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(12.dp, Alignment.End)) {
            QuietButton(tr("common-cancel"), onClose)
            if (over <= 0 && text != now) MainButton(tr("common-save"), { onSave(text.trim()); onClose() })
        }
    }
}

/** Everything else to do with the show: kept out of the way of watching it. */
@Composable
private fun MoreSheet(show: Show, state: ShowState, onClose: () -> Unit) {
    val nav = LocalNav.current
    val uri = LocalUriHandler.current
    val model = state.model
    var forgetting by remember { mutableStateOf(false) }
    Sheet(onClose) {
        if (!show.far && !show.film) SheetRow(tr("series-get-episodes"), { onClose(); nav.open(Route.Downloads(show.query)) })
        val site = show.anilist?.let { "https://anilist.co/anime/$it" } ?: show.site // i18n: none
        if (site != null) SheetRow(tr("series-open-anilist"), { onClose(); uri.openUri(site) })
        if (!show.far) {
            if (!show.film) SheetRow(tr("series-fix-schedule"), { state.over = Over.Count })
            SheetRow(tr(if (show.matched) "series-fix-match" else "series-find-match"), { state.over = Over.Match })
            if (show.matched) SheetRow(tr("match-refresh"), { onClose(); model.refresh() })
            SheetRow(tr("series-fix-rescan-folder"), { onClose(); model.rescan() })
        }
        if (show.logo != null || show.also.isNotEmpty()) {
            SheetRow(tr(if (show.logo != null) "series-show-title-text" else "series-show-logo"), { onClose(); model.logo(show.logo == null) })
        }
        if (!show.far) SheetRow(tr(if (show.hidden) "series-unhide" else "series-hide"), { onClose(); model.hide(!show.hidden, show.title) })
        if (!show.far && show.files.isNotEmpty()) {
            SheetRow(tr("series-delete-episodes"), { onClose(); state.picking = true }, danger = true)
        }
        if (show.missing) {
            SheetRow(tr(if (forgetting) "metadata-forget-armed" else "show-forget"), {
                if (forgetting) {
                    onClose()
                    model.forget(nav::back)
                } else {
                    forgetting = true
                }
            }, danger = true)
        }
    }
}

/** Which show on AniList or TVmaze this folder is. */
@Composable
private fun MatchSheet(show: Show, model: ShowModel, onClose: () -> Unit) {
    val c = Look.colors
    var provider by rememberSaveable { mutableStateOf("Anilist") } // i18n: none
    var query by rememberSaveable { mutableStateOf(show.query) }
    var clearing by remember { mutableStateOf(false) }
    val hits by model.hits.collectAsStateWithLifecycle()
    Sheet(onClose, tr("phone-match-title")) {
        Row(PAD, Arrangement.spacedBy(8.dp)) {
            Pill(tr("tracker-anilist"), provider == "Anilist", { provider = "Anilist"; model.search(provider, query) }) // i18n: none
            Pill(tr("match-tvmaze"), provider == "Tvmaze", { provider = "Tvmaze"; model.search(provider, query) }) // i18n: none
        }
        OutlinedTextField(
            query, { query = it }, PAD.fillMaxWidth().padding(top = 12.dp),
            singleLine = true, textStyle = Type.body,
            placeholder = { Text(tr(if (provider == "Anilist") "match-search-anilist" else "match-search-tvmaze"), style = Type.body) }, // i18n: none
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { model.search(provider, query) }),
        )
        when (val now = hits) {
            null -> Unit
            Load.Waiting -> Text(tr("match-looking-up"), PAD.padding(vertical = 16.dp), style = Type.body, color = c.dim)
            is Load.Failed -> Empty(now.message)
            is Load.Ready -> {
                if (now.value.isEmpty()) {
                    Text(tr("match-none", "name" to tr(if (provider == "Anilist") "tracker-anilist" else "match-tvmaze")), PAD.padding(vertical = 16.dp), style = Type.body, color = c.dim) // i18n: none
                }
                now.value.forEach { hit ->
                    val line = listOfNotNull(hit.format?.let { formatWord(it) }, hit.year?.toString(), hit.episodes?.let { tr("count-episodes", "count" to it) })
                    SheetRow(listOf(hit.title, line.joinToString(", ")).filter { it.isNotEmpty() }.joinToString("\n"), {
                        model.applyMatch(hit)
                        onClose()
                    })
                }
            }
        }
        if (show.matched) {
            SheetRow(tr(if (clearing) "match-clear-it" else "phone-match-clear"), {
                if (clearing) {
                    model.clearMatch()
                    onClose()
                } else {
                    clearing = true
                }
            }, danger = true)
            if (clearing) Text(tr("match-clear-warning"), PAD, style = Type.ledger, color = c.dim)
        }
    }
}

private fun formatWord(format: String) = when (format) {
    "TV" -> tr("show-format-tv") // i18n: none
    "TV_SHORT" -> tr("show-format-tv-short") // i18n: none
    "OVA" -> tr("show-format-ova") // i18n: none
    "ONA" -> tr("show-format-ona") // i18n: none
    "SPECIAL" -> tr("show-format-special") // i18n: none
    "MOVIE" -> tr("show-format-film") // i18n: none
    "MUSIC" -> tr("match-format-music") // i18n: none
    else -> format.lowercase().replaceFirstChar { it.uppercase() }.replace('_', ' ')
}

/** The episode count, set by hand when the record has none or the wrong one. */
@Composable
private fun CountSheet(now: Int?, onClose: () -> Unit, onSave: (Int?) -> Unit) {
    var text by rememberSaveable { mutableStateOf(now?.toString().orEmpty()) }
    val count = text.toIntOrNull()?.takeIf { it in 1..9999 }
    Sheet(onClose, tr("schedule-title")) {
        OutlinedTextField(
            text, { t -> text = t.filter(Char::isDigit).take(4) }, PAD.fillMaxWidth(),
            singleLine = true, textStyle = Type.body,
            label = { Text(tr("schedule-last-episode"), style = Type.ledger) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
        )
        Row(PAD.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(12.dp, Alignment.End)) {
            if (now != null) QuietButton(tr("action-clear"), { onSave(null); onClose() })
            if (count != null && count != now) MainButton(tr("common-save"), { onSave(count); onClose() })
        }
    }
}

/** One episode held: play a release of it, mark from it, get it, delete it, and what it is about. */
@Composable
private fun EpisodeSheet(show: Show, state: ShowState, index: Int, onClose: () -> Unit) {
    val nav = LocalNav.current
    val row = state.model.windows.row(index) ?: return onClose()
    val c = Look.colors
    Sheet(onClose, row.title) {
        val line = listOfNotNull(row.n.takeIf { it.isNotEmpty() }, row.at.takeIf { it > 0 }?.let { day(it, row.k == "u", row.guess) }, row.on.takeIf { it.isNotEmpty() })
        if (line.isNotEmpty()) Text(line.joinToString("  "), PAD, style = Type.ledger, color = c.dim)
        row.about?.let { Text(it, PAD.padding(vertical = 8.dp), style = Type.body, color = c.text) }
        if (row.versions.size > 1) {
            Text(tr("series-versions", "count" to row.versions.size), PAD.padding(top = 8.dp), style = Type.strong, color = c.text)
            row.versions.forEach { v -> SheetRow(v.label, { onClose(); nav.open(Route.Player(v.file)) }, R.drawable.ic_play, on = v.file == row.file) }
        } else if (row.playable) {
            SheetRow(tr("action-play"), { onClose(); nav.open(Route.Player(row.file)) }, R.drawable.ic_play)
        }
        if (row.mark != null && !show.far) {
            SheetRow(tr(if (row.seen) "frame-mark-unwatched" else "frame-mark-watched"), {
                onClose()
                state.model.mark(row, show.track.watched)
            }, R.drawable.ic_check)
        }
        if (row.k == "a" && !show.far) SheetRow(tr("episode-row-get"), { onClose(); nav.open(Route.Downloads(show.query)) })
        if (row.playable && !row.far && !show.far) {
            SheetRow(tr("action-delete"), { onClose(); state.model.delete(listOf(row.file)) }, danger = true)
        }
    }
}
