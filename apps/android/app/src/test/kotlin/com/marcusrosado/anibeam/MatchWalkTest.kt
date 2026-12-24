package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.test.espresso.Espresso
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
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

    private val core = FakeCore(
        mapOf(
            "info" to THREE_UNKNOWN,
            "show" to Json { encodeDefaults = false }.encodeToString(someShow()),
            "SearchProvider" to """{"Started":{"job":1}}""",
        ),
    )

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
        assertFalse(core.asked.any { it.startsWith("show ") && "13" in it })
    }

    @Test
    fun anUnknownTileOpensItsMatch() {
        val nav = open()
        tap("Glass Orchard")
        waitFor("Match")
        rule.waitUntil(5_000) { core.asked.any { it.startsWith("show ") && "12" in it } }
        // One series alone is no walk: no place in it and no Skip
        assertFalse(seen("Skip"))
        assertTrue(seen("Look up every folder Anibeam does not know yet"))
        assertEquals(Route.Info, nav.here)
    }
}
