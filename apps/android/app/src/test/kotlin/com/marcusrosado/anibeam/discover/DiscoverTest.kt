package com.marcusrosado.anibeam.discover

import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import com.marcusrosado.anibeam.Held
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.shoot
import com.marcusrosado.anibeam.show
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableSharedFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** How the made-up core answers Discover. */
enum class Way { Full, Empty, Failed, Waiting }

/** A core with an invented season, invented recommendations and invented search hits. */
class DiscoverCore(var way: Way = Way.Full) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    val asked = mutableListOf<String>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        if (name == "call") return Answer("\"Ok\"".encodeToByteArray())
        return when (way) {
            Way.Waiting -> awaitCancellation()
            Way.Failed -> throw CoreException("AniList could not be reached")
            Way.Empty -> Answer(
                when (name) {
                    "discover-airing" -> """{"season":"Now","label":"Airing now","later":"Next","read":1766000000}"""
                    "discover-recommended" -> """{"scope":"All","state":"NoScores"}"""
                    else -> """{"shows":[]}"""
                }.encodeToByteArray(),
            )
            Way.Full -> Answer(
                when (name) {
                    "discover-airing" -> season(text.contains("\"filter\":\"lists\""))
                    "discover-recommended" -> picks()
                    "discover-search" -> """{"shows":[{"anilist":301,"title":"Velvet Orbit","year":2025},{"anilist":302,"series":9,"title":"Velvet Orbit: Second Lap","year":2026}]}"""
                    else -> throw CoreException("no answer for $name")
                }.encodeToByteArray(),
            )
        }
    }
}

private val TITLES = listOf(
    "Harbour Lights", "The Tin Astronomer", "Seven Lanterns", "Marigold Station", "Paper Wings",
    "North of Nowhere", "Quiet Engine", "Glass Orchard", "Rooftop Gardeners", "The Last Ferry",
    "Signal Fire", "Copper Moth",
)

private fun season(lists: Boolean): String {
    val now = System.currentTimeMillis() / 1000
    val shows = TITLES.mapIndexed { i, t ->
        val listed = i % 3 == 0
        val series = if (i % 4 == 1) ""","series":${i + 1}""" else ""
        """{"anilist":${200 + i},"title":"$t"$series${if (listed) ""","listed":true""" else ""},"score":${60 + i * 2},"next":{"episode":${3 + i % 5},"at":${now + 3600L * (i + 1) * 7}},"url":"https://anilist.co/anime/${200 + i}"}"""
    }.filterIndexed { i, _ -> !lists || i % 3 == 0 }
    val out = (0 until 4).joinToString(",") { i -> """{"anilist":${200 + i},"title":"${TITLES[i]}"${if (i % 4 == 1) ""","series":${i + 1}""" else ""},"episode":${2 + i},"at":${now - 3600L * (i + 1)}}""" }
    return """{"season":"Now","label":"Airing now","later":"Next","earlier":{"Season":{"name":"Summer","year":2026}},"counts":{"all":12,"lists":4,"library":3},"unhidden":${shows.size},"shows":[${shows.joinToString(",")}],"out":[$out],"read":${now - 600}}"""
}

