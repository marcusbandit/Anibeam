package com.marcusrosado.anibeam

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.espresso.Espresso
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.player.LocalPicture
import com.marcusrosado.anibeam.player.LocalPlayback
import com.marcusrosado.anibeam.player.Playback
import com.marcusrosado.anibeam.player.RoomAsk
import com.marcusrosado.anibeam.player.RoomFollow
import com.marcusrosado.anibeam.player.Rooms
import com.marcusrosado.anibeam.player.Shown
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.Tab
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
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

/**
 * A core that knows only rooms: [answer] gives each room ask's view by the ask's JSON, and
 * every ask is kept in [asked].
 */
class RoomCore(var answer: (String) -> String) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    val asked = mutableListOf<String>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        if (name != "room") throw CoreException("no answer for $name")
        return Answer(answer(text).encodeToByteArray())
    }

    fun rooms() = synchronized(asked) { asked.filter { it.startsWith("room ") }.map { it.removePrefix("room ") } }
}

/** Alex Example hosts; Sam Example is downloading Paper Comet's third episode and Robin Example lacks it. */
private const val HOSTING = """{"name":"Alex Example","room":{"code":"K7QM2X","link":"https://rooms.example.com/K7QM2X",
"host":true,"watching":"Paper Comet, Episode 3","file":41,"driving":true,
"gate":{"line":"1 of 3 ready, 33%","ready":1,"total":3},"people":"3 people","members":[
{"id":1,"name":"Alex Example","initial":"A","hue":2,"host":true,"you":true,"state":"Ready","look":"ready","later":true},
{"id":2,"name":"Sam Example","initial":"S","hue":5,"state":"42%","look":"downloading","done":0.427,"speed":1200000,
"eta":300,"route":"Host's torrent","peers":"5 peers, 2 seeding","removable":true},
{"id":3,"name":"Robin Example","initial":"R","hue":1,"state":"Doesn't have it","look":"missing","removable":true}],
"offset":"+0.5 s","suggested":{"line":"The openings suggest +1.0 s","offset":1.0,"differs":true},
"asks_more":true,"leave_asks":true}}"""

/** Robin Example in Alex Example's room, without the episode. */
private const val LACKING = """{"name":"Robin Example","room":{"code":"K7QM2X","link":"https://rooms.example.com/K7QM2X",
"watching":"Paper Comet, Episode 3","people":"2 people","members":[
{"id":1,"name":"Alex Example","initial":"A","hue":2,"host":true,"state":"Ready","look":"ready"},
{"id":3,"name":"Robin Example","initial":"R","hue":1,"you":true,"look":"missing","offer":true}],
"offset":"0.0 s","asks_more":true}}"""

private val catalog by lazy { Catalog(File(System.getProperty("anibeam.i18n")!!, "en")) }

/** The app over [core] at [nav], following the room as the activity does. */
fun ComposeContentTestRule.showRoom(core: Core, nav: Nav, held: Held = Held.Slab, playback: Playback = FakePlayback(Shown())) {
    inPlace()
    Words.source = catalog::word
    Words.changed()
    RuntimeEnvironment.setQualifiers(held.qualifiers)
    setContent {
        CompositionLocalProvider(LocalCore provides core, LocalPlayback provides playback, LocalPicture provides { m -> Box(m.background(Color.Black)) }) {
            AnibeamTheme(AnibeamDark) {
                RoomFollow(nav)
                Shell(nav, held.seam)
            }
        }
    }
    waitForIdle()
}

