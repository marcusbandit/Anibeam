package com.marcusrosado.anibeam

import android.app.LocaleManager
import android.os.LocaleList
import com.marcusrosado.anibeam.settings.Device
import java.io.File
import kotlin.io.path.createTempDirectory
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A language picked in the Slint app becomes Android's app language once (#1938). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], application = android.app.Application::class)
class LanguageTest {
    private val context = RuntimeEnvironment.getApplication()
    private val locales get() = context.getSystemService(LocaleManager::class.java)

    private fun files(language: String?) = createTempDirectory("language").toFile().also { dir ->
        language?.let { File(dir, "language.json").writeText(it) }
    }

    @Test
    fun `the Slint pick moves to Android once, and the file keeps the rest`() {
        locales.applicationLocales = LocaleList.getEmptyLocaleList()
        val dir = files("""{"pick":"da","other":1}""")
        assertEquals("da", Device.adoptOldPick(context, dir))
        assertEquals("da", locales.applicationLocales.toLanguageTags())
        assertEquals("""{"pick":"","other":1}""", File(dir, "language.json").readText())
        // Changed on Android's page later, a second start leaves it alone
        locales.applicationLocales = LocaleList.forLanguageTags("de")
        Device.adoptOldPick(context, dir)
        assertEquals("de", locales.applicationLocales.toLanguageTags())
    }

    @Test
    fun `a language already set with Android stays`() {
        locales.applicationLocales = LocaleList.forLanguageTags("fr")
        val dir = files("""{"pick":"da"}""")
        assertEquals("", Device.adoptOldPick(context, dir))
        assertEquals("fr", locales.applicationLocales.toLanguageTags())
        assertEquals("", Device.oldPick(dir))
    }

    @Test
    fun `a file that cannot be read is left alone`() {
        locales.applicationLocales = LocaleList.getEmptyLocaleList()
        val dir = files("not json")
        assertEquals("", Device.adoptOldPick(context, dir))
        assertEquals("", locales.applicationLocales.toLanguageTags())
        assertEquals("not json", File(dir, "language.json").readText())
    }

    @Test
    fun `no file, or no pick, changes nothing`() {
        assertEquals("", Device.adoptOldPick(context, files(null)))
        assertEquals(false, Device.clearOldPick(files(null)))
        val dir = files("""{"pick":""}""")
        assertEquals("", Device.adoptOldPick(context, dir))
        assertEquals("""{"pick":""}""", File(dir, "language.json").readText())
    }
}
