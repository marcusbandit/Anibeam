package com.marcusrosado.anibeam

import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.marcusrosado.anibeam.cast.asksLocalNetwork
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val tvs = """[{"id":"cast:1","name":"Living room TV","kind":"Chromecast Ultra","on":true},{"id":"dlna:2","name":"Bedroom","kind":"TV"}]"""

/** A TV playing an episode, as `views::cast` writes it. */
fun castPanel(poster: Boolean = true, state: String = """"playing":true""", extra: String = ""): String {
    val art = if (poster) ""","poster":"${Pictures.poster(4, 400, 600)}"""" else ""
    return """{"linked":true,"device":"Living room TV","place":"Playing on Living room TV",$state,"file":41,"series":3,
        "title":"Lantern Harbour","episode":"S01E04  The Lighthouse Keeper's Daughter"$art,"position":610.0,"duration":1420.0,
        "bands":[[50.0,140.0],[1300.0,1390.0]],"prev":true,"next":true,
        "audio":[{"id":1,"label":"Japanese","on":true},{"id":2,"label":"English"}],
        "subtitles":[{"id":3,"label":"English","on":true},{"id":4,"label":"Signs"}],
        "volume":0.4,"devices":$tvs$extra}"""
}

private val failed = castPanel(
    state = """"failed":true,"line":"This episode's audio (TrueHD) cannot be cast."""",
)

/** The control panel, the strip and the sheet as the phone is held, dark and light. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class CastShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name = held.name.lowercase()

    private fun panel(view: String = castPanel(), dark: Boolean = true) {
        rule.show(FakeCore(mapOf("cast" to view, "home" to someHome(), "library" to someLibrary())), held, dark) {
            Nav().apply {
                go(Tab.Library)
                open(Route.Cast)
            }
        }
    }

    @Test
    fun panelDark() {
        panel()
        rule.shoot("cast-panel-$name")
    }

    @Test
    fun panelLight() {
        panel(dark = false)
        rule.shoot("cast-panel-light-$name")
    }

    @Test
    fun failedEpisode() {
        panel(failed)
        rule.shoot("cast-failed-$name")
    }

    @Test
    fun strip() {
        rule.show(FakeCore(mapOf("cast" to castPanel(), "home" to someHome())), held) { Nav() }
        rule.shoot("cast-strip-$name")
    }

    @Test
    fun ratingPrompt() {
        panel(castPanel(extra = ""","rate":{"series":5,"title":"Paper Comet"}"""))
        rule.shoot("cast-rate-$name")
    }

    @Test
    fun ratingPromptLight() {
        panel(castPanel(extra = ""","rate":{"series":5,"title":"Paper Comet"}"""), dark = false)
        rule.shoot("cast-rate-light-$name")
    }

    @Test
    fun sheet() {
        panel(castPanel(), dark = false)
        rule.onNodeWithContentDescription("Casting to Living room TV").performClick()
        rule.waitForIdle()
        captureScreenRoboImage("cast-sheet-$name.png")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

/** What the panel and the app do with a link. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class CastTest {
    @get:Rule val rule = createComposeRule()

    private fun orders(core: FakeCore) = synchronized(core.asked) { core.asked.filter { it.startsWith("cast.do ") }.map { it.removePrefix("cast.do ") } }

    @Test
    fun `while a TV is linked an episode picked anywhere goes to it and the panel opens`() {
        val core = FakeCore(mapOf("cast" to castPanel(), "cast.do" to "{}", "library" to someLibrary()))
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(core, Held.Slab) { nav }
        rule.runOnIdle { nav.open(Route.Player(52)) }
        rule.waitForIdle()
        assertEquals(Route.Cast, nav.here)
        rule.waitUntil(5_000) { orders(core).contains("""{"episode":{"file":52}}""") }
    }

    @Test
    fun `nothing linked, an episode opens the player`() {
        val core = FakeCore(mapOf("cast" to "{}", "library" to someLibrary()))
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(core, Held.Slab) { nav }
        rule.runOnIdle { nav.open(Route.Player(52)) }
        rule.waitForIdle()
        assertEquals(Route.Player(52), nav.here)
    }

    @Test
    fun `the panel's buttons are orders, given in turn`() {
        val core = FakeCore(mapOf("cast" to castPanel(), "cast.do" to "{}", "library" to someLibrary()))
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Cast) } }
        rule.onNodeWithContentDescription("Pause").performClick()
        rule.onNodeWithContentDescription("Forward 10 seconds").performClick()
        rule.onNodeWithContentDescription("Next episode").performClick()
        rule.onNodeWithText("Stop casting").performClick()
        rule.waitUntil(5_000) { orders(core).size == 4 }
        assertEquals(listOf("\"toggle\"", """{"jump":{"by":10.0}}""", "\"next\"", "\"stop\""), orders(core))
    }

    @Test
    fun `the rewatch question and the rating prompt are orders`() {
        val core = FakeCore(mapOf("cast" to castPanel(extra = ""","rewatch":false"""), "cast.do" to "{}", "library" to someLibrary()))
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Cast) } }
        rule.onNodeWithText("Rewatching show?").performClick()
        rule.waitUntil(5_000) { orders(core) == listOf("\"rewatch\"") }
    }

    @Test
    fun `the rating prompt rates or is put off`() {
        val core = FakeCore(mapOf("cast" to castPanel(extra = ""","rate":{"series":3}"""), "cast.do" to "{}", "library" to someLibrary()))
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Cast) } }
        rule.onNodeWithText("Not now").performClick()
        rule.onNodeWithText("Rate").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Save").performClick()
        rule.waitUntil(5_000) { orders(core).size == 2 }
        assertEquals(listOf("\"not_now\"", """{"rate":{"series":3,"score":8.0}}"""), orders(core))
    }

    @Test
    fun `a failed episode offers Try again`() {
        val core = FakeCore(mapOf("cast" to failed, "cast.do" to "{}", "library" to someLibrary()))
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Cast) } }
        rule.onNodeWithText("This episode's audio (TrueHD) cannot be cast.").assertExists()
        rule.onNodeWithText("Try again").performClick()
        rule.waitUntil(5_000) { orders(core) == listOf("\"retry\"") }
    }

    @Test
    fun `the strip leads back to the panel, and Back leaves it one step at a time`() {
        val core = FakeCore(mapOf("cast" to castPanel(), "library" to someLibrary()))
        val nav = Nav().apply { go(Tab.Library); open(Route.Show(3)) }
        lateinit var back: OnBackPressedDispatcher
        rule.show(core, Held.Slab) {
            back = LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher
            nav
        }
        rule.onNodeWithText("Lantern Harbour").performClick()
        rule.waitForIdle()
        assertEquals(Route.Cast, nav.here)
        rule.runOnUiThread { back.onBackPressed() }
        rule.waitForIdle()
        assertEquals(Route.Show(3), nav.here)
    }

    @Test
    fun `Android 17 asks for the local network only where the app targets it`() {
        assertTrue(asksLocalNetwork(37, 37, granted = false))
        assertFalse(asksLocalNetwork(37, 36, granted = false))
        assertFalse(asksLocalNetwork(37, 37, granted = true))
        assertFalse(asksLocalNetwork(36, 37, granted = false))
    }
}
