package com.marcusrosado.anibeam

import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.marcusrosado.anibeam.downloads.Links
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A queue with something of everything: moving, paused, rolling, a batch, a computer's, and done. */
val someQueue = """
{"here":[
 {"hash":"a1","title":"Lantern Harbour","series":1,"state":"down","done":620,"rate":3400000,"left":340,"size":1400000000,"release":"Lumen 1080p","episode":7},
 {"hash":"a2","title":"Nine Winters","series":2,"state":"down","done":180,"rate":900000,"left":2900,"size":9800000000,"files":"ddddppwwwwww","roll":{"id":4,"ahead":3,"through":6,"total":12,"watched":2}},
 {"hash":"a3","title":"Paper Comet","state":"paused","done":410,"size":700000000,"episode":2},
 {"hash":"a4","title":"Salt and Circuits","state":"error","done":30,"size":1100000000},
 {"hash":"a5","title":"Midnight Tram","series":5,"state":"done","done":1000,"size":1300000000,"episode":11}
],
"computers":[{"id":"node-1","name":"Study","rows":[
 {"hash":"b1","title":"Orchard of Glass","state":"down","done":740,"rate":12000000,"left":60,"size":2100000000},
 {"hash":"b2","title":"Kitefighters","state":"done","done":1000,"size":4400000000}
]}]}
""".trimIndent()

val someMore = """
{"storage":{"bytes":48200000000,"watched":17600000000,"episodes":61,"finished":2},
 "following":[{"name":"Low Tide Radio","title":"Low Tide Radio","taken":6},{"name":"Kitefighters","title":"Kitefighters","stuck":true}],
 "sources":2,"computers":[{"id":"node-1","name":"Study"}],"to":"node-1"}
""".trimIndent()

val someFound = """
{"id":3,"query":"Paper Comet","endpoint":"Source one","best":true,
 "tried":[{"name":"Source one","status":"ok"},{"name":"Source two","status":"unreachable"}],
 "rows":[
  {"title":"[Lumen] Paper Comet - 03 (1080p) [ABCD1234].mkv","group":"Lumen","resolution":"1080p","episode":3,"size":1400000000,"seeds":220},
  {"title":"[Lumen] Paper Comet - 02 (1080p) [EFGH5678].mkv","group":"Lumen","resolution":"1080p","episode":2,"size":1380000000,"seeds":180,"have":true},
  {"title":"[Quill] Paper Comet (01-12) [1080p] Batch","group":"Quill","resolution":"1080p","batch":true,"from":1,"to":12,"size":16200000000,"seeds":41},
  {"title":"Paper Comet 03 720p","resolution":"720p","episode":3,"size":620000000,"seeds":0}
 ]}
""".trimIndent()

