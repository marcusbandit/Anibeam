package com.marcusrosado.anibeam

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.marcusrosado.anibeam.core.Answer
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.Said
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Tab
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableSharedFlow
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.annotation.Config

/** A core that never answers, so a page stays on its first frame. */
internal class SilentCore : Core {
    override val says = MutableSharedFlow<Said>()
    override suspend fun ask(name: String, body: ByteArray): Answer = awaitCancellation()
}

/** Library in every way the phone is held, in each of its states. */
@RunWith(ParameterizedRobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class LibraryShots(private val held: Held) {
    @get:Rule val rule = createComposeRule()

    private val name = held.name.lowercase()

    /** Lets posters decode and rows settle before a picture. */
    private fun settle() = repeat(4) {
        Thread.sleep(120)
        rule.waitForIdle()
    }

    private fun library(core: Core, dark: Boolean = true) {
        rule.show(core, held, dark) { Nav().apply { go(Tab.Library) } }
        settle()
    }

    @Test fun libraryFull() = library(FakeCore(mapOf("library" to someLibrary(60, posters = true)))).also { rule.shoot("library-full-$name") }

    @Test fun libraryLight() = library(FakeCore(mapOf("library" to someLibrary(posters = true))), dark = false).also { rule.shoot("library-lit-$name") }

    @Test fun libraryArranged() = library(FakeCore(mapOf("library" to someLibrary(arranged = true, posters = true)))).also { rule.shoot("library-arranged-$name") }

    @Test fun libraryEmpty() = library(FakeCore(mapOf("library" to emptyTab()))).also { rule.shoot("library-empty-$name") }

    @Test fun libraryFailed() = library(FakeCore(emptyMap())).also { rule.shoot("library-failed-$name") }

    @Test fun libraryLoading() = library(SilentCore()).also { rule.shoot("library-loading-$name") }

    @Test
    fun libraryPicking() {
        library(FakeCore(mapOf("library" to someLibrary(posters = true))))
        rule.onAllNodes(hasText(NAMES[0])).onFirst().performTouchInput { longClick() }
        // A held poster opens its menu, where Select starts picking
        rule.waitUntil(5_000) { rule.onAllNodes(hasText("Select shows")).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasText("Select shows")).onFirst().performClick()
        rule.waitForIdle()
        rule.onAllNodes(hasText(NAMES[2])).onFirst().performClick()
        settle()
        rule.shoot("library-picking-$name")
    }

    @Test
    fun libraryViewSheet() {
        library(FakeCore(mapOf("library" to someLibrary(posters = true))))
        // Roomy postures show the choices inline; the narrow ones open them in a sheet
        val sort = SemanticsMatcher("taps to sort") { it.config.getOrNull(SemanticsActions.OnClick)?.label == "Sort" }
        if (rule.onAllNodes(sort).fetchSemanticsNodes().isNotEmpty()) rule.onNode(sort).performClick()
        settle()
        rule.shoot("library-sheet-$name")
    }

    companion object {
        @JvmStatic
        @ParameterizedRobolectricTestRunner.Parameters(name = "{0}")
        fun held() = Held.entries
    }
}
