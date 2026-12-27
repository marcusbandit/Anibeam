package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/** Two releases of one episode and a second episode, in the show's folder. */
private val somePlan = """{"title":"Lantern Harbour","files":[11,12,13],"episodes":2,"bytes":2400000000,"folder":"Anime/Lantern Harbour"}"""

/** A held poster's menu, its Delete that asks first, Find in Downloads, and the book's glance. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class LibraryMenuTest {
    @get:Rule val rule = createComposeRule()

    private fun seen(text: String) = rule.onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty()

    private fun waitFor(text: String) = rule.waitUntil(5_000) { seen(text) }

    private fun library(core: FakeCore, held: Held = Held.Slab): Nav {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(core, held) { nav }
        waitFor(NAMES[0])
        return nav
    }

    @Test
    fun deleteAsksFirstAndSaysWhatGoesAndWhere() {
        val core = FakeCore(mapOf("library" to someLibrary(), "remove" to somePlan, "DeleteEpisodes" to """{"Job":{"job":1}}"""))
        library(core)
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        waitFor("Delete episodes")
        assertTrue(seen("Get episodes"))
        rule.onAllNodes(hasText("Delete episodes")).onFirst().performClick()
        // The heading's count is a nested plural, which the JVM's catalog leaves as written
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("of Lantern Harbour?", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        assertTrue(rule.onAllNodes(hasText("in Anime/Lantern Harbour", substring = true)).fetchSemanticsNodes().isNotEmpty())
        captureScreenRoboImage("library-delete-ask.png")
        // Nothing goes until it is confirmed
        assertFalse(core.asked.any { "DeleteEpisodes" in it })
        rule.onAllNodes(hasText("Delete 2 episodes")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { "DeleteEpisodes" in it } }
        val sent = core.asked.first { "DeleteEpisodes" in it }
        assertTrue(sent, "\"series\":1" in sent && "[11,12,13]" in sent)
    }

    @Test
    fun cancelDeletesNothing() {
        val core = FakeCore(mapOf("library" to someLibrary(), "remove" to somePlan))
        library(core)
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        waitFor("Delete episodes")
        rule.onAllNodes(hasText("Delete episodes")).onFirst().performClick()
        waitFor("Cancel")
        rule.onAllNodes(hasText("Cancel")).onFirst().performClick()
        rule.waitForIdle()
        assertFalse(core.asked.any { "DeleteEpisodes" in it })
    }

    @Test
    fun nothingHereOffersNoDelete() {
        val core = FakeCore(mapOf("library" to someLibrary(), "remove" to """{"title":"Lantern Harbour","files":[],"episodes":0,"bytes":0,"folder":""}"""))
        library(core)
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        waitFor("Get episodes")
        rule.waitUntil(5_000) { core.asked.any { it.startsWith("remove") } }
        rule.waitForIdle()
        assertFalse(seen("Delete episodes"))
    }

    @Test
    fun getEpisodesLooksInDownloads() {
        val nav = library(FakeCore(mapOf("library" to someLibrary(), "remove" to somePlan)))
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        waitFor("Get episodes")
        rule.onAllNodes(hasText("Get episodes")).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Downloads(NAMES[0]), nav.here)
    }

    @Test
    fun selectStartsPicking() {
        library(FakeCore(mapOf("library" to someLibrary(), "remove" to somePlan)))
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        waitFor("Select shows")
        rule.onAllNodes(hasText("Select shows")).onFirst().performClick()
        waitFor("1 selected")
    }

    @Test
    fun typedWordsCanBeFoundInDownloads() {
        val nav = library(FakeCore(mapOf("library" to someLibrary())))
        rule.onNode(hasSetTextAction()).performTextInput("Velvet")
        waitFor("Find \"Velvet\" in Downloads")
        rule.onAllNodes(hasText("Find \"Velvet\" in Downloads")).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Downloads("Velvet"), nav.here)
    }

    @Test
    fun theBookGlancesAtThePhone() {
        val storage = """{"bytes":48200000000,"watched":0,"episodes":61,"finished":0}"""
        library(FakeCore(mapOf("library" to someLibrary(posters = true), "downloads.storage" to storage)), Held.Book)
        waitFor("on the phone")
        captureScreenRoboImage("library-glance-book.png")
    }

    @Test
    fun homePostersHoldTheSameMenu() {
        val core = FakeCore(mapOf("home" to someHome(), "remove" to somePlan))
        File(RuntimeEnvironment.getApplication().cacheDir, "home.json").delete()
        rule.show(core, Held.Slab) { Nav() }
        // Recently aired starts with series 5; under the hero it may be below the fold, where a
        // lazy list has not made it yet
        rule.waitUntil(5_000) {
            runCatching { rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText(NAMES[4])) }.isSuccess
        }
        // Out from under the tab bar, where the scroll leaves it
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performTouchInput { swipeUp(centerY, centerY - 300f) }
        rule.waitForIdle()
        rule.onAllNodes(hasText(NAMES[4])).onFirst().performTouchInput { longClick() }
        waitFor("Get episodes")
        waitFor("Delete episodes")
    }
}
