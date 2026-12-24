package com.marcusrosado.anibeam.schedule

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** How the made-up core answers the schedule. */
enum class Way { Full, Ready, Get, Kept, Late, Undated, Empty, Failed, Waiting, Gaps, After }

/** A core with a made-up week around whatever days are asked, and a file for every episode. */
class ScheduleCore(var way: Way = Way.Full) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    val asked = mutableListOf<String>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        return when (name) {
            "schedule" -> when (way) {
                Way.Waiting -> awaitCancellation()
                Way.Failed -> throw CoreException("The library could not be read")
                Way.Empty -> Answer("""{"days":[${days(text).dropLast(1).joinToString(",") { "[]" }}]}""".encodeToByteArray())
                Way.Full -> Answer(week(days(text), text.contains("\"all\":true")).encodeToByteArray())
                Way.Ready -> Answer(ready(days(text)).encodeToByteArray())
                Way.Gaps -> Answer(gaps(days(text)).encodeToByteArray())
                Way.After -> Answer(after(days(text)).encodeToByteArray())
                Way.Get -> Answer(nowhere(days(text)).encodeToByteArray())
                Way.Kept -> Answer(kept(days(text)).encodeToByteArray())
                Way.Undated -> Answer(undated(days(text)).encodeToByteArray())
                Way.Late -> Answer(late(days(text)).encodeToByteArray())
            }
            "schedule-file" -> Answer("""{"file":41}""".encodeToByteArray())
            "call" -> Answer("\"Ok\"".encodeToByteArray())
            else -> throw CoreException("no answer for $name")
        }
    }

    private fun days(ask: String) =
        Json.parseToJsonElement(ask).jsonObject.getValue("days").jsonArray.map { it.jsonPrimitive.long }
}

private val SHOWS = listOf(
    "Lantern Harbour", "Nine Winters", "The Clockmaker's Apprentice", "Salt and Circuits", "Paper Comet",
    "Orchard of Glass", "Midnight Tram", "Kitefighters", "Low Tide Radio", "A Short History of Rain",
)

/** Three or four episodes a day at set hours: out ones ready, missing or watched, the rest to come. */
fun week(midnights: List<Long>, all: Boolean): String {
    val now = System.currentTimeMillis() / 1000
    val shows = SHOWS.mapIndexed { i, t ->
        val mine = all.not() || i % 3 != 0
        """{"i":${if (i == 7) 0 else i + 1},"a":${100 + i},"n":"$t"${if (mine) ""","m":true""" else ""}}"""
    }
    val hours = listOf(13 * 3600 + 1800, 17 * 3600, 22 * 3600 + 900, 23 * 3600 + 1800)
    var next: String? = null
    val days = midnights.dropLast(1).mapIndexed { d, start ->
        val many = if (all) 4 else 2 + d % 2
        (0 until many).joinToString(",", "[", "]") { k ->
            val show = (d * 3 + k) % SHOWS.size
            val at = start + hours[k]
            val episode = 3 + d / 7
            val state = when {
                at > now -> "s"
                show == 7 -> "o"
                (d + k) % 4 == 0 -> "m"
                (d + k) % 4 == 1 -> "w"
                else -> "r"
            }
            val guess = if (d % 5 == 4 && k == 1) ""","g":true""" else ""
            val through = if (d % 6 == 2 && k == 0) ""","u":${episode + 2}""" else ""
            val item = """"s":$show,"e":$episode$through$guess,"k":"$state""""
            if (next == null && at > now) next = """{$item,"at":$at}"""
            """{$item,"t":${hours[k]}}"""
        }
    }
    return """{"shows":[${shows.joinToString(",")}],"days":[${days.joinToString(",")}]${next?.let { ""","next":$it""" } ?: ""}}"""
}

/** One episode a day a minute after midnight, every one of them ready to play. */
fun ready(midnights: List<Long>): String {
    val days = midnights.dropLast(1).joinToString(",") { """[{"s":0,"e":2,"t":60,"k":"r"}]""" }
    return """{"shows":[{"i":5,"n":"Paper Comet","m":true},{"a":108,"n":"Kitefighters"}],"days":[$days]}"""
}

