package com.marcusrosado.anibeam.ui.shell

import android.app.Activity
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker

/** A bent screen's seam, in dp from the window's left edge ([upright]) or its top. */
@Immutable
data class Seam(val upright: Boolean, val from: Dp, val to: Dp)

/**
 * How the phone is held. Pages read what they need from it and never which device it is:
 * [wide] for two panes, [short] for a phone on its side, [seam] for a crease nothing may cross.
 * [size] is the window's; [page] is how wide the page beside the rail is, and the seam is
 * measured from that page's own left edge. [top] is what a bar over the page takes, and a
 * seam across is measured from under it.
 */
@Immutable
data class Posture(val size: DpSize, val seam: Seam? = null, val page: Dp = size.width, val top: Dp = 0.dp) {
    /** How tall the page is. */
    val tall get() = size.height - top

    /** The room under a bar [bar] tall. */
    fun below(bar: Dp) = copy(top = top + bar, seam = seam?.let { if (it.upright) it else it.copy(from = it.from - bar, to = it.to - bar) })

    /** Room for two panes side by side: an unfolded screen, either way round. */
    val wide get() = minOf(size.width, size.height) >= 600.dp

    /** A phone on its side. */
    val short get() = size.height < 480.dp

    /** The rail down the side instead of the bar along the bottom. */
    val rail get() = wide || size.width > size.height
}

val LocalPosture = staticCompositionLocalOf { Posture(DpSize(400.dp, 860.dp)) }

/** The bend from flat that counts as half folded, and how much nearer to flat ends it again. */
private const val BENT = 170f
private const val FLAT = 175f

/** Under this the phone is as good as shut, and its outer screen has no seam. */
private const val SHUT = 20f

/**
 * The seam while the screen is bent. Where it runs comes from WindowManager. Whether it is
 * bent comes from the hinge's own angle, since Android's half-open can start much deeper;
 * a phone without the sensor goes by Android's word.
 */
@Composable
fun rememberSeam(activity: Activity): Seam? {
    val density = LocalDensity.current
    var fold by remember { mutableStateOf<Pair<Seam, Boolean>?>(null) }
    var bent by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(activity, density) {
        WindowInfoTracker.getOrCreate(activity).windowLayoutInfo(activity).collect { info ->
            fold = info.displayFeatures.filterIsInstance<FoldingFeature>().firstOrNull()?.let { f ->
                val upright = f.orientation == FoldingFeature.Orientation.VERTICAL
                val seam = with(density) {
                    if (upright) Seam(true, f.bounds.left.toDp(), f.bounds.right.toDp())
                    else Seam(false, f.bounds.top.toDp(), f.bounds.bottom.toDp())
                }
                seam to (f.state == FoldingFeature.State.HALF_OPENED)
            }
        }
    }
    // Only while the app shows: a sensor left on wakes the phone at every bend
    LifecycleStartEffect(activity) {
        val sensors = activity.getSystemService(SensorManager::class.java)
        val hinge = sensors?.getDefaultSensor(Sensor.TYPE_HINGE_ANGLE)
        val listener = object : SensorEventListener {
            override fun onSensorChanged(e: SensorEvent) {
                val angle = e.values[0]
                val now = angle > SHUT && angle < if (bent == true) FLAT else BENT
                if (now != bent) bent = now
            }

            override fun onAccuracyChanged(s: Sensor?, accuracy: Int) = Unit
        }
        hinge?.let { sensors.registerListener(listener, it, SensorManager.SENSOR_DELAY_UI) }
        onStopOrDispose { sensors?.unregisterListener(listener) }
    }
    val (seam, halfOpen) = fold ?: return null
    return seam.takeIf { bent ?: halfOpen }
}
