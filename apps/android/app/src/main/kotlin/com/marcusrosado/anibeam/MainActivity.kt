package com.marcusrosado.anibeam

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.rememberSeam
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import com.marcusrosado.anibeam.core.Core
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val core = (application as App).core
        setContent {
            CompositionLocalProvider(LocalCore provides core) {
                AnibeamTheme { Shell(seam = rememberSeam(this)) }
            }
        }
    }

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