/** Something on every third day only, so most days are empty and point at the next one. */
fun gaps(midnights: List<Long>): String {
    val days = midnights.dropLast(1).mapIndexed { d, _ -> if (d % 3 == 2) """[{"s":${d % 2},"e":${4 + d},"t":${20 * 3600},"k":"s"}]""" else "[]" }
    return """{"shows":[{"i":5,"n":"Paper Comet","m":true},{"i":6,"n":"Midnight Tram","m":true}],"days":[${days.joinToString(",")}]}"""
}

/** Nothing up to today, then something every day after it, so every quiet day points past today. */
fun after(midnights: List<Long>): String {
    val now = System.currentTimeMillis() / 1000
    val days = midnights.dropLast(1).mapIndexed { d, m -> if (m > now) """[{"s":0,"e":${4 + d},"t":${20 * 3600},"k":"s"}]""" else "[]" }
    return """{"shows":[{"i":5,"n":"Paper Comet","m":true}],"days":[${days.joinToString(",")}]}"""
}

/** Two episodes out a day and on no device: one of a held show with its own search, one of a show not held. */
fun nowhere(midnights: List<Long>): String {
    val days = midnights.dropLast(1).joinToString(",") { """[{"s":0,"e":3,"t":60,"k":"m"},{"s":1,"e":7,"t":120,"k":"o"}]""" }
    return """{"shows":[{"i":5,"n":"Paper Comet","q":"Kami no Suisei","m":true},{"a":108,"n":"Kitefighters"}],"days":[$days]}"""
}

/** Missing episodes Get leaves alone: one downloading already, one of a show only a computer holds. */
fun kept(midnights: List<Long>): String {
    val days = midnights.dropLast(1).joinToString(",") { """[{"s":0,"e":3,"t":60,"k":"m","d":true},{"s":1,"e":7,"t":120,"k":"m"}]""" }
    return """{"shows":[{"i":5,"n":"Paper Comet","m":true},{"i":9,"n":"Kitefighters","m":true,"f":true}],"days":[$days]}"""
}

/** Nothing airs; two shows on air have no date at all. */
fun undated(midnights: List<Long>): String {
    val days = midnights.dropLast(1).joinToString(",") { "[]" }
    return """{"shows":[{"i":6,"n":"Midnight Tram","m":true},{"i":7,"n":"Orchard of Glass","m":true}],"days":[$days],"later":[0,1]}"""
}

