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
import androidx.compose.runtime.LaunchedEffect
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
        Over.Notes -> NotesSheet(show.track.notes, show.track.sites, close, model::notes)
        Over.More -> MoreSheet(show, state, close)
        Over.Match -> MatchSheet(show, model, close)
        Over.Count -> CountSheet(show.countSet, close, model::count)
        Over.Fix -> {
            val fix = show.fix
            // A fix that went away while open closes its sheet, so the next one waits for a tap
            if (fix != null) FixSheet(fix, close) { model.fix(fix) } else LaunchedEffect(Unit) { close() }
        }
        is Over.Episode -> EpisodeSheet(show, state, over.row, close)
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
private fun NotesSheet(now: String, sites: String, onClose: () -> Unit, onSave: (String) -> Unit) {
    var text by rememberSaveable { mutableStateOf(now) }
    val over = text.length - NOTE_LIMIT
    Sheet(onClose, tr("show-notes-title")) {
        OutlinedTextField(
            text, { text = it }, PAD.fillMaxWidth().heightIn(min = 160.dp),
            textStyle = Type.body,
        )
        // Where the words go: the tracker the show is on, not this phone
        Text(
            when {
                over > 0 -> tr("show-notes-over", "count" to over)
                sites.isNotEmpty() -> tr("show-notes-saved-to", "sites" to sites)
                else -> tr("show-notes-saved-to-tracker")
            },
            PAD.padding(top = 8.dp), style = Type.ledger, color = if (over > 0) Look.colors.red else Look.colors.dim,
        )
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
        show.anilist?.let { id -> SheetRow(tr("series-open-anilist"), { onClose(); uri.openUri("https://anilist.co/anime/$id") }) } // i18n: none
        if (!show.far) {
            if (!show.film) SheetRow(tr("series-fix-schedule"), { state.over = Over.Count })
            SheetRow(tr(if (show.matched) "series-fix-match" else "series-find-match"), { state.over = Over.Match })
            if (show.matched) SheetRow(tr("match-refresh"), { onClose(); model.refresh() })
            SheetRow(tr("series-fix-rescan-folder"), { onClose(); model.rescan() })
        }
        if (show.logos) {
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

/** Which show this folder is: a search, a pasted link, or the automatic match run again. */
@Composable
private fun MatchSheet(show: Show, model: ShowModel, onClose: () -> Unit) {
    val c = Look.colors
    val providers = show.providers.ifEmpty { listOf("Anilist", "Tvmaze") } // i18n: none
    var provider by rememberSaveable { mutableStateOf(show.provider?.takeIf { it in providers } ?: providers.first()) }
    var query by rememberSaveable { mutableStateOf(show.query) }
    var url by rememberSaveable { mutableStateOf("") }
    var clearing by remember { mutableStateOf(false) }
    val hits by model.hits.collectAsStateWithLifecycle()
    val link by model.link.collectAsStateWithLifecycle()
    // It searches at once on open, from the show's name or its folder's
    LaunchedEffect(Unit) {
        model.forgetLookups()
        model.search(provider, query)
    }
    Sheet(onClose, tr("phone-match-title")) {
        if (show.matchedOn.isNotEmpty()) Text(show.matchedOn, PAD.padding(bottom = 8.dp), style = Type.ledger, color = c.dim)
        if (providers.size > 1) {
            Row(PAD, Arrangement.spacedBy(8.dp)) {
                providers.forEach { p ->
                    Pill(providerWord(p), provider == p, {
                        if (provider != p) {
                            provider = p
                            model.search(p, query)
                        }
                    })
                }
            }
        }
        OutlinedTextField(
            query, { query = it }, PAD.fillMaxWidth().padding(top = 12.dp),
            singleLine = true, textStyle = Type.body,
            placeholder = { Text(tr(
                    when (provider) {
                        "Tvmaze" -> "match-search-tvmaze" // i18n: none
                        "Tmdb" -> "match-search-tmdb" // i18n: none
                        else -> "match-search-anilist" // i18n: none
                    },
                ), style = Type.body) },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { model.search(provider, query) }),
        )
        val name = providerWord(provider)
        when (val now = hits) {
            null -> Unit
            Load.Waiting -> Text(tr("phone-match-searching", "name" to name), PAD.padding(vertical = 16.dp), style = Type.body, color = c.dim)
            is Load.Failed -> Row(PAD.fillMaxWidth().padding(vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(now.message, Modifier.weight(1f), style = Type.body, color = c.text)
                QuietButton(tr("common-retry"), { model.search(provider, query) })
            }
            is Load.Ready -> {
                if (now.value.isEmpty()) Text(tr("match-none", "name" to name), PAD.padding(vertical = 16.dp), style = Type.body, color = c.dim)
                now.value.forEach { hit ->
                    val line = listOfNotNull(
                        hit.alt?.takeIf { it.isNotBlank() && it != hit.title },
                        listOfNotNull(hit.year?.toString(), hit.format?.let { formatWord(it) }, hit.episodes?.let { tr("common-episodes", "count" to it) })
                            .joinToString(", ").takeIf { it.isNotEmpty() },
                    )
                    SheetRow((listOf(hit.title) + line).joinToString("\n"), {
                        model.applyMatch(hit)
                        onClose()
                    })
                }
            }
        }
        // A link from any of the sites, looked up, then applied
        Row(PAD.fillMaxWidth().padding(top = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            OutlinedTextField(
                url, { url = it }, Modifier.weight(1f),
                singleLine = true, textStyle = Type.body,
                placeholder = { Text(tr(
                        when (provider) {
                            "Tvmaze" -> "match-paste-tvmaze" // i18n: none
                            "Tmdb" -> "match-paste-tmdb" // i18n: none
                            else -> "match-paste-anilist" // i18n: none
                        },
                    ), style = Type.body) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { model.resolve(url) }),
            )
            QuietButton(tr("phone-match-look-up"), { model.resolve(url) })
        }
        when (val now = link) {
            null -> Unit
            Load.Waiting -> Text(tr("match-looking-up"), PAD.padding(vertical = 12.dp), style = Type.body, color = c.dim)
            is Load.Failed -> Row(PAD.fillMaxWidth().padding(vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(now.message, Modifier.weight(1f), style = Type.body, color = c.text)
                QuietButton(tr("common-retry"), { model.resolve(url) })
            }
            is Load.Ready -> Row(PAD.fillMaxWidth().padding(vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(now.value.text, Modifier.weight(1f), style = Type.body, color = c.text)
                MainButton(tr("match-apply"), { model.applyTarget(now.value.target); onClose() })
            }
        }
        SheetRow(tr("match-look-up-all"), { model.autoMatch(); onClose() })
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

/** A quick fix looked over before it applies: each file, what it reads as now, and what it will. */
@Composable
private fun FixSheet(fix: Fix, onClose: () -> Unit, onApply: () -> Unit) {
    val c = Look.colors
    Sheet(onClose, tr("series-quick-fix")) {
        Text(fix.text, PAD.padding(bottom = 8.dp), style = Type.body, color = c.text)
        fix.lines.forEach { line ->
            Column(PAD.fillMaxWidth().padding(vertical = 8.dp), Arrangement.spacedBy(2.dp)) {
                Text(line.name, style = Type.strong, color = c.text, maxLines = 2)
                if (line.now.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(tr("fix-column-reads-as"), style = Type.ledger, color = c.dim)
                        Text(line.now, style = Type.ledger, color = c.text)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(tr("fix-column-should-be"), style = Type.ledger, color = c.dim)
                    Text(line.then, style = Type.ledger, color = c.accentInk)
                }
            }
        }
        Row(PAD.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(12.dp, Alignment.End)) {
            QuietButton(tr("common-cancel"), onClose)
            MainButton(tr("fix-apply-count", "count" to fix.lines.size), { onApply(); onClose() })
        }
    }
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
private fun EpisodeSheet(show: Show, state: ShowState, row: Row, onClose: () -> Unit) {
    val nav = LocalNav.current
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
                state.model.mark(row, show.before)
            }, R.drawable.ic_check)
        }
        if (row.k == "a" && !show.far) SheetRow(tr("episode-row-get"), { onClose(); nav.open(Route.Downloads(show.query)) })
        if (row.playable && !row.far && !show.far) {
            SheetRow(tr("action-delete"), { onClose(); state.model.delete(listOf(row.file)) }, danger = true)
        }
    }
}
