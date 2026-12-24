package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.ui.shell.Nav
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/** Home in every way the phone is held, in each of its states. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class HomeShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name = held.name.lowercase()

    @Before
    fun forget() {
        // The last Home kept on disk would draw before the fake core answers
        File(RuntimeEnvironment.getApplication().cacheDir, "home.json").delete()
    }

    /** Lets posters decode and rows settle before a picture. */
    private fun settle() = repeat(4) {
        Thread.sleep(120)
        rule.waitForIdle()
    }

    private fun home(core: Core, dark: Boolean = true) {
        rule.show(core, held, dark) { Nav() }
        settle()
    }

    @Test fun homeFull() = home(FakeCore(mapOf("home" to someHome()))).also { rule.shoot("home-full-$name") }

    @Test fun homeLight() = home(FakeCore(mapOf("home" to someHome())), dark = false).also { rule.shoot("home-light-$name") }

    @Test fun homeNoComputer() = home(FakeCore(mapOf("home" to firstHome()))).also { rule.shoot("home-connect-$name") }

    @Test fun homeAway() = home(FakeCore(mapOf("home" to someHome(away = true)))).also { rule.shoot("home-away-$name") }

    @Test fun homeFailed() = home(FakeCore(emptyMap())).also { rule.shoot("home-failed-$name") }

    @Test fun homeLoading() = home(SilentCore()).also { rule.shoot("home-loading-$name") }

    @Test
    fun homeScopeSheet() {
        home(FakeCore(mapOf("home" to someHome())))
        // Recommended is far down the page; the page is the first list that scrolls
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Recommended for you"))
        rule.onAllNodesWithText("All").onFirst().performClick()
        settle()
        rule.shoot("home-sheet-$name")
    }

    @Test
    fun homeFeed() {
        home(FakeCore(mapOf("home" to someHome())))
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Earlier"))
        settle()
        rule.shoot("home-feed-$name")
    }

    @Test
    fun homeNextUp() {
        home(FakeCore(mapOf("home" to someHome())), dark = false)
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Next to air"))
        settle()
        rule.shoot("home-next-light-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

/** What Home asks and opens. */
@RunWith(org.robolectric.RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class HomeTest {
    @get:Rule val rule = createComposeRule()

    @Before
    fun forget() {
        File(RuntimeEnvironment.getApplication().cacheDir, "home.json").delete()
    }

    @Test
    fun `the next to air stands alone, and the feed's sort is asked of the core`() {
        val core = FakeCore(mapOf("home" to someHome()))
        rule.show(core, Held.Slab) { Nav() }
        // The card sits below the fold of a lazy list, so it exists only once scrolled to
        rule.waitUntil(5_000) {
            runCatching { rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Next to air")) }.isSuccess
        }
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("After that"))
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Coming soon"))
        rule.onAllNodesWithText("Coming soon").onFirst().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("home ") && it.contains("\"feed\":\"Upcoming\"") } } }
    }

    @Test
    fun `a recently aired episode that is not here says whether it is on its way`() {
        rule.show(FakeCore(mapOf("home" to someHome())), Held.Slab) { Nav() }
        rule.waitUntil(5_000) {
            runCatching { rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Not downloaded yet", substring = true)) }.isSuccess
        }
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("downloading", substring = true))
    }

    @Test
    fun `a Recommended scope with nothing left keeps its row and the way back to All`() {
        val empty = someHome().replace(Regex(""""recommended":\[.*?\],"scope":"All""""), """"recs":true,"scope":"InLibrary"""")
        assertTrue(empty.contains("\"recs\":true"))
        val core = FakeCore(mapOf("home" to empty))
        rule.show(core, Held.Slab) { Nav() }
        rule.waitUntil(5_000) {
            runCatching { rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Nothing left here")) }.isSuccess
        }
        rule.onAllNodes(hasText("All") and hasClickAction()).onFirst().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("home ") && it.contains("\"scope\":\"All\"") } } }
    }
}
