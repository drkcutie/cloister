package dev.cloister.app.ui

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.cloister.app.cloister.BellState
import dev.cloister.app.cloister.CatRow
import dev.cloister.app.cloister.CloisterFeed
import dev.cloister.app.cloister.CloisterPage
import dev.cloister.app.cloister.CloisterScreen
import dev.cloister.app.cloister.FriendRow
import dev.cloister.app.cloister.InviteHold
import dev.cloister.app.cloister.InviteRow
import dev.cloister.app.cloister.Notice as CloisterNotice
import dev.cloister.app.cloister.ReceiptRow
import dev.cloister.app.cloister.ReceiptVerdict
import dev.cloister.app.cloister.asCloisterAccount
import dev.cloister.sync.Device
import dev.cloister.sync.Pose
import dev.cloister.sync.gardenSharing
import kotlinx.coroutines.launch

/**
 * The cloister: start one or join with an invite (who's in and what Friends see first), each
 * Friend's Cat, Streak and latest Receipt, the week, the Receipts with the Bell, the
 * invite to share, and leaving. Everything shown is the backend's; nothing is worked out here.
 */
@Composable
fun CloisterTabScreen(device: Device, feed: CloisterFeed, hold: InviteHold, openGarden: (FriendRow) -> Unit) {
    val c = LocalColors.current
    Page {
        Masthead("Cloister")
        Text("Your cloister", style = Type.title, color = c.ink, modifier = Modifier.semantics { heading() })
        Text(
            "Up to 8 Friends who see each other's days. Nobody watches without being watched.",
            style = Type.body, color = c.ink2,
        )
        CloisterBody(device, feed, hold, friendsOnly = false, openGarden = openGarden)
    }
}

/**
 * The cloister as the backend has it: starting or joining outside one; inside, its Friends (the
 * Host can remove), the invite and leaving, and unless [friendsOnly] the week and the Receipts with
 * the Bell. Settings' Cloister page shows it with [friendsOnly]. Another Friend who shares their
 * Garden has their name open it through [openGarden] (the model decides: [FriendRow.opensGarden]).
 */
@Composable
fun CloisterBody(
    device: Device,
    feed: CloisterFeed,
    hold: InviteHold,
    friendsOnly: Boolean,
    openGarden: (FriendRow) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val account = remember(device) { device.asCloisterAccount() }
    val model = remember { CloisterScreen() }
    var rev by remember { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    val fed by feed.view.collectAsState()

    /** Run an action against the backend, then share its view with the feed and redraw. */
    fun act(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                block()
                feed.adopt(model.view)
            } finally {
                busy = false
                rev++
            }
        }
    }

    LaunchedEffect(Unit) {
        fed?.let(model::setView)
        rev++
        act {
            model.refresh(account)
            // An invite opened before signing in, waiting until now.
            hold.held()?.let { token ->
                if (model.view.cloister == null) model.lookUp(account, token)
                hold.release()
            }
        }
    }
    // Who shares their Garden with you; offline, no name opens one.
    LaunchedEffect(Unit) {
        runCatching { device.gardenSharing() }.onSuccess {
            model.setSharing(it.friends.toSet())
            rev++
        }
    }
    LaunchedEffect(fed) {
        val v = fed ?: return@LaunchedEffect
        if (!busy && v != model.view) {
            model.setView(v)
            rev++
        }
    }

    val page = remember(rev) { model.page() }
    val notice = remember(rev) { model.notice }
    notice?.let { CloisterNoticeView(it) }
    when (page) {
        is CloisterPage.Outside -> Outside(page, busy, ::act, model, account)
        is CloisterPage.Preview -> Preview(page, busy, ::act, model, account)
        is CloisterPage.Inside -> Inside(page, busy, ::act, model, account, friendsOnly, openGarden)
    }
}

@Composable
private fun CloisterNoticeView(n: CloisterNotice) {
    if (n.text.isNotEmpty()) Notice(n.text, recorded = n.recorded, arriving = true)
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    val c = LocalColors.current
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(title, style = Type.heading, color = c.ink, modifier = Modifier.semantics { heading() })
        content()
    }
}

private typealias Act = (suspend () -> Unit) -> Unit

