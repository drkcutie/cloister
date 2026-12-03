package dev.cloister.app.ui

import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.os.Build
import android.widget.ImageView
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import android.graphics.BitmapFactory
import dev.cloister.core.DeepHoursGraph
import kotlin.math.abs

/** The four tabs of the Deep Hours tile (#69), Today first. */
private enum class GraphTab(val label: String) { Today("Today"), Week("Week"), Month("Month"), Year("Year") }

/**
 * The Deep Hours tile: Today against the Daily Target, then the Week, Month and Year in tally
 * marks. The twin of the desktop's Today graph. Today moves once, when the target is met while
 * it is on screen (the bar lights up and the dachshund arrives); otherwise it is still (doc 59).
 */
@Composable
fun DeepHoursTile(tile: DeepHoursGraph.Tile, modifier: Modifier = Modifier) {
    val c = LocalColors.current
    // The tab chosen is kept on this Device, like the desktop's graph setting.
    val prefs = LocalContext.current.getSharedPreferences("deep-hours-tile", android.content.Context.MODE_PRIVATE)
    var tab by remember { mutableStateOf(GraphTab.entries.firstOrNull { it.name == prefs.getString("tab", null) } ?: GraphTab.Today) }
    Column(
        modifier
            .fillMaxWidth()
            .clip(CardShape)
            .background(c.surface)
            .border(1.dp, c.line, CardShape)
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Tabs(tab) {
            tab = it
            prefs.edit().putString("tab", it.name).apply()
        }
        when (tab) {
            GraphTab.Today -> TodayView(tile.today)
            GraphTab.Week -> Tallies(tile.week)
            GraphTab.Month -> Tallies(tile.month)
            GraphTab.Year -> Tallies(tile.year)
        }
    }
}

/** Underlined text tabs over a hairline: no pills (ADR 0009). */
@Composable
private fun Tabs(current: GraphTab, choose: (GraphTab) -> Unit) {
    val c = LocalColors.current
    Box {
        Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(1.dp).background(c.line))
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            for (t in GraphTab.entries) {
                val on = t == current
                Column(
                    Modifier
                        .heightIn(min = 44.dp)
                        .semantics { selected = on }
                        .clickable(role = Role.Tab) { choose(t) },
                    verticalArrangement = Arrangement.Bottom,
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        t.label,
                        style = Type.body.copy(fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal),
                        color = if (on) c.ink else c.ink2,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                    Box(Modifier.width(IntrinsicTabWidth(t.label)).height(2.dp).background(if (on) Depth.d4 else Color.Transparent))
                }
            }
        }
    }
}

/** The underline's width: the label's, roughly (Source Sans at 16sp). */
private fun IntrinsicTabWidth(label: String) = (label.length * 8.6f + 4f).dp

/** How long the light runs along the bar when the target is met. */
private const val IGNITION_MS = 1400

