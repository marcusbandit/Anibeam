package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import com.marcusrosado.anibeam.settings.Section
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import com.marcusrosado.anibeam.ui.theme.LookChoice
import com.marcusrosado.anibeam.ui.theme.Themes
import com.marcusrosado.anibeam.ui.theme.theme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Made-up choices: a person signed in to one tracker, with a few changes from the defaults. */
const val SOME_CHOICES = """{"main":"Anilist","anilist":{"on":true,"name":"alex_example","synced":1766000000,"can":true},
"mal":{"can":true},"on_hold":true,"on_hold_days":60,"mark_after":true,"airing_time":true,"subs":["en"],"audio":["ja"],
"subs_scale":1.1,"styled":"ScaleOnly",
"subs_font":"","subs_bold":false,"subs_colour":"#ffe14d","subs_line":"#000000","subs_outline":1.65,"subs_shadow":0.0,"subs_box":0.35,
"subs_spot":"Bottom","subs_restyled":true,"skip_intro":true,"quality":"Auto","episodes_out":true,"wifi_only":true,"cap_on":true,
"cap_gb":18.0,"rolling":{"big":true,"ahead":12,"over":24,"delete_watched":true,"keep_watched":1},"images":812,
"image_bytes":96000000,"episodes":12400000000,"usage":true,"language":"",
"languages":[{"code":"en","name":"English"},{"code":"da","name":"Dansk"},{"code":"ja","name":"日本語"}],"nightly":false,"news":true}"""

const val SOME_HOSTS = """{"computers":[{"address":"den-pc:8790","name":"Den PC","state":"online","paired":true,
"checked":1766000000,"answered":1766000000,"series":96,"episodes":1240},{"address":"198.51.100.7:8790","state":"offline",
"checked":1766000000,"error":"No answer"}]}"""

const val SOME_NOTES = """{"line":"","above":0,"versions":[{"version":"3.0.0","title":"Made new","day":"24 Dec 2026","lit":true,
"blocks":[{"kind":"paragraph","text":"Everything you have, wherever it lives."},{"kind":"list","items":[
{"lead":"Your computers first","body":"The library on them is the library here."},{"lead":"Schedule","body":"A tab of its own."}]}]}]}"""

