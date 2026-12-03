package dev.cloister.app.ui

import android.content.Context
import android.graphics.BitmapFactory
import android.os.SystemClock
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.time.Duration
import java.time.Instant
import kotlin.math.roundToInt

/**
 * The sausage progress bar (doc 58): a running Deep Session drawn as the dachshund, its head
 * fixed at the start, its rear at the moving edge, and its body growing between them,
 * slithering like a snake under a cape streaming in the wind. The frames are rendered in
 * Blender by `scripts/render-sausage.py`, the same ones the desktop app draws (ADR 0010).
 */
@Composable
fun Sausage(startsAt: Instant, endsAt: Instant, now: Instant, description: String) {
    val context = LocalContext.current
    val still = rememberReduceMotion()
    val frames = remember { SausageFrames(context) }
    // Bumped when frames finish decoding in the background, to redraw with them.
    var decoded by remember { mutableIntStateOf(0) }
    // The loops' clock, ticking 12 times a second (not at all under reduce-motion).
    var clockMs by remember { mutableLongStateOf(SystemClock.uptimeMillis()) }
    if (!still) {
        LaunchedEffect(Unit) {
            while (true) {
                clockMs = SystemClock.uptimeMillis()
                delay((1000 / SausageLayout.FPS).toLong())
            }
        }
    }
    val height = (SausageLayout.HEIGHT / SausageLayout.SCALE).dp
    BoxWithConstraints(Modifier.fillMaxWidth().height(height).semantics { contentDescription = description }) {
        val track = maxWidth.value
        // Between the once-a-second `now` ticks, move on with the loop's clock (for the settle).
        val tickedAt = remember(now) { SystemClock.uptimeMillis() }
        val sinceTick = if (still) 0L else (clockMs - tickedAt).coerceIn(0L, 1000L)
        val at = now.plusMillis(sinceTick)
        val total = Duration.between(startsAt, endsAt).toMillis().coerceAtLeast(1L).toFloat()
        val remaining = Duration.between(at, endsAt).toMillis() / 1000f
        val progress = 1f - remaining * 1000f / total
        val p = placeSausage(track, progress, clockMs / 1000f, remaining, still)
        val body = p.settle?.let { "finish/from-%02d/settle-%02d.png".format(it.from + 1, it.frame + 1) }
            ?: "body/step-%02d/sway-%02d.png".format(p.step, p.sway + 1)
        // Decode the frames this step (and the settle) will need, off the main thread.
        LaunchedEffect(p.step, p.settle?.from) {
            val wanted = buildList {
                add("head.png")
                for (f in 1..SausageLayout.WAG_FRAMES) add("tail/wag-%02d.png".format(f))
                for (f in 1..SausageLayout.SWAY_FRAMES) add("body/step-%02d/sway-%02d.png".format(p.step, f))
                p.settle?.let { s ->
                    for (f in 1..SausageLayout.SETTLE_FRAMES) add("finish/from-%02d/settle-%02d.png".format(s.from + 1, f))
                }
            }
            withContext(Dispatchers.IO) { wanted.forEach(frames::load) }
            decoded++
        }
        Canvas(Modifier.fillMaxWidth().height(height)) {
            decoded // Read, so this redraws once frames arrive.
            val h = size.height.roundToInt()
            fun layer(slot: String, path: String, x: Float, w: Float) {
                val image = frames.ready(slot, path) ?: return
                drawImage(
                    image,
                    srcSize = IntSize(image.width, image.height),
                    dstOffset = IntOffset(x.dp.toPx().roundToInt(), 0),
                    dstSize = IntSize(w.dp.toPx().roundToInt(), h),
                )
            }
            layer("body", body, p.bodyX, p.bodyW)
            layer("head", "head.png", p.headX, p.headW)
            layer("rear", "tail/wag-%02d.png".format(p.wag + 1), p.rearX, p.rearW)
        }
    }
}

/** A frame of the body settling still, carrying on from the slither frame it began on. */
data class SausageSettle(val from: Int, val frame: Int)

/** Which frames show and where, in dp. The same rules as the desktop's `sausage::place`. */
data class SausagePlacement(
    val step: Int,
    val sway: Int,
    val wag: Int,
    val settle: SausageSettle?,
    val headX: Float,
    val headW: Float,
    val bodyX: Float,
    val bodyW: Float,
    val rearX: Float,
    val rearW: Float,
)

fun placeSausage(track: Float, progress: Float, clock: Float, remaining: Float, still: Boolean): SausagePlacement {
    val l = SausageLayout
    fun dp(px: Float) = px / l.SCALE
    val p = progress.coerceIn(0f, 1f)
    val min = dp(l.MIN_DOG)
    val dog = min + p * (track - min).coerceAtLeast(0f)
    val rearX = dog - dp(l.REAR_W)
    val bodyX = dp(l.BODY_X)
    val bodyW = rearX + dp(l.REAR_JOIN) - bodyX
    // The rendered step whose body is the length needed, so it's barely stretched: the slither
    // keeps its spacing and the still ends line up under the head and rear on any track.
    val perStep = (l.BODY_W_LAST - l.BODY_W_FIRST) / (l.STEPS - 1)
    val step = ((bodyW * l.SCALE - l.BODY_W_FIRST) / perStep).roundToInt().coerceIn(0, l.STEPS - 1)
    val frame = if (still) 0 else (clock.coerceAtLeast(0f) * l.FPS).toInt()
    val settling = l.SETTLE_FRAMES / l.FPS
    val settle = if (!still && remaining < settling) {
        val began = ((clock - (settling - remaining.coerceAtLeast(0f))).coerceAtLeast(0f) * l.FPS).toInt()
        SausageSettle(from = began % l.SWAY_FRAMES, frame = (frame - began).coerceIn(0, l.SETTLE_FRAMES - 1))
    } else {
        null
    }
    return SausagePlacement(
        step = step,
        sway = frame % l.SWAY_FRAMES,
        wag = frame % l.WAG_FRAMES,
        settle = settle,
        headX = 0f,
        headW = dp(l.HEAD_W),
        bodyX = bodyX,
        bodyW = bodyW,
        rearX = rearX,
        rearW = dp(l.REAR_W),
    )
}

/**
 * The frames drawn lately, decoded from `assets/sausage/` in the background; older ones are let
 * go. Until a frame is decoded, its layer keeps showing the one it showed last.
 */
private class SausageFrames(private val context: Context) {
    // One step's slither, the wag, the head and the settle.
    private val cache = LruCache<String, ImageBitmap>(48)
    private val shown = mutableMapOf<String, ImageBitmap>()

    /** Decodes `path` if it isn't cached. Safe off the main thread. */
    fun load(path: String) {
        if (cache.get(path) != null) return
        runCatching {
            context.assets.open("sausage/$path").use { BitmapFactory.decodeStream(it) }.asImageBitmap()
        }.getOrNull()?.let { cache.put(path, it) }
    }

    /** The frame for `slot` (body, head or rear): `path` if decoded, else what it showed last. */
    fun ready(slot: String, path: String): ImageBitmap? =
        (cache.get(path) ?: shown[slot])?.also { shown[slot] = it }
}
