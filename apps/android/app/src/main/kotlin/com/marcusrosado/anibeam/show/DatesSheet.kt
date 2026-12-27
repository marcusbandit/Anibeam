package com.marcusrosado.anibeam.show

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.Pill
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.parts.Sheet
import com.marcusrosado.anibeam.ui.theme.marks
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.delay

/**
 * Episodes and dates: every episode a tile with its date, tap some, then date them, end the
 * season there or clear them; or paste a release list. The draft is in Rust (`show-dates`).
 */
@Composable
internal fun DatesSheet(model: ShowModel, onClose: () -> Unit, onSaved: () -> Unit = onClose) {
    val c = MaterialTheme.colorScheme
    val now by model.dates.collectAsStateWithLifecycle()
    val saving by model.savingDates.collectAsStateWithLifecycle()
    var typed by rememberSaveable { mutableStateOf("") }
    var pasting by rememberSaveable { mutableStateOf(false) }
    var paste by rememberSaveable { mutableStateOf("") }
    var calendar by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) { model.dates("open") }
    // What is typed and pasted is read as it settles, by the same rules as the desktop
    LaunchedEffect(typed) {
        delay(250)
        model.dates("typed", text = typed)
    }
    // Once the picked tiles are dated or let go, the field starts empty for the next ones
    LaunchedEffect(now?.picked) { if (now?.picked == 0) typed = "" }
    LaunchedEffect(paste) {
        if (paste.isBlank()) return@LaunchedEffect
        delay(400)
        model.dates("paste", text = paste)
    }
    Sheet(onClose, tr("dates-title")) {
        val d = now ?: return@Sheet
        if (d.line.isNotEmpty()) Text(d.line, PAD.padding(bottom = 8.dp), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
        Row(PAD.fillMaxWidth().padding(bottom = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Pill(tr("dates-run"), d.run, { model.dates("run") })
            Pill(tr(if (pasting) "dates-paste-done" else "dates-paste-open"), pasting, { pasting = !pasting })
        }
        if (pasting) {
            OutlinedTextField(
                paste, { paste = it }, PAD.fillMaxWidth().heightIn(min = 120.dp).padding(bottom = 12.dp),
                shape = MaterialTheme.shapes.large,
            )
        }
        FlowRow(PAD.fillMaxWidth(), Arrangement.spacedBy(6.dp), Arrangement.spacedBy(6.dp)) {
            d.tiles.forEach { tile -> DateTile(tile) { model.dates("tap", ep = tile.ep) } }
            if (d.more) {
                Card({ model.dates("more") }, Modifier.size(TILE_W, TILE_H), shape = MaterialTheme.shapes.medium) {
                    Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
                        Icon(painterResource(R.drawable.ic_plus), tr("series-more"), Modifier.size(20.dp))
                    }
                }
            }
        }
        if (d.picked > 0) {
            Text(d.pickedWord, PAD.padding(top = 16.dp, bottom = 8.dp), style = MaterialTheme.typography.titleSmall, color = c.onSurface)
            OutlinedTextField(
                typed, { typed = it }, PAD.fillMaxWidth(),
                singleLine = true,
                shape = MaterialTheme.shapes.large,
                placeholder = { Text(tr("dates-field-hint"), maxLines = 1) },
                trailingIcon = { IconTap(R.drawable.ic_calendar, tr("cal-title"), { calendar = true }) },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { if (typed.isNotBlank()) model.dates("set", text = typed) }),
            )
            FlowRow(PAD.fillMaxWidth().padding(top = 10.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
                if (typed.isNotBlank()) MainButton(tr("dates-set"), { model.dates("set", text = typed) })
                QuietButton(tr("dates-no-date"), { model.dates("no-date"); typed = "" })
                if (d.picked > 1) Pill(tr("dates-weekly"), d.weekly, { model.dates("weekly") })
                if (d.picked == 1) QuietButton(tr(if (d.isLast) "dates-not-last" else "dates-last"), { model.dates("last") })
                if (d.canClear) QuietButton(tr("dates-clear"), { model.dates("clear") })
            }
        }
        if (d.summary.isNotEmpty()) Text(d.summary, PAD.padding(top = 16.dp), style = MaterialTheme.typography.bodyMedium, color = c.onSurfaceVariant)
        d.error?.let { Text(it, PAD.padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium, color = c.error) }
        SheetButtons {
            QuietButton(tr("dates-cancel"), onClose)
            if (saving) MainButton(tr("dates-saving"), {}, enabled = false)
            else if (d.dirty) MainButton(tr("dates-save"), { model.dates("save", onSaved = onSaved) })
        }
    }
    if (calendar) {
        Calendar({ calendar = false }) { picked ->
            calendar = false
            typed = picked
            model.dates("set", text = picked)
        }
    }
}

/** A day picked on Material's calendar, said the way the sheet's parser reads a date: "8 Jan 2027". */
@Composable
private fun Calendar(onClose: () -> Unit, onPick: (String) -> Unit) {
    val state = rememberDatePickerState()
    DatePickerDialog(
        onDismissRequest = onClose,
        confirmButton = {
            TextButton(
                {
                    val at = state.selectedDateMillis ?: return@TextButton onClose()
                    // The picker's day is at midnight UTC, and the parser's words are English
                    onPick(DAY.format(Instant.ofEpochMilli(at).atZone(ZoneOffset.UTC)))
                },
                enabled = state.selectedDateMillis != null,
            ) { Text(tr("dates-set")) }
        },
        dismissButton = { TextButton(onClose) { Text(tr("common-cancel")) } },
    ) { DatePicker(state) }
}

private val DAY = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH) // i18n: none

private val TILE_W = 64.dp
private val TILE_H = 52.dp

@Composable
private fun DateTile(tile: Tile, onTap: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val fill = when (tile.kind) {
        1 -> c.primary.copy(alpha = 0.22f)
        2 -> MaterialTheme.marks.blue.copy(alpha = 0.22f)
        3 -> MaterialTheme.marks.yellow.copy(alpha = 0.22f)
        4 -> c.outline.copy(alpha = 0.22f)
        else -> c.surfaceContainerHighest
    }
    Card(
        onTap,
        Modifier.size(TILE_W, TILE_H).alpha(if (tile.past) 0.4f else 1f).semantics(mergeDescendants = true) { selected = tile.picked },
        shape = MaterialTheme.shapes.medium,
        colors = CardDefaults.cardColors(containerColor = fill),
        border = if (tile.picked) BorderStroke(2.dp, c.primary) else null,
    ) {
        Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
            Text(tile.ep.toString(), style = MaterialTheme.typography.titleSmall, color = if (tile.out) c.onSurfaceVariant else c.onSurface, maxLines = 1)
            if (tile.date.isNotEmpty()) {
                Text(tile.date, style = MaterialTheme.typography.bodySmall, color = if (tile.end) c.primary else c.onSurfaceVariant, maxLines = 1)
            }
        }
    }
}
