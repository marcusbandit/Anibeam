package com.marcusrosado.anibeam.ui.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.navigation3.runtime.NavBackStack
import androidx.navigation3.runtime.NavKey
import androidx.navigation3.runtime.rememberNavBackStack

/**
 * Where the person is and how they got there. Each tab keeps its own pages, so a tab left is
 * found again as it was. Back undoes one step in the tab, then goes to Home, and only Home
 * with nothing over it leaves the app.
 */
@Stable
class Nav(
    val stacks: List<NavBackStack<NavKey>> = Tab.entries.map { NavBackStack(it.route) },
    at: MutableState<Tab> = mutableStateOf(Tab.Home),
) {
    var tab by at
        private set

    private val stack get() = stacks[tab.ordinal]

    /** The page on top. */
    val here: Route get() = stack.last() as Route

    /** Whether the page on top is its tab's own first page. */
    val atRoot get() = stack.size == 1

    /** To a tab as it was left, or to its first page when it is already the one shown. */
    fun go(to: Tab) {
        if (to == tab) while (stack.size > 1) stack.removeAt(stack.lastIndex)
        tab = to
    }

    /** To [route]: a page already open here is gone back to, so no page is in a stack twice. */
    fun open(route: Route) {
        val at = stack.indexOf(route)
        if (at < 0) stack.add(route) else while (stack.lastIndex > at) stack.removeAt(stack.lastIndex)
    }

    /** This page's place taken by [route], as the player moves on to the next episode. */
    fun swap(route: Route) {
        stack[stack.lastIndex] = route
    }

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex) else tab = Tab.Home
    }
}

@Composable
fun rememberNav(): Nav {
    val stacks = Tab.entries.map { rememberNavBackStack(it.route) }
    val at = rememberSaveable { mutableStateOf(Tab.Home) }
    return remember { Nav(stacks, at) }
}

val LocalNav = staticCompositionLocalOf<Nav> { error("no nav") } // i18n: none