/** Every day: a guessed episode past its time and not out, one downloading, one on no device. */
fun late(midnights: List<Long>): String {
    val days = midnights.dropLast(1).joinToString(",") {
        """[{"s":0,"e":6,"t":3600,"g":true,"k":"m","o":true},{"s":1,"e":4,"t":7200,"k":"m","d":true},{"s":2,"e":9,"t":10800,"k":"m"}]"""
    }
    return """{"shows":[{"i":5,"n":"Paper Comet","m":true},{"i":6,"n":"Midnight Tram","m":true},{"i":7,"n":"Orchard of Glass","m":true}],"days":[$days]}"""
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ScheduleShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private fun open(way: Way, dark: Boolean = true): ScheduleCore {
        val core = ScheduleCore(way)
        rule.show(core, held, dark) { Nav().apply { go(Tab.Schedule) } }
        return core
    }

    private val name get() = held.name.lowercase()

    @Test fun week() {
        open(Way.Full)
        rule.shoot("schedule-week-$name")
    }

    @Test fun board() {
        open(Way.Full)
        rule.waitForIdle()
        // Offered unfolded only; on a phone held upright the week stays a list
        val pill = rule.onAllNodes(hasText("Board") and hasClickAction()).fetchSemanticsNodes()
        if (pill.isNotEmpty()) {
            rule.onAllNodes(hasText("Board") and hasClickAction())[0].performClick()
            rule.waitUntil(5_000) { rule.onAllNodes(hasText("Lantern Harbour")).fetchSemanticsNodes().isNotEmpty() }
        }
        rule.waitForIdle()
        rule.shoot("schedule-board-$name")
    }

    @Test fun undated() {
        open(Way.Undated)
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Orchard of Glass")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("schedule-undated-$name")
        val pill = rule.onAllNodes(hasText("Board") and hasClickAction()).fetchSemanticsNodes()
        if (pill.isNotEmpty()) {
            rule.onAllNodes(hasText("Board") and hasClickAction())[0].performClick()
            rule.waitForIdle()
            rule.shoot("schedule-undated-board-$name")
        }
    }

    @Test fun states() {
        open(Way.Late)
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Episode 4, downloading")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("schedule-states-$name")
        val pill = rule.onAllNodes(hasText("Board") and hasClickAction()).fetchSemanticsNodes()
        if (pill.isNotEmpty()) {
            rule.onAllNodes(hasText("Board") and hasClickAction())[0].performClick()
            rule.waitForIdle()
            rule.shoot("schedule-states-board-$name")
        }
    }

    @Test fun gaps() {
        open(Way.Gaps, dark = false)
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Next airing", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("schedule-gaps-light-$name")
    }

    @Test fun weekLight() {
        open(Way.Full, dark = false)
        rule.shoot("schedule-week-light-$name")
    }

    @Test fun everything() {
        open(Way.Full)
        rule.onNodeWithText("Everything on air").performClick()
        rule.waitForIdle()
        rule.shoot("schedule-everything-$name")
    }

    @Test fun month() {
        open(Way.Full)
        rule.onNodeWithText("Month").performClick()
        rule.waitForIdle()
        rule.shoot("schedule-month-$name")
    }

    @Test fun monthLight() {
        open(Way.Full, dark = false)
        rule.onNodeWithText("Month").performClick()
        rule.waitForIdle()
        rule.shoot("schedule-month-light-$name")
    }

    @Test fun empty() {
        open(Way.Empty)
        rule.shoot("schedule-empty-$name")
    }

    @Test fun emptyLight() {
        open(Way.Empty, dark = false)
        rule.shoot("schedule-empty-light-$name")
    }

    @Test fun failed() {
        open(Way.Failed)
        rule.shoot("schedule-failed-$name")
    }

    @Test fun failedLight() {
        open(Way.Failed, dark = false)
        rule.shoot("schedule-failed-light-$name")
    }

    @Test fun waiting() {
        open(Way.Waiting)
        rule.shoot("schedule-waiting-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ScheduleTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `a week is asked for in the phone's midnights, then everything`() {
        val core = ScheduleCore()
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Schedule) } }
        val first = core.asked.first { it.startsWith("schedule ") }
        assertTrue(first, first.contains("\"all\":false"))
        val days = Json.parseToJsonElement(first.removePrefix("schedule ")).jsonObject.getValue("days").jsonArray
        assertEquals(8, days.size)
        rule.onNodeWithText("Everything on air").performClick()
        rule.waitForIdle()
        assertTrue(core.asked.last { it.startsWith("schedule ") }.contains("\"all\":true"))
        assertTrue(core.asked.any { it.contains("RefreshAiringNow") })
    }

    @Test
    fun `an empty day jumps to the next one with something`() {
        val core = ScheduleCore(Way.After)
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Schedule) } }
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("schedule ") } } }
        val midnights = synchronized(core.asked) { core.asked.first { it.startsWith("schedule ") } }
            .let { Json.parseToJsonElement(it.removePrefix("schedule ")).jsonObject.getValue("days").jsonArray.map { d -> d.jsonPrimitive.long } }
        // On the week's last day nothing comes after today to jump to
        org.junit.Assume.assumeTrue(midnights.dropLast(1).any { it > System.currentTimeMillis() / 1000 })
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Next airing", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasText("Next airing", substring = true) and hasClickAction())[0].performClick()
        rule.waitForIdle()
        // The pick moved on: Today is offered to come back
        rule.onAllNodes(hasText("Today") and hasClickAction())[0].assertExists()
    }

    @Test
    fun `unfolded, the week turns into a board and back`() {
        val core = ScheduleCore(Way.Full)
        rule.show(core, Held.Open) { Nav().apply { go(Tab.Schedule) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Lantern Harbour")).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasText("Board") and hasClickAction())[0].performClick()
        // Only the board heads a column with a day's count
        val count = SemanticsMatcher("a day's count") { n ->
            n.config.getOrNull(SemanticsProperties.Text).orEmpty().any { it.text == "Nothing" || Regex("""\d+ episodes?""").matches(it.text) }
        }
        rule.waitUntil(5_000) { rule.onAllNodes(count).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasText("Days") and hasClickAction())[0].performClick()
        rule.waitForIdle()
        rule.onAllNodes(hasText("Board") and hasClickAction())[0].assertExists()
    }

    @Test
    fun `an episode out plays in one tap, and a show opens`() {
        val core = ScheduleCore(Way.Ready)
        val nav = Nav().apply { go(Tab.Schedule) }
        rule.show(core, Held.Slab) { nav }
        val plays = SemanticsMatcher("plays") { SemanticsActions.OnClick in it.config && it.config[SemanticsActions.OnClick].label == "Play" }
        // The read lands off the main thread
        rule.waitUntil(5_000) { rule.onAllNodes(plays).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(plays)[0].performClick()
        rule.waitUntil(5_000) { nav.here is Route.Player }
        assertEquals(Route.Player(41), nav.here)
        assertTrue(core.asked.any { it == """schedule-file {"series":5,"episode":2}""" })
        nav.back()
        rule.waitForIdle()
        rule.onAllNodes(hasText("Paper Comet") and hasClickAction())[0].performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(5), nav.here)
    }

    @Test
    fun `an episode out and on no device gets it from Downloads`() {
        val nav = Nav().apply { go(Tab.Schedule) }
        rule.show(ScheduleCore(Way.Get), Held.Slab) { nav }
        val gets = hasText("Get") and hasClickAction()
        rule.waitUntil(5_000) { rule.onAllNodes(gets).fetchSemanticsNodes().size >= 2 }
        rule.onAllNodes(gets)[0].performClick()
        rule.waitUntil(5_000) { nav.here is Route.Downloads }
        assertEquals(Route.Downloads("Kami no Suisei"), nav.here)
        nav.back()
        rule.waitUntil(5_000) { rule.onAllNodes(gets).fetchSemanticsNodes().size >= 2 }
        rule.onAllNodes(gets)[1].performClick()
        rule.waitUntil(5_000) { nav.here is Route.Downloads }
        assertEquals(Route.Downloads("Kitefighters"), nav.here)
    }

    private fun noGet(way: Way) {
        rule.show(ScheduleCore(way), Held.Slab) { Nav().apply { go(Tab.Schedule) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Paper Comet")).fetchSemanticsNodes().isNotEmpty() }
        assertTrue(rule.onAllNodes(hasText("Get")).fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun `an episode here has no Get`() = noGet(Way.Ready)

    @Test
    fun `an episode downloading or a computer's has no Get`() = noGet(Way.Kept)

    @Test
    fun `a show with no date waits under the week and opens`() {
        val nav = Nav().apply { go(Tab.Schedule) }
        rule.show(ScheduleCore(Way.Undated), Held.Slab) { nav }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("No date yet")).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasText("Midnight Tram")).onFirst().performClick()
        rule.waitUntil(5_000) { nav.here is Route.Show }
        assertEquals(Route.Show(6), nav.here)
    }

    @Test
    fun `a late guess says it is not out and a download says so, neither offers Get`() {
        rule.show(ScheduleCore(Way.Late), Held.Slab) { Nav().apply { go(Tab.Schedule) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Episode 6, not out yet")).fetchSemanticsNodes().isNotEmpty() }
        assertTrue(rule.onAllNodes(hasText("Episode 4, downloading")).fetchSemanticsNodes().isNotEmpty())
        val gets = rule.onAllNodes(hasText("Get") and hasClickAction()).fetchSemanticsNodes().size
        val lacking = rule.onAllNodes(hasText("Not on a computer yet")).fetchSemanticsNodes().size
        assertTrue(lacking > 0)
        assertEquals(lacking, gets)
    }

    @Test
    fun `a refused read says why and tries again`() {
        val core = ScheduleCore(Way.Failed)
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Schedule) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("The library could not be read")).fetchSemanticsNodes().isNotEmpty() }
        core.way = Way.Full
        rule.onNodeWithText("Try again").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("The library could not be read")).fetchSemanticsNodes().isEmpty() }
        assertEquals(2, core.asked.count { it.startsWith("schedule ") })
    }
}
