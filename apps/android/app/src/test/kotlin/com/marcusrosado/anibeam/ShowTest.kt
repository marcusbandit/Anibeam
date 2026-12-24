package com.marcusrosado.anibeam

import androidx.compose.ui.test.assert
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToKey
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.show.Dates
import com.marcusrosado.anibeam.show.DatesAsk
import com.marcusrosado.anibeam.show.Edit
import com.marcusrosado.anibeam.show.Family
import com.marcusrosado.anibeam.show.FileRow
import com.marcusrosado.anibeam.show.Files
import com.marcusrosado.anibeam.show.Jump
import com.marcusrosado.anibeam.show.Listing
import com.marcusrosado.anibeam.show.Person
import com.marcusrosado.anibeam.show.Pick
import com.marcusrosado.anibeam.show.Play
import com.marcusrosado.anibeam.show.Row
import com.marcusrosado.anibeam.show.Rows
import com.marcusrosado.anibeam.show.RowsAsk
import com.marcusrosado.anibeam.show.Show
import com.marcusrosado.anibeam.show.Status
import com.marcusrosado.anibeam.show.TagChip
import com.marcusrosado.anibeam.show.Tile
import com.marcusrosado.anibeam.show.Version
import com.marcusrosado.anibeam.show.refusals
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import com.marcusrosado.anibeam.show.Track
import com.marcusrosado.anibeam.show.WINDOW
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val fixtures = Json { encodeDefaults = false }

/** The rows of a made-up show of [count] episodes, [watched] of them seen, from [from]. */
private fun someRows(count: Int, watched: Int, from: Int, size: Int, seasons: Int = 1): List<Row> {
    val per = (count + seasons - 1) / seasons
    val heads = seasons > 1
    val all = buildList {
        for (s in 0 until seasons) {
            if (heads) add(Row(k = "h", title = "Season ${s + 1}")) // i18n: none
            for (e in 1..minOf(per, count - s * per)) {
                val i = s * per + e
                val seen = i <= watched
                val have = i <= count - 3
                add(
                    Row(
                        k = if (have) "e" else if (i <= count - 1) "a" else "u",
                        file = if (have) 1000L + i else 0,
                        n = "$e",
                        mark = listOf(e, s + 1),
                        title = titles[i % titles.size],
                        at = 1_700_000_000L + i * 604_800L,
                        cube = if (seen) "w" else if (have) "d" else if (i <= count - 1) "m" else "f",
                        seen = seen,
                        resume = if (i == watched + 1) 0.4f else 0f,
                        next = i == watched + 1,
                        on = if (have && i % 5 == 0) "Also on Den" else "", // i18n: none
                    ),
                )
            }
        }
    }
    return all.drop(from).take(size)
}

private val titles = listOf(
    "The Lamp on the Pier", "Gulls at Dawn", "What the Tide Left", "A Letter Unsent", "Fog Bell",
    "The Keeper's Daughter", "Driftwood", "Night Ferry", "Rope and Salt", "The Last Light Out",
)

