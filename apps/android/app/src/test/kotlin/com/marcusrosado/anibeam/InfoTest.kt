package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.hasScrollToIndexAction
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.info.InfoModel
import com.marcusrosado.anibeam.info.Order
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
import kotlinx.serialization.json.JsonObject

/** Every section once, the figures, and the counts by filter. */
fun someInfo(posters: Boolean = false): String {
    val now = System.currentTimeMillis() / 1000
    fun p(i: Int) = if (posters) ""","poster":"${Pictures.poster(i)}"""" else ""
    return """
{"counts":{"all":8,"series":6,"movies":2,"missing":1},
 "figures":{"unmatched":1,"incomplete":1,"empty":1,"airing":2,"complete":2,"missing":1,"have":61,"expected":75},
 "sections":[
  {"key":"unmatched","rows":[{"id":1,"title":"Paper Comet"${p(1)},"have":4}]},
  {"key":"incomplete","rows":[{"id":2,"title":"Nine Winters"${p(2)},"have":9,"of":12,"season":"Fall 2024"}]},
  {"key":"empty","rows":[{"id":3,"title":"Snowline"${p(3)},"of":12,"year":2021}]},
  {"key":"airing","rows":[{"id":4,"title":"Lantern Harbour"${p(4)},"have":5,"of":7,"next":${now + 7200}},{"id":5,"title":"Velvet Engine"${p(5)},"have":2,"of":2,"next":${now + 90000}}]},
  {"key":"complete","rows":[{"id":6,"title":"Kitefighters"${p(6)},"have":14,"of":12,"extra":2},{"id":7,"title":"Moss and Iron"${p(7)},"film":true,"have":1,"of":1}]},
  {"key":"missing","rows":[{"id":8,"title":"Low Tide Radio"${p(8)},"have":0,"of":10}]}
 ]}
""".trimIndent()
}

