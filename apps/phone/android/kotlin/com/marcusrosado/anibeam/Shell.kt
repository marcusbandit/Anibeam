package com.marcusrosado.anibeam

import android.app.Activity
import android.app.Application
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.window.BackEvent
import android.window.OnBackAnimationCallback
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import android.window.SystemOnBackInvokedCallbacks
import androidx.annotation.RequiresApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.ShortNavigationBar
import androidx.compose.material3.ShortNavigationBarItem
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.WideNavigationRail
import androidx.compose.material3.WideNavigationRailItem
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import org.json.JSONObject

/**
 * The navigation in Material 3 Expressive, over the pages Slint draws (#1698). NativeActivity
 * hands its whole window to the native side, which leaves nowhere in it for a view to draw,
 * so the bar is a panel window of its own on top. Slint says where it goes, which tab is
 * picked and the theme's colours; a tap goes back through [picked].
 */
object Shell {
    private class Tab(val page: Int, val icon: Int, val filled: Int)

    private val tabs = listOf(
        Tab(0, R.drawable.nav_home, R.drawable.nav_home_filled),
        Tab(4, R.drawable.nav_calendar, R.drawable.nav_calendar_filled),
        Tab(1, R.drawable.nav_library, R.drawable.nav_library_filled),
        Tab(2, R.drawable.nav_downloads, R.drawable.nav_downloads_filled),
        Tab(3, R.drawable.nav_more, R.drawable.nav_more_filled),
    )

    private class Nav(json: String) {
        private val o = JSONObject(json)
        val page = o.getInt("page")
        val shown = o.getBoolean("shown")
        val back = o.getBoolean("back")
        val over = o.getInt("over")
        val rail = o.getBoolean("rail")
        val x = o.getInt("x")
        val y = o.getInt("y")
        val width = o.getInt("width")
        val height = o.getInt("height")
        val top = o.getInt("top")
        val bottom = o.getInt("bottom")
        val left = o.getInt("left")
        val dot = o.getBoolean("dot")
        val dark = o.getBoolean("dark")
        val ground = Color(o.getLong("ground"))
        val text = Color(o.getLong("text"))
        val dim = Color(o.getLong("dim"))
        val labels = o.getJSONArray("labels").let { a -> List(a.length(), a::getString) }
    }

    private class Action(o: JSONObject) {
        val id = o.getInt("id")
        val label: String = o.getString("label")
        val note: String = o.getString("note")
        val on = o.getBoolean("on")
        val danger = o.getBoolean("danger")
        val icon = when (o.getString("glyph")) {
            "Download" -> R.drawable.menu_download
            "Hide" -> R.drawable.menu_visibility_off
            "Delete" -> R.drawable.menu_delete
            "Watched" -> R.drawable.menu_done_all
            "Play" -> R.drawable.menu_play_arrow
            "Plan" -> R.drawable.menu_bookmark
            "Done" -> R.drawable.menu_check_circle
            "Pause" -> R.drawable.menu_pause
            "Never" -> R.drawable.menu_block
            "Web" -> R.drawable.menu_language
            else -> 0
        }
    }

    /** A list of things to do, or a question with one answer. */
    private class Menu(json: String) {
        private val o = JSONObject(json)
        val over = o.getInt("over")
        val title: String = o.getString("title")
        val line: String = o.getString("line")
        val ask = o.getBoolean("ask")
        val cancel: String = o.getString("cancel")
        val actions = o.getJSONArray("actions").let { a -> List(a.length()) { Action(a.getJSONObject(it)) } }

        /** Cleared once it is answered or gone from the window, and it slides away. */
        var open by mutableStateOf(true)

        fun answer(id: Int) {
            if (!open) return
            open = false
            answered(id)
        }
    }

    private var nav by mutableStateOf<Nav?>(null)
    private var menu by mutableStateOf<Menu?>(null)
    private var panel: Panel? = null

    /** The tab a tap picked, for the native side. */
    @JvmStatic
    external fun picked(page: Int)

    /** A back swipe has come this far, 0 to 1. */
    @JvmStatic
    external fun backMoved(way: Float)

    /** The swipe ended, going back or called off. */
    @JvmStatic
    external fun backEnded(went: Boolean)

    /** What was picked in the menu, or -1 for nothing. */
    @JvmStatic
    external fun answered(id: Int)

    /** Shows the menu `json` describes. Called from the native side's own thread. */
    @JvmStatic
    fun menu(activity: Activity, json: String) {
        val next = Menu(json)
        activity.runOnUiThread { menu = next }
    }