private fun roomNav(code: String = "") = Nav().apply {
    go(Tab.Library)
    open(Route.Room(code))
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class RoomTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `a link with a name saved joins its room at once`() {
        val core = RoomCore { if (it.startsWith("{\"join\"")) HOSTING else """{"name":"Alex Example"}""" }
        rule.showRoom(core, roomNav("k7qm2x"))
        rule.waitUntil(5_000) { core.rooms().any { it.startsWith("{\"join\"") } }
        assertEquals("""{"join":{"code":"k7qm2x"}}""", core.rooms().first { it.startsWith("{\"join\"") })
        rule.onNodeWithText("Paper Comet, Episode 3").assertExists()
    }

    @Test
    fun `without a name a link asks for one, then joins with it`() {
        val core = RoomCore { if (it.startsWith("{\"join\"")) LACKING else "{}" }
        rule.showRoom(core, roomNav("K7QM2X"))
        rule.onNode(hasSetTextAction()).performTextInput("Robin Example")
        rule.onNodeWithText("Join the room").performClick()
        rule.waitForIdle()
        assertEquals(listOf("\"read\"", """{"join":{"code":"K7QM2X","name":"Robin Example"}}"""), core.rooms())
        rule.onNodeWithText("Get episode").assertExists()
    }

    @Test
    fun `a link's join that fails after the name was saved is not sent again`() {
        val core = RoomCore {
            when {
                it.startsWith("{\"join\"") -> """{"name":"Robin Example","error":"No room has that code."}"""
                else -> "{}"
            }
        }
        rule.showRoom(core, roomNav("K7QM2X"))
        rule.onNode(hasSetTextAction()).performTextInput("Robin Example")
        rule.onNodeWithText("Join the room").performClick()
        rule.waitForIdle()
        assertEquals(1, core.rooms().count { it.startsWith("{\"join\"") })
        rule.onNodeWithText("No room has that code.").assertExists()
    }

    @Test
    fun `Back closes the name form before it leaves the page`() {
        val nav = roomNav("K7QM2X")
        rule.showRoom(RoomCore { "{}" }, nav)
        rule.onNodeWithText("Join the room").assertExists()
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithText("Join the room").assertDoesNotExist()
        assertEquals(Route.Room("K7QM2X"), nav.here)
    }

    @Test
    fun `Back closes the Leave and Remove questions before it leaves`() {
        val nav = roomNav()
        rule.showRoom(RoomCore { HOSTING }, nav)
        rule.onNodeWithText("Leave the room").performScrollTo().performClick()
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithText("Leave the room").performScrollTo().assertExists()
        rule.onAllNodesWithContentDescription("Remove from the room").onFirst().performScrollTo().performClick()
        Espresso.pressBack()
        rule.waitForIdle()
        rule.onNodeWithText("Remove Sam Example from the room?").assertDoesNotExist()
        assertEquals(Route.Room(), nav.here)
    }

    @Test
    fun `starting a room with no name asks for the name and starts with it`() {
        val core = RoomCore { if (it.startsWith("{\"start\"")) HOSTING else "{}" }
        rule.showRoom(core, roomNav())
        rule.onNodeWithText("Start a room").performClick()
        rule.onNode(hasSetTextAction()).performTextInput("Alex Example")
        rule.onNodeWithText("Start the room").performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().contains("""{"start":{"here":false,"name":"Alex Example"}}"""))
        rule.onNodeWithText("K7QM2X").assertDoesNotExist()
        rule.onNodeWithContentDescription("Show room code").performClick()
        rule.onNodeWithText("K7QM2X").assertExists()
    }

    @Test
    fun `the host's gate starts now or waits for everyone`() {
        val core = RoomCore { HOSTING }
        rule.showRoom(core, roomNav())
        rule.onNodeWithText("Start anyway").performScrollTo().performClick()
        rule.onNodeWithText("Wait for everyone").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().containsAll(listOf("""{"gate":{"wait":false}}""", """{"gate":{"wait":true}}""")))
    }

    @Test
    fun `removing someone asks first, and Leave asks first while others are here`() {
        val core = RoomCore { HOSTING }
        rule.showRoom(core, roomNav())
        rule.onAllNodesWithContentDescription("Remove from the room").onFirst().performScrollTo().performClick()
        rule.onNodeWithText("Remove Sam Example from the room?").assertExists()
        rule.onNodeWithText("Remove").performScrollTo().performClick()
        rule.onNodeWithText("Leave the room").performScrollTo().performClick()
        rule.onNodeWithText("Leave").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().containsAll(listOf("""{"kick":{"member":2}}""", "\"leave\"")))
    }

    @Test
    fun `the host picks who controls playback`() {
        val core = RoomCore { HOSTING }
        rule.showRoom(core, roomNav())
        rule.onNodeWithText("Host only").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().contains("""{"control":{"host":true}}"""))
    }

    @Test
    fun `Get episode on a numbered episode asks how much of the show`() {
        val core = RoomCore { LACKING }
        rule.showRoom(core, roomNav())
        rule.onNodeWithText("Get episode").performScrollTo().performClick()
        rule.onNodeWithText("And the next three").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().contains("""{"fetch":{"more":{"k":"next","count":3}}}"""))
    }

    @Test
    fun `the room's episode opens the player`() {
        val core = RoomCore { LACKING }
        val nav = roomNav()
        rule.showRoom(core, nav)
        core.says.tryEmit(Said.Event("RoomEpisode", buildJsonObject { put("file", JsonPrimitive(41)) }, null, null))
        rule.waitForIdle()
        assertEquals(Route.Player(41), nav.here)
    }

    @Test
    fun `the room's episode goes back to a player further down rather than stacking another`() {
        val core = RoomCore { LACKING }
        val playback = FakePlayback(Shown(file = 5, title = "Paper Comet", episode = "Episode 2", duration = 1420.0, paused = true))
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Player(5))
            open(Route.Room())
        }
        rule.showRoom(core, nav, playback = playback)
        core.says.tryEmit(Said.Event("RoomEpisode", buildJsonObject { put("file", JsonPrimitive(9)) }, null, null))
        rule.waitForIdle()
        assertEquals(Route.Player(5), nav.here)
        assertEquals(listOf(Route.Library, Route.Player(5)), nav.stacks[Tab.Library.ordinal].toList())
        assertTrue(synchronized(playback.asked) { playback.asked.any { it.startsWith("""{"open":{"file":9""") } })
    }

    @Test
    fun `a read overtaken by a newer ask does not bring back the room it saw`() {
        val gate = CompletableDeferred<String>()
        val core = object : Core {
            override val says = MutableSharedFlow<Said>()
            override suspend fun ask(name: String, body: ByteArray): Answer =
                Answer((if (body.decodeToString() == "\"read\"") gate.await() else """{"name":"Alex Example"}""").encodeToByteArray())
        }
        inPlace()
        val rooms = Rooms.of(core)
        runBlocking {
            val reading = launch(start = CoroutineStart.UNDISPATCHED) { rooms.ask(RoomAsk.Read) }
            rooms.ask(RoomAsk.Leave)
            gate.complete(HOSTING)
            reading.join()
        }
        assertEquals(null, rooms.view.value.room)
    }

    @Test
    fun `in the player the room can be left to follow, and its sheet nudges the offset`() {
        val core = RoomCore { HOSTING }
        runBlocking {
            inPlace()
            Rooms.of(core).ask(RoomAsk.Read)
        }
        val playback = FakePlayback(Shown(file = 41, title = "Paper Comet", episode = "Episode 3", duration = 1420.0, paused = true))
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Player(41))
        }
        rule.showRoom(core, nav, playback = playback)
        rule.onNodeWithContentDescription("Stop following the room").performClick()
        rule.onNodeWithContentDescription("Room, 3 people").performClick()
        rule.onNodeWithContentDescription("Half a second later").performScrollTo().performClick()
        rule.waitForIdle()
        assertTrue(core.rooms().containsAll(listOf("\"detach\"", """{"offset":{"by":0.5}}""")))
        // The room's next episode plays in this player, which the page keeps
        core.says.tryEmit(Said.Event("RoomEpisode", buildJsonObject { put("file", JsonPrimitive(42)) }, null, null))
        rule.waitForIdle()
        assertEquals(Route.Player(41), nav.here)
        assertTrue(synchronized(playback.asked) { playback.asked.any { it.startsWith("""{"open":{"file":42""") } })
    }
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class RoomShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name get() = held.name.lowercase()

    @Test
    fun outside() {
        rule.showRoom(RoomCore { """{"name":"Alex Example"}""" }, roomNav(), held)
        rule.shoot("room-outside-$name")
    }

    @Test
    fun hosting() {
        rule.showRoom(RoomCore { HOSTING }, roomNav(), held)
        rule.shoot("room-hosting-$name")
    }

    @Test
    fun gate() {
        val core = RoomCore { HOSTING }
        runBlocking {
            inPlace()
            Rooms.of(core).ask(RoomAsk.Read)
        }
        val playback = FakePlayback(Shown(file = 41, title = "Paper Comet", episode = "Episode 3", duration = 1420.0, paused = true))
        rule.showRoom(core, Nav().apply { go(Tab.Library); open(Route.Player(41)) }, held, playback)
        rule.shoot("room-gate-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}