@Composable
private fun TodayView(t: DeepHoursGraph.TodayGraph) {
    val c = LocalColors.current
    val reduce = rememberReduceMotion()
    // Ignite only on the change from not met to met while this is on screen: opening the app on
    // a day already met shows it met and still.
    var wasMet by remember { mutableStateOf(t.met) }
    var playing by remember { mutableStateOf(false) }
    val light = remember { Animatable(1f) }
    LaunchedEffect(t.met) {
        if (t.met && !wasMet && !reduce) {
            playing = true
            light.snapTo(0f)
            light.animateTo(1f, tween(IGNITION_MS, easing = LinearEasing))
        }
        wasMet = t.met
    }

    Column(
        Modifier.clearAndSetSemantics { contentDescription = "${t.hours} hours ${t.minutes} minutes of Deep Hours today. ${t.line}" },
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.SpaceBetween) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text(t.hours, style = Type.timer.copy(fontSize = 52.sp, lineHeight = 56.sp), color = c.ink)
                Text("h", style = Type.figure.copy(fontSize = 20.sp), color = c.ink3, modifier = Modifier.padding(start = 2.dp, end = 8.dp, bottom = 8.dp))
                Text(t.minutes, style = Type.timer.copy(fontSize = 52.sp, lineHeight = 56.sp), color = c.ink)
                Text("m", style = Type.figure.copy(fontSize = 20.sp), color = c.ink3, modifier = Modifier.padding(start = 2.dp, bottom = 8.dp))
            }
            if (t.met) GoalMetDog(play = playing, modifier = Modifier.size(72.dp).alpha(if (playing) (light.value / 0.2f).coerceIn(0f, 1f) else 1f))
        }
        Text(
            t.line,
            style = Type.body.copy(
                fontFamily = Type.title.fontFamily,
                fontSize = 19.sp, lineHeight = 25.sp,
                fontStyle = if (t.met) FontStyle.Italic else FontStyle.Normal,
            ),
            color = if (t.met) c.brass else c.ink2,
        )
        HourBar(t, if (playing) light.value else null)
    }
}

/**
 * One segment per hour, up to the target or past it: worked time fills in Depth, time past the
 * target in brass. While [light] runs (0 to 1) a band of light passes along it once.
 */
@Composable
private fun HourBar(t: DeepHoursGraph.TodayGraph, light: Float?) {
    val c = LocalColors.current
    val n = t.segments.size.coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth().height(14.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            t.segments.forEachIndexed { i, s ->
                val base = when {
                    s.pastTarget -> c.brass
                    s.filled == 60 -> Depth.d4
                    else -> Depth.d3
                }
                // The band is centred on light * (n + 2) - 1, so it enters before the first
                // segment and leaves after the last.
                val glow = light?.let { (1f - abs(it * (n + 2) - 1 - i) / 1.4f).coerceIn(0f, 1f) } ?: 0f
                Box(
                    Modifier
                        .weight(1f)
                        .height(14.dp)
                        .clip(SmallShape)
                        .background(if (s.pastTarget) c.brassTint else c.sunk),
                ) {
                    Box(
                        Modifier
                            .fillMaxWidth(s.filled / 60f)
                            .height(14.dp)
                            .background(lerp(base, c.art.flame, glow * 0.85f)),
                    )
                }
            }
        }
        HourMarks(t.marks, n)
    }
}

/** The hour labels under the bar; the target's long label takes the room of its neighbours. */
@Composable
private fun HourMarks(marks: List<DeepHoursGraph.HourMark>, segments: Int) {
    val c = LocalColors.current
    val target = marks.indexOfFirst { it.target }
    BoxWithConstraints(Modifier.fillMaxWidth().height(18.dp)) {
        val room = 72.dp
        marks.forEachIndexed { i, m ->
            if (i > 0 && target >= 0 && abs(target - i) == 1) return@forEachIndexed
            val at = maxWidth * (m.hour.toFloat() / segments)
            val x = when (i) {
                0 -> 0.dp
                marks.lastIndex -> (at - room).coerceAtLeast(0.dp)
                else -> (at - room / 2).coerceIn(0.dp, maxWidth - room)
            }
            val align = when (i) {
                0 -> TextAlign.Start
                marks.lastIndex -> TextAlign.End
                else -> TextAlign.Center
            }
            Text(
                m.text,
                style = Type.figure.copy(fontSize = 11.sp, lineHeight = 14.sp),
                color = if (m.target) c.brass else c.ink3,
                textAlign = align,
                modifier = Modifier.width(room).offset(x = x),
            )
        }
    }
}

/**
 * The goal-met dachshund (ADR 0011): the animated WebP once when [play], else its still. Android 8
 * (API 26 to 27) has no animated WebP and always shows the still.
 */
