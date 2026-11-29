package dev.cloister.app.ui

import android.content.Context
import android.provider.Settings
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import dev.cloister.core.CatArt
import dev.cloister.core.CatView

/**
 * Placeholder art, as on the desktop (`cloister-app/src/cat.rs`, `screens/garth.rs`): flat shapes
 * in the Day and Night palettes in a 96 by 96 box, keyed by [CatArt.key] and piece kind, so the
 * commissioned art (#25) replaces [catParts] and [pieceParts] without touching the screens.
 */

/** Whether the system asks for reduced motion: animations are off (animator duration scale 0). */
fun reduceMotion(context: Context): Boolean =
    runCatching { Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE) == 0f }
        .getOrDefault(false)

@Composable
fun rememberReduceMotion(): Boolean {
    val context = LocalContext.current
    return remember { reduceMotion(context) }
}

/** One shape at (x, y), w by h, in the 96 box. */
private data class Part(val x: Float, val y: Float, val w: Float, val h: Float, val color: Color, val round: Boolean = false, val ring: Color? = null)

private fun DrawScope.draw(parts: List<Part>, lift: Float) {
    val s = size.width / 96f
    for (p in parts) {
        val topLeft = Offset(p.x * s, (p.y - lift) * s)
        val sz = Size(p.w * s, p.h * s)
        val radius = if (p.round) CornerRadius(minOf(sz.width, sz.height) / 2) else CornerRadius.Zero
        drawRoundRect(p.color, topLeft, sz, radius)
        p.ring?.let { drawRoundRect(it, topLeft, sz, radius, style = Stroke(2 * s)) }
    }
}

private fun catParts(art: CatArt, c: CloisterColors): List<Part> {
    val fur = if (c.night) Color(0xFFC7A27A) else Color(0xFFB4824E)
    val dark = if (c.night) Color(0xFF7A5A3C) else Color(0xFF6E4A2A)
    val cushion = if (c.night) Color(0xFF2C3C3A) else c.sunk
    val eye = c.ink
    fun ear(x: Float, y: Float) = Part(x, y, 10f, 10f, fur)
    return when (art) {
        // Low and round, head tucked, eyes shut, tail around.
        CatArt.AsleepInCorner, CatArt.Asleep, CatArt.CurledUp -> listOf(
            Part(10f, 70f, 76f, 14f, cushion, round = true),
            Part(18f, 50f, 60f, 26f, fur, round = true),
            Part(56f, 44f, 26f, 22f, fur, round = true),
            ear(60f, 38f), ear(72f, 38f),
            Part(62f, 54f, 6f, 2f, eye), Part(72f, 54f, 6f, 2f, eye),
            Part(14f, 66f, 48f, 6f, dark, round = true),
        )
        // Up on its feet, coming over, eyes open.
        CatArt.Waking -> listOf(
            Part(20f, 48f, 52f, 24f, fur, round = true),
            Part(24f, 70f, 6f, 14f, fur), Part(62f, 70f, 6f, 14f, fur),
            Part(56f, 26f, 28f, 26f, fur, round = true),
            ear(58f, 20f), ear(74f, 20f),
            Part(63f, 36f, 4f, 4f, eye), Part(74f, 36f, 4f, 4f, eye),
            Part(10f, 40f, 6f, 22f, dark, round = true),
        )
        // Sitting, tail curled at its feet.
        CatArt.Calm, CatArt.Idle -> {
            val eyeH = if (art == CatArt.Calm) 2f else 4f
            listOf(
                Part(30f, 40f, 36f, 44f, fur, round = true),
                Part(32f, 18f, 32f, 28f, fur, round = true),
                ear(34f, 12f), ear(52f, 12f),
                Part(40f, 28f, 4f, eyeH, eye), Part(52f, 28f, 4f, eyeH, eye),
                Part(20f, 78f, 40f, 6f, dark, round = true),
            )
        }
        // Sitting up, ears raised high, eyes wide: a Friend rang the Bell.
        CatArt.Belled -> listOf(
            Part(30f, 40f, 36f, 44f, fur, round = true),
            Part(32f, 18f, 32f, 28f, fur, round = true),
            Part(34f, 4f, 10f, 16f, fur), Part(52f, 4f, 10f, 16f, fur),
            Part(40f, 28f, 5f, 5f, eye), Part(52f, 28f, 5f, 5f, eye),
            Part(20f, 78f, 40f, 6f, dark, round = true),
        )
        // Out of view: only its cushion, and a few paw marks leading off. Never anything worse.
        CatArt.Away -> listOf(
            Part(10f, 70f, 76f, 14f, cushion, round = true),
            Part(70f, 56f, 5f, 5f, cushion, round = true),
            Part(80f, 48f, 5f, 5f, cushion, round = true),
        )
    }
}

