package com.marcusrosado.anibeam

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.onboarding.Intro
import com.marcusrosado.anibeam.ui.shell.Route
import com.marcusrosado.anibeam.ui.shell.Shell
import com.marcusrosado.anibeam.ui.shell.rememberNav
import com.marcusrosado.anibeam.ui.shell.rememberSeam
import com.marcusrosado.anibeam.ui.theme.AnibeamLook
import com.marcusrosado.anibeam.ui.theme.LookStore

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // The look is a small file read beside the core's start; the splash waits for it
        installSplashScreen().setKeepOnScreenCondition { LookStore.choice.value == null || Intro.due.value == null }
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val core = (application as App).core
        setContent {
            CompositionLocalProvider(LocalCore provides core) {
                AnibeamLook {
                    val nav = rememberNav()
                    // The first start opens on the introduction; the splash waited until that was known
                    LaunchedEffect(Unit) { if (Intro.due.value == true) nav.open(Route.Onboarding) }
                    Shell(nav, rememberSeam(this))
                }
            }
        }
    }
}