/** A made-up series, as `show.rs` would hand it over. */
fun someShow(count: Int = 24, watched: Int = 9, seasons: Int = 1, tracked: Boolean = true): Show {
    val heads = if (seasons > 1) seasons else 0
    val per = (count + seasons - 1) / seasons
    return Show(
        id = 1,
        title = "Lantern Harbour", // i18n: none
        also = listOf("Ranta no Minato"), // i18n: none
        facts = listOf("TV", "$count episodes", "Spring 2024", "Finished"), // i18n: none
        scores = listOf("82%"), // i18n: none
        genres = listOf("Drama", "Mystery", "Slice of Life"), // i18n: none
        tags = listOf(TagChip("Coastal, 88%"), TagChip("Found family, 74%"), TagChip("A twist at the end, 61%", covered = true)), // i18n: none
        synopsis = "A lighthouse keeper's apprentice finds letters in the harbour that nobody admits to writing, " + // i18n: none
            "and the town's quiet winter turns into a search for who keeps sending them.", // i18n: none
        track = if (tracked) {
            Track(Status.Watching, 8.0, "$watched of $count watched, ${count - 3} on this phone", watched, count) // i18n: none
        } else {
            Track(progress = "Not tracked") // i18n: none
        },
        play = Play(1000L + watched + 1, 1, "Continue episode ${watched + 1}", 0.4f), // i18n: none
        cubes = if (count < 3) "" else "w".repeat(watched) + "d".repeat(count - watched - 3) + "mmf",
        jumps = if (seasons > 1) List(seasons) { Jump("Season ${it + 1}", it * (per + 1)) } else emptyList(), // i18n: none
        count = count + heads,
        rows = someRows(count, watched, 0, WINDOW, seasons),
        rev = 7,
        at = watched + if (seasons > 1) watched / per + 1 else 0,
        people = listOf(
            Person("Mira Holt", "Main", actor = "Ana Example"), // i18n: none
            Person("Old Tobin", "Supporting", actor = "Ben Example"), // i18n: none
            Person("Quill", "Supporting"), // i18n: none
        ),
        recs = listOf(
            Pick(11, "Nine Winters", line = "TV · 2023"), // i18n: none
            Pick(12, "Low Tide Radio", owned = 5, line = "TV · 2021"), // i18n: none
            Pick(13, "Paper Comet", line = "Movie · 2020"), // i18n: none
        ),
        family = true,
        matched = true,
        anilist = 101,
        query = "Lantern Harbour", // i18n: none
    )
}

private val family = Family(
    seasons = listOf(
        Pick(1, "Lantern Harbour", line = "TV, 2024"), // i18n: none
        Pick(21, "Lantern Harbour: Winter Lights", line = "TV, 2025"), // i18n: none
    ),
    here = 0,
    picks = listOf(Pick(22, "Lantern Harbour Shorts", line = "Side story, ONA, 2024")), // i18n: none
)

/** A show the library does not hold. */
private val listing = Listing(
    anilist = 11,
    title = "Nine Winters", // i18n: none
    facts = listOf("TV", "12 episodes", "Winter 2023", "Finished"), // i18n: none
    scores = listOf("77%"), // i18n: none
    genres = listOf("Adventure", "Fantasy"), // i18n: none
    synopsis = "Nine travellers cross a frozen country, one winter at a time.", // i18n: none
    related = listOf(Pick(31, "Nine Winters: The Thaw", line = "Sequel · TV · 2024")), // i18n: none
    recs = listOf(Pick(1, "Lantern Harbour", owned = 1, line = "TV · 2024")), // i18n: none
    forecast = "84% for you", // i18n: none
    because = listOf(Pick(41, "Salt Road", line = "You gave it 9")), // i18n: none
    hidden = "Matches 2 hidden tags you tend to like", // i18n: none
    query = "Nine Winters", // i18n: none
)

/**
 * A core that holds one show: rows by the window asked, refusals where [refuse] says, and
 * [hold] to never answer the head.
 */
class ShowCore(
    private val show: Show? = someShow(),
    private val refuse: Boolean = false,
    private val hold: Boolean = false,
    private val count: Int = 24,
    private val watched: Int = 9,
    private val seasons: Int = 1,
    /** Calls never answer, so a mark stays as drawn. */
    private val holdCalls: Boolean = false,
) : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    val asked = mutableListOf<String>()

    /** The bytes of every answer, by ask. */
    val bytes = mutableMapOf<String, Int>()

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        synchronized(asked) { asked += "$name $text" }
        val answer = when (name) {
            "show" -> when {
                hold -> awaitCancellation()
                refuse -> throw CoreException("This show could not be read") // i18n: none
                else -> fixtures.encodeToString(show!!)
            }
            "show-rows" -> {
                val ask = fixtures.decodeFromString<RowsAsk>(text)
                fixtures.encodeToString(Rows(7, someRows(count, watched, ask.from, ask.count, seasons)))
            }
            "show-family" -> fixtures.encodeToString(family)
            "listing" -> fixtures.encodeToString(listing)
            "call" -> if (holdCalls && "SetProgress" in text) awaitCancellation() else throw CoreException("no answer for $name") // i18n: none
            "show-files" -> fixtures.encodeToString(files)
            "show-dates" -> fixtures.encodeToString(dates(fixtures.decodeFromString<DatesAsk>(text)))
            else -> throw CoreException("no answer for $name")
        }
        synchronized(bytes) { bytes[name] = (bytes[name] ?: 0) + answer.length }
        return Answer(answer.encodeToByteArray())
    }
}