private const val NO_FOLDER = """{"counts":{"all":0,"series":0,"movies":0,"missing":0},"figures":{},"sections":[],"folders":false}"""
private const val NO_INFO = """{"counts":{"all":0,"series":0,"movies":0,"missing":0},"figures":{},"sections":[],"folders":true}"""

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class InfoShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name = held.name.lowercase()

    private fun info(core: com.marcusrosado.anibeam.core.Core, dark: Boolean = true) {
        rule.show(core, held, dark) { Nav().apply { go(Tab.Library); open(Route.Info) } }
        repeat(4) {
            Thread.sleep(120)
            rule.waitForIdle()
        }
    }

    @Test fun infoFull() = info(FakeCore(mapOf("info" to someInfo(posters = true)))).also { rule.shoot("info-full-$name") }

    @Test fun infoLight() = info(FakeCore(mapOf("info" to someInfo(posters = true))), dark = false).also { rule.shoot("info-lit-$name") }

    @Test fun infoEmpty() = info(FakeCore(mapOf("info" to NO_INFO))).also { rule.shoot("info-empty-$name") }

    @Test fun infoFailed() = info(FakeCore(emptyMap())).also { rule.shoot("info-failed-$name") }

    @Test fun infoLoading() = info(SilentCore()).also { rule.shoot("info-loading-$name") }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class InfoTest {
    @get:Rule val rule = createComposeRule()

    private fun seen(text: String, substring: Boolean = false) =
        rule.onAllNodes(hasText(text, substring = substring)).fetchSemanticsNodes().isNotEmpty()

    private fun waitFor(text: String, substring: Boolean = false) = rule.waitUntil(5_000) { seen(text, substring) }

    private fun info(core: FakeCore): Nav {
        val nav = Nav().apply { go(Tab.Library); open(Route.Info) }
        rule.show(core, Held.Open) { nav }
        waitFor("Paper Comet")
        return nav
    }

    private fun scrollTo(text: String) {
        rule.onAllNodes(hasScrollToIndexAction()).onFirst().performScrollToNode(hasText(text))
    }

    @Test
    fun eachTileSaysItsSectionsFact() {
        info(FakeCore(mapOf("info" to someInfo())))
        assertTrue(seen("No show info yet"))
        assertTrue(seen("9 of 12"))
        scrollTo("Lantern Harbour")
        assertTrue(seen("5 of 7 aired"))
        scrollTo("Kitefighters")
        assertTrue(seen("14 of 12 +2"))
    }

    @Test
    fun aFilterAsksTheCore() {
        val core = FakeCore(mapOf("info" to someInfo()))
        info(core)
        rule.onAllNodes(hasText("Movies 2")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { it.startsWith("info ") && "Movies" in it } }
    }

    @Test
    fun aTileOpensItsShow() {
        val nav = info(FakeCore(mapOf("info" to someInfo())))
        rule.onAllNodes(hasText("Nine Winters")).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Show(2), nav.here)
    }

    @Test
    fun forgettingAGoneFolderAsksFirst() {
        val core = FakeCore(mapOf("info" to someInfo(), "ForgetSeries" to "\"Done\""))
        info(core)
        scrollTo("Low Tide Radio")
        rule.onAllNodes(hasText("Low Tide Radio")).onFirst().performClick()
        waitFor("Remove it")
        assertFalse(core.asked.any { "ForgetSeries" in it })
        rule.onAllNodes(hasText("Remove it")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { "ForgetSeries" in it && "8" in it } }
    }

    @Test
    fun scanAllCanBeCancelled() {
        val core = FakeCore(mapOf("info" to someInfo(), "Scan" to """{"Started":{"job":42}}""", "CancelJob" to "\"Done\""))
        info(core)
        rule.onAllNodes(hasText("Scan all")).onFirst().performClick()
        waitFor("Scanning")
        rule.onAllNodes(hasText("Cancel")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { "CancelJob" in it && "42" in it } }
    }

    @Test
    fun anEmptyLibraryOffersAScan() {
        val core = FakeCore(mapOf("info" to NO_INFO, "Scan" to """{"Started":{"job":7}}"""))
        rule.show(core, Held.Slab) { Nav().apply { go(Tab.Library); open(Route.Info) } }
        waitFor("Nothing found in your folders yet")
        rule.onAllNodes(hasText("Scan all")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { it.contains("\"Scan\"") || it.contains("{\"Scan\"") } }
    }

    @Test
    fun libraryOpensShowInfo() {
        val nav = Nav().apply { go(Tab.Library) }
        rule.show(FakeCore(mapOf("library" to someLibrary(), "info" to someInfo())), Held.Slab) { nav }
        waitFor(NAMES[0])
        rule.onNode(androidx.compose.ui.test.hasContentDescription("Show info")).performClick()
        rule.waitForIdle()
        assertEquals(Route.Info, nav.here)
    }

    @Test
    fun aScanThatEndsBeforeItsAnswerIsNotLeftRunning() {
        // The core says job 42 is over before Scan answers with it
        val core = FakeCore(mapOf("info" to someInfo(), "Scan" to """{"Started":{"job":42}}"""))
        info(core)
        core.says.tryEmit(Said.Event("ScanFinished", JsonObject(emptyMap()), null, Said.Job(42))) // i18n: none
        rule.waitForIdle()
        val reads = core.asked.count { it.startsWith("info ") }
        rule.onAllNodes(hasText("Scan all")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asked.any { "Scan" in it && !it.startsWith("info ") } }
        // Not left running: the page reads again at once instead of waiting on a scan
        rule.waitUntil(5_000) { core.asked.count { it.startsWith("info ") } > reads }
        rule.waitForIdle()
        assertFalse(seen("Scanning"))
    }

    @Test
    fun withNoFolderEpisodesComeFromDownloads() {
        val nav = Nav().apply { go(Tab.Library); open(Route.Info) }
        rule.show(FakeCore(mapOf("info" to NO_FOLDER)), Held.Slab) { nav }
        waitFor("No show info yet")
        rule.onAllNodes(hasText("Get episodes")).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Downloads(), nav.here)
    }

    @Test
    fun theCompleteOrderIsKept() {
        val kept = ApplicationProvider.getApplicationContext<Context>().getSharedPreferences("info-test", Context.MODE_PRIVATE) // i18n: none
        val core = FakeCore(mapOf("info" to someInfo()))
        InfoModel(core, kept).complete(Order.Title)
        assertEquals(Order.Title, InfoModel(core, kept).ask.complete)
    }

    @Test
    fun aLoneUnknownShowSaysOnlyWhatThereIs() {
        val lone = """{"counts":{"all":1,"series":1,"movies":0,"missing":0},"figures":{"unmatched":1,"have":2,"expected":0},
            "sections":[{"key":"unmatched","rows":[{"id":1,"title":"Paper Comet","have":2}]}],"folders":true}"""
        info(FakeCore(mapOf("info" to lone)))
        waitFor("Files on disk")
        assertFalse(seen("2 of 0"))
        assertTrue(seen("All 1"))
        assertTrue(seen("Series 1"))
        assertFalse(seen("Movies 0"))
        assertFalse(seen("Complete"))
    }
}
