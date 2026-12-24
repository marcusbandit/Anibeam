package com.marcusrosado.anibeam.show

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.Load
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.ui.parts.IconTap
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.theme.Corner
import com.marcusrosado.anibeam.ui.theme.Look
import com.marcusrosado.anibeam.ui.theme.Type
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** The words of the six kinds a file reads as, in the order of `Edit.kind`. */
private val KIND_WORDS = listOf("fix-kind-episode", "fix-kind-opening", "fix-kind-ending", "fix-kind-preview", "fix-kind-special", "fix-kind-other")

/** The core's `ExtraKind` by `Edit.kind`, the episode's slot empty. */
private val EXTRA_KINDS = listOf("", "Op", "Ed", "Pv", "Sp", "Other") // i18n: none

/** One row's controls as edited; [undo] hands the file back to its name's reading. */
@Immutable
private data class Typed(val kind: Int, val number: String, val season: Int?, val undo: Boolean = false)

private fun Edit.typed() = Typed(kind, number, season)

private val EPISODE = Regex("""^\d{1,5}(\.\d+)?$""")
private val INDEX = Regex("""^\d{1,5}$""")

/** The reading a row's controls say, or null when they cannot say one yet. */
private fun readingOf(t: Typed): JsonElement? {
    val text = t.number.trim()
    if (t.kind == 0) {
        val n = text.takeIf { EPISODE.matches(it) }?.toDoubleOrNull()?.takeIf { it <= 10_000 } ?: return null
        return buildJsonObject {
            put("Episode", buildJsonObject {
                put("number", n)
                if (t.season == null) put("season", JsonNull) else put("season", t.season)
            })
        }
    }
    if (text.isNotEmpty() && (!INDEX.matches(text) || text.toInt() > 10_000)) return null
    return buildJsonObject {
        put("Extra", buildJsonObject {
            put("kind", EXTRA_KINDS[t.kind])
            if (text.isEmpty()) put("index", JsonNull) else put("index", text.toInt())
        })
    }
}

/** Whether [t] reads the file as it already reads. */
private fun same(t: Typed, now: Edit): Boolean {
    if (t.kind != now.kind) return false
    return if (t.kind == 0) t.number.trim().toDoubleOrNull() == now.number.toDoubleOrNull() && t.season == now.season
    else t.number.trim() == now.number
}

/**
 * The quick fix editor: every file of the series, what it reads as, and controls to say what
 * it is. Opened from the fix banner it comes filled in with the suggestion; from Files the
 * suggestion waits behind Fill in. Leaving with fixes not applied asks once.
 */
@Composable
internal fun FixEditor(model: ShowModel, fill: Boolean, onClose: () -> Unit) {
    val c = Look.colors
    val insets = LocalPageInsets.current
    val posture = LocalPosture.current
    val files by model.files
    val edits = remember { mutableStateMapOf<Long, Typed>() }
    var confirming by remember { mutableStateOf(false) }
    var applying by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { model.readFiles() }
    val ready = (files as? Load.Ready)?.value
    LaunchedEffect(ready, fill) {
        if (fill && ready != null && edits.isEmpty()) ready.suggested.forEach { edits[it.file] = it.typed() }
    }
    val rows = ready?.rows.orEmpty()
    val changes = rows.mapNotNull { row ->
        val t = edits[row.file] ?: return@mapNotNull null
        when {
            t.undo -> if (row.fixed) row.file to JsonNull else null
            else -> readingOf(t)?.takeIf { !same(t, row.now) }?.let { row.file to it }
        }
    }
    val invalid = rows.any { row -> edits[row.file]?.let { !it.undo && readingOf(it) == null } == true }
    val filled = ready != null && ready.suggested.isNotEmpty() && ready.suggested.all { s -> edits[s.file]?.let { !it.undo && same(it, s) } == true }
    val leave = { if (changes.isNotEmpty() && !applying && !confirming) confirming = true else onClose() }
    BackHandler(onBack = leave)

    // On a bent screen it keeps to one half, as a sheet does
    val seam = posture.seam
    val half = when {
        seam == null -> Modifier
        seam.upright -> Modifier.padding(start = seam.to)
        else -> Modifier.padding(top = seam.to)
    }
    Column(Modifier.fillMaxSize().background(c.ground).then(half).padding(top = if (seam != null && !seam.upright) 0.dp else insets.calculateTopPadding())) {
        Row(Modifier.fillMaxWidth().padding(start = 8.dp, end = 16.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            IconTap(R.drawable.ic_x, tr("common-close"), leave)
            Text(tr("fix-title"), Modifier.weight(1f).padding(start = 8.dp), style = Type.section, color = c.text)
            if (ready != null && ready.suggested.isNotEmpty()) {
                QuietButton(tr(if (filled) "fix-filled-in" else "fix-fill-in"), { ready.suggested.forEach { edits[it.file] = it.typed() } })
            }
        }
        when (val f = files) {
            is Load.Failed -> Text(f.message, Modifier.padding(24.dp), style = Type.body, color = c.text)
            Load.Waiting, null -> Unit
            is Load.Ready -> LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(vertical = 8.dp)) {
                items(f.value.rows, key = { it.file }) { row ->
                    FileLine(row, edits[row.file] ?: row.now.typed(), edits.containsKey(row.file)) { t ->
                        if (t == null) edits.remove(row.file) else edits[row.file] = t
                        confirming = false
                    }
                }
            }
        }
        Column(Modifier.fillMaxWidth().background(c.surface).padding(bottom = insets.calculateBottomPadding()).padding(16.dp), Arrangement.spacedBy(8.dp)) {
            val line = when {
                confirming -> tr("fix-close-unapplied", "count" to changes.size)
                invalid -> tr("fix-number-invalid")
                else -> error
            }
            line?.let { Text(it, style = Type.body, color = if (confirming) c.text else c.red) }
            FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp, Alignment.End), Arrangement.spacedBy(8.dp)) {
                if (confirming) {
                    QuietButton(tr("fix-keep-editing"), { confirming = false })
                    QuietButton(tr("fix-close-anyway"), onClose)
                } else {
                    QuietButton(tr("action-cancel"), leave)
                    if (changes.isNotEmpty() && !invalid && !applying) {
                        MainButton(tr("fix-apply-count", "count" to changes.size), {
                            applying = true
                            error = null
                            val fixes = buildJsonArray {
                                changes.forEach { (file, reading) -> add(buildJsonObject { put("file", file); put("reading", reading) }) }
                            }
                            model.applyFixes(fixes) { failed ->
                                applying = false
                                if (failed == null) onClose() else error = failed
                            }
                        })
                    }
                }
            }
        }
    }
}