/** Three files, one read wrongly, with a suggestion that reads it as the opening. */
private val files = Files(
    rows = listOf(
        FileRow(101, "Lantern Harbour - 01.mkv", "Episode 1", 0, "1"), // i18n: none
        FileRow(102, "Lantern Harbour - 02.mkv", "Episode 2", 0, "2"), // i18n: none
        FileRow(103, "Lantern Harbour - NCOP.mkv", "Episode 3", 0, "3"), // i18n: none
    ),
    suggested = listOf(Edit(103, 1, "1")),
)

/** A season of 16 with eight out, two dated by hand, the 12th marked last; a tap picks it. */
private fun dates(ask: DatesAsk): Dates {
    val picked = if (ask.act == "tap") setOfNotNull(ask.ep) else emptySet() // i18n: none
    val tiles = (1..16).map { ep ->
        Tile(
            ep,
            date = when { // i18n: none
                ep <= 8 -> "Out"
                ep in 9..10 -> "${ep + 4} Mar"
                ep == 11 -> "≈ 22 Mar"
                ep == 12 -> "Last"
                else -> ""
            },
            kind = if (ep in 9..10) 1 else 0,
            picked = ep in picked,
            out = ep <= 8,
            end = ep == 12,
            past = ep > 12,
        )
    }
    return Dates(
        tiles = tiles,
        picked = picked.size,
        pickedWord = if (picked.isEmpty()) "" else "Episode ${picked.first()}:", // i18n: none
        summary = "Ends at episode 12 · 2 dates set by you · 1 guessed", // i18n: none
        dirty = picked.isNotEmpty(),
        more = true,
    )
}

/** Waits for [text] on screen: the core answers off the main thread. */
private fun androidx.compose.ui.test.junit4.ComposeContentTestRule.sees(text: String) =
    waitUntil(5_000) { onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty() }