@Composable
private fun Outside(
    page: CloisterPage.Outside,
    busy: Boolean,
    act: Act,
    model: CloisterScreen,
    account: dev.cloister.app.cloister.CloisterAccount,
) {
    val c = LocalColors.current
    var name by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    page.removed?.let { removed ->
        Notice(removed)
        QuietButton("Dismiss", enabled = !busy) { act { model.dismissRemoval(account) } }
    }
    Section("Start a cloister") {
        Text(
            "You become its Host. Choose the name your Friends will see.",
            style = Type.detail, color = c.ink2,
        )
        LineField(name, { name = it.take(40) }, "Your name in the cloister")
        CommitButton("Start a cloister", enabled = !busy) { act { model.start(account, name) } }
    }
    Section("Join a cloister") {
        Text(
            "Open the invite link a Friend sent you, or paste its code here. You'll see who's in before you accept.",
            style = Type.detail, color = c.ink2,
        )
        LineField(code, { code = it.trim() }, "Invite code or link")
        QuietButton("Look it up", Modifier.fillMaxWidth(), enabled = !busy && code.isNotEmpty()) {
            act { model.lookUp(account, code) }
        }
    }
}

@Composable
private fun Preview(
    page: CloisterPage.Preview,
    busy: Boolean,
    act: Act,
    model: CloisterScreen,
    account: dev.cloister.app.cloister.CloisterAccount,
) {
    val c = LocalColors.current
    var name by rememberSaveable { mutableStateOf("") }
    Section("Join this cloister") {
        Eyebrow("Who's in", c.ink2)
        for (f in page.friends) Text(f, style = Type.body, color = c.ink)
        Text(page.expires, style = Type.label, color = c.ink2)
        Eyebrow("Here's exactly what Friends see about you", c.ink2)
        for (line in page.friendsSee) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.padding(top = 8.dp).size(6.dp).background(c.brass))
                Text(line, style = Type.detail, color = c.ink)
            }
        }
        Text(page.neverShared, style = Type.detail.copy(fontWeight = FontWeight.SemiBold), color = c.ink)
        Text(
            "Choose the name your Friends will see.",
            style = Type.detail, color = c.ink2,
        )
        LineField(name, { name = it.take(40) }, "Your name in the cloister")
        CommitButton("Join", enabled = !busy) { act { model.join(account, name) } }
        TextAction("Not now") { act { model.cancelJoin() } }
    }
}

@Composable
private fun Inside(
    page: CloisterPage.Inside,
    busy: Boolean,
    act: Act,
    model: CloisterScreen,
    account: dev.cloister.app.cloister.CloisterAccount,
    friendsOnly: Boolean,
    openGarden: (FriendRow) -> Unit,
) {
    val c = LocalColors.current
    Section("Friends") {
        Text(page.count, style = Type.label, color = c.ink2)
        Column {
            for (f in page.friends) {
                FriendLine(f, busy, open = { openGarden(f) }) { act { model.remove(account, f.account) } }
                Box(Modifier.fillMaxWidth().height(1.dp).background(c.line))
            }
        }
    }
    if (!friendsOnly) {
        WeekAndReceipts(page, busy, act, model, account)
    }
    Section("Bring a Friend in") {
        InviteSection(page.invite, busy) { act { model.createInvite(account) } }
    }
    Section("Leave") {
        Text(
            if (page.youAreHost) "Leaving takes effect at your next Workday Start. Then the longest-standing Friend becomes Host."
            else "Leaving takes effect at your next Workday Start. Until then you're a full Friend.",
            style = Type.detail, color = c.ink2,
        )
        QuietButton("Leave this cloister", Modifier.fillMaxWidth(), enabled = !busy) { act { model.leave(account) } }
    }
}

