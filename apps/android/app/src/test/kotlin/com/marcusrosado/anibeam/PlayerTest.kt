package com.marcusrosado.anibeam

import android.view.Surface
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.test.espresso.Espresso
import androidx.compose.ui.test.performTouchInput
import com.marcusrosado.anibeam.cast.Casting
import com.marcusrosado.anibeam.cast.LocalCasting
import com.marcusrosado.anibeam.core.LocalCore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.player.At
import com.marcusrosado.anibeam.player.Do
import com.marcusrosado.anibeam.player.LocalPicture
import com.marcusrosado.anibeam.player.LocalPlayback
import com.marcusrosado.anibeam.player.NextUp
import com.marcusrosado.anibeam.player.Notice
import com.marcusrosado.anibeam.player.Playback
import com.marcusrosado.anibeam.player.RateAsk
import com.marcusrosado.anibeam.player.Shown
import com.marcusrosado.anibeam.player.TrackRow
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.Tab
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamLight
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/** A player that plays nothing and shows what it is told. */
class FakePlayback(shown: Shown, at: At = At()) : Playback {
    override val shown = MutableStateFlow(shown)
    override val at = MutableStateFlow(at)
    val asked = mutableListOf<String>()

    override fun ask(what: Do) {
        synchronized(asked) { asked += what.json }
    }

    override fun attach(surface: Surface, width: Int, height: Int) = Unit
    override fun resize(width: Int, height: Int) = Unit
    override fun detach() = Unit
}

/** A made-up frame, letterboxed as mpv letterboxes one: dusk over two hills. */
@Composable
private fun Still(modifier: Modifier) {
    BoxWithConstraints(modifier, Alignment.Center) {
        Canvas(Modifier.aspectRatio(16f / 9f, matchHeightConstraintsFirst = maxWidth / maxHeight > 16f / 9f)) {
            drawRect(Brush.verticalGradient(listOf(Color(0xFF2B3A67), Color(0xFFE88D67), Color(0xFFF3C178))))
            drawCircle(Color(0xFFFFF1D0), size.height * 0.12f, Offset(size.width * 0.68f, size.height * 0.52f))
            val far = Path().apply {
                moveTo(0f, size.height * 0.7f)
                cubicTo(size.width * 0.3f, size.height * 0.5f, size.width * 0.6f, size.height * 0.85f, size.width, size.height * 0.62f)
                lineTo(size.width, size.height); lineTo(0f, size.height); close()
            }
            drawPath(far, Color(0xFF3E4C59))
            val near = Path().apply {
                moveTo(0f, size.height * 0.86f)
                cubicTo(size.width * 0.4f, size.height * 0.72f, size.width * 0.7f, size.height * 0.95f, size.width, size.height * 0.8f)
                lineTo(size.width, size.height); lineTo(0f, size.height); close()
            }
            drawPath(near, Color(0xFF1F2933))
            drawRect(Color.Black.copy(alpha = 0.05f), Offset.Zero, Size(size.width, size.height))
        }
    }
}

private val catalog by lazy { Catalog(File(System.getProperty("anibeam.i18n")!!, "en")) }

/** The app at the player over [playback], held as [held]. */
fun ComposeContentTestRule.showPlayer(playback: Playback, held: Held, dark: Boolean = true, nav: Nav = playerNav()) {
    inPlace()
    warmGraphics()
    Words.source = catalog::word
    Words.changed()
    RuntimeEnvironment.setQualifiers(held.qualifiers)
    val core = FakeCore(emptyMap())
    setContent {
        CompositionLocalProvider(
            LocalCore provides core,
            LocalCasting provides Casting(core, CoroutineScope(Dispatchers.Unconfined)),
            LocalPlayback provides playback,
            LocalPicture provides { m -> Still(m) },
        ) {
            AnibeamTheme(if (dark) AnibeamDark else AnibeamLight) { Shell(nav, held.seam) }
        }
    }
    waitForIdle()
}

fun playerNav() = Nav().apply {
    go(Tab.Library)
    open(Route.Show(3))
    open(Route.Player(41))
}

private val playing = Shown(
    file = 41,
    title = "Lantern Harbour",
    episode = "The Lighthouse Keeper's Daughter",
    duration = 1420.0,
    prev = true,
    next = true,
    bands = listOf(listOf(62.0, 152.0), listOf(1302.0, 1392.0)),
    chapters = listOf(62.0, 152.0, 760.0, 1302.0),
)

/** A file with two languages of sound and three subtitle tracks, the signs one picked. */
private val tracked = playing.copy(
    audio = listOf(TrackRow(1, "Japanese", on = true), TrackRow(2, "English")),
    subtitles = listOf(TrackRow(1, "Full Dialogue · English"), TrackRow(2, "Signs · English", on = true), TrackRow(3, "Spanish (file)")),
    chapterTitles = listOf("Opening", "Part A", "Part B", "Ending"),
)

