package com.marcusrosado.anibeam.player

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.AndroidExternalSurface
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconButton
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Button
import androidx.compose.material3.TextButton
import androidx.compose.material3.Snackbar
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.marcusrosado.anibeam.R
import com.marcusrosado.anibeam.core.LocalCore
import com.marcusrosado.anibeam.core.tr
import com.marcusrosado.anibeam.show.ScoreSheet
import com.marcusrosado.anibeam.ui.parts.MainButton
import com.marcusrosado.anibeam.ui.parts.QuietButton
import com.marcusrosado.anibeam.ui.shell.LocalNav
import com.marcusrosado.anibeam.ui.shell.LocalPageInsets
import com.marcusrosado.anibeam.ui.shell.LocalPosture
import com.marcusrosado.anibeam.ui.shell.Seam
import com.marcusrosado.anibeam.ui.theme.AnibeamDark
import com.marcusrosado.anibeam.ui.theme.AnibeamTheme
import com.marcusrosado.anibeam.ui.theme.LocalPalette
import java.util.Locale

/** What draws the picture in place of mpv's Surface: a screenshot test's still. */
internal val LocalPicture = staticCompositionLocalOf<(@Composable (Modifier) -> Unit)?> { null }

/** The house's glide: a quick take-off and a long settle. */
private val glide = CubicBezierEasing(0.2f, 0f, 0f, 1f)

/** The player islands' glass, as the desktop's: near black at 0.55, a faint edge. */
private val Glass = Color.Black.copy(alpha = 0.55f)
private val GlassEdge = Color.White.copy(alpha = 0.08f)

internal fun Modifier.glass(shape: Shape = RoundedCornerShape(16.dp)) =
    clip(shape).background(Glass).border(1.dp, GlassEdge, shape)

/** The player, over everything: it opens [file] with the page and closes it when the page goes. */
@Composable
fun PlayerPage(file: Long) {
    val core = LocalCore.current
    val context = LocalContext.current
    val playback = LocalPlayback.current ?: remember(core) { NativePlayback.of(core, context) }
    val model = viewModel { PlayerModel(playback, file) }
    val shown by model.shown.collectAsStateWithLifecycle()
    val at = model.at.collectAsStateWithLifecycle()
    val nav = LocalNav.current
    val still = LocalPicture.current
    val palette = LocalPalette.current
    // A dark room either way, as on the desktop
    AnibeamTheme(if (palette.dark) palette else AnibeamDark) {
        PlayerScreen(
            shown = shown,
            at = at,
            chrome = model.chrome,
            ask = model::ask,
            tap = model::tap,
            back = nav::back,
            picture = still ?: { m -> VideoSurface(playback, m) },
        )
    }
}

/** mpv's picture: a SurfaceView it draws into itself, never a texture. */
@Composable
private fun VideoSurface(playback: Playback, modifier: Modifier) {
    AndroidExternalSurface(modifier) {
        onSurface { surface, width, height ->
            playback.attach(surface, width, height)
            surface.onChanged { w, h -> playback.resize(w, h) }
            // Synchronous: mpv lets go before Android takes the Surface away
            surface.onDestroyed { playback.detach() }
        }
    }
}

/** Where the picture goes and where the controls go, in the page's own dp. */
private data class Region(val x: Dp, val y: Dp, val w: Dp, val h: Dp)

/**
 * Flat, the picture fills the screen and the controls float over it. Bent, the picture takes
 * the upper half (or the left, held like a book) and the controls the other, and nothing
 * crosses the seam.
 */
private fun regions(w: Dp, h: Dp, seam: Seam?): Pair<Region, Region> = when {
    seam == null -> Region(0.dp, 0.dp, w, h) to Region(0.dp, 0.dp, w, h)
    seam.upright -> Region(0.dp, 0.dp, seam.from, h) to Region(seam.to, 0.dp, w - seam.to, h)
    else -> Region(0.dp, 0.dp, w, seam.from) to Region(0.dp, seam.to, w, h - seam.to)
}