    /**
     * Takes Back while the app has somewhere to go, with how far the swipe has come where
     * Android says. Otherwise it leaves for the home screen, shown behind the app from
     * Android 16 on. Slint always has a callback of its own, so the system's needs asking for.
     */
    @RequiresApi(33)
    private class Back(private val activity: Activity) {
        private val inside = if (Build.VERSION.SDK_INT >= 34) following() else
            OnBackInvokedCallback { backEnded(true) }
        private val leaving = if (Build.VERSION.SDK_INT >= 36)
            SystemOnBackInvokedCallbacks.moveTaskToBackCallback(activity) else null
        private var current: OnBackInvokedCallback? = null

        @RequiresApi(34)
        private fun following() = object : OnBackAnimationCallback {
            override fun onBackProgressed(event: BackEvent) = backMoved(event.progress)
            override fun onBackCancelled() = backEnded(false)
            override fun onBackInvoked() = backEnded(true)
        }

        fun take(on: Boolean) {
            val next = if (on) inside else leaving
            if (next === current) return
            val to = activity.onBackInvokedDispatcher
            current?.let(to::unregisterOnBackInvokedCallback)
            next?.let { to.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, it) }
            current = next
        }
    }

    /** Draws the navigation as `json` says. Called from the native side's own thread. */
    @JvmStatic
    fun nav(activity: Activity, json: String) {
        val next = Nav(json)
        activity.runOnUiThread {
            nav = next
            menu?.let { if (it.over != next.over) it.open = false }
            if (panel?.activity !== activity) {
                panel?.close()
                panel = Panel(activity)
            }
            panel?.place(next)
        }
    }

    /** The panel window, and the lifecycle Compose wants, which follows the activity's. */
    private class Panel(val activity: Activity) :
        SavedStateRegistryOwner, Application.ActivityLifecycleCallbacks {
        private val registry = LifecycleRegistry(this)
        private val saved = SavedStateRegistryController.create(this)
        override val lifecycle: Lifecycle get() = registry
        override val savedStateRegistry get() = saved.savedStateRegistry

        private val view = ComposeView(activity)
        private val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                // With the flag above, this keeps it under the keyboard.
                WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
                WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            PixelFormat.TRANSLUCENT,
        )
        private var added = false
        private val back = if (Build.VERSION.SDK_INT >= 33) Back(activity) else null

        init {
            saved.performRestore(null)
            registry.currentState = Lifecycle.State.RESUMED
            view.setViewTreeLifecycleOwner(this)
            view.setViewTreeSavedStateRegistryOwner(this)
            view.setContent {
                val n = nav ?: return@setContent
                MaterialExpressiveTheme(colorScheme = scheme(n)) {
                    Navigation(n)
                    menu?.let { key(it) { if (it.ask) Question(it) else Choices(it) } }
                }
            }
            params.gravity = Gravity.TOP or Gravity.LEFT
            params.title = "Anibeam navigation"
            if (Build.VERSION.SDK_INT >= 30) {
                params.fitInsetsTypes = 0
                params.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            }
            activity.application.registerActivityLifecycleCallbacks(this)
        }

        fun place(n: Nav) {
            if (Build.VERSION.SDK_INT >= 33) back?.take(n.back)
            params.x = n.x
            params.y = n.y
            params.width = n.width
            params.height = n.height
            view.visibility = if (n.shown) View.VISIBLE else View.GONE
            if (added) {
                activity.windowManager.updateViewLayout(view, params)
                return
            }
            // A panel hangs off the activity's window, which has no token until it is attached.
            val decor = activity.window.decorView
            if (decor.windowToken == null) {
                decor.post { if (panel === this) nav?.let(::place) }
                return
            }
            activity.windowManager.addView(view, params)
            added = true
        }

        fun close() {
            activity.application.unregisterActivityLifecycleCallbacks(this)
            registry.currentState = Lifecycle.State.DESTROYED
            if (added) activity.windowManager.removeViewImmediate(view)
            added = false
        }

        override fun onActivityStarted(a: Activity) {
            if (a === activity) registry.currentState = Lifecycle.State.RESUMED
        }

        override fun onActivityStopped(a: Activity) {
            if (a === activity) registry.currentState = Lifecycle.State.CREATED
        }

        override fun onActivityDestroyed(a: Activity) {
            if (a !== activity) return
            close()
            if (panel === this) panel = null
        }

        override fun onActivityCreated(a: Activity, state: Bundle?) {}
        override fun onActivityResumed(a: Activity) {}
        override fun onActivityPaused(a: Activity) {}
        override fun onActivitySaveInstanceState(a: Activity, state: Bundle) {}
    }

    /** The phone's own Material You colours, on the ground and ink of the theme in use. */
    @Composable
    private fun scheme(n: Nav): ColorScheme {
        val context = LocalContext.current
        val base = when {
            Build.VERSION.SDK_INT >= 31 && n.dark -> dynamicDarkColorScheme(context)
            Build.VERSION.SDK_INT >= 31 -> dynamicLightColorScheme(context)
            n.dark -> darkColorScheme()
            else -> lightColorScheme()
        }
        return base.copy(
            surface = n.ground,
            surfaceContainer = n.ground,
            onSurface = n.text,
            onSurfaceVariant = n.dim,
        )
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Navigation(n: Nav) {
        val none = WindowInsets(0, 0, 0, 0)
        val space = with(LocalDensity.current) {
            Modifier.padding(start = n.left.toDp(), top = n.top.toDp(), bottom = n.bottom.toDp())
        }
        // Not a Surface: it would stretch every tab to the panel's own width.
        Box(Modifier.fillMaxSize().background(n.ground)) {
            if (n.rail) {
                WideNavigationRail(modifier = space, windowInsets = none) {
                    tabs.forEachIndexed { i, tab ->
                        WideNavigationRailItem(
                            selected = n.page == tab.page,
                            onClick = { picked(tab.page) },
                            icon = { TabIcon(n, tab) },
                            label = { Text(n.labels[i]) },
                            railExpanded = false,
                        )
                    }
                }
            } else {
                ShortNavigationBar(modifier = space, windowInsets = none) {
                    tabs.forEachIndexed { i, tab ->
                        ShortNavigationBarItem(
                            selected = n.page == tab.page,
                            onClick = { picked(tab.page) },
                            icon = { TabIcon(n, tab) },
                            label = { Text(n.labels[i], maxLines = 1) },
                        )
                    }
                }
            }
        }
    }

    @OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Choices(m: Menu) {
        val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        LaunchedEffect(m.open) {
            if (m.open) return@LaunchedEffect
            sheet.hide()
            if (menu === m) menu = null
        }
        ModalBottomSheet(onDismissRequest = { m.answer(-1) }, sheetState = sheet) {
            Column(
                Modifier.verticalScroll(rememberScrollState())
                    .padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
            ) {
                Text(
                    m.title,
                    Modifier.padding(horizontal = 8.dp),
                    style = MaterialTheme.typography.headlineSmall,
                )
                if (m.line.isNotEmpty()) Text(
                    m.line,
                    Modifier.padding(start = 8.dp, end = 8.dp, top = 4.dp),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodyMedium,
                )
                Spacer(Modifier.height(16.dp))
                Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                    m.actions.forEachIndexed { i, a -> Choice(m, a, i) }
                }
            }
        }
    }

    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    @Composable
    private fun Choice(m: Menu, a: Action, i: Int) {
        val ink = if (a.danger) MaterialTheme.colorScheme.error else Color.Unspecified
        SegmentedListItem(
            selected = a.on,
            onClick = { if (a.on) m.answer(-1) else m.answer(a.id) },
            shapes = ListItemDefaults.segmentedShapes(i, m.actions.size),
            colors = ListItemDefaults.segmentedColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
                contentColor = ink,
                leadingContentColor = ink,
            ),
            leadingContent = if (a.icon == 0) null else {
                { Icon(painterResource(a.icon), null) }
            },
            trailingContent = if (!a.on) null else {
                { Icon(painterResource(R.drawable.menu_check), null) }
            },
            supportingContent = if (a.note.isEmpty()) null else {
                { Text(a.note) }
            },
        ) { Text(a.label) }
    }

    @Composable
    private fun Question(m: Menu) {
        if (!m.open) {
            LaunchedEffect(m) { if (menu === m) menu = null }
            return
        }
        AlertDialog(
            onDismissRequest = { m.answer(-1) },
            title = { Text(m.title) },
            text = { Text(m.line) },
            confirmButton = {
                m.actions.forEach { a ->
                    TextButton(
                        onClick = { m.answer(a.id) },
                        colors = if (a.danger) ButtonDefaults.textButtonColors(
                            contentColor = MaterialTheme.colorScheme.error,
                        ) else ButtonDefaults.textButtonColors(),
                    ) { Text(a.label) }
                }
            },
            dismissButton = { TextButton(onClick = { m.answer(-1) }) { Text(m.cancel) } },
        )
    }

    /** The tab's icon, with a dot on More while an update waits behind it. */
    @Composable
    private fun TabIcon(n: Nav, tab: Tab) {
        BadgedBox(badge = { if (n.dot && tab.page == 3) Badge() }) {
            Icon(painterResource(if (n.page == tab.page) tab.filled else tab.icon), null)
        }
    }
}