@Composable
private fun GoalMetDog(play: Boolean, modifier: Modifier) {
    val context = LocalContext.current
    if (play && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
        AndroidView(
            modifier = modifier,
            factory = { ctx ->
                ImageView(ctx).apply {
                    val drawable = ImageDecoder.decodeDrawable(ImageDecoder.createSource(ctx.assets, "dachshund/goal-met.webp"))
                    setImageDrawable(drawable)
                    (drawable as? AnimatedImageDrawable)?.apply { repeatCount = 0; start() }
                }
            },
        )
    } else {
        val still = remember {
            runCatching { context.assets.open("dachshund/goal-met-still.png").use { BitmapFactory.decodeStream(it) }.asImageBitmap() }.getOrNull()
        }
        if (still != null) Image(still, contentDescription = null, modifier = modifier)
    }
}

/** A period's total, then a row per day, week or month with its hours in tally marks. */
@Composable
private fun Tallies(period: DeepHoursGraph.Period) {
    val c = LocalColors.current
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(10.dp), modifier = Modifier.padding(bottom = 8.dp)) {
            Text(period.figure, style = Type.figure.copy(fontSize = 28.sp, lineHeight = 32.sp), color = c.ink)
            Text(period.label, style = Type.detail, color = c.ink2, modifier = Modifier.padding(bottom = 3.dp))
        }
        for (row in period.rows) TallyRow(row)
    }
}

@Composable
private fun TallyRow(row: DeepHoursGraph.Row) {
    val c = LocalColors.current
    // Future days and Rest Days are dimmer: a Rest Day is not a day that missed the target.
    val ink = if (row.future || row.restDay) c.ink3 else c.ink2
    Row(
        Modifier
            .fillMaxWidth()
            .clip(SmallShape)
            .background(if (row.today) c.brassTint else Color.Transparent)
            .heightIn(min = 32.dp)
            .padding(horizontal = 8.dp)
            .clearAndSetSemantics { contentDescription = row.hover ?: row.label },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(row.label, style = Type.figure.copy(fontSize = 13.sp), color = ink, modifier = Modifier.width(36.dp))
        Box(Modifier.weight(1f)) { if (!row.future) Tally(row.minutes, row.targetMet) }
        if (!row.future) Text(row.figure, style = Type.figure.copy(fontSize = 13.sp), color = ink)
    }
}

/**
 * Hours as tally marks: four strokes and a brass fifth across them, a half stroke for a half
 * hour or more, and a brass dot on a day that met the Daily Target.
 */
@Composable
private fun Tally(minutes: Long, targetMet: Boolean) {
    val c = LocalColors.current
    val hours = (minutes / 60).toInt()
    val half = minutes % 60 >= 30
    val ink = c.ink
    val brass = c.brass
    Canvas(Modifier.fillMaxWidth().height(18.dp)) {
        val stroke = 1.6.dp.toPx()
        val gap = 5.dp.toPx()
        val groupGap = 9.dp.toPx()
        val top = 2.dp.toPx()
        val bottom = size.height - 2.dp.toPx()
        var x = 1.dp.toPx()
        var drawn = 0
        while (drawn < hours && x < size.width - 12.dp.toPx()) {
            val inGroup = drawn % 5
            if (inGroup == 4) {
                val left = x - gap * 4 - 1.dp.toPx()
                drawLine(brass, Offset(left, bottom - 1.dp.toPx()), Offset(x - gap + 2.dp.toPx(), top + 1.dp.toPx()), stroke, StrokeCap.Round)
                x += groupGap - gap
            } else {
                drawLine(ink, Offset(x, top), Offset(x, bottom), stroke, StrokeCap.Round)
                x += gap
            }
            drawn++
        }
        if (half) drawLine(ink, Offset(x, (top + bottom) / 2), Offset(x, bottom), stroke, StrokeCap.Round)
        if (targetMet) drawCircle(brass, 2.6.dp.toPx(), Offset(x + (if (half) gap else 0f) + 4.dp.toPx(), size.height / 2))
    }
}