@Composable
private fun animate(r: Region): Region {
    val spec = tween<Dp>(520, easing = glide)
    val x by animateDpAsState(r.x, spec, label = "x") // i18n: none
    val y by animateDpAsState(r.y, spec, label = "y") // i18n: none
    val w by animateDpAsState(r.w, spec, label = "w") // i18n: none
    val h by animateDpAsState(r.h, spec, label = "h") // i18n: none
    return Region(x, y, w, h)
}

@Composable
fun PlayerScreen(
    shown: Shown,
    at: State<At>,
    chrome: Boolean,
    ask: (Do) -> Unit,
    tap: () -> Unit,
    back: () -> Unit,
    picture: @Composable (Modifier) -> Unit,
) {
    val posture = LocalPosture.current
    val insets = LocalPageInsets.current
    var scrub by remember { mutableStateOf<Double?>(null) }
    var picker by remember { mutableStateOf<Picker?>(null) }
    var locked by remember { mutableStateOf(false) }
    // The show the score sheet rates, kept from the prompt that opened it
    var rating by remember { mutableStateOf<Long?>(null) }
    val swipe = remember { Swipe() }
    val levels = rememberLevels()
    val split = posture.seam != null
    val held = shown.paused || shown.waiting || shown.error != null || shown.replay || scrub != null || picker != null
    val shows = !locked && (split || chrome || held)
    Immersive(awake = !shown.paused && !shown.waiting && shown.error == null && !shown.replay)
    Landscape()
    BoxWithConstraints(Modifier.fillMaxSize().background(Color.Black)) {
        val (pictureAt, controlsAt) = regions(maxWidth, maxHeight, posture.seam)
        val pic = animate(pictureAt)
        val ctl = animate(controlsAt)
        val there = Modifier.offset(pic.x, pic.y).size(pic.w, pic.h)
        picture(there)
        // A tap shows or hides the controls; a double tap on a side jumps ten seconds; a finger
        // held down plays at twice the speed until it lifts
        Box(
            there.swipeLevels(levels, swipe).pointerInput(Unit) {
                var holding = false
                detectTapGestures(
                    onPress = {
                        // A gesture cancelled mid-hold lets go of 2x too
                        try {
                            tryAwaitRelease()
                        } finally {
                            if (holding) {
                                holding = false
                                ask(Hold(false))
                            }
                        }
                    },
                    onLongPress = {
                        holding = true
                        ask(Hold(true))
                    },
                    onTap = { tap() },
                    onDoubleTap = { o -> ask(Do.Jump(if (o.x < size.width / 2) -10.0 else 10.0)) },
                )
            },
        )
        Box(there, Alignment.Center) { Middle(shown, ask, back) }
        Box(there.padding(horizontal = 32.dp), if (swipe.level == Level.Brightness) Alignment.CenterStart else Alignment.CenterEnd) {
            LevelBar(swipe)
        }
        Box(Modifier.offset(ctl.x, ctl.y).size(ctl.w, ctl.h).padding(insets).padding(12.dp)) {
            AnimatedVisibility(shows, Modifier.align(Alignment.TopStart).fillMaxWidth(), enter = fadeIn(), exit = fadeOut()) {
                // The tools go under the title where both do not fit on one line
                FlowRow(horizontalArrangement = Arrangement.SpaceBetween, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Header(shown, back, Modifier.padding(end = 8.dp))
                    Tools(shown, open = { picker = it }, ask = ask, lock = { locked = true })
                }
            }
            if (shown.holding) HoldPill(Modifier.align(Alignment.TopCenter))
            Column(
                Modifier.align(Alignment.BottomCenter).widthIn(max = 720.dp).fillMaxWidth(),
                Arrangement.spacedBy(8.dp),
                Alignment.End,
            ) {
                if (!locked) {
                    Pills(shown, ask) { series ->
                        rating = series
                        ask(Do.Rating(true))
                    }
                }
                AnimatedVisibility(
                    // While it waits there is nothing yet to move through
                    shows && shown.error == null && !shown.waiting,
                    enter = fadeIn() + expandVertically(expandFrom = Alignment.Top),
                    exit = fadeOut() + shrinkVertically(shrinkTowards = Alignment.Top),
                ) {
                    Island(shown, at, scrub, onScrub = { scrub = it }, ask = ask)
                }
            }
        }
        if (locked) LockCover(unlock = { locked = false })
    }
    picker?.let { PickerSheet(it, shown, position = { at.value.position }, ask = ask, open = { picker = it }, close = { picker = null }) }
    rating?.let { series ->
        ScoreSheet(null, "", { rating = null; ask(Do.Rating(false)) }) { score -> ask(Do.Rate(series, score)) }
    }
}

