package com.marcusrosado.anibeam.ui.theme

import android.app.Activity
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import java.io.File
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * How the app looks, as `look.json` has kept it since the Slint app: [mode] 0 dark, 1 light,
 * 2 the phone's own; a dark and a light theme; [accent] -1 for the theme's own or one of its
 * [hues]; [size] an index into [SIZES].
 */
@Immutable
@Serializable
data class LookChoice(
    val mode: Int = 2,
    val dark: String = AnibeamDark.id,
    val light: String = AnibeamLight.id,
    val accent: Int = -1,
    val size: Int = 1,
) {
    fun palette(phoneDark: Boolean): Palette {
        val dark = when (mode) {
            0 -> true
            1 -> false
            else -> phoneDark
        }
        val base = theme(if (dark) this.dark else light, dark)
        return base.hues.getOrNull(accent)?.let(base::withAccent) ?: base
    }

    val scale get() = SIZES[size.coerceIn(SIZES.indices)]

    companion object {
        /** Smaller to largest, as the desktop's theme file names them. */
        val SIZES = listOf(0.875f, 1f, 1.15f, 1.3f, 1.5f)
    }
}

/**
 * The look as picked, read once as the process starts and written whole on each change.
 * Until the file is read the value is null, and the splash stays up the few milliseconds.
 */
@OptIn(ExperimentalCoroutinesApi::class)
object LookStore {
    private val held = MutableStateFlow<LookChoice?>(null)
    val choice: StateFlow<LookChoice?> = held.asStateFlow()

    private var file: File? = null
    private val writes = CoroutineScope(SupervisorJob() + Dispatchers.IO.limitedParallelism(1))
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    fun load(files: File) {
        file = File(files, "look.json")
        thread(name = "look") {
            held.value = runCatching { json.decodeFromString<LookChoice>(file!!.readText()) }.getOrDefault(LookChoice())
        }
    }

    fun pick(change: (LookChoice) -> LookChoice) {
        val now = change(held.value ?: LookChoice())
        held.value = now
        val to = file ?: return
        writes.launch {
            runCatching {
                val tmp = File(to.path + ".tmp")
                tmp.writeText(json.encodeToString(now))
                tmp.renameTo(to)
            }
        }
    }
}

/** The app in the picked look: its colours, its text size, and the system bars to match. */
@Composable
fun AnibeamLook(content: @Composable () -> Unit) {
    val choice by LookStore.choice.collectAsStateWithLifecycle()
    val picked = choice ?: LookChoice()
    val phoneDark = isSystemInDarkTheme()
    val palette = remember(picked, phoneDark) { picked.palette(phoneDark) }
    val activity = LocalContext.current as? Activity
    LaunchedEffect(palette.dark, palette.ground) {
        (activity as? ComponentActivity)?.enableEdgeToEdge(
            if (palette.dark) SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
            else SystemBarStyle.light(android.graphics.Color.TRANSPARENT, palette.ground.copy(alpha = 0.5f).toArgb()),
        )
    }
    val density = LocalDensity.current
    val scaled = remember(density, picked.scale) { Density(density.density, density.fontScale * picked.scale) }
    CompositionLocalProvider(LocalDensity provides scaled) {
        AnibeamTheme(palette, content)
    }
}
