package com.marcusrosado.anibeam.ui.parts

import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.navigation3.ui.LocalNavAnimatedContentScope

/** The shell's shared transitions, so a picture can move from one page into the next. */
val LocalShared = staticCompositionLocalOf<SharedTransitionScope?> { null }

/**
 * A series' poster that moves between pages: from its tile into the Show page's head and
 * back. Nothing outside the shell's pages, a test drawing one part, shares it.
 */
@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun Modifier.sharedPoster(series: Long?): Modifier {
    val shared = LocalShared.current ?: return this
    if (series == null) return this
    val pages = LocalNavAnimatedContentScope.current
    return with(shared) {
        this@sharedPoster.sharedElement(rememberSharedContentState("poster $series"), pages) // i18n: none
    }
}