private fun views(queue: String = someQueue, more: String = someMore) = mapOf(
    "downloads" to queue,
    "downloads.more" to more,
    "find" to someFound,
    "find.names" to """[{"title":"Paper Comet","series":3,"episodes":12},{"title":"Paper Comet: Afterglow","year":2025,"airing":true}]""",
    "downloads.do" to "{}",
    "find.get" to """{"to":"Study","count":4}""",
)

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class DownloadsShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name = held.name.lowercase()

    @Test
    fun queue() {
        rule.show(FakeCore(views()), held) { Nav().apply { open(Route.Downloads()) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Lantern Harbour")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("downloads-$name")
    }

    @Test
    fun found() {
        rule.show(FakeCore(views()), held) { Nav().apply { open(Route.Downloads("Paper Comet")) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Get all 4")).fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasText("Lumen", substring = true) and hasText("03", substring = true)).performClick()
        rule.waitForIdle()
        rule.shoot("downloads-found-$name")
    }

    @Test
    fun sheet() {
        rule.show(FakeCore(views()), held) { Nav().apply { open(Route.Downloads()) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Nine Winters") and hasClickAction()).fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasText("Nine Winters") and hasClickAction()).performClick()
        rule.waitForIdle()
        captureScreenRoboImage("downloads-sheet-$name.png")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class DownloadsTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun `light, with nothing anywhere`() {
        val empty = views(queue = "{}", more = """{"sources":0}""")
        rule.show(FakeCore(empty), Held.Slab, dark = false) { Nav().apply { open(Route.Downloads()) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Nothing downloading.")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("downloads-empty-light")
    }

    @Test
    fun `light, full`() {
        rule.show(FakeCore(views()), Held.Slab, dark = false) { Nav().apply { open(Route.Downloads()) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Lantern Harbour")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("downloads-light")
    }

    @Test
    fun `waiting for the core`() {
        rule.show(SilentCore(), Held.Slab) { Nav().apply { open(Route.Downloads()) } }
        rule.shoot("downloads-loading")
    }

    @Test
    fun `a queue that cannot be read says why`() {
        val core = FakeCore(mapOf("downloads.more" to someMore))
        rule.show(core, Held.Slab) { Nav().apply { open(Route.Downloads()) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("no answer for downloads")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("downloads-error")
    }

    @Test
    fun `pause asks for that download alone`() {
        val core = FakeCore(views())
        rule.show(core, Held.Slab) { Nav().apply { open(Route.Downloads()) } }
        rule.onAllNodes(hasContentDescription("Pause") and hasClickAction()).onFirst().performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("downloads.do") } } }
        val asked = synchronized(core.asked) { core.asked.first { it.startsWith("downloads.do") } }
        assertEquals("""downloads.do {"do":"pause","hashes":["a1"]}""", asked)
    }

    @Test
    fun `get sends to the computer first`() {
        val core = FakeCore(views())
        rule.show(core, Held.Slab) { Nav().apply { open(Route.Downloads("Paper Comet")) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Get all 4")).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Get all 4").performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("find.get") } } }
        val asked = synchronized(core.asked) { core.asked.first { it.startsWith("find.get") } }
        assertTrue(asked, asked.contains(""""to":"node-1"""") && asked.contains(""""picks":[0,1,2,3]"""))
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Getting 4 releases on Study.")).fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun `back closes the search, then leaves`() {
        val nav = Nav().apply { open(Route.Downloads("Paper Comet")) }
        rule.show(FakeCore(views()), Held.Slab) { nav }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Get all 4")).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription("Close").performClick()
        rule.waitForIdle()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Downloading")).fetchSemanticsNodes().isNotEmpty() }
        assertEquals(Route.Downloads("Paper Comet"), nav.here)
    }

    @Test
    fun `back from Downloading leaves an unseen search alone`() {
        val nav = Nav().apply { open(Route.Downloads("Paper Comet")) }
        lateinit var back: OnBackPressedDispatcher
        rule.show(FakeCore(views()), Held.Slab) {
            back = LocalOnBackPressedDispatcherOwner.current!!.onBackPressedDispatcher
            nav
        }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Get all 4")).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Downloading").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Lantern Harbour")).fetchSemanticsNodes().isNotEmpty() }
        rule.runOnUiThread { back.onBackPressed() }
        rule.waitForIdle()
        assertEquals(Route.Home, nav.here)
    }

    @Test
    fun `an add-repo link reads its address or says why not`() {
        assertEquals(Route.AddRepo("https://lists.example.com/index.json", ""), Links.route("anibeam://add-repo?url=https%3A%2F%2Flists.example.com%2Findex.json"))
        assertEquals("repos-link-not-https", (Links.route("anibeam://add-repo?url=http://lists.example.com/i.json") as Route.AddRepo).refused)
        assertEquals("repos-link-no-url", (Links.route("anibeam://add-repo") as Route.AddRepo).refused)
        assertEquals("repos-link-unreadable", (Links.route("anibeam://add-repo?url=https://me@lists.example.com/") as Route.AddRepo).refused)
        assertEquals(Route.Downloads(), Links.route(Links.DOWNLOADS))
    }

    @Test
    fun `an add-repo link shows the list and adds nothing until trusted`() {
        val preview = """{"EndpointRepoPreview":{"preview":{"url":"https://lists.example.com/index.json","name":"Example lists","key":"k1",""" +
            """"fingerprint":"AB12 CD34 EF56 7890","endpoints":[{"name":"Source one"},{"name":"Source two"}],"trusted":false}}}"""
        val core = FakeCore(mapOf("AddEndpointRepo" to preview, "TrustEndpointRepo" to "\"Ok\"", "AttachEndpointRepo" to "\"Ok\""))
        rule.show(core, Held.Slab) { Nav().apply { open(Route.AddRepo("https://lists.example.com/index.json")) } }
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Example lists")).fetchSemanticsNodes().isNotEmpty() }
        rule.shoot("add-repo")
        assertTrue(synchronized(core.asked) { core.asked.none { it.contains("TrustEndpointRepo") } })
        rule.onNodeWithText("Trust").performClick()
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Example lists added.")).fetchSemanticsNodes().isNotEmpty() }
        // Its key pinned first, then its sources on
        val (trust, attach) = synchronized(core.asked) {
            core.asked.indexOfFirst { "TrustEndpointRepo" in it } to core.asked.indexOfFirst { "AttachEndpointRepo" in it }
        }
        assertTrue("$trust then $attach", trust >= 0 && attach > trust)
    }
}
