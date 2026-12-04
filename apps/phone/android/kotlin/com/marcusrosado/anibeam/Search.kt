package com.marcusrosado.anibeam

import android.app.Activity
import android.os.Build
import android.view.KeyEvent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import org.json.JSONObject

/** The Library's search bar, over the page Slint draws, which filters as it is typed in. */
internal object Search {
    private class Bar(json: String) {
        private val o = JSONObject(json)
        val shown = o.getBoolean("shown")
        val x = o.getInt("x")
        val y = o.getInt("y")
        val width = o.getInt("width")
        val height = o.getInt("height")
        val query: String = o.getString("query")
        val hint: String = o.getString("hint")
        val ground = Color(o.getLong("ground"))
        val text = Color(o.getLong("text"))
        val dim = Color(o.getLong("dim"))
    }

    private var bar by mutableStateOf<Bar?>(null)
    private var panel: Panel? = null
    private var query by mutableStateOf("")

    /** The window takes the keyboard, and Back, only while something is being searched for. */
    private var typing by mutableStateOf(false)

    fun show(activity: Activity, json: String) {
        val next = Bar(json)
        activity.runOnUiThread {
            bar = next
            if (panel?.activity !== activity) {
                panel?.close()
                typing = false
                panel = Panel(activity, "Anibeam search") {
                    Shell.Themed { bar?.let { Field(it) } }
                }
            }
            if (!next.shown) type(false)
            if (!typing) query = next.query
            panel?.place(next.x, next.y, next.width, next.height, next.shown)
        }
    }

    private fun type(on: Boolean) {
        if (typing == on) return
        typing = on
        panel?.focus(on, away = { type(false) }, back = ::leave)
    }

    private fun find(words: String) {
        query = words
        Shell.act(98, 0f, words)
    }

    private fun leave() {
        find("")
        type(false)
    }

    @OptIn(ExperimentalMaterial3Api::class)
    @Composable
    private fun Field(b: Bar) {
        val focus = remember { FocusRequester() }
        val focused = LocalWindowInfo.current.isWindowFocused
        val keyboard = LocalSoftwareKeyboardController.current
        val fields = LocalFocusManager.current
        LaunchedEffect(typing, focused) {
            if (typing && focused) {
                focus.requestFocus()
                keyboard?.show()
            } else if (!typing) {
                fields.clearFocus()
            }
        }
        Surface(Modifier.fillMaxSize(), CircleShape, b.ground, b.text) {
            Box {
                SearchBarDefaults.InputField(
                    query = query,
                    onQueryChange = ::find,
                    onSearch = { type(false) },
                    expanded = typing,
                    onExpandedChange = {},
                    modifier = Modifier.fillMaxSize().focusRequester(focus).onPreviewKeyEvent {
                        val back = it.nativeKeyEvent.keyCode == KeyEvent.KEYCODE_BACK
                        // From Android 13 Back comes to the window instead.
                        if (back && Build.VERSION.SDK_INT < 33 && it.nativeKeyEvent.action == KeyEvent.ACTION_UP) leave()
                        back && Build.VERSION.SDK_INT < 33
                    },
                    placeholder = { Text(b.hint, color = b.dim, maxLines = 1) },
                    leadingIcon = { Icon(painterResource(R.drawable.set_search), null, tint = b.dim) },
                    trailingIcon = if (query.isEmpty()) null else {
                        {
                            IconButton(onClick = { find("") }) {
                                Icon(painterResource(R.drawable.menu_close), null, tint = b.dim)
                            }
                        }
                    },
                )
                // The field can have no keyboard until its window has the focus.
                if (!typing) Box(
                    Modifier.fillMaxSize().padding(end = if (query.isEmpty()) 0.dp else 56.dp)
                        .clickable(remember { MutableInteractionSource() }, null) { type(true) },
                )
            }
        }
    }
}