/** One file: its name, what it reads as now, and what it is. */
@Composable
private fun FileLine(row: FileRow, t: Typed, edited: Boolean, onEdit: (Typed?) -> Unit) {
    val c = Look.colors
    var picking by remember { mutableStateOf(false) }
    val bad = !t.undo && readingOf(t) == null
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(row.name, Modifier.weight(1f), style = Type.strong, color = c.text, maxLines = 2)
            if (row.fixed) Text(tr("fix-fixed"), Modifier.padding(start = 8.dp), style = Type.ledger, color = c.accentInk)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(tr("fix-column-reads-as"), style = Type.ledger, color = c.dim)
            Text(row.reads, style = Type.ledger, color = c.text)
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Box {
                Row(
                    Modifier.clip(Corner.row).background(c.raised).heightIn(min = 48.dp)
                        .clickable(enabled = !t.undo, role = Role.DropdownList) { picking = true }
                        .padding(start = 14.dp, end = 10.dp),
                    Arrangement.spacedBy(6.dp),
                    Alignment.CenterVertically,
                ) {
                    Text(tr(KIND_WORDS[t.kind]), style = Type.body, color = if (t.undo) c.dim else c.text)
                    Icon(painterResource(R.drawable.ic_chevron_down), null, Modifier.size(16.dp), c.dim)
                }
                DropdownMenu(picking, { picking = false }) {
                    KIND_WORDS.forEachIndexed { i, word ->
                        DropdownMenuItem({ Text(tr(word), style = Type.body) }, {
                            picking = false
                            onEdit(t.copy(kind = i, undo = false))
                        })
                    }
                }
            }
            OutlinedTextField(
                if (t.undo) "" else t.number,
                { onEdit(t.copy(number = it.filter { ch -> ch.isDigit() || ch == '.' }.take(8), undo = false)) },
                Modifier.width(104.dp),
                enabled = !t.undo,
                singleLine = true,
                isError = bad,
                textStyle = Type.body,
                placeholder = { Text(tr(if (t.kind == 0) "fix-number-placeholder" else "fix-index-placeholder"), style = Type.body) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            )
            Box(Modifier.weight(1f))
            when {
                t.undo -> IconTap(R.drawable.ic_rotate_cw, tr("fix-keep"), { onEdit(null) })
                edited -> IconTap(R.drawable.ic_rotate_ccw, tr("fix-leave-as-read"), { onEdit(null) })
                row.fixed -> IconTap(R.drawable.ic_rotate_ccw, tr("fix-read-by-name"), { onEdit(t.copy(undo = true)) })
            }
        }
    }
}
