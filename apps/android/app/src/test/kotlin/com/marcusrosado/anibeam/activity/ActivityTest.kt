package com.marcusrosado.anibeam.activity

import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import com.marcusrosado.anibeam.Held
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.discover.seen
import com.marcusrosado.anibeam.shoot
import com.marcusrosado.anibeam.show
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import kotlinx.coroutines.flow.MutableSharedFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A made-up log: a run of the same line, a warning, an error, and lines from yesterday. */
class LogCore(var empty: Boolean = false) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    val asked = mutableListOf<String>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        if (name == "call") {
            // Only Clear empties the log; the shell's own calls (Home's refreshes) leave it be
            if (text == "\"ClearEvents\"") empty = true
            return Answer("\"Ok\"".encodeToByteArray())
        }
        val problems = text.contains("\"problems\":true")
        val open = text.contains("\"open\":[40]")
        return Answer(log(problems, open).encodeToByteArray())
    }

    private fun log(problems: Boolean, open: Boolean): String {
        if (empty) return """{"rows":[],"any":false}"""
        val now = System.currentTimeMillis() / 1000
        val run = if (open) {
            """{"key":42,"at":${now - 60},"msg":"Checked Paper Comet for new episodes","fold":40},""" +
                """{"key":41,"at":${now - 120},"msg":"Checked Paper Comet for new episodes"},""" +
                """{"key":40,"at":${now - 180},"msg":"Checked Paper Comet for new episodes"},"""
        } else {
            """{"key":40,"at":${now - 60},"msg":"Checked Paper Comet for new episodes","count":3},"""
        }
        val warn = """{"key":30,"at":${now - 600},"level":1,"msg":"The tracker answered slowly, so the list may be a minute behind"},"""
        val error = """{"key":20,"at":${now - 900},"level":2,"msg":"Midnight Tram episode 4 could not be opened"}"""
        val old = """,{"key":10,"at":${now - 2 * 86_400},"msg":"Added 12 episodes of Harbour Lights"}"""
        return if (problems) """{"rows":[${warn}$error],"any":true}"""
        else """{"rows":[$run$warn$error$old],"any":true}"""
    }
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ActivityShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name get() = held.name.lowercase()

    private fun open(core: Core, dark: Boolean = true) =
        rule.show(core, held, dark) { Nav().apply { go(Tab.Home); open(Route.Activity) } }

    @Test fun activity() {
        open(LogCore())
        rule.seen("Checked Paper Comet for new episodes")
        rule.shoot("activity-$name")
    }

    @Test fun activityLight() {
        open(LogCore(), dark = false)
        rule.seen("Checked Paper Comet for new episodes")
        rule.shoot("activity-light-$name")
    }

    @Test fun activityOpen() {
        open(LogCore())
        rule.seen("×3")
        rule.onAllNodes(hasText("×3")).onFirst().performClick()
        rule.seen("Fold")
        rule.shoot("activity-run-$name")
    }

    @Test fun activityEmpty() {
        open(LogCore(empty = true))
        rule.seen("Nothing to report yet. Anibeam's activity will show up here.")
        rule.shoot("activity-empty-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ActivityTest {
    @get:Rule val rule = createComposeRule()

    @Test fun `Problems asks for problems only, and Clear wants a second tap`() {
        val core = LogCore()
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Home); open(Route.Activity) } }
        rule.seen("Checked Paper Comet for new episodes")
        rule.onAllNodes(hasText("Problems")).onFirst().performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Checked Paper Comet for new episodes")).fetchSemanticsNodes().isEmpty() }
        assertTrue(synchronized(core.asked) { core.asked.any { it.startsWith("activity ") && it.contains("\"problems\":true") } })

        rule.onAllNodes(hasText("Clear")).onFirst().performClick()
        rule.seen("Clear every line")
        assertTrue(synchronized(core.asked) { core.asked.none { it == "call \"ClearEvents\"" } })
        rule.onAllNodes(hasText("Clear every line")).onFirst().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it == "call \"ClearEvents\"" } } }
        rule.seen("Nothing to report yet. Anibeam's activity will show up here.")
    }

    @Test fun `the time says the day only for lines before today`() {
        val zone = ZoneId.of("UTC")
        val today = LocalDate.of(2026, 3, 14)
        val noon = today.atTime(12, 5, 9).toEpochSecond(ZoneOffset.UTC)
        assertEquals("'x'HH':'mm':'ss", strf("x%H:%M:%S"))
        assertEquals("d'. 'MMM' 'HH':'mm", strf("%-d. %b %H:%M"))
        Words.source = { id, _, _ -> if (id == "activity-time-today") "%H:%M:%S" else "%-d %b %H:%M" }
        Words.changed()
        assertEquals("12:05:09", stamp(noon, zone, today))
        assertTrue(stamp(noon - 86_400, zone, today).startsWith("13 "))
    }

    @Test fun `every language's time patterns read whole`() {
        val root = java.io.File(System.getProperty("anibeam.i18n")!!)
        val patterns = root.listFiles()!!.mapNotNull { java.io.File(it, "android.ftl").takeIf(java.io.File::exists) }
            .flatMap { f -> f.readLines().filter { it.startsWith("activity-time-") }.map { it.substringAfter("=").trim() } }
        assertTrue(patterns.size >= 13)
        for (p in patterns) {
            val f = strf(p)
            assertTrue("$p reads as $f", '%' !in f)
            java.time.format.DateTimeFormatter.ofPattern(f)
        }
    }
}