private fun picks(): String {
    val shows = TITLES.reversed().take(8).mapIndexed { i, t -> """{"anilist":${400 + i},"title":"$t","forecast":${92 - i * 6},"year":${2019 + i % 6}}""" }
    return """{"scope":"All","state":"Ready","counts":{"all":8,"lists":2,"library":1},"shows":[${shows.joinToString(",")}],"ranked":1766000000}"""
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class DiscoverShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private fun open(way: Way, dark: Boolean = true): DiscoverCore {
        val core = DiscoverCore(way)
        rule.show(core, held, dark) { Nav().apply { go(Tab.Discover) } }
        return core
    }

    private val name get() = held.name.lowercase()

    @Test fun airing() {
        open(Way.Full)
        rule.shoot("discover-airing-$name")
    }

    @Test fun airingLight() {
        open(Way.Full, dark = false)
        rule.shoot("discover-airing-light-$name")
    }

    @Test fun recommended() {
        open(Way.Full)
        rule.onNodeWithText("Recommended").performClick()
        rule.waitForIdle()
        rule.shoot("discover-recommended-$name")
    }

    @Test fun recommendedLight() {
        open(Way.Full, dark = false)
        rule.onNodeWithText("Recommended").performClick()
        rule.waitForIdle()
        rule.shoot("discover-recommended-light-$name")
    }

    @Test fun search() {
        open(Way.Full)
        rule.onNode(hasSetTextAction()).performTextInput("velvet")
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Velvet Orbit")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("discover-search-$name")
    }

    @Test fun sortSheet() {
        open(Way.Full)
        rule.onAllNodes(hasText("Popularity") and hasClickAction())[0].performClick()
        rule.waitForIdle()
        rule.shoot("discover-sort-$name")
    }

    @Test fun filterSheet() {
        open(Way.Full)
        rule.onAllNodes(hasText("Everything", substring = true) and hasClickAction())[0].performClick()
        rule.waitForIdle()
        rule.shoot("discover-filter-$name")
    }

    @Test fun showSheet() {
        open(Way.Full, dark = false)
        rule.seen("Harbour Lights")
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(hasText("Seven Lanterns") and hasClickAction())
        rule.onAllNodes(hasText("Seven Lanterns") and hasClickAction())[0].performTouchHold()
        rule.waitForIdle()
        rule.shoot("discover-show-sheet-light-$name")
    }

    @Test fun empty() {
        open(Way.Empty)
        rule.shoot("discover-empty-$name")
    }

    @Test fun emptyLight() {
        open(Way.Empty, dark = false)
        rule.onNodeWithText("Recommended").performClick()
        rule.waitForIdle()
        rule.shoot("discover-recommended-empty-light-$name")
    }

    @Test fun failed() {
        open(Way.Failed)
        rule.shoot("discover-failed-$name")
    }

    @Test fun waiting() {
        open(Way.Waiting)
        rule.shoot("discover-waiting-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

/** Waits for the core's answer to land: the page reads it off the main thread. */
internal fun androidx.compose.ui.test.junit4.ComposeContentTestRule.seen(text: String) =
    waitUntil(5_000) { onAllNodes(hasText(text)).fetchSemanticsNodes().isNotEmpty() }

/** Holds a node down long enough to count as a long press. */
private fun SemanticsNodeInteraction.performTouchHold() = performTouchInput { longClick() }

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class DiscoverTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `the season is read, refreshed, and a filter reads it again`() {
        val core = DiscoverCore()
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Discover) } }
        assertTrue(core.asked.any { it.startsWith("discover-airing ") && it.contains("\"season\":\"Now\"") })
        assertTrue(core.asked.any { it.contains("RefreshAiringNow") })
        rule.onAllNodes(hasText("Everything", substring = true) and hasClickAction())[0].performClick()
        rule.waitForIdle()
        rule.onAllNodes(hasText("On my lists", substring = true) and hasClickAction())[0].performClick()
        rule.waitForIdle()
        assertTrue(core.asked.last { it.startsWith("discover-airing ") }.contains("\"filter\":\"lists\""))
    }

    @Test
    fun `a sort and its way are asked of the core`() {
        val core = DiscoverCore()
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Discover) } }
        rule.onAllNodes(hasText("Popularity") and hasClickAction())[0].performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Score").performClick()
        rule.waitForIdle()
        assertTrue(core.asked.last { it.startsWith("discover-airing ") }.contains("\"sort\":\"score\""))
    }

    @Test
    fun `a show the library holds opens its page, another its listing`() {
        val core = DiscoverCore()
        val nav = Nav().apply { go(Tab.Discover) }
        rule.show(core, Held.Slab) { nav }
        rule.seen("The Tin Astronomer")
        rule.onAllNodes(hasText("The Tin Astronomer") and hasClickAction())[0].performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(2), nav.here)
        nav.back()
        rule.waitForIdle()
        rule.onAllNodes(hasText("Harbour Lights") and hasClickAction()).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Listing(200), nav.here)
    }

    @Test
    fun `a search waits for the typing to stop, and back clears it`() {
        val core = DiscoverCore()
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Discover) } }
        rule.onNode(hasSetTextAction()).performTextInput("velvet")
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Velvet Orbit")).fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, core.asked.count { it.startsWith("discover-search ") })
        assertTrue(core.asked.any { it == """discover-search {"query":"velvet"}""" })
        androidx.test.espresso.Espresso.pressBack()
        rule.waitForIdle()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Velvet Orbit")).fetchSemanticsNodes().isEmpty() }
        rule.onNodeWithText("Out now").assertExists()
    }

    @Test
    fun `a refused read says why and tries again`() {
        val core = DiscoverCore(Way.Failed)
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Discover) } }
        rule.onNodeWithText("AniList could not be reached").assertExists()
        core.way = Way.Full
        rule.onNodeWithText("Try again").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Harbour Lights")).fetchSemanticsNodes().isNotEmpty() }
    }
}
