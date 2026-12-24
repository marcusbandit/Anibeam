package com.marcusrosado.anibeam.ui.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberNavBackStack

/**
 * Where the person is and how they got there. Home is always the bottom of the stack, a tab
 * sits on it, and pages open over the tab, so Back undoes one step and only Home leaves.
 */
@Stable
class Nav(val stack: NavBackStack<NavKey>) {
    val tab: Tab
        get() = stack.asReversed().firstNotNullOfOrNull { key -> Tab.entries.find { it.route == key } } ?: Tab.Home

    fun go(tab: Tab) {
        // From a page over a tab, the tab's own button goes back to the tab
        while (stack.size > 1) stack.removeAt(stack.lastIndex)
        if (tab != Tab.Home) stack.add(tab.route)
    }

    fun open(route: Route) {
        if (stack.lastOrNull() != route) stack.add(route)
    }

    /** This page's place taken by [route], as the player moves on to the next episode. */
    fun swap(route: Route) {
        stack[stack.lastIndex] = route
    }

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
    }
}

@Composable
fun rememberNav(): Nav {
    val stack = rememberNavBackStack(Route.Home)
    return remember(stack) { Nav(stack) }
}

val LocalNav = staticCompositionLocalOf<Nav> { error("no nav") } // i18n: none