/**
 * The Cat at [size], described to TalkBack. Sleeping poses breathe in a slow loop, held still
 * when the system asks for reduced motion.
 */
@Composable
fun CatFigure(cat: CatView, size: Dp = 96.dp, modifier: Modifier = Modifier) {
    val c = LocalColors.current
    val still = rememberReduceMotion() || !cat.art.breathing
    val lift = if (still) 0f else {
        val breath = rememberInfiniteTransition(label = "cat-breath")
        val t by breath.animateFloat(0f, 2f, infiniteRepeatable(tween(2400, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "breath")
        t
    }
    val parts = remember(cat.art, c) { catParts(cat.art, c) }
    Canvas(modifier.size(size).semantics { role = Role.Image; contentDescription = cat.description }) { draw(parts, lift) }
}

private fun pieceParts(kind: String, c: CloisterColors): List<Part> {
    val stone = if (c.night) Color(0xFF5E6B68) else Color(0xFFB9B3A6)
    val wood = if (c.night) Color(0xFF5A4630) else Color(0xFF8A6A44)
    val leaf = if (c.night) Depth.d3 else Depth.d2
    val water = if (c.night) Depth.d4 else Depth.d1
    val flame = if (c.night) c.brass else c.brassTint
    return when (kind) {
        "flagstone" -> listOf(Part(14f, 52f, 32f, 20f, stone), Part(50f, 52f, 32f, 20f, stone), Part(30f, 30f, 36f, 18f, stone))
        "herb_bed" -> listOf(Part(12f, 60f, 72f, 14f, wood), Part(18f, 44f, 12f, 16f, leaf), Part(42f, 40f, 12f, 20f, leaf), Part(66f, 46f, 12f, 14f, leaf))
        "bench" -> listOf(Part(14f, 48f, 68f, 8f, wood), Part(18f, 56f, 6f, 18f, wood), Part(72f, 56f, 6f, 18f, wood))
        "lantern" -> listOf(Part(46f, 30f, 4f, 44f, stone), Part(38f, 18f, 20f, 16f, stone), Part(42f, 22f, 12f, 8f, flame, ring = if (c.night) c.brass else null))
        "climbing_rose" -> listOf(
            Part(44f, 14f, 6f, 62f, wood), Part(34f, 24f, 10f, 10f, leaf), Part(52f, 36f, 10f, 10f, c.brass),
            Part(34f, 50f, 10f, 10f, c.brass), Part(52f, 60f, 10f, 10f, leaf),
        )
        "birdbath" -> listOf(Part(26f, 34f, 44f, 10f, stone), Part(30f, 30f, 36f, 4f, water), Part(44f, 44f, 8f, 26f, stone))
        "lemon_tree" -> listOf(
            Part(44f, 46f, 8f, 30f, wood), Part(26f, 16f, 44f, 34f, leaf, round = true),
            Part(38f, 26f, 8f, 8f, c.brass, round = true), Part(54f, 34f, 8f, 8f, c.brass, round = true),
        )
        "sundial" -> listOf(Part(24f, 30f, 48f, 48f, stone, round = true), Part(46f, 34f, 4f, 22f, c.ink3))
        "archway" -> listOf(Part(20f, 22f, 12f, 54f, stone), Part(64f, 22f, 12f, 54f, stone), Part(20f, 14f, 56f, 12f, stone))
        "well" -> listOf(Part(22f, 34f, 52f, 40f, stone, round = true), Part(32f, 42f, 32f, 24f, water, round = true), Part(20f, 16f, 56f, 6f, wood))
        "olive_tree" -> listOf(Part(44f, 44f, 8f, 32f, wood), Part(20f, 20f, 34f, 28f, leaf, round = true), Part(42f, 12f, 34f, 30f, leaf, round = true))
        "fountain" -> listOf(Part(16f, 54f, 64f, 18f, stone), Part(22f, 50f, 52f, 6f, water), Part(44f, 22f, 8f, 30f, stone), Part(38f, 16f, 20f, 8f, water))
        "milestone" -> listOf(Part(22f, 18f, 52f, 58f, c.brassTint), Part(26f, 22f, 44f, 50f, c.brass), Part(36f, 32f, 24f, 30f, flame))
        // A newer kit than this build knows: a plain stone, so a piece is never missing.
        else -> listOf(Part(26f, 40f, 44f, 30f, stone))
    }
}

/** A Garth piece's placeholder art by its kind. Decorative: its label says what it is. */
@Composable
fun PieceArt(kind: String, size: Dp = 64.dp, modifier: Modifier = Modifier) {
    val c = LocalColors.current
    val parts = remember(kind, c) { pieceParts(kind, c) }
    Canvas(modifier.size(size)) { draw(parts, 0f) }
}