@Composable
private fun WeekAndReceipts(
    page: CloisterPage.Inside,
    busy: Boolean,
    act: Act,
    model: CloisterScreen,
    account: dev.cloister.app.cloister.CloisterAccount,
) {
    val c = LocalColors.current
    Section("This week") {
        for (f in page.friends) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp), modifier = Modifier.semantics(mergeDescendants = true) {}) {
                Text(f.name, style = Type.body.copy(fontWeight = FontWeight.SemiBold), color = c.ink)
                f.week?.let { w ->
                    Text(w.lockedIn, style = Type.body, color = c.ink)
                    Text("${w.missedRituals} · ${w.shutdownDelays} · ${w.breaches}", style = Type.label, color = c.ink2)
                }
            }
        }
    }
    Section("Receipts") {
        for (f in page.friends) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Eyebrow(f.name, c.ink2)
                if (f.history.isEmpty()) {
                    Text("No Receipt yet. One posts when a day of theirs closes.", style = Type.label, color = c.ink2)
                }
                for (r in f.history) {
                    ReceiptLine(r, busy) { act { model.ring(account, f.account, r.day) } }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FriendLine(f: FriendRow, busy: Boolean, open: () -> Unit, remove: () -> Unit) {
    val c = LocalColors.current
    Row(
        Modifier.fillMaxWidth().padding(vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.Top,
    ) {
        CatArt(f.cat)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    f.name,
                    style = Type.body.copy(fontWeight = FontWeight.SemiBold),
                    color = c.ink,
                    modifier = if (f.opensGarden) Modifier.clickable(role = Role.Button, onClickLabel = "Open their Garden", onClick = open) else Modifier,
                )
                for (t in f.tags) Tag(t)
            }
            Text(f.streak, style = Type.label, color = c.ink2)
            Text(f.cat.caption, style = Type.label, color = c.ink2)
            f.latest?.let { r ->
                Status("${r.verdict.label} · ${r.date}", on = r.verdict == ReceiptVerdict.LockedIn)
                r.line?.let { Text(it, style = Type.label, color = c.ink2) }
            }
            f.leaving?.let { Text(it, style = Type.label, color = c.ink) }
            if (f.opensGarden) TextAction("Open their Garden", onClick = open)
            if (f.removable) QuietButton("Remove", enabled = !busy, onClick = remove)
        }
    }
}

/**
 * Placeholder art for a Friend's Cat, keyed by pose ([CatRow.art]): a head with two ears, raised
 * when belled, and a mark for the pose. The designed Cat replaces this without other changes.
 */
@Composable
fun CatArt(cat: CatRow) {
    val c = LocalColors.current
    val (mark, earsUp, faded) = when (cat.pose) {
        Pose.Deep -> Triple("…", false, false)
        Pose.Belled -> Triple("!", true, false)
        Pose.Asleep -> Triple("z", false, false)
        Pose.Calm -> Triple("~", false, false)
        Pose.Away -> Triple("", false, true)
        Pose.Idle -> Triple("·", false, false)
    }
    val fill = if (faded) c.line else c.brassTint
    val edge = if (faded) c.line else c.brass
    Column(
        Modifier.width(44.dp).clearAndSetSemantics { contentDescription = cat.caption },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(
            Modifier.width(36.dp).padding(bottom = if (earsUp) 2.dp else 0.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            repeat(2) { Box(Modifier.size(10.dp).background(fill).border(1.dp, edge)) }
        }
        Box(
            Modifier.size(36.dp).clip(RoundedCornerShape(12.dp)).background(fill).border(1.dp, edge, RoundedCornerShape(12.dp)),
            contentAlignment = Alignment.Center,
        ) {
            Text(mark, style = Type.body, color = c.ink)
        }
    }
}

@Composable
private fun ReceiptLine(r: ReceiptRow, busy: Boolean, ring: () -> Unit) {
    val c = LocalColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
        Text(r.date, style = Type.label, color = c.ink2, modifier = Modifier.width(84.dp).padding(top = 2.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Status(r.verdict.label, on = r.verdict == ReceiptVerdict.LockedIn)
            r.line?.let { Text(it, style = Type.label, color = c.ink2) }
            if (r.details.isNotEmpty()) Text(r.details.joinToString(" · "), style = Type.label, color = c.ink)
            when (r.bell) {
                BellState.None -> Unit
                BellState.Rung -> Text("You rang the Bell", style = Type.label, color = c.brass)
                BellState.Ring -> QuietButton("Ring the Bell", enabled = !busy, onClick = ring)
            }
        }
    }
}

@Composable
private fun InviteSection(invite: InviteRow?, busy: Boolean, create: () -> Unit) {
    val c = LocalColors.current
    val context = LocalContext.current
    if (invite == null) {
        Text("Any Friend can create an invite. It's open for 7 days.", style = Type.detail, color = c.ink2)
        QuietButton("Create an invite", Modifier.fillMaxWidth(), enabled = !busy, onClick = create)
        return
    }
    Text("Send this invite link. Anyone with it can join.", style = Type.detail, color = c.ink2)
    Text(invite.link, style = Type.figure, color = c.ink)
    Text(invite.expires, style = Type.label, color = c.ink2)
    CommitButton("Share invite") {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, invite.shareText)
        context.startActivity(Intent.createChooser(send, "Share invite"))
    }
    QuietButton("New invite", Modifier.fillMaxWidth(), enabled = !busy, onClick = create)
}
