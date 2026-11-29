package dev.cloister.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.cloister.core.Celebration
import dev.cloister.core.CelebrationKind
import dev.cloister.core.CatView
import dev.cloister.core.Motion

/**
 * A celebration over the screen (ADR 0006): the new pieces settle into place, the Cat, warm
 * words. One tap or Back dismisses it. Under reduce-motion it is a simple fade. TalkBack hears
 * [Celebration.announcement] as it starts.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CelebrationLayer(celebration: Celebration, cat: CatView, onDismiss: () -> Unit) {
    val c = LocalColors.current
    val shown = remember(celebration) { Animatable(0f) }
    val settle = remember(celebration) { Animatable(0f) }
    val full = celebration.motion == Motion.Full
    LaunchedEffect(celebration) {
        shown.animateTo(1f, tween(if (full) 320 else 200))
        if (full) settle.animateTo(1f, tween(if (celebration.kind == CelebrationKind.MilestoneReached) 1400 else 900, easing = FastOutSlowInEasing))
        else settle.snapTo(1f)
    }
    BackHandler(onBack = onDismiss)
    Box(
        Modifier.fillMaxSize()
            .graphicsLayer { alpha = shown.value }
            .background(c.ground.copy(alpha = 0.97f))
            .clickable(onClickLabel = "Continue", onClick = onDismiss)
            .semantics { liveRegion = LiveRegionMode.Polite; contentDescription = celebration.announcement },
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(horizontal = 28.dp, vertical = 40.dp)
                .clearAndSetSemantics { },
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) {
            if (celebration.pieces.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)) {
                    celebration.pieces.forEachIndexed { i, piece ->
                        // Each piece settles in turn: from a little above, into its place.
                        val t = ((settle.value * (celebration.pieces.size + 1)) - i).coerceIn(0f, 1f)
                        PieceArt(
                            piece.kind,
                            size = if (celebration.kind == CelebrationKind.MilestoneReached) 112.dp else 72.dp,
                            modifier = Modifier.graphicsLayer {
                                alpha = if (full) t else 1f
                                translationY = if (full) (1f - t) * -24.dp.toPx() else 0f
                            },
                        )
                    }
                }
            } else if (celebration.kind == CelebrationKind.ShutdownComplete) {
                // The lamps in the Garden light, one after another.
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)) {
                    for (i in 0 until 3) {
                        val t = ((settle.value * 4) - i).coerceIn(0f, 1f)
                        PieceArt("lantern", size = 56.dp, modifier = Modifier.graphicsLayer { alpha = 0.3f + 0.7f * t })
                    }
                }
            }
            CatFigure(cat, size = 112.dp)
            Text(celebration.headline, style = Type.title, color = c.ink, textAlign = TextAlign.Center)
            Text(celebration.words, style = Type.body, color = c.ink2, textAlign = TextAlign.Center)
            Text("Tap to continue", style = Type.label, color = c.ink3)
        }
    }
}
