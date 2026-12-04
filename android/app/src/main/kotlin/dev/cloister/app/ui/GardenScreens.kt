package dev.cloister.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.cloister.app.Rewards
import dev.cloister.core.Garden
import dev.cloister.core.GardenPage
import dev.cloister.core.WeekGrowth
import dev.cloister.sync.Device
import dev.cloister.sync.friendGarden
import java.time.ZoneId

/** Your Garden: every piece in the order it was earned, its Milestones, this week's growth and the Cat. */
@Composable
fun GardenScreen(rewards: Rewards, version: Long) {
    val garden by rewards.garden.collectAsState()
    var offline by remember { mutableStateOf(false) }
    LaunchedEffect(version) { offline = rewards.refresh() == null }
    Page {
        Eyebrow("Garden")
        Text("Your Garden", style = Type.title, color = LocalColors.current.ink, modifier = Modifier.semantics { heading() })
        if (offline) Notice("Offline, still enforcing. Your Garden shows what it held when last online.")
        garden?.let { GardenBody(GardenPage.of(it, ZoneId.systemDefault())) }
    }
}

/** A Friend's Garden they share, opened from their name: alone on the screen, only to look at. */
@Composable
fun FriendGardenScreen(device: Device, account: String, name: String, back: () -> Unit) {
    val c = LocalColors.current
    var garden by remember { mutableStateOf<Garden?>(null) }
    var notice by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(account) {
        runCatching { device.friendGarden(account) }.fold(
            { garden = it; notice = if (it == null) "$name's Garden is private." else null },
            { notice = "Offline, still enforcing. A Friend's Garden needs a connection." },
        )
    }
    Page {
        TextAction("Back to Cloister", onClick = back)
        Text(GardenPage.friendTitle(name), style = Type.title, color = c.ink, modifier = Modifier.semantics { heading() })
        Text(GardenPage.friendLine(name), style = Type.detail, color = c.ink2)
        notice?.let { Notice(it, arriving = true) }
        garden?.let { GardenBody(GardenPage.ofFriend(it, name, ZoneId.systemDefault())) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun GardenBody(page: GardenPage) {
    val c = LocalColors.current
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        CatFigure(page.cat, size = 96.dp)
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(page.summary, style = Type.body, color = c.ink)
            Text(page.nextPiece, style = Type.detail, color = c.ink2)
            page.thisWeek?.let { Text(it, style = Type.detail, color = c.ink2) }
        }
    }
    if (page.milestones.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Eyebrow("Milestones", c.ink2)
            for (m in page.milestones) Text(m, style = Type.detail, color = c.ink)
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (piece in page.pieces) {
            Column(
                Modifier.width(96.dp).background(if (piece.milestone) c.brassTint else c.surface).padding(8.dp)
                    .semantics(mergeDescendants = true) {},
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                PieceArt(piece.kind, size = 64.dp)
                Text(piece.label, style = Type.label, color = c.ink, textAlign = TextAlign.Center)
                Text(piece.earned, style = Type.label, color = c.ink2)
                if (piece.newThisWeek) Tag("This week", Depth.d1, Depth.d5)
            }
        }
    }
}

/**
 * What the Garden gained this week (story 23), for the Weekly Review: the backend's `this_week`
 * pieces with their art. Nothing shows until the Garden has been read.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun WeekGrowthSection(garden: Garden?) {
    val c = LocalColors.current
    val growth = remember(garden) { garden?.let(WeekGrowth::of) } ?: return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Eyebrow("Your Garden this week", c.ink2)
        Text(growth.line, style = Type.body, color = c.ink)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (piece in growth.pieces) {
                Column(
                    Modifier.width(80.dp).background(if (piece.milestone) c.brassTint else c.surface).padding(6.dp)
                        .semantics(mergeDescendants = true) {},
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    PieceArt(piece.kind, size = 48.dp)
                    Text(piece.label, style = Type.label, color = c.ink, textAlign = TextAlign.Center)
                }
            }
        }
    }
}
