package com.marcusrosado.anibeam

import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.ui.shell.BAR_MOST
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import com.marcusrosado.anibeam.ui.shell.TabStore
import com.marcusrosado.anibeam.ui.shell.moved
import com.marcusrosado.anibeam.ui.shell.with
import com.marcusrosado.anibeam.ui.shell.without
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ShellShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    @Test
    fun library() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary())), held) { nav }
        rule.shoot("library-${held.name.lowercase()}")
    }

    @Test
    fun menu() {
        val core = FakeCore(mapOf("library" to someLibrary(), "home" to someHome()))
        rule.show(core, held) { Nav().apply { go(Tab.Library) } }
        rule.onNodeWithContentDescription("Menu").performClick()
        rule.waitForIdle()
        rule.shoot("menu-${held.name.lowercase()}")
        rule.onNodeWithContentDescription("Edit tabs").performClick()
        rule.waitForIdle()
        captureScreenRoboImage("menu-edit-${held.name.lowercase()}.png")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ShellTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `back undoes one step and stops at home`() {
        val nav = Nav()
        nav.go(Tab.Library)
        nav.open(Route.Show(7))
        nav.open(Route.Show(7))
        nav.go(Tab.Schedule)
        nav.go(Tab.Library)
        assertEquals(Route.Show(7), nav.here)
        nav.back()
        assertEquals(Route.Library, nav.here)
        nav.back()
        nav.back()
        assertEquals(Route.Home, nav.here)
    }

    @Test
    fun `a page already open is gone back to, never stacked twice`() {
        val nav = Nav().apply { go(Tab.Downloads); open(Route.Show(12)) }
        nav.open(Route.Downloads())
        assertTrue(nav.atRoot)
        nav.open(Route.Show(12))
        nav.open(Route.Settings())
        nav.open(Route.Show(12))
        assertEquals(Route.Show(12), nav.here)
        nav.back()
        assertEquals(Route.Downloads(), nav.here)
    }

    @Test
    fun `a tab, a page over it, and the way back`() {
        val core = FakeCore(mapOf("library" to someLibrary(3)))
        val nav = Nav()
        rule.show(core, Held.Slab, dark = false) { nav }
        rule.onNode(hasContentDescription("Library") and hasClickAction()).performClick()
        rule.onNode(hasContentDescription("Library") and hasClickAction()).assertIsSelected()
        rule.shoot("library-light")
        rule.onAllNodesWithText("Hidden").assertCountEquals(0)
        rule.onNode(hasText("Lantern Harbour")).performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(1), nav.here)
        rule.onNodeWithContentDescription("Back").performClick()
        rule.waitForIdle()
        assertEquals(Route.Library, nav.here)
        assertTrue(core.asked.any { it.startsWith("library {") })
    }

    @Test
    fun `a tab left is found again as it was`() {
        val core = FakeCore(mapOf("library" to someLibrary(3)))
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("Movies").performClick()
        rule.onNodeWithContentDescription("Home").performClick()
        rule.waitForIdle()
        rule.onNode(hasContentDescription("Library") and hasClickAction()).performClick()
        rule.onNodeWithText("Movies").assertIsSelected()
    }

    @Test
    fun `the side menu goes anywhere, and back shuts it before it moves a page`() {
        val core = FakeCore(mapOf("library" to someLibrary(3), "home" to someHome()))
        val nav = Nav().apply { go(Tab.Library) }
        lateinit var back: OnBackPressedDispatcher
        rule.show(core, Held.Slab) {
            back = LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher
            nav
        }
        rule.onNodeWithContentDescription("Menu").performClick()
        rule.onNodeWithText("Show info").assertExists()
        rule.runOnUiThread { back.onBackPressed() }
        rule.waitForIdle()
        rule.onAllNodesWithText("Show info").assertCountEquals(0)
        assertEquals(Route.Library, nav.here)

        rule.onNodeWithContentDescription("Menu").performClick()
        rule.onNodeWithText("Show info").performClick()
        rule.waitForIdle()
        assertEquals(Tab.Info, nav.tab)
        rule.runOnUiThread { back.onBackPressed() }
        rule.waitForIdle()
        assertEquals(Route.Home, nav.here)
    }

    @Test
    fun `a page opened over a tab has the way back, and the tab bar gives it the room`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Slab) { nav }
        rule.onNode(hasContentDescription("Discover") and hasClickAction()).assertExists()
        rule.runOnIdle { nav.open(Route.Info) }
        rule.waitForIdle()
        rule.onAllNodes(hasContentDescription("Discover") and hasClickAction()).assertCountEquals(0)
        rule.onAllNodesWithContentDescription("Menu").assertCountEquals(0)
        rule.onNodeWithContentDescription("Back").assertExists()
    }

    @Test
    fun `a finger slid along the bar opens the tab it lets go of`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary())), Held.Slab) { nav }
        val home = rule.onNodeWithContentDescription("Home")
        // The next tab along is as far as this one is wide
        home.performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(width / 10f, 0f)) }
        }
        rule.waitForIdle()
        assertEquals(Tab.Library, nav.tab)
        rule.shoot("bar-slid")
        home.performTouchInput { up() }
        rule.waitForIdle()
        assertEquals(Tab.Schedule, nav.tab)
    }

    @Test
    fun `a slide the system takes away opens nothing`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Slab) { nav }
        rule.onNodeWithContentDescription("Home").performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(width / 10f, 0f)) }
            cancel()
        }
        rule.waitForIdle()
        assertEquals(Tab.Library, nav.tab)
    }

    @Test
    fun `a slide moved off the bar opens nothing, and one moved back does`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Slab) { nav }
        val home = rule.onNodeWithContentDescription("Home")
        home.performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(width / 10f, 0f)) }
            repeat(4) { moveBy(Offset(0f, -height.toFloat())) }
        }
        rule.waitForIdle()
        home.performTouchInput { up() }
        rule.waitForIdle()
        assertEquals(Tab.Library, nav.tab)
        home.performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(width / 10f, 0f)) }
            repeat(4) { moveBy(Offset(0f, -height.toFloat())) }
            repeat(4) { moveBy(Offset(0f, height.toFloat())) }
            up()
        }
        rule.waitForIdle()
        assertEquals(Tab.Schedule, nav.tab)
    }

    @Test
    fun `a slow scroll that begins on the bar opens nothing`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Slab) { nav }
        rule.onNodeWithContentDescription("Home").performTouchInput {
            down(center)
            repeat(10) { moveBy(Offset(0f, -height / 5f), 100) }
            up()
        }
        rule.waitForIdle()
        assertEquals(Tab.Library, nav.tab)
    }

    @Test
    fun `a second finger on the bar taps nothing while the first slides`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Slab) { nav }
        rule.onNodeWithContentDescription("Home").performTouchInput {
            down(0, center)
            repeat(10) { moveBy(0, Offset(width / 10f, 0f)) }
            down(1, center + Offset(width * 3f, 0f))
            up(0)
            up(1)
        }
        rule.waitForIdle()
        assertEquals(Tab.Schedule, nav.tab)
    }

    @Test
    fun `a finger held on a tab opens it when it lifts`() {
        val nav = Nav()
        rule.show(FakeCore(mapOf("library" to someLibrary(3), "home" to someHome())), Held.Slab) { nav }
        rule.onNodeWithContentDescription("Discover").performTouchInput { longClick() }
        rule.waitForIdle()
        assertEquals(Tab.Discover, nav.tab)
    }

    @Test
    fun `the rail opens tabs, the menu and settings`() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(3))), Held.Open) { nav }
        rule.onNodeWithContentDescription("Library").assertIsSelected()
        rule.onNodeWithContentDescription("Settings").performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings(), nav.here)
        rule.onNodeWithContentDescription("Library").performClick()
        rule.waitForIdle()
        assertEquals(Route.Library, nav.here)
        rule.onNodeWithContentDescription("Menu").performClick()
        rule.onNodeWithText("Show info").assertExists()
    }

    @Test
    fun `large text writes the tabs' names out`() {
        RuntimeEnvironment.setFontScale(2f)
        rule.show(FakeCore(mapOf("library" to someLibrary())), Held.Slab, dark = false) { Nav().apply { go(Tab.Library) } }
        rule.shoot("bar-large-text")
    }

    @Test
    fun `the bar holds what is put in it, up to four, and never nothing`() {
        val first = TabStore.tabs(null)
        assertEquals(listOf(Tab.Home, Tab.Schedule, Tab.Library, Tab.Discover), first)
        assertEquals(listOf(Tab.Home, Tab.Schedule, Tab.Library, Tab.Downloads), first.with(Tab.Downloads))
        assertEquals(first, first.with(Tab.Library))
        assertEquals(listOf(Tab.Home, Tab.Library, Tab.Schedule, Tab.Discover), first.moved(2, 1))
        assertEquals(listOf(Tab.Info), listOf(Tab.Info).without(Tab.Info))
        // A file from another version: a name it does not know, one twice, and too many
        assertEquals(listOf(Tab.Stats, Tab.Home), TabStore.tabs(listOf("Stats", "Gone", "Home", "Stats")))
        assertEquals(BAR_MOST, TabStore.tabs(Tab.entries.map { it.name }).size)
        assertEquals(first, TabStore.tabs(emptyList()))
    }

    @Test
    fun `a refused read is tried again when a series changes`() {
        val views = mutableMapOf<String, String>()
        val core = FakeCore(views)
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("no answer for library").assertExists()
        rule.onAllNodesWithText("Hidden").assertCountEquals(0)
        views["library"] = someLibrary(3)
        core.says.tryEmit(Said.Series(setOf(1)))
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Nine Winters").fetchSemanticsNodes().isNotEmpty() }
    }
}
