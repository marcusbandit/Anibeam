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
import com.marcusrosado.anibeam.ui.theme.AnibeamLook
import com.marcusrosado.anibeam.ui.theme.LookStore

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // The look is a small file read beside the core's start; the splash waits for it
        installSplashScreen().setKeepOnScreenCondition { LookStore.choice.value == null }
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val core = (application as App).core
        setContent {
            CompositionLocalProvider(LocalCore provides core) {
                AnibeamLook { Shell(seam = rememberSeam(this)) }
            }
        }
    }
}
