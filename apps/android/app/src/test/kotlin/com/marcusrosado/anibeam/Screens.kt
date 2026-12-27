package com.marcusrosado.anibeam

import android.graphics.BitmapFactory
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import com.github.takahirom.roborazzi.captureRoboImage
import com.marcusrosado.anibeam.cast.Casting
import com.marcusrosado.anibeam.cast.LocalCasting
import com.marcusrosado.anibeam.core.Core
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.Words
import com.marcusrosado.anibeam.core.decoder
import com.marcusrosado.anibeam.core.disk
import com.marcusrosado.anibeam.player.LocalPlayback
import com.marcusrosado.anibeam.player.Shown
import com.marcusrosado.anibeam.ui.shell.Nav
import com.marcusrosado.anibeam.ui.shell.Seam
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamLight
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.robolectric.RuntimeEnvironment
import java.io.File
import java.nio.ByteBuffer
import java.util.Base64

/** The ways the phone is held that every page is drawn in. */
enum class Held(val qualifiers: String, val seam: Seam? = null) {
    Slab("w411dp-h923dp-420dpi"),
    Side("w923dp-h411dp-land-420dpi"),
    Open("w852dp-h883dp-390dpi"),
    Book("w852dp-h883dp-390dpi", Seam(true, 426.dp, 426.dp)),
    Tent("w883dp-h852dp-land-390dpi", Seam(false, 426.dp, 426.dp)),
}

private val catalog by lazy { Catalog(File(System.getProperty("anibeam.i18n")!!, "en")) }

/** Reads decode and keep on the thread that asks, so an idle rule has waited for them. */
fun inPlace() {
    decoder = Dispatchers.Unconfined
    disk = Dispatchers.Unconfined
}

/** A one pixel PNG. */
private const val DOT = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="

/**
 * Robolectric's graphics must come up on the test's own thread. Its native side looks up the
 * buffer classes once, at the first picture handed over in a buffer, and aborts the whole
 * process when a background thread gets there first.
 */
fun warmGraphics() {
    val dot = Base64.getDecoder().decode(DOT).let { BitmapFactory.decodeByteArray(it, 0, it.size) }
    dot.copyPixelsToBuffer(ByteBuffer.allocateDirect(dot.byteCount))
}

/** The whole app over [core], held as [held], from [nav]'s place. */
fun ComposeContentTestRule.show(core: Core, held: Held, dark: Boolean = true, nav: @Composable () -> Nav) {
    inPlace()
    warmGraphics()
    Words.source = catalog::word
    Words.changed()
    RuntimeEnvironment.setQualifiers(held.qualifiers)
    // The app's own player loads libmpv, which the JVM has not
    val silent = FakePlayback(Shown())
    // Its own link over the test's core, read in place, never the process's
    val casting = Casting(core, CoroutineScope(Dispatchers.Unconfined))
    setContent {
        CompositionLocalProvider(LocalCore provides core, LocalPlayback provides silent, LocalCasting provides casting) {
            AnibeamTheme(if (dark) AnibeamDark else AnibeamLight) { Shell(nav(), held.seam) }
        }
    }
    waitForIdle()
}

/** A picture in `captures/screens`. */
fun ComposeContentTestRule.shoot(name: String) = onRoot().captureRoboImage("$name.png")
