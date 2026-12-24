package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.onboarding.Step
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A made-up computer at each stage of being connected. */
private fun computer(state: String) =
    """{"computers":[{"address":"den-pc:8790","name":"Den PC","state":"$state","series":24,"episodes":310}]}"""

/** A fresh phone: no computer, signed in nowhere. */
private val FRESH = """{"anilist":{"can":true},"mal":{"can":true},"languages":[{"code":"en","name":"English"},{"code":"da","name":"Dansk"}]}"""

fun onboardingCore(state: String = "pair", library: String = emptyTab(), more: Map<String, String> = emptyMap()) = FakeCore(
    mapOf(
        "settings" to FRESH,
        "hosts" to """{"computers":[]}""",
        "hosts.add" to computer(state),
        "hosts.try" to computer("online"),
        "hosts.pair" to """{"code":"481 207","host":"Den PC","lasts":120}""",
        "hosts.trust" to """{"paired":true}""",
        "settings-set" to "null",
        "library" to library,
    ) + more,
)

private const val LIST = "https://lists.example.com/index.json"

/** The sources as the core keeps them: [installed] pairs of install id and source list. */
private fun catalog(vararg installed: Pair<String, String>) =
    """{"EndpointCatalog":{"catalog":{"repos":[],"offered":[],"installed":[""" +
        installed.joinToString(",") { (id, repo) -> """{"install_id":"$id","repo_url":"$repo","enabled":true,"missing":[]}""" } + "]}}}"

private fun searchSource(i: Int) = """{"name":"Source $i","kind":"rss","url":"https://feed.example.com/$i","enabled":true}"""

/**
 * A phone with no sources yet, where a feed and a made-up source list can be added. A search
 * then asks one source a feed added and two a list attached.
 */
class SourcesCore(
    private val fake: FakeCore = onboardingCore(
        more = mapOf(
            "AddCustomEndpoint" to catalog("custom-1" to ""),
            "AddEndpointRepo" to """{"EndpointRepoPreview":{"preview":{"url":"$LIST","name":"Example lists","key":"k1",""" +
                """"fingerprint":"AB12 CD34 EF56 7890","endpoints":[{"name":"Source one"},{"name":"Source two"}],"trusted":false}}}""",
            "TrustEndpointRepo" to catalog(),
            "AttachEndpointRepo" to catalog("one" to LIST, "two" to LIST),
        ),
    ),
) : Core by fake {
    val asked get() = fake.asked

    override suspend fun ask(name: String, body: ByteArray): Answer {
        val text = body.decodeToString()
        if (name != "call" || "PhoneSearchSources" !in text) return fake.ask(name, body)
        val on = synchronized(fake.asked) {
            fake.asked += "$name $text"
            fake.asked.count { "AddCustomEndpoint" in it } + 2 * fake.asked.count { "AttachEndpointRepo" in it }
        }
        return Answer("""{"PhoneSources":{"sources":[${(1..on).joinToString(",", transform = ::searchSource)}]}}""".encodeToByteArray())
    }
}

fun sourcesCore() = SourcesCore()

/** A core that refuses the contract call [refused] with [why], as one that cannot read an address. */
class RefusingCore(private val inner: Core, private val refused: String, private val why: String) : Core by inner {
    override suspend fun ask(name: String, body: ByteArray): Answer {
        if (name == "call" && body.decodeToString().contains("\"$refused\"")) throw com.marcusrosado.anibeam.core.CoreException(why)
        return inner.ask(name, body)
    }
}

/** A core that never answers [slow], as a computer that has not decided yet. */
class SlowCore(private val inner: FakeCore, private val slow: Set<String>) : Core by inner {
    override suspend fun ask(name: String, body: ByteArray): Answer {
        if (name in slow) {
            synchronized(inner.asked) { inner.asked += "$name ${body.decodeToString()}" }
            awaitCancellation()
        }
        return inner.ask(name, body)
    }
}

