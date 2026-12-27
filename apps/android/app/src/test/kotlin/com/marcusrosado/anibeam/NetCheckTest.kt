package com.marcusrosado.anibeam

import android.content.ClipboardManager
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.marcusrosado.anibeam.settings.Section
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A made-up check: the lookup went through, the secure connection did not. */
const val SOME_CHECK = """{"summary":"1 of 2 checks failed.","failed":1,"rows":[
{"name":"DNS feeds.example.org  12 ms","detail":"203.0.113.4","ok":true},
{"name":"HTTPS feeds.example.org  5000 ms","detail":"timed out"}],
"text":"Anibeam 3.1.0 connection check\nOK   DNS feeds.example.org: 203.0.113.4 (12 ms)\nFAIL HTTPS feeds.example.org: timed out (5000 ms)"}"""

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class NetCheckTest {
    @get:Rule val rule = createComposeRule()

    private fun open(core: FakeCore) {
        val nav = Nav().apply { open(Route.Settings(Section.Downloads.key)) }
        rule.show(core, Held.Slab) { nav }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Check the connection")).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun shown(text: String) = rule.onAllNodes(hasText(text, substring = true)).fetchSemanticsNodes().isNotEmpty()

    private fun runCheck() = rule.onNodeWithText("Check the connection").performScrollTo().performClick()

    @Test
    fun `the check runs and lists each step as passed or failed`() {
        val core = settingsCore(mapOf("settings-netcheck" to SOME_CHECK))
        open(core)
        runCheck()
        rule.waitUntil(5_000) { shown("HTTPS feeds.example.org") }
        assertEquals(1, synchronized(core.asked) { core.asked.count { it.startsWith("settings-netcheck {\"version\":") } })
        rule.onNodeWithText("1 of 2 checks failed.").assertExists()
        rule.onNode(hasText("DNS feeds.example.org", substring = true) and stateIs("Passed")).assertExists()
        rule.onNode(hasText("HTTPS feeds.example.org", substring = true) and stateIs("Failed")).assertExists()
        rule.onNodeWithText("timed out", substring = true).assertExists()
        rule.onNodeWithText("Copy the results").performScrollTo()
        rule.shoot("settings-netcheck-slab")
        // It can run again
        runCheck()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.count { it.startsWith("settings-netcheck") } } == 2 }
    }

    @Test
    fun `copy puts the whole report on the clipboard, and Android says so`() {
        open(settingsCore(mapOf("settings-netcheck" to SOME_CHECK)))
        runCheck()
        rule.waitUntil(5_000) { shown("Copy the results") }
        rule.onNodeWithText("Copy the results").performScrollTo().performClick()
        val clip = RuntimeEnvironment.getApplication().getSystemService(ClipboardManager::class.java)
        rule.waitUntil(5_000) { clip.primaryClip != null }
        assertEquals(
            "Anibeam 3.1.0 connection check\nOK   DNS feeds.example.org: 203.0.113.4 (12 ms)\nFAIL HTTPS feeds.example.org: timed out (5000 ms)",
            clip.primaryClip!!.getItemAt(0).text.toString(),
        )
    }

    @Test
    fun `a check that cannot run says why, and can be tried again`() {
        val core = settingsCore()
        open(core)
        runCheck()
        rule.waitUntil(5_000) { shown("no answer for settings-netcheck") }
        rule.onNodeWithText("Check the connection").assertExists()
        runCheck()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.count { it.startsWith("settings-netcheck") } } == 2 }
    }

    private fun stateIs(state: String) = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, state)
}