fun settingsCore(extra: Map<String, String> = emptyMap()) = FakeCore(
    mapOf("settings" to SOME_CHOICES, "hosts" to SOME_HOSTS, "settings-set" to "null", "whats-new" to SOME_NOTES) + extra,
)

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class SettingsShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private fun at(section: String, dark: Boolean = true, core: FakeCore = settingsCore()) {
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Settings())
            if (section.isNotEmpty()) open(Route.Settings(section))
        }
        rule.show(core, held, dark) { nav }
    }

    private val name get() = held.name.lowercase()

    @Test
    fun list() {
        at("")
        rule.shoot("settings-$name")
    }

    @Test
    fun light() {
        at(Section.Appearance.key, dark = false)
        rule.shoot("settings-look-light-$name")
    }

    @Test
    fun refused() {
        at("", core = FakeCore(emptyMap()))
        rule.shoot("settings-refused-$name")
    }

    @Test
    fun sheet() {
        at(Section.Watching.key)
        rule.onNode(hasText("Stream quality") and hasClickAction()).performClick()
        rule.waitForIdle()
        rule.shoot("settings-sheet-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

/** Every section once in each posture: one test each, since a test sets its content once. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class SettingsSectionShots(private val held: Held, private val section: Section) {
    @get:Rule val rule = createComposeRule()

    @Test
    fun shot() {
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Settings())
            open(Route.Settings(section.key))
        }
        rule.show(settingsCore(), held, true) { nav }
        if (section == Section.WhatsNew) rule.waitUntil(5_000) { rule.onAllNodes(hasText("Made new", substring = true)).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("settings-${section.key}-${held.name.lowercase()}")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0} {1}")
        fun pages() = Held.entries.flatMap { h -> Section.entries.map { arrayOf<Any>(h, it) } }
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class SettingsTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `a section opens over the list on a flat phone, and Back closes it`() {
        val core = settingsCore()
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Settings())
        }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("Downloads").performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings("downloads"), nav.here)
        rule.onNodeWithContentDescription("Back").performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings(), nav.here)
    }

    @Test
    fun `side by side a section takes the other's place, so Back goes to the list`() {
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Settings())
        }
        rule.show(settingsCore(), Held.Open) { nav }
        rule.onNodeWithText("Watching").performClick()
        rule.onNodeWithText("Downloads").performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings("downloads"), nav.here)
        nav.back()
        assertEquals(Route.Settings(), nav.here)
    }

    @Test
    fun `a switch is written through one ask with only what changed`() {
        val core = settingsCore()
        val nav = Nav().apply { open(Route.Settings(Section.Watching.key)) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("Skip outros").performScrollTo().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("settings-set") } } }
        assertEquals("""settings-set {"skip_outro":true}""", synchronized(core.asked) { core.asked.first { it.startsWith("settings-set") } })
    }

    @Test
    fun `the list kept here is offered to a tracker and moves only on Move`() {
        val moves = """{"lists":[{"tracker":"Anilist","title":"Move your list to AniList","lead":"Two shows have a status or a score only on this phone.",
"go":"Move 2 shows","rows":[{"series":7,"title":"Example Show","here":"On this phone: On hold, score 8.3","there":"On AniList now: Not on your list"},
{"series":8,"title":"Another Example","here":"On this phone: score 6.0","there":"On AniList now: Planning"}]}]}"""
        val core = settingsCore(mapOf("settings-moves" to moves, "settings-move" to """{"line":"Moving 2 shows to AniList"}"""))
        val nav = Nav().apply { open(Route.Settings(Section.Trackers.key)) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("Move your list to AniList").performScrollTo().performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Another Example").assertExists()
        assertTrue(synchronized(core.asked) { core.asked.none { it.startsWith("settings-move ") } })
        rule.shoot("settings-move-slab")
        // The sheet's own row, not the one under it that opened the sheet
        rule.onNode(hasText("Move 2 shows") and !hasText("Move your list to AniList")).performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("settings-move ") } } }
        assertEquals("""settings-move {"tracker":"Anilist","series":[7,8]}""", synchronized(core.asked) { core.asked.first { it.startsWith("settings-move ") } })
    }

    @Test
    fun `a search lists what it finds and a hit opens its section`() {
        val core = settingsCore(mapOf("settings-find" to """{"hits":[{"section":"downloads","label":"Mobile data"},{"section":"computers","label":"Computers"}]}"""))
        val nav = Nav().apply {
            go(Tab.Library)
            open(Route.Settings())
        }
        rule.show(core, Held.Slab) { nav }
        rule.onNode(hasSetTextAction()).performTextInput("wifi")
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Mobile data").fetchSemanticsNodes().isNotEmpty() }
        assertTrue(synchronized(core.asked) { core.asked.contains("""settings-find {"query":"wifi"}""") })
        rule.shoot("settings-search-slab")
        rule.onNodeWithText("Mobile data").performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings("downloads"), nav.here)
    }

    @Test
    fun `a subtitle colour is picked from the swatches and Reset is offered`() {
        val core = settingsCore()
        val nav = Nav().apply { open(Route.Settings(Section.Watching.key)) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("Reset subtitle style").performScrollTo()
        rule.onNodeWithText("Let's head back.", useUnmergedTree = true).performScrollTo()
        rule.shoot("settings-subtitle-look-slab")
        rule.onNodeWithContentDescription("#8fe0ff").performScrollTo().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("settings-set") } } }
        assertEquals("""settings-set {"subs_colour":"#8fe0ff"}""", synchronized(core.asked) { core.asked.first { it.startsWith("settings-set") } })
    }

    @Test
    fun `signing in asks the core for its page`() {
        val core = settingsCore(mapOf("ConnectTracker" to """{"Started":{"job":7}}"""))
        val nav = Nav().apply { open(Route.Settings(Section.Trackers.key)) }
        rule.show(core, Held.Slab) { nav }
        rule.onNodeWithText("MyAnimeList").performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("call {\"ConnectTracker\"") } } }
        // The answer is drawn a frame after the ask
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Waiting for you to approve in the browser").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun `every theme reads, and the Slint app's names find theirs`() {
        assertTrue(Themes.size >= 35)
        assertEquals(Themes.size, Themes.map { it.id }.toSet().size)
        assertEquals("tokyo-night-dark", theme("tokyo-night", true).id)
        assertEquals("tesserae-dark", theme("graphite-dark", true).id)
        assertEquals("anibeam-light", theme("nothing", false).id)
        // A dark choice is never a light theme
        assertTrue(theme("catppuccin-latte", true).dark)
        val accent = LookChoice(mode = 0, dark = "nord", accent = 3).palette(phoneDark = false)
        assertEquals(theme("nord", true).green, accent.accent)
    }
}