/** Every page as a fresh phone first sees it, and each stage of a computer being connected. */
enum class Page { Welcome, Language, Computer, Code, Waiting, Linked, Lists, Downloads, Sources, SourceList, Notifications, Light }

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class OnboardingShots(private val held: Held, private val page: Page) {
    @get:Rule val rule = createComposeRule()

    @Test
    fun shot() {
        Intro.pretend(true)
        val core: Core = when (page) {
            Page.Waiting -> SlowCore(onboardingCore(), setOf("hosts.trust"))
            Page.Linked -> onboardingCore("online", someLibrary(12))
            Page.Sources, Page.SourceList -> sourcesCore()
            else -> onboardingCore()
        }
        val step = when (page) {
            Page.Welcome, Page.Light -> Step.Welcome
            Page.Computer, Page.Code, Page.Waiting, Page.Linked -> Step.Computer
            Page.Lists -> Step.Lists
            Page.Language -> Step.Language
            Page.Downloads -> Step.Downloads
            Page.Notifications -> Step.Notifications
            Page.Sources, Page.SourceList -> Step.Sources
        }
        val nav = Nav()
        Intro.open(nav, step)
        rule.show(core, held, page != Page.Light) { nav }
        if (page in setOf(Page.Code, Page.Waiting, Page.Linked)) {
            rule.onNode(hasSetText()).performTextInput("den-pc:8790")
            rule.onNode(hasText("Pair") and hasClickAction()).performClick()
            rule.waitUntil(5_000) { rule.onAllNodesWithText(if (page == Page.Linked) "Paired with Den PC" else "481 207").fetchSemanticsNodes().isNotEmpty() }
            if (page == Page.Waiting) {
                rule.onNode(hasText("Trust") and hasClickAction()).performClick()
                rule.waitForIdle()
            }
        }
        if (page == Page.SourceList) {
            rule.waitUntil(5_000) { rule.onAllNodes(hasText("Source list") and hasClickAction()).fetchSemanticsNodes().isNotEmpty() }
            rule.onNode(hasText("Source list") and hasClickAction()).performClick()
            rule.onNode(hasSetText()).performTextInput(LIST)
            rule.onNode(hasText("Add") and hasClickAction()).performClick()
            rule.waitUntil(5_000) { rule.onAllNodesWithText("AB12 CD34 EF56 7890").fetchSemanticsNodes().isNotEmpty() }
        }
        rule.shoot("onboarding-${page.name.lowercase()}-${held.name.lowercase()}")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0} {1}")
        fun pages() = Held.entries.flatMap { h -> Page.entries.map { arrayOf<Any>(h, it) } }
    }
}

