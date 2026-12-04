package com.marcusrosado.anibeam

import android.app.Activity
import android.app.Application
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.FrameLayout
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner

/**
 * A window of its own above the one Slint draws in, which has no room for a view (#1698). It
 * is also the lifecycle Compose wants, which follows the activity's.
 */
internal class Panel(val activity: Activity, title: String, content: @Composable () -> Unit) :
    SavedStateRegistryOwner, Application.ActivityLifecycleCallbacks {
    private val registry = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry get() = saved.savedStateRegistry

    private val view = object : FrameLayout(activity) {
        // Before Android 13, Back is a key for the window in focus.
        override fun dispatchKeyEvent(event: KeyEvent): Boolean {
            if (super.dispatchKeyEvent(event)) return true
            if (event.keyCode != KeyEvent.KEYCODE_BACK) return false
            if (event.action == KeyEvent.ACTION_UP && !event.isCanceled) Shell.backEnded(true)
            return true
        }
    }
    private val params = WindowManager.LayoutParams(
        WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
        WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
            WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
            WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
        PixelFormat.TRANSLUCENT,
    )
    private var added = false
    private var closed = false

    init {
        saved.performRestore(null)
        registry.currentState = Lifecycle.State.RESUMED
        view.setViewTreeLifecycleOwner(this)
        view.setViewTreeSavedStateRegistryOwner(this)
        view.addView(ComposeView(activity).apply { setContent(content) })
        view.visibility = View.GONE
        params.gravity = Gravity.TOP or Gravity.LEFT
        params.title = title
        @Suppress("DEPRECATION") // It keeps Android from panning; the page makes the room itself.
        params.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE
        if (Build.VERSION.SDK_INT >= 30) {
            params.fitInsetsTypes = 0
            params.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        }
        activity.application.registerActivityLifecycleCallbacks(this)
    }

    /** With something to type in, it takes the keyboard and Back. */
    fun place(x: Int, y: Int, width: Int, height: Int, shown: Boolean, typing: Boolean = false) {
        params.flags = if (typing || held) params.flags and unfocusable.inv() else params.flags or unfocusable
        params.x = x
        params.y = y
        params.width = width
        params.height = height
        view.visibility = if (shown) View.VISIBLE else View.GONE
        if (added) activity.windowManager.updateViewLayout(view, params) else add()
    }

    private var held = false
    private var leaving: OnBackInvokedCallback? = null

    /**
     * Takes the keyboard and Back, or gives them up. A touch outside it goes where it was
     * aimed, after [away].
     */
    fun focus(on: Boolean, away: () -> Unit, back: () -> Unit) {
        held = on
        params.flags = if (on) {
            params.flags and unfocusable.inv() or WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH
        } else {
            params.flags or unfocusable and WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH.inv()
        }
        params.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING
        view.setOnTouchListener { _, e ->
            if (on && e.actionMasked == MotionEvent.ACTION_OUTSIDE) away()
            false
        }
        if (added) activity.windowManager.updateViewLayout(view, params)
        if (Build.VERSION.SDK_INT < 33) return
        val to = view.findOnBackInvokedDispatcher() ?: return
        leaving?.let(to::unregisterOnBackInvokedCallback)
        leaving = if (on) OnBackInvokedCallback(back) else null
        leaving?.let { to.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, it) }
    }

    /** Takes the keyboard while a field in it is typed in. It is under it the rest of the time. */
    fun type(on: Boolean) {
        held = on
        params.flags = if (on) params.flags and unfocusable.inv() else params.flags or unfocusable
        if (added) activity.windowManager.updateViewLayout(view, params)
    }

    private fun add() {
        if (added || closed) return
        // It hangs off the activity's window, which has no token until it is attached.
        val decor = activity.window.decorView
        if (decor.windowToken == null) {
            decor.post(::add)
            return
        }
        activity.windowManager.addView(view, params)
        added = true
        if (Build.VERSION.SDK_INT >= 33) Shell.takeBack(view)
    }

    fun close() {
        if (closed) return
        closed = true
        activity.application.unregisterActivityLifecycleCallbacks(this)
        registry.currentState = Lifecycle.State.DESTROYED
        if (added) activity.windowManager.removeViewImmediate(view)
    }

    override fun onActivityStarted(a: Activity) {
        if (a === activity) registry.currentState = Lifecycle.State.RESUMED
    }

    override fun onActivityStopped(a: Activity) {
        if (a === activity) registry.currentState = Lifecycle.State.CREATED
    }

    override fun onActivityDestroyed(a: Activity) {
        if (a === activity) close()
    }

    private companion object {
        const val unfocusable = WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
            // With the flag above, this keeps it under the keyboard.
            WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM
    }

    override fun onActivityCreated(a: Activity, state: Bundle?) {}
    override fun onActivityResumed(a: Activity) {}
    override fun onActivityPaused(a: Activity) {}
    override fun onActivitySaveInstanceState(a: Activity, state: Bundle) {}
}