/** The system bars go while the player shows, and the screen stays on while it plays. */
@Composable
private fun Immersive(awake: Boolean) {
    val view = LocalView.current
    DisposableEffect(view) {
        val window = view.context.activity()?.window
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { bars?.show(WindowInsetsCompat.Type.systemBars()) }
    }
    DisposableEffect(view, awake) {
        view.keepScreenOn = awake
        onDispose { view.keepScreenOn = false }
    }
}

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/** What sits on the middle of the picture: the wait, the way back from a refusal, Replay. */
@Composable
private fun Middle(shown: Shown, ask: (Do) -> Unit, back: () -> Unit) {
    val c = MaterialTheme.colorScheme
    when {
        shown.error != null -> Column(
            Modifier.widthIn(max = 420.dp).padding(12.dp * 2).glass().padding(20.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterHorizontally,
        ) {
            Text(shown.error, style = MaterialTheme.typography.bodyMedium, color = c.onSurface, textAlign = TextAlign.Center)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                QuietButton(tr("common-back"), back)
                MainButton(tr("common-retry"), { ask(Do.Open(shown.file)) })
            }
        }
        shown.replay && shown.nextUp?.counting != true -> ChromeButton(
            R.drawable.ic_rotate_ccw, tr("player-replay"), onTap = { ask(Do.Replay) },
            modifier = Modifier.glass(CircleShape), size = 72.dp, glyph = 32.dp,
        )
        shown.waiting || shown.buffering -> LoadingIndicator(Modifier.size(64.dp))
    }
}

