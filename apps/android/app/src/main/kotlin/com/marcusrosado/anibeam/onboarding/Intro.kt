package com.marcusrosado.anibeam.onboarding

import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File
import kotlin.concurrent.thread

/**
 * Whether onboarding is due, read from two small files beside the core's start: the Slint
 * app's `phone.json` says it ran, and its companion's `settings.json` names a computer saved
 * there. Somebody updating with either never sees it again.
 */
object Intro {
    private val held = MutableStateFlow<Boolean?>(null)

    /** Null until read. */
    val due: StateFlow<Boolean?> = held.asStateFlow()

    private val json = Json { ignoreUnknownKeys = true }

    @Serializable
    private class Phone(val onboarded: Boolean = false)

    @Serializable
    private class Companion(val address: String = "")

    fun load(files: File) {
        thread(name = "intro") {
            val ran = runCatching { json.decodeFromString<Phone>(File(files, "phone.json").readText()).onboarded }.getOrDefault(false)
            val computer = runCatching { json.decodeFromString<Companion>(File(files, "settings.json").readText()).address }.getOrDefault("")
            held.value = !ran && computer.isBlank()
        }
    }

    /** Ran or closed: it is not shown at the next start. The file is written by the core. */
    fun done() {
        held.value = false
    }

    /** The step the next opening starts at, then the first again. */
    @Volatile var startAt = 0
        private set

    /** Onboarding opened at [step], as Home's pointer and Settings open it for a computer. */
    fun open(nav: Nav, step: Step = Step.Welcome) {
        startAt = step.ordinal
        nav.open(Route.Onboarding)
    }

    /** Taken by the page as it opens. */
    fun takeStart(): Int = startAt.also { startAt = 0 }

    /** For a test: as if read. */
    internal fun pretend(due: Boolean?) {
        held.value = due
    }
}
