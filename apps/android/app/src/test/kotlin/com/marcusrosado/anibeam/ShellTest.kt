package com.marcusrosado.anibeam

import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.navigation3.runtime.NavBackStack
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ShellShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    @Test
    fun library() {
        val nav = Nav(NavBackStack(Route.Home, Route.Library))
        rule.show(FakeCore(mapOf("library" to someLibrary())), held) { nav }
        rule.shoot("library-${held.name.lowercase()}")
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
        val nav = Nav(NavBackStack(Route.Home))
        nav.go(Tab.Library)
        nav.open(Route.Show(7))
        nav.open(Route.Show(7))
        assertEquals(listOf(Route.Home, Route.Library, Route.Show(7)), nav.stack.toList())
        nav.back()
        assertEquals(Tab.Library, nav.tab)
        nav.back()
        nav.back()
        assertEquals(listOf<Any>(Route.Home), nav.stack.toList())
    }

    @Test
    fun `a tab, a page over it, and the way back`() {
        val core = FakeCore(mapOf("library" to someLibrary(3)))
        val nav = Nav(NavBackStack(Route.Home))
        rule.show(core, Held.Slab, dark = false) { nav }
        rule.onNode(hasText("Library") and hasClickAction()).performClick()
        rule.onNode(hasText("Library") and hasClickAction()).assertIsSelected()
        rule.shoot("library-light")
        rule.onAllNodesWithText("Hidden").assertCountEquals(0)
        rule.onNode(hasText("Lantern Harbour")).performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(1), nav.stack.last())
        rule.onNodeWithContentDescription("Back").performClick()
        rule.waitForIdle()
        assertEquals(Route.Library, nav.stack.last())
        assertTrue(core.asked.first().startsWith("""library {"tab":"All""""))
    }
}
