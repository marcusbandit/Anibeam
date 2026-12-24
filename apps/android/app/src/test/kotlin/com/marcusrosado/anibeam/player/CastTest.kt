package com.marcusrosado.anibeam.player

import android.os.Looper
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.marcusrosado.anibeam.Catalog
import com.marcusrosado.anibeam.FakeCore
import com.marcusrosado.anibeam.FakePlayback
import com.marcusrosado.anibeam.Held
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.core.read
import com.marcusrosado.anibeam.inPlace
import com.marcusrosado.anibeam.playerNav
import com.marcusrosado.anibeam.shoot
import com.marcusrosado.anibeam.showPlayer
import com.marcusrosado.anibeam.someLibrary
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.Tab
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.File
import java.time.Duration

/** A made-up Chromecast and a made-up TV on a made-up network. */
private val tv = CastDevice("dlna:http://198.51.100.40:9197/dmr", "Living Room TV", "TV")
private val stick = CastDevice("cast:4f2a", "Bedroom", "Chromecast Ultra")

private val episode = Shown(
    file = 41,
    title = "Signal Over Saltmarsh",
    episode = "The Night Ferry",
    duration = 1420.0,
    prev = true,
    next = true,
)

/** The episode on the TV, the phone its remote. */
private val onTv = episode.copy(cast = CastShown(device = "Living Room TV", line = "Playing"))

/** The sheet open, two devices found, the TV playing it. */
private val looking = episode.copy(
    paused = true,
    cast = CastShown(device = "Living Room TV", line = "Paused", looking = true, devices = listOf(tv.copy(on = true), stick)),
)

private val catalog by lazy { Catalog(File(System.getProperty("anibeam.i18n")!!, "en")) }

/** The app on the Library tab over [playback], held as [held]. */
private fun ComposeContentTestRule.showLibrary(playback: Playback, held: Held, nav: Nav) {
    inPlace()
    Words.source = catalog::word
    Words.changed()
    RuntimeEnvironment.setQualifiers(held.qualifiers)
    setContent {
        CompositionLocalProvider(
            LocalCore provides FakeCore(mapOf("library" to someLibrary())),
            LocalPlayback provides playback,
        ) {
            AnibeamTheme(AnibeamDark) { Shell(nav, held.seam) }
        }
    }
    waitForIdle()
}

