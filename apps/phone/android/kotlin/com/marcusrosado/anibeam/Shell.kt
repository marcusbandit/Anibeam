package com.marcusrosado.anibeam

import android.app.Activity
import android.graphics.Bitmap
import android.os.Build
import android.view.View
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
import androidx.compose.material3.Typography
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import java.nio.ByteBuffer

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
        val accent = Color(o.getLong("accent"))
        val onAccent = Color(o.getLong("onAccent"))
        val system = o.getBoolean("system")
        val scale = o.getDouble("scale").toFloat()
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
    private var back: Back? = null

    /** How far a back swipe has come, 0 to 1. */
    internal var way by mutableFloatStateOf(0f)
        private set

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

    /** Something was done to a row of More: its new number, or the words typed. */
    @JvmStatic
    external fun act(id: Int, at: Float, words: String)

    /** Draws a page of More as `json` says. Called from the native side's own thread. */
    @JvmStatic
    fun pane(activity: Activity, json: String) = Settings.show(activity, json)

    /** The subtitle preview, four bytes a pixel. Called from the native side's own thread. */
    @JvmStatic
    fun picture(activity: Activity, rgba: ByteArray, width: Int, height: Int) {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(rgba))
        activity.runOnUiThread { Settings.preview = bitmap.asImageBitmap() }
    }

    /** The phone's Material You colours: ground, text, dim, faint, accent. */
    @JvmStatic
    fun colours(activity: Activity, dark: Boolean): IntArray? {
        if (Build.VERSION.SDK_INT < 31) return null
        val c = if (dark) dynamicDarkColorScheme(activity) else dynamicLightColorScheme(activity)
        return intArrayOf(
            c.surface.toArgb(), c.onSurface.toArgb(), c.onSurfaceVariant.toArgb(),
            c.outline.toArgb(), c.primary.toArgb(),
        )
    }

    /** Back for a panel that has the keyboard, as the activity has it. */
    @RequiresApi(33)
    internal fun takeBack(view: View) {
        val inside = back?.inside ?: return
        view.findOnBackInvokedDispatcher()
            ?.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, inside)
    }

    /** Draws the Library's search bar as `json` says. Called from the native side's own thread. */
    @JvmStatic
    fun search(activity: Activity, json: String) = Search.show(activity, json)

    /** Draws a part of Downloads as `json` says. Called from the native side's own thread. */
    @JvmStatic
    fun downloads(activity: Activity, json: String) = Downloads.show(activity, json)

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
        val inside = if (Build.VERSION.SDK_INT >= 34) following() else
            OnBackInvokedCallback { backEnded(true) }
        private val leaving = if (Build.VERSION.SDK_INT >= 36)
            SystemOnBackInvokedCallbacks.moveTaskToBackCallback(activity) else null
        private var current: OnBackInvokedCallback? = null

        @RequiresApi(34)
        private fun following() = object : OnBackAnimationCallback {
            override fun onBackProgressed(event: BackEvent) {
                way = event.progress
                backMoved(event.progress)
            }

            override fun onBackCancelled() = end(false)
            override fun onBackInvoked() = end(true)

            private fun end(went: Boolean) {
                way = 0f
                backEnded(went)
            }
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
                panel = Panel(activity, "Anibeam navigation") {
                    Themed(scaled = false) { nav?.let { Navigation(it) } }
                    Themed {
                        menu?.let { key(it) { if (it.ask) Question(it) else Choices(it) } }
                    }
                }
                back = if (Build.VERSION.SDK_INT >= 33) Back(activity) else null
            }
            if (Build.VERSION.SDK_INT >= 33) back?.take(next.back)
            panel?.place(next.x, next.y, next.width, next.height, next.shown)
        }
    }

    /** Compose in the app's colours; nothing until the navigation has said them. */
    @Composable
    internal fun Themed(scaled: Boolean = true, content: @Composable () -> Unit) {
        val n = nav ?: return
        val scale = if (scaled) n.scale else 1f
        MaterialExpressiveTheme(
            colorScheme = scheme(n),
            typography = remember(scale) { letters(scale) },
            content = content,
        )
    }

    /** Anibeam's faces in Material's roles (`theme.slint` has them), as large as Appearance says. */
    @OptIn(ExperimentalMaterial3ExpressiveApi::class)
    private fun letters(scale: Float) = Typography().run {
        fun TextStyle.of(face: FontFamily, size: Float = fontSize.value) = copy(
            fontFamily = face,
            fontWeight = FontWeight.Normal,
            fontSize = (size * scale).sp,
            lineHeight = lineHeight * (size / fontSize.value * scale),
            letterSpacing = 0.sp,
        )
        copy(
            displaySmall = displaySmall.of(display, 46f),
            headlineMedium = headlineMedium.of(display, 46f),
            headlineSmall = headlineSmall.of(display, 31f),
            titleLarge = titleLarge.of(display, 31f),
            titleMedium = titleMedium.of(strong),
            titleSmall = titleSmall.of(strong),
            bodyLarge = bodyLarge.of(ui),
            bodyMedium = bodyMedium.of(ui),
            bodySmall = bodySmall.of(ui),
            labelLarge = labelLarge.of(strong),
            labelMedium = labelMedium.of(strong),
            labelSmall = labelSmall.of(strong),
            displaySmallEmphasized = displaySmallEmphasized.of(display, 46f),
            headlineMediumEmphasized = headlineMediumEmphasized.of(display, 46f),
            headlineSmallEmphasized = headlineSmallEmphasized.of(display, 31f),
            titleLargeEmphasized = titleLargeEmphasized.of(display, 31f),
            titleMediumEmphasized = titleMediumEmphasized.of(title),
            labelLargeEmphasized = labelLargeEmphasized.of(strong),
        )
    }

    private val display = FontFamily(Font(R.font.archivo_display))
    private val title = FontFamily(Font(R.font.archivo_title))
    private val ui = FontFamily(Font(R.font.archivo_ui))
    private val strong = FontFamily(Font(R.font.archivo_strong))
    internal val figure = FontFamily(Font(R.font.b612))

    /** Material's colours out of the theme's few, or the phone's own when that is the theme. */
    @Composable
    private fun scheme(n: Nav): ColorScheme {
        val context = LocalContext.current
        fun toned(to: Color, by: Float) = lerp(n.ground, to, if (n.dark) by else by * 0.6f)
        val base = when {
            n.system && Build.VERSION.SDK_INT >= 31 ->
                if (n.dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            else -> (if (n.dark) darkColorScheme() else lightColorScheme()).copy(
                primary = n.accent,
                onPrimary = n.onAccent,
                primaryContainer = toned(n.accent, 0.3f),
                onPrimaryContainer = n.text,
                secondary = n.accent,
                onSecondary = n.onAccent,
                secondaryContainer = toned(n.accent, 0.24f),
                onSecondaryContainer = n.text,
                tertiary = n.accent,
                onTertiary = n.onAccent,
                tertiaryContainer = toned(n.accent, 0.3f),
                onTertiaryContainer = n.text,
                surfaceVariant = toned(n.text, 0.12f),
                surfaceTint = n.accent,
                outline = toned(n.text, 0.45f),
                outlineVariant = toned(n.text, 0.2f),
                surfaceBright = toned(n.text, 0.14f),
                surfaceDim = n.ground,
                surfaceContainerLowest = n.ground,
                surfaceContainerLow = toned(n.text, 0.04f),
                surfaceContainerHigh = toned(n.text, 0.08f),
                surfaceContainerHighest = toned(n.text, 0.12f),
            )
        }
        return base.copy(
            background = n.ground,
            onBackground = n.text,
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