private fun showNav() = Nav().apply {
    go(Tab.Library)
    open(Route.Show(1))
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ShowShots(private val held: Held, private val dark: Boolean) {
    @get:Rule val rule = createComposeRule()

    private val name get() = "${held.name.lowercase()}-${if (dark) "dark" else "light"}"

    @Test
    fun full() {
        rule.show(ShowCore(), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.shoot("show-full-$name")
    }

    @Test
    fun seasons() {
        rule.show(ShowCore(someShow(26, 14, seasons = 2), count = 26, watched = 14, seasons = 2), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.shoot("show-seasons-$name")
    }

    @Test
    fun loading() {
        rule.show(ShowCore(hold = true), held, dark) { showNav() }
        rule.shoot("show-loading-$name")
    }

    @Test
    fun empty() {
        val bare = someShow(0, 0, tracked = false).copy(
            facts = listOf("TV"), cubes = "", count = 0, rows = emptyList(), play = null, at = null, // i18n: none
            people = emptyList(), recs = emptyList(), family = false, synopsis = "", genres = emptyList(), tags = emptyList(),
        )
        rule.show(ShowCore(bare, count = 0, watched = 0), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.shoot("show-empty-$name")
    }

    @Test
    fun error() {
        rule.show(ShowCore(refuse = true), held, dark) { showNav() }
        rule.sees("could not be read")
        rule.shoot("show-error-$name")
    }

    @Test
    fun sheet() {
        rule.show(ShowCore(), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.waitForIdle()
        rule.shoot("show-sheet-$name")
    }

    @Test
    fun dates() {
        rule.show(ShowCore(), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.sees("Episodes and dates")
        rule.onAllNodesWithText("Episodes and dates").onFirst().performClick()
        rule.sees("Ends at episode 12")
        rule.shoot("show-dates-$name")
    }

    @Test
    fun fix() {
        rule.show(ShowCore(), held, dark) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.sees("Fix how files are read")
        rule.onAllNodesWithText("Fix how files are read").onFirst().performClick()
        rule.sees("NCOP")
        rule.shoot("show-fix-$name")
    }

    @Test
    fun listing() {
        val nav = Nav().apply {
            go(Tab.Discover)
            open(Route.Listing(11))
        }
        rule.show(ShowCore(), held, dark) { nav }
        rule.sees("Nine Winters")
        rule.shoot("listing-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}-{1}")
        fun held() = Held.entries.flatMap { listOf(arrayOf<Any>(it, true), arrayOf<Any>(it, false)) }
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class ShowTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `a thousand episodes open with one window and scroll in a few more`() {
        val core = ShowCore(someShow(1000, 400), count = 1000, watched = 400)
        rule.show(core, Held.Slab) { showNav() }
        rule.sees("Lantern Harbour")
        val head = core.bytes["show"]!!
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("r700")
        rule.waitForIdle()
        assertTrue(rule.onAllNodesWithText(titles[701 % titles.size]).fetchSemanticsNodes().isNotEmpty())
        rule.shoot("show-thousand-scrolled")
        val reads = core.asked.count { it.startsWith("show-rows") }
        println("show head $head bytes; ${core.bytes["show-rows"]} bytes in $reads window reads to row 700")
        assertTrue("windows read: $reads", reads in 1..4)
        assertTrue(core.asked.none { it.startsWith("show-rows") && it.contains("\"from\":0") })
    }

    @Test
    fun `scrolled, the buttons stand on a bar and the seasons stay`() {
        rule.show(ShowCore(someShow(26, 14, seasons = 2), count = 26, watched = 14, seasons = 2), Held.Slab) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("r6")
        rule.waitForIdle()
        rule.shoot("show-scrolled-slab-dark")
    }

    @Test
    fun `the family is read only when its shelf is reached`() {
        val core = ShowCore()
        rule.show(core, Held.Slab) { showNav() }
        assertTrue(core.asked.none { it.startsWith("show-family") })
    }

    @Test
    fun `back from the show goes to where it was opened`() {
        val nav = showNav()
        rule.show(ShowCore(), Held.Slab) { nav }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("Back").performClick()
        rule.waitForIdle()
        assertEquals(Route.Library, nav.here)
    }

    @Test
    fun `a tile tapped on the dates sheet goes to the draft and comes back picked`() {
        val core = ShowCore()
        rule.show(core, Held.Slab) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.sees("Episodes and dates")
        rule.onAllNodesWithText("Episodes and dates").onFirst().performClick()
        rule.sees("Ends at episode 12")
        rule.onAllNodesWithText("14").onFirst().performClick()
        rule.sees("Episode 14:")
        assertTrue(synchronized(core.asked) { core.asked.any { it.startsWith("show-dates") && "\"tap\"" in it && "\"ep\":14" in it } })
    }

    @Test
    fun `a mark flips at once, before the core answers`() {
        rule.show(ShowCore(holdCalls = true), Held.Slab) { showNav() }
        rule.sees("Lantern Harbour")
        // The first nine are watched: bring the tenth, the first one not, into view, a few
        // rows down so the page's own buttons along the top don't take the tap
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("r5")
        val unwatched = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "Not watched yet") // i18n: none
        rule.waitUntil(5_000) { rule.onAllNodes(unwatched).fetchSemanticsNodes().isNotEmpty() }
        // The very box tapped reads watched while the core has not answered yet
        val id = rule.onAllNodes(unwatched).fetchSemanticsNodes().first().id
        val tapped = rule.onNode(SemanticsMatcher("node $id") { it.id == id }) // i18n: none
        tapped.performClick()
        rule.waitForIdle()
        tapped.assert(SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "Watched")) // i18n: none
    }

    @Test
    fun `the seasons run in watch order with this one marked, the rest under them`() {
        rule.show(ShowCore(), Held.Slab) { showNav() }
        rule.sees("Lantern Harbour")
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("family")
        rule.sees("Seasons")
        rule.sees("You are here")
        rule.sees("Winter Lights")
        rule.sees("Relations")
        rule.sees("Lantern Harbour Shorts")
    }

    @Test
    fun `a lone film gets its own panel that plays and marks it`() {
        val film = someShow(1, 0).copy(
            film = true,
            rows = listOf(
                Row(
                    "d", 1001, "1", mark = listOf(1, 1), title = "Lantern Harbour", resume = 0.4f, // i18n: none
                    note = "Resume at 0:43:12", about = "The keeper's last winter, told from the lamp room.", // i18n: none
                    versions = listOf(Version(1001, "1080p"), Version(1002, "720p")), // i18n: none
                ),
            ),
        )
        rule.show(ShowCore(film, count = 1, watched = 0, holdCalls = true), Held.Slab) { showNav() }
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("r0")
        rule.sees("Resume at 0:43:12")
        rule.sees("The keeper's last winter")
        rule.sees("2 versions")
        rule.sees("About film")
        rule.onAllNodesWithText("Mark watched").onFirst().performClick()
        rule.sees("Mark unwatched")
    }

    @Test
    fun `a show you do not have says its forecast and what it is like`() {
        val nav = Nav().apply {
            go(Tab.Discover)
            open(Route.Listing(11))
        }
        rule.show(ShowCore(), Held.Slab) { nav }
        rule.sees("84% for you")
        rule.onAllNodes(hasScrollAction()).onFirst().performScrollToKey("because")
        rule.sees("Because you watched")
        rule.sees("You gave it 9")
        rule.sees("Matches 2 hidden tags you tend to like")
    }

    @Test
    fun `a refusal says why, and a list that did not answer offers settings`() {
        fun outcome(tracker: String, ok: Boolean, reason: String? = null) = kotlinx.serialization.json.buildJsonObject {
            put("tracker", kotlinx.serialization.json.JsonPrimitive(tracker))
            put("ok", kotlinx.serialization.json.JsonPrimitive(ok))
            if (reason != null) put("reason", kotlinx.serialization.json.JsonPrimitive(reason))
        }
        assertEquals(null, refusals(listOf(outcome("Anilist", true))))
        val (why, settings) = refusals(listOf(outcome("Anilist", false, "Hidden")))!!
        assertTrue(why.startsWith("AniList")) // i18n: none
        assertEquals(false, settings)
        assertEquals(true, refusals(listOf(outcome("Mal", false)))!!.second)
    }

    @Test
    fun `the fix editor fills in the suggestion and asks before it is left`() {
        val nav = showNav()
        rule.show(ShowCore(), Held.Slab) { nav }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.sees("Fix how files are read")
        rule.onAllNodesWithText("Fix how files are read").onFirst().performClick()
        rule.sees("NCOP")
        rule.onAllNodesWithText("Fill in").onFirst().performClick()
        rule.sees("Apply 1 fix")
        androidx.test.espresso.Espresso.pressBack()
        rule.sees("Close without applying 1 fix?")
        assertEquals(Route.Show(1), nav.here)
    }

    @Test
    fun `a sheet closes before the page on back`() {
        val nav = showNav()
        rule.show(ShowCore(), Held.Slab) { nav }
        rule.sees("Lantern Harbour")
        rule.onNodeWithContentDescription("More").performClick()
        rule.waitForIdle()
        androidx.test.espresso.Espresso.pressBack()
        rule.waitForIdle()
        assertEquals(Route.Show(1), nav.here)
    }
}