private fun libraryNav() = Nav().apply { go(Tab.Library) }

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class CastTest {
    @get:Rule val rule = createComposeRule()

    @After fun letGo() = Multicast.release()

    @Test
    fun `only a phone and a target of Android 17 ask for the local network`() {
        assertFalse(asksLocalNetwork(sdk = 36, target = 36, granted = false))
        assertFalse("a target of 36 keeps it through INTERNET", asksLocalNetwork(sdk = 37, target = 36, granted = false))
        assertTrue(asksLocalNetwork(sdk = 37, target = 37, granted = false))
        assertFalse(asksLocalNetwork(sdk = 37, target = 37, granted = true))
        val once = Access.Asking.refused()
        assertEquals(Access.Refused(1), once)
        assertFalse(once.toSettings)
        assertTrue("after two refusals only Settings can grant it", once.refused().toSettings)
    }

    @Test
    fun `the asks are the JSON the Rust player reads`() {
        assertEquals("""{"cast":"look"}""", CastFind.json)
        assertEquals("""{"cast":"done"}""", CastDone.json)
        assertEquals("""{"cast":"stop"}""", CastStop.json)
        assertEquals("""{"cast":{"to":{"device":"dlna:http://198.51.100.40:9197/dmr"}}}""", CastTo(tv.id).json)
        assertEquals("""{"cast":{"to":{"device":"a\"b"}}}""", CastTo("a\"b").json)
    }

    @Test
    fun `the cast reads as the Rust player writes it`() {
        val json = """{"file":41,"paused":true,"cast":{"device":"Bedroom","line":"Paused","looking":true,""" +
            """"devices":[{"id":"cast:4f2a","name":"Bedroom","kind":"Chromecast Ultra","on":true}]}}"""
        val shown = Answer(json.encodeToByteArray()).read<Shown>()
        assertEquals("Bedroom", shown.casting?.device)
        assertEquals(listOf(stick.copy(on = true)), shown.cast?.devices)
        assertEquals(null, Answer("""{"file":41}""".encodeToByteArray()).read<Shown>().casting)
        // The sheet open with nothing casting is no cast
        val open = Answer("""{"file":41,"cast":{"looking":true}}""".encodeToByteArray()).read<Shown>()
        assertEquals(null, open.casting)
        assertTrue(open.cast!!.looking)
    }

    @Test
    fun `while a TV plays it the player says where, and its buttons are the remote`() {
        val playback = FakePlayback(onTv)
        rule.showPlayer(playback, Held.Side)
        rule.onNodeWithText("Playing on Living Room TV").assertExists()
        rule.onNodeWithContentDescription("Casting to Living Room TV").assertExists()
        rule.onNodeWithContentDescription("Pause").performClick()
        assertTrue("\"toggle\"" in playback.asked)
    }

    @Test
    fun `the sheet looks for devices with multicast open, and a tap casts`() {
        val playback = FakePlayback(episode)
        rule.showPlayer(playback, Held.Side)
        rule.onNodeWithContentDescription("Cast to a TV").performClick()
        rule.waitForIdle()
        assertTrue(CastFind.json in playback.asked)
        assertTrue("mDNS answers come through", Multicast.held)
        playback.shown.value = episode.copy(cast = CastShown(looking = true, devices = listOf(tv, stick)))
        rule.waitForIdle()
        rule.onNodeWithText("Cast to").assertExists()
        rule.onNodeWithText("Chromecast Ultra").assertExists()
        rule.onNodeWithText("Bedroom").performClick()
        rule.waitForIdle()
        val asked = playback.asked.filter { it.contains("cast") }
        assertEquals(listOf(CastFind.json, CastTo(stick.id).json, CastDone.json), asked)
        // The look runs on in the core after the sheet shut; multicast goes when it ends
        assertTrue(Multicast.held)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(LOOK_FOR_MS))
        assertFalse(Multicast.held)
    }

    @Test
    fun `a look that found nothing says so and can look again`() {
        val playback = FakePlayback(episode)
        rule.showPlayer(playback, Held.Slab)
        rule.onNodeWithContentDescription("Cast to a TV").performClick()
        rule.waitForIdle()
        rule.mainClock.advanceTimeBy(LOOK_FOR_MS + 500)
        rule.waitForIdle()
        rule.onNodeWithText("No Chromecasts or TVs found").assertExists()
        rule.onNodeWithText("Look again").performClick()
        rule.waitForIdle()
        assertEquals(2, playback.asked.count { it == CastFind.json })
    }

    @Test
    fun `the sheet stops a cast that plays`() {
        val playback = FakePlayback(looking)
        rule.showPlayer(playback, Held.Slab)
        rule.onNodeWithContentDescription("Casting to Living Room TV").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Stop casting to Living Room TV").performClick()
        rule.waitForIdle()
        assertTrue(CastStop.json in playback.asked)
        // A tap on the one that plays already only closes the sheet
        rule.onNodeWithContentDescription("Casting to Living Room TV").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Living Room TV").performClick()
        rule.waitForIdle()
        assertFalse(playback.asked.any { it.startsWith("""{"cast":{"to"""") })
    }

    @Test
    fun `with the player closed a tile is the way back to the remote`() {
        val playback = FakePlayback(onTv)
        val nav = libraryNav()
        rule.showLibrary(playback, Held.Slab, nav)
        rule.onNodeWithText("Playing on Living Room TV").assertExists()
        rule.onNodeWithText("Signal Over Saltmarsh").assertExists()
        rule.onNodeWithContentDescription("Pause").performClick()
        rule.onNodeWithContentDescription("Stop casting to Living Room TV").performClick()
        assertEquals(listOf("\"toggle\"", CastStop.json), playback.asked.filter { it == "\"toggle\"" || "cast" in it })
        rule.onNodeWithText("Playing on Living Room TV").performClick()
        rule.waitForIdle()
        assertEquals(Route.Player(41), nav.here)
        // The player hides the tile; its own card says the same
        rule.onNodeWithText("Playing on Living Room TV").assertExists()
        rule.onNodeWithContentDescription("Stop casting to Living Room TV").assertDoesNotExist()
    }

    @Test
    fun `a finished episode has no Cast button`() {
        rule.showPlayer(FakePlayback(episode.copy(next = false, replay = true, paused = true)), Held.Slab)
        rule.onNodeWithContentDescription("Cast to a TV").assertDoesNotExist()
        rule.onNodeWithContentDescription("Lock").assertExists()
    }

    @Test
    fun `nothing casting, no tile`() {
        val playback = FakePlayback(episode)
        rule.showLibrary(playback, Held.Slab, libraryNav())
        rule.onNodeWithText("Playing on", substring = true).assertDoesNotExist()
    }
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class CastShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    @After fun letGo() = Multicast.release()

    @Test
    fun player() {
        val playback = FakePlayback(onTv, At(498.0, 0.0))
        rule.showPlayer(playback, held, nav = playerNav())
        rule.shoot("cast-player-${held.name.lowercase()}")
        playback.shown.value = looking
        rule.onNodeWithContentDescription("Casting to Living Room TV").performClick()
        rule.waitForIdle()
        rule.shoot("cast-sheet-${held.name.lowercase()}")
    }

    @Test
    fun searching() {
        val playback = FakePlayback(episode)
        rule.showPlayer(playback, held)
        rule.onNodeWithContentDescription("Cast to a TV").performClick()
        rule.waitForIdle()
        rule.shoot("cast-searching-${held.name.lowercase()}")
        rule.mainClock.advanceTimeBy(LOOK_FOR_MS + 500)
        rule.waitForIdle()
        rule.shoot("cast-none-${held.name.lowercase()}")
    }

    @Test
    fun tile() {
        rule.showLibrary(FakePlayback(onTv), held, libraryNav())
        rule.shoot("cast-tile-${held.name.lowercase()}")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}
