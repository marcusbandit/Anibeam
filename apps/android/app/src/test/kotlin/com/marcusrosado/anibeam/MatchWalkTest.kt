package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.test.espresso.Espresso
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.serialization.json.Json
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Show info with three series it does not recognise. */
private const val THREE_UNKNOWN = """
{"counts":{"all":3,"series":3,"movies":0,"missing":0},
 "figures":{"unmatched":3},
 "sections":[{"key":"unmatched","rows":[{"id":11,"title":"Paper Comet"},{"id":12,"title":"Glass Orchard"},{"id":13,"title":"Tin Lantern"}]}],
 "folders":true}"""

/** The walk through the series that need a match: "2 of 3", Skip, and its end. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class MatchWalkTest {
    @get:Rule val rule = createComposeRule()

    private val answers =
        mapOf(
            "info" to THREE_UNKNOWN,
            "show" to Json { encodeDefaults = false }.encodeToString(someShow()),
            "SearchProvider" to """{"Started":{"job":1}}""",
            "AutoMatch" to """{"Started":{"job":2}}""",
        )

    private val core = FakeCore(answers)

    private fun seen(text: String) = rule.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()

    private fun waitFor(text: String) = rule.waitUntil(5_000) { seen(text) }

    private fun open(): Nav {
        val nav = Nav().apply { go(Tab.Library); open(Route.Info) }
        rule.show(core, Held.Slab) { nav }
        waitFor("Paper Comet")
        return nav
    }

    private fun tap(text: String) = rule.onAllNodes(hasText(text)).onFirst().performClick()

    @Test
    fun skipWalksToTheNextAndTheLastEndsIt() {
        open()
        tap("Match 3")
        waitFor("Match, 1 of 3")
        rule.waitUntil(5_000) { core.asked.any { it.startsWith("show ") && "11" in it } }
        tap("Skip")
        waitFor("Match, 2 of 3")
        rule.waitUntil(5_000) { core.asked.any { it.startsWith("show ") && "12" in it } }
        tap("Skip")
        waitFor("Match, 3 of 3")
        tap("Skip")
        waitFor("That was the last one")
        assertFalse(seen("Skip"))
    }

    @Test
    fun closingStopsTheWalk() {
        open()
        tap("Match 3")
        waitFor("Match, 1 of 3")
        tap("Skip")
        waitFor("Match, 2 of 3")
        Espresso.pressBack()
        rule.waitUntil(5_000) { !seen("Match, 2 of 3") }
        assertFalse(seen("Skip"))
        // The next show was read ahead, but its sheet never opens
        rule.waitForIdle()
        assertFalse(seen("Match, 3 of 3"))
    }

    @Test
    fun aShowThatCannotBeReadIsPassedOverAndSaysWhy() {
        val fake = FakeCore(answers)
        val refusing = object : Core by fake {
            override suspend fun ask(name: String, body: ByteArray): Answer {
                if (name == "show" && "12" in body.decodeToString()) {
                    throw CoreException("This show could not be read") // i18n: none
                }
                return fake.ask(name, body)
            }
        }
        rule.show(refusing, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Info) } }
        waitFor("Paper Comet")
        tap("Match 3")
        waitFor("Match, 1 of 3")
        tap("Skip")
        waitFor("This show could not be read")
        waitFor("Match, 3 of 3")
    }

    @Test
    fun lookingUpEveryFolderEndsTheWalkQuietly() {
        open()
        tap("Match 3")
        waitFor("Match, 1 of 3")
        tap("Look up every folder Anibeam does not know yet")
        rule.waitUntil(5_000) { core.asked.any { "AutoMatch" in it } }
        rule.waitUntil(5_000) { !seen("Match, 1 of 3") }
        assertFalse(seen("3 left under Not recognized"))
    }
}