/** Every state the page has, by name. */
private val states: Map<String, Pair<Shown, At>> = mapOf(
    "waiting" to (Shown(file = 41, waiting = true) to At()),
    "playing" to (playing to At(498.0, 640.0)),
    "paused" to (
        playing.copy(paused = true, skip = "Skip intro", notice = Notice("Resumed at 1:08", "Start over")) to
            At(71.0, 300.0)
        ),
    "credits" to (playing.copy(nextUp = NextUp("Next", counting = true), skip = "Skip outro") to At(1395.0, 1420.0)),
    "ended" to (playing.copy(next = false, paused = true, replay = true) to At(1420.0, 1420.0)),
    "error" to (Shown(file = 41, error = "This file did not play: the computer did not answer.") to At()),
    "tracks" to (tracked.copy(paused = true, speed = 1.5) to At(498.0, 640.0)),
    "holding" to (tracked.copy(speed = 1.25, holding = true) to At(498.0, 640.0)),
    "marking" to (tracked.copy(paused = true, canMark = true, notice = Notice("Marked watched")) to At(1300.0, 1420.0)),
    "rewatch" to (playing.copy(rewatch = false) to At(12.0, 120.0)),
    "rating" to (playing.copy(rate = RateAsk(3), nextUp = NextUp("Next season", counting = false)) to At(1400.0, 1420.0)),
)

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class PlayerShots(private val held: Held, private val dark: Boolean) {
    @get:Rule val rule = createComposeRule()

    @Test
    fun everyState() {
        val playback = FakePlayback(Shown(file = 41, waiting = true))
        rule.showPlayer(playback, held, dark)
        for ((name, state) in states) {
            playback.shown.value = state.first
            playback.at.value = state.second
            rule.waitForIdle()
            rule.shoot("player-$name-${held.name.lowercase()}-${if (dark) "dark" else "light"}")
        }
        playback.shown.value = tracked.copy(paused = true)
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Subtitles").performClick()
        rule.waitForIdle()
        rule.shoot("player-subtitles-sheet-${held.name.lowercase()}-${if (dark) "dark" else "light"}")
        playback.shown.value = tracked.copy(paused = true, subtitleDelay = -0.25, subSize = 1.2, fill = true, sleepMinutes = 30)
        rule.onNodeWithText("Signs · English").performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("More").performClick()
        rule.waitForIdle()
        rule.shoot("player-more-sheet-${held.name.lowercase()}-${if (dark) "dark" else "light"}")
        rule.onNodeWithContentDescription("Audio 0.1 s later").performClick()
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Chapters").performClick()
        rule.waitForIdle()
        rule.shoot("player-chapters-sheet-${held.name.lowercase()}-${if (dark) "dark" else "light"}")
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Lock").performClick()
        rule.onRoot().performTouchInput { click(center) }
        rule.waitForIdle()
        rule.shoot("player-locked-${held.name.lowercase()}-${if (dark) "dark" else "light"}")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0} dark={1}")
        fun held() = Held.entries.flatMap { listOf(arrayOf<Any>(it, true), arrayOf<Any>(it, false)) }
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class PlayerTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `the page opens its episode and the buttons ask the player`() {
        val playback = FakePlayback(playing.copy(file = 0))
        rule.showPlayer(playback, Held.Side)
        assertTrue(playback.asked.first().startsWith("""{"open":{"file":41,"page":"""))
        playback.shown.value = playing
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Pause").performClick()
        rule.onNodeWithContentDescription("Next episode").performClick()
        assertTrue(playback.asked.containsAll(listOf("\"toggle\"", "\"next\"")))
    }

    @Test
    fun `back leaves the player, and the episode closes for the page that opened it`() {
        val playback = FakePlayback(playing)
        val nav = playerNav()
        rule.showPlayer(playback, Held.Slab, nav = nav)
        val page = Regex(""""page":(\d+)""").find(playback.asked.first())!!.groupValues[1]
        rule.onNodeWithContentDescription("Back").performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(3), nav.here)
        rule.waitUntil(5_000) { """{"close":{"page":$page}}""" in playback.asked }
    }

    @Test
    fun `a refusal offers the way back and another try`() {
        val playback = FakePlayback(Shown(file = 41, error = "The computer did not answer."))
        val nav = playerNav()
        rule.showPlayer(playback, Held.Slab, nav = nav)
        rule.onNodeWithText("Try again").performClick()
        val opens = playback.asked.filter { it.startsWith("""{"open":{"file":41,""") }
        assertEquals(2, opens.size)
        assertEquals("the same page asks again", opens[0], opens[1])
    }

    @Test
    fun `the pickers ask for a track and a speed, and a held finger for twice the speed`() {
        val playback = FakePlayback(tracked)
        rule.showPlayer(playback, Held.Side)
        rule.onNodeWithContentDescription("Subtitles").performClick()
        rule.onNodeWithText("Spanish (file)").performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Subtitles").performClick()
        rule.onNodeWithText("Subtitles off").performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Audio track").performClick()
        rule.onNodeWithText("English").performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Speed").performClick()
        rule.onNodeWithText("1.5×").performClick()
        rule.waitForIdle()
        rule.onRoot().performTouchInput { longClick(center) }
        rule.waitForIdle()
        val asked = playback.asked.filter { it.contains("control") }
        assertEquals(
            listOf(
                """{"control":{"subtitles":{"id":3}}}""",
                """{"control":{"subtitles":{}}}""",
                """{"control":{"audio":{"id":2}}}""",
                """{"control":{"speed":{"to":1.5}}}""",
                """{"control":{"hold":{"on":true}}}""",
                """{"control":{"hold":{"on":false}}}""",
            ),
            asked,
        )
    }

    @Test
    fun `the delays step and reset, Mark asks, and the lock holds Back until Unlock`() {
        val playback = FakePlayback(tracked.copy(canMark = true, subtitleDelay = 0.2))
        val nav = playerNav()
        rule.showPlayer(playback, Held.Side, nav = nav)
        rule.onNodeWithContentDescription("Mark watched").performClick()
        rule.onNodeWithContentDescription("More").performClick()
        rule.onNodeWithContentDescription("Subtitles 0.1 s earlier").performClick()
        rule.onNodeWithContentDescription("Audio 0.1 s later").performClick()
        rule.onAllNodesWithContentDescription("Reset to 0 until the next file")[0].performClick()
        rule.waitForIdle()
        assertEquals(
            listOf(
                """{"control":"mark"}""",
                """{"control":{"delay":{"of":"subtitles","by":-0.1}}}""",
                """{"control":{"delay":{"of":"audio","by":0.1}}}""",
                """{"control":{"delay":{"of":"subtitles"}}}""",
            ),
            playback.asked.filter { it.contains("control") },
        )
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Lock").performClick()
        rule.waitForIdle()
        Espresso.pressBack()
        rule.waitForIdle()
        assertEquals(Route.Player(41), nav.here)
        rule.onNodeWithText("Unlock").performClick()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Back").assertExists()
    }

    @Test
    fun `the rest asks for a subtitle size, Fill and a sleep timer, and a chapter jumps there`() {
        val playback = FakePlayback(tracked.copy(subSize = 2.0))
        rule.showPlayer(playback, Held.Side)
        rule.onNodeWithContentDescription("More").performClick()
        rule.onNodeWithContentDescription("Larger subtitles").assertIsNotEnabled()
        rule.onNodeWithContentDescription("Smaller subtitles").performClick()
        rule.onNodeWithText("Fill screen").performClick()
        rule.onNodeWithText("Sleep timer").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("30 min").performClick()
        rule.waitForIdle()
        // The timer closes back to More, and Back closes that
        rule.onNodeWithText("Fill screen").assertExists()
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithContentDescription("Chapters").performClick()
        rule.onNodeWithText("Part B").performClick()
        rule.waitForIdle()
        assertEquals(
            listOf(
                """{"control":{"sub_size":{"by":-0.1}}}""",
                """{"control":{"fill":{"on":true}}}""",
                """{"control":{"sleep":{"minutes":30}}}""",
            ),
            playback.asked.filter { it.contains("control") },
        )
        assertTrue(playback.asked.contains("""{"seek":{"to":760.0}}"""))
    }

    @Test
    fun `a scrub let go of seeks, and one the system takes away does not`() {
        val playback = FakePlayback(tracked.copy(paused = true), At(498.0, 640.0))
        rule.showPlayer(playback, Held.Slab)
        val bar = rule.onNode(SemanticsMatcher.keyIsDefined(androidx.compose.ui.semantics.SemanticsActions.SetProgress))
        bar.performTouchInput { down(center); moveBy(Offset(width / 8f, 0f)); moveBy(Offset(width / 8f, 0f)); cancel() }
        rule.waitForIdle()
        assertTrue(playback.asked.none { it.contains("seek") })
        bar.performTouchInput { down(center); moveBy(Offset(width / 8f, 0f)); moveBy(Offset(width / 8f, 0f)); up() }
        rule.waitForIdle()
        assertTrue(playback.asked.any { it.contains("seek") })
    }

    @Test
    fun `the rewatch question and the rating prompt ask for what they say`() {
        val playback = FakePlayback(playing.copy(rewatch = false))
        rule.showPlayer(playback, Held.Slab)
        rule.onNodeWithText("Rewatching show?").performClick()
        playback.shown.value = playing.copy(rate = RateAsk(3))
        rule.waitForIdle()
        rule.onNodeWithText("Not now").performClick()
        rule.onNodeWithText("Rate").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Save").performClick()
        rule.waitForIdle()
        assertEquals(listOf("\"rewatch\"", "\"not_now\"", """{"rate":{"series":3,"score":8.0}}"""), playback.asked.filter { it.contains("rewatch") || it.contains("rate") || it.contains("not_now") })
    }

    @Test
    fun `the next pill and the skip chip ask for what they say`() {
        val playback = FakePlayback(playing.copy(nextUp = NextUp("Next"), skip = "Skip outro"))
        rule.showPlayer(playback, Held.Open)
        rule.onNodeWithText("Stay").performClick()
        rule.onNodeWithText("Skip outro").performClick()
        assertTrue(playback.asked.containsAll(listOf("\"stay\"", "\"skip\"")))
    }
}
