package com.marcusrosado.anibeam

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import android.os.SystemClock
import android.view.KeyEvent
import com.marcusrosado.anibeam.cast.CastService
import com.marcusrosado.anibeam.cast.Casting
import com.marcusrosado.anibeam.cast.Order
import com.marcusrosado.anibeam.cast.toPanel
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.downloads.Links
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.schedule.openFrom
import com.marcusrosado.anibeam.settings.Section
import com.marcusrosado.anibeam.settings.takeNews
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.TabStore
import com.marcusrosado.anibeam.ui.shell.rememberNav
import com.marcusrosado.anibeam.ui.shell.rememberSeam
import com.marcusrosado.anibeam.ui.theme.AnibeamLook
import com.marcusrosado.anibeam.ui.theme.LookStore
import com.marcusrosado.anibeam.core.Core
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    /** What the app was opened for from outside: a notification, a widget. */
    private val opened = MutableStateFlow<Intent?>(null)

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        Links.take(intent)
        opened.value = intent
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // The look and the tabs are small files read beside the core's start; the splash waits for them
        installSplashScreen().setKeepOnScreenCondition { LookStore.choice.value == null || TabStore.names.value == null || Intro.due.value == null }
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val core = (application as App).core
        casting = Casting.of(core, this)
        Links.take(intent)
        if (savedInstanceState == null) opened.value = intent
        setContent {
            val nav = rememberNav()
            // The first start opens on the introduction; the splash waited until that was known
            // A plain start from the launcher after an update opens What's new once, over Home;
            // a notification, the widget or a link goes where it points instead
            val plain = savedInstanceState == null && intent?.action == Intent.ACTION_MAIN && intent?.data == null
            LaunchedEffect(Unit) {
                if (Intro.due.filterNotNull().first()) {
                    nav.open(Route.Onboarding)
                } else if (plain && takeNews(core)) {
                    nav.open(Route.Settings(Section.WhatsNew.key))
                }
            }
            LaunchedEffect(nav) {
                opened.filterNotNull().collect {
                    // The cast notification opens the panel, over the page that was open
                    if (it.action == CastService.OPEN) {
                        if (casting.panel.value.linked) toPanel(nav)
                    } else {
                        openFrom(nav, it)
                    }
                    opened.value = null
                }
            }
            CompositionLocalProvider(LocalCore provides core) {
                LaunchedEffect(nav) { Links.opened.collect(nav::open) }
                AnibeamLook { Shell(nav, seam = rememberSeam(this)) }
            }
        }
    }

    private lateinit var casting: Casting

    /**
     * While a TV whose volume can be set is linked, the volume keys turn it up and down in
     * steps of 5%, as the notification's own control does with the screen off.
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val step = when (event.keyCode) {
            KeyEvent.KEYCODE_VOLUME_UP -> VOLUME_STEP
            KeyEvent.KEYCODE_VOLUME_DOWN -> -VOLUME_STEP
            else -> return super.dispatchKeyEvent(event)
        }
        val panel = if (::casting.isInitialized) casting.panel.value else null
        val level = panel?.volume?.takeIf { panel.linked } ?: return super.dispatchKeyEvent(event)
        if (event.action == KeyEvent.ACTION_DOWN) {
            val now = SystemClock.elapsedRealtime()
            val from = pressed.takeIf { now - pressedAt < 1_500 } ?: level
            pressed = (from + step).coerceIn(0.0, 1.0)
            pressedAt = now
            casting.send(Order.Volume(pressed))
        }
        return true
    }

    /**
     * Where the last presses got to, and when: quick presses count on from there and not from
     * the TV's word, which trails.
     */
    private var pressed = 0.0
    private var pressedAt = 0L

    // In front, the computers' changes arrive as they happen; behind, nothing is asked
    override fun onStart() {
        super.onStart()
        front.value = true
        tell((application as App).core)
    }

    override fun onStop() {
        front.value = false
        super.onStop()
    }

    private companion object {
        const val VOLUME_STEP = 0.05

        // One collector for the process, so a turn's stop and start land in order
        val front = MutableStateFlow(false)
        var telling = false

        fun tell(core: Core) {
            if (telling) return
            telling = true
            CoroutineScope(Dispatchers.Default).launch {
                front.collect { on ->
                    runCatching { core.ask("hosts.awake", """{"awake":$on}""".encodeToByteArray()) } // i18n: none
                }
            }
        }
    }
}