/** Back, the series and the episode, in a tile as small as its words. */
@Composable
private fun Header(shown: Shown, back: () -> Unit, modifier: Modifier = Modifier) {
    val c = MaterialTheme.colorScheme
    Row(
        modifier.widthIn(max = 520.dp).glass().padding(end = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ChromeButton(R.drawable.ic_arrow_left, tr("player-chrome-back"), onTap = back)
        Column(Modifier.padding(vertical = 8.dp)) {
            if (shown.title.isNotEmpty()) {
                Text(shown.title, style = MaterialTheme.typography.titleMedium, color = c.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (shown.episode.isNotEmpty()) {
                Text(shown.episode, style = MaterialTheme.typography.bodySmall, color = c.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** What floats above the controls: the two questions about the show, a notice, the Skip chip, the next episode. */
@Composable
private fun ColumnScope.Pills(shown: Shown, ask: (Do) -> Unit, rate: (Long) -> Unit) {
    val c = MaterialTheme.colorScheme
    shown.rate?.let { r -> RatePrompt(r.title, { rate(r.series) }, later = { ask(Do.NotNow) }, Modifier.align(Alignment.Start).glass()) }
    shown.rewatch?.let { started -> RewatchButton(started, { ask(Do.Rewatch) }) }
    shown.notice?.let { n ->
        Snackbar(
            Modifier.align(Alignment.Start).widthIn(max = 480.dp),
            action = n.undo?.let { u -> { TextButton({ ask(Do.Undo) }) { Text(u) } } },
        ) { Text(n.line, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }
    shown.skip?.let { words -> QuietButton(words, { ask(Do.Skip) }, icon = R.drawable.ic_skip_forward) }
    shown.nextUp?.let { up -> NextPill(up, ask) }
}

/** The next episode at the credits, filling up while it counts down. */
@Composable
private fun NextPill(up: NextUp, ask: (Do) -> Unit) {
    val c = MaterialTheme.colorScheme
    val filled = remember { Animatable(0f) }
    LaunchedEffect(up.counting) {
        if (up.counting) filled.animateTo(1f, tween(COUNT_MS, easing = LinearEasing)) else filled.snapTo(0f)
    }
    val fill = c.onPrimary.copy(alpha = 0.22f)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        QuietButton(tr("player-next-stay"), { ask(Do.Stay) })
        Button(
            { ask(Do.Next) },
            Modifier.heightIn(min = 48.dp).clip(CircleShape),
            contentPadding = PaddingValues(0.dp),
        ) {
            Row(
                Modifier.drawBehind { drawRect(fill, size = size.copy(width = size.width * filled.value)) }.heightIn(min = 48.dp).padding(horizontal = 20.dp),
                Arrangement.spacedBy(8.dp),
                Alignment.CenterVertically,
            ) {
                Icon(painterResource(R.drawable.ic_skip_forward), null, Modifier.size(18.dp))
                Text(up.label)
            }
        }
    }
}

/** The countdown the Rust player waits before the next episode (`player::COUNT`). */
private const val COUNT_MS = 5_000

/** The seek bar and the buttons, one island at the foot. */
@Composable
private fun Island(shown: Shown, at: State<At>, scrub: Double?, onScrub: (Double?) -> Unit, ask: (Do) -> Unit) {
    val c = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().glass().padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Elapsed(at, scrub)
            SeekBar(
                at, shown.duration, shown.bands, shown.chapters,
                onScrub = onScrub,
                onSeek = { ask(Do.Seek(it)) },
                modifier = Modifier.weight(1f).padding(horizontal = 12.dp),
            )
            Text(clock(shown.duration), style = MaterialTheme.typography.labelMedium, color = c.onSurfaceVariant)
        }
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly, Alignment.CenterVertically) {
            ChromeButton(R.drawable.ic_skip_back, tr("player-chrome-previous"), enabled = shown.prev, onTap = { ask(Do.Prev) })
            ChromeButton(R.drawable.ic_rotate_ccw, tr("player-jump-back"), onTap = { ask(Do.Jump(-10.0)) })
            FilledIconButton({ ask(Do.Toggle) }, IconButtonDefaults.shapes(), Modifier.size(84.dp, 56.dp)) {
                Icon(
                    painterResource(if (shown.paused) R.drawable.ic_play else R.drawable.ic_pause),
                    tr(if (shown.paused) "player-chrome-play" else "player-chrome-pause"), Modifier.size(28.dp),
                )
            }
            ChromeButton(R.drawable.ic_rotate_cw, tr("player-jump-forward"), onTap = { ask(Do.Jump(10.0)) })
            ChromeButton(R.drawable.ic_skip_forward, tr("player-chrome-next"), enabled = shown.next, onTap = { ask(Do.Next) })
        }
    }
}

/** The time played, or the time a drag holds. The only thing that recomposes as it plays. */
@Composable
private fun Elapsed(at: State<At>, scrub: Double?) {
    val shown = scrub ?: at.value.position
    Text(clock(shown), style = MaterialTheme.typography.labelMedium, color = if (scrub != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
}

@Composable
internal fun ChromeButton(
    @DrawableRes icon: Int,
    name: String,
    onTap: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    size: Dp = 48.dp,
    glyph: Dp = 24.dp,
    faint: Boolean = false,
) {
    val ink = MaterialTheme.colorScheme.onSurface
    IconButton(
        onTap, IconButtonDefaults.shapes(), modifier.size(size), enabled,
        colors = IconButtonDefaults.iconButtonColors(
            contentColor = if (faint) ink.copy(alpha = 0.6f) else ink, disabledContentColor = ink.copy(alpha = 0.32f),
        ),
    ) { Icon(painterResource(icon), name, Modifier.size(glyph)) }
}

/** `1:02:03`, `4:05`, as `player::clock` writes it. */
fun clock(secs: Double): String {
    val s = secs.coerceAtLeast(0.0).toLong()
    val (h, m, r) = Triple(s / 3600, s / 60 % 60, s % 60)
    return if (h > 0) String.format(Locale.ROOT, "%d:%02d:%02d", h, m, r) else String.format(Locale.ROOT, "%d:%02d", m, r)
}