private fun hasSetText() = androidx.compose.ui.test.SemanticsMatcher.keyIsDefined(androidx.compose.ui.semantics.SemanticsActions.SetText)

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class OnboardingTest {
    @get:Rule val rule = createComposeRule()

    private fun open(core: Core, step: Step = Step.Welcome): Nav {
        Intro.pretend(true)
        val nav = Nav()
        Intro.open(nav, step)
        rule.show(core, Held.Slab) { nav }
        return nav
    }

    @Test
    fun `the close button on the first page ends it for good`() {
        val core = onboardingCore()
        val nav = open(core)
        rule.onNodeWithContentDescription("Close").performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it.startsWith("settings-set") } } }
        assertEquals("""settings-set {"onboarded":true}""", synchronized(core.asked) { core.asked.first { it.startsWith("settings-set") } })
        assertEquals(Route.Home, nav.here)
        assertEquals(false, Intro.due.value)
    }

    @Test
    fun `leaving Wi-Fi only asks first, and Back steps back a page`() {
        val core = onboardingCore()
        open(core, Step.Lists)
        rule.onNodeWithText("Skip for now").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Wi-Fi only").performClick()
        rule.onNodeWithText("Wi-Fi and mobile data").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Download over mobile data?").assertExists()
        rule.onNodeWithText("Keep Wi-Fi only").performClick()
        rule.waitForIdle()
        assertFalse(synchronized(core.asked) { core.asked.any { it.contains("wifi_only") } })
        rule.onNodeWithText("Wi-Fi only").performClick()
        rule.onNodeWithText("Wi-Fi and mobile data").performClick()
        rule.onNodeWithText("Use mobile data too").performClick()
        rule.waitUntil(5_000) { synchronized(core.asked) { core.asked.any { it == """settings-set {"wifi_only":false}""" } } }
        rule.onNodeWithText("Back").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Connect your anime list").assertExists()
    }

    @Test
    fun `every step after the first can be skipped`() {
        open(onboardingCore(), Step.Computer)
        rule.onNodeWithText("Skip for now").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Connect your anime list").assertExists()
    }

    @Test
    fun `the code is asked for with the phone's name, and trusting reads the library`() {
        val core = onboardingCore()
        open(core, Step.Computer)
        rule.onNode(hasSetText()).performTextInput("den-pc:8790")
        rule.onNode(hasText("Pair") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("481 207").fetchSemanticsNodes().isNotEmpty() }
        val pair = synchronized(core.asked) { core.asked.first { it.startsWith("hosts.pair") } }
        assertTrue(pair, pair.contains("\"address\":\"den-pc:8790\"") && pair.contains("\"name\":"))
        rule.onNode(hasText("Trust") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Paired with Den PC").fetchSemanticsNodes().isNotEmpty() }
        assertTrue(synchronized(core.asked) { core.asked.any { it.startsWith("library") } })
    }

    @Test
    fun `a computer saved before is not taken for the one typed`() {
        val saved = """{"address":"attic-pc:8790","name":"Attic PC","state":"online"}"""
        val core = FakeCore(
            mapOf(
                "settings" to FRESH, "settings-set" to "null", "library" to emptyTab(),
                "hosts" to """{"computers":[$saved]}""",
                "hosts.add" to """{"computers":[$saved,{"address":"den-pc:8790","name":"Den PC","state":"pair"}]}""",
                "hosts.pair" to """{"code":"481 207","host":"Den PC","lasts":120}""",
            ),
        )
        open(core, Step.Computer)
        // Typed without the port, which the core adds
        rule.onNode(hasSetText()).performTextInput("den-pc")
        rule.onNode(hasText("Pair") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("481 207").fetchSemanticsNodes().isNotEmpty() }
        val pair = synchronized(core.asked) { core.asked.first { it.startsWith("hosts.pair") } }
        assertTrue(pair, pair.contains("\"address\":\"den-pc:8790\""))
    }

    @Test
    fun `a computer that does not answer says why and stays to be typed again`() {
        val core = FakeCore(
            mapOf(
                "settings" to FRESH, "hosts" to """{"computers":[]}""", "settings-set" to "null",
                "library" to emptyTab(),
                "hosts.add" to """{"computers":[{"address":"198.51.100.7:8790","state":"offline","error":"No answer"}]}""",
            ),
        )
        open(core, Step.Computer)
        rule.onNode(hasSetText()).performTextInput("198.51.100.7:8790")
        rule.onNode(hasText("Pair") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("No answer").fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasSetText()).assertExists()
    }

    @Test
    fun `an RSS feed is added by its address, named after its host, and the step can go on`() {
        val core = sourcesCore()
        open(core, Step.Sources)
        rule.waitUntil(5_000) { rule.onAllNodes(hasSetText()).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Skip for now").assertExists()
        rule.onNode(hasSetText()).performTextInput("https://www.feed.example.com/rss?q={query}")
        rule.onNode(hasText("Add") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Added feed.example.com as a search feed.").fetchSemanticsNodes().isNotEmpty() }
        val add = synchronized(core.asked) { core.asked.first { "AddCustomEndpoint" in it } }
        assertTrue(add, add.contains("\"name\":\"feed.example.com\"") && add.contains("\"url\":\"https://www.feed.example.com/rss?q={query}\""))
        rule.onNodeWithText("1 source ready to search.").assertExists()
        rule.onNodeWithText("Continue").assertExists()
    }

    @Test
    fun `a source list shows its key and turns its sources on only once trusted`() {
        val core = sourcesCore()
        open(core, Step.Sources)
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Source list") and hasClickAction()).fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasText("Source list") and hasClickAction()).performClick()
        rule.onNode(hasSetText()).performTextInput(LIST)
        rule.onNode(hasText("Add") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("AB12 CD34 EF56 7890").fetchSemanticsNodes().isNotEmpty() }
        assertTrue(synchronized(core.asked) { core.asked.none { "TrustEndpointRepo" in it || "AttachEndpointRepo" in it } })
        rule.onNode(hasText("Trust") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Added Example lists: 2 sources are on.").fetchSemanticsNodes().isNotEmpty() }
        val (trust, attach) = synchronized(core.asked) {
            core.asked.indexOfFirst { "TrustEndpointRepo" in it } to core.asked.indexOfFirst { "AttachEndpointRepo" in it }
        }
        assertTrue("$trust then $attach", trust >= 0 && attach > trust)
        rule.onNodeWithText("2 sources ready to search.").assertExists()
    }

    @Test
    fun `a refused address says why and stays to be typed again`() {
        val core = RefusingCore(sourcesCore(), "AddCustomEndpoint", "The address has no {query} in it.")
        open(core, Step.Sources)
        rule.waitUntil(5_000) { rule.onAllNodes(hasSetText()).fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasSetText()).performTextInput("https://feed.example.com/rss")
        rule.onNode(hasText("Add") and hasClickAction()).performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("The address has no {query} in it.").fetchSemanticsNodes().isNotEmpty() }
        rule.onNode(hasSetText()).assertExists()
        rule.onNodeWithText("Skip for now").assertExists()
    }
    @Test
    fun `the sources step can be skipped, and Back comes back to it`() {
        val core = sourcesCore()
        open(core, Step.Downloads)
        rule.onNodeWithText("Continue").performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Skip for now").fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText("Download sources").assertExists()
        rule.onNodeWithText("Skip for now").performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Notifications").fetchSemanticsNodes().isNotEmpty() }
        assertTrue(synchronized(core.asked) { core.asked.none { "AddCustomEndpoint" in it || "AttachEndpointRepo" in it } })
        rule.onNodeWithText("Back").performClick()
        rule.waitUntil(5_000) { rule.onAllNodesWithText("Download sources").fetchSemanticsNodes().isNotEmpty() }
    }

    @Test
    fun `an update from the Slint app with a computer saved never sees it`() {
        val files = kotlin.io.path.createTempDirectory("intro").toFile()
        java.io.File(files, "settings.json").writeText("""{"address":"den-pc:8790"}""")
        Intro.pretend(null)
        Intro.load(files)
        val start = System.currentTimeMillis()
        while (Intro.due.value == null && System.currentTimeMillis() - start < 5_000) Thread.sleep(10)
        assertFalse(Intro.due.value!!)
        java.io.File(files, "settings.json").delete()
        Intro.pretend(null)
        Intro.load(files)
        while (Intro.due.value == null && System.currentTimeMillis() - start < 10_000) Thread.sleep(10)
        assertTrue(Intro.due.value!!)
    }

    @Test
    fun `shows without a poster make no shelf`() {
        val model = com.marcusrosado.anibeam.onboarding.OnboardingModel(onboardingCore(library = someLibrary(1)))
        rule.waitUntil(5_000) { model.count.value > 0 }
        assertTrue(model.shows.value.isEmpty())
        val posters = com.marcusrosado.anibeam.onboarding.OnboardingModel(onboardingCore(library = someLibrary(4, posters = true)))
        rule.waitUntil(5_000) { posters.shows.value.isNotEmpty() }
        assertTrue(posters.shows.value.all { it != null })
    }
}
