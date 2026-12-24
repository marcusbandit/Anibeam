package com.marcusrosado.anibeam

import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.CoreException
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.discover.seen
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.coroutines.flow.MutableSharedFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A core that refuses every read the way the door words it. */
private class WordedRefusals : Core {
    override val says = MutableSharedFlow<Said>(extraBufferCapacity = 8)
    var asks = 0

    override suspend fun ask(name: String, body: ByteArray): Answer {
        asks++
        throw CoreException(
            "AniList could not be reached.",
            next = "Check the connection, then try again.",
            fix = "settings:trackers",
            detail = "provider anilist: request failed (status none)",
        )
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class TroubleTest {
    @get:Rule val rule = createComposeRule()

    @Test fun `a refusal says what to do, offers its fix, and keeps the core's words under Details`() {
        val core = WordedRefusals()
        val nav = Nav().apply { go(Tab.Discover); open(Route.Stats()) }
        rule.show(core, Held.Slab) { nav }
        rule.seen("AniList could not be reached.")
        rule.seen("Check the connection, then try again.")
        assertTrue(rule.onAllNodes(hasText("provider anilist: request failed (status none)")).fetchSemanticsNodes().isEmpty())
        rule.onAllNodes(hasText("Details")).onFirst().performClick()
        rule.seen("provider anilist: request failed (status none)")

        val before = core.asks
        rule.onAllNodes(hasText("Try again")).onFirst().performClick()
        rule.waitUntil(5_000) { core.asks > before }

        rule.onAllNodes(hasText("Open settings")).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(Route.Settings("trackers"), nav.here)
    }
}

@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class TroubleShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private fun shot(dark: Boolean, details: Boolean, name: String) {
        rule.show(WordedRefusals(), held, dark) { Nav().apply { go(Tab.Discover); open(Route.Stats()) } }
        rule.seen("Check the connection, then try again.")
        if (details) rule.onAllNodes(hasText("Details")).onFirst().performClick()
        rule.waitForIdle()
        rule.shoot("$name-${held.name.lowercase()}")
    }

    @Test fun worded() = shot(dark = true, details = false, "trouble")

    @Test fun details() = shot(dark = true, details = true, "trouble-details")

    @Test fun light() = shot(dark = false, details = true, "trouble-light")

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}
