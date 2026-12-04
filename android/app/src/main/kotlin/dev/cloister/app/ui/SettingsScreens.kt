package dev.cloister.app.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import dev.cloister.app.CloisterApp
import dev.cloister.app.Rewards
import dev.cloister.app.enforce.EnforcementNow
import dev.cloister.app.installedApps
import dev.cloister.core.BlocklistsPage
import dev.cloister.core.CatName
import dev.cloister.core.Command
import dev.cloister.core.EntryKind
import dev.cloister.core.DailyTarget
import dev.cloister.core.HourCycle
import dev.cloister.core.InstalledApp
import dev.cloister.core.ListView
import dev.cloister.core.Review
import dev.cloister.core.SettingsField
import dev.cloister.core.SettingsNotes
import dev.cloister.core.SettingsSection
import dev.cloister.core.State
import dev.cloister.core.WorkdaysForm
import dev.cloister.sync.CloisterFriend
import dev.cloister.sync.CommandOutcome
import dev.cloister.sync.Device
import dev.cloister.sync.DeviceSummary
import dev.cloister.sync.GardenSharing
import dev.cloister.sync.devices
import dev.cloister.sync.gardenSharing
import dev.cloister.sync.setCatName
import dev.cloister.sync.setGardenSharing
import java.time.Instant
import java.time.ZoneId
import java.util.UUID
import kotlinx.coroutines.launch

/** What the outcome of a command says, in the calm voice; offline gets [offline]. */
private suspend fun Device.say(command: Command, offline: String, accepted: (State) -> String): Pair<String, Boolean> =
    runCatching { send(command) }.fold(
        { if (it is CommandOutcome.Rejected) Copy.reason(it.reason) to false else accepted(state()) to true },
        { offline to false },
    )

/**
 * Settings in five pages (spec #33), the same as the desktop's sidebar entries: a list of the
 * sections, each opening its page with a heading and one line saying what it controls.
 */
@Composable
fun SettingsScreen(
    device: Device, now: EnforcementNow, version: Long, actions: Actions, rewards: Rewards,
    cloister: CloisterParts,
    openFriendGarden: (CloisterFriend) -> Unit,
) {
    val c = LocalColors.current
    var section by rememberSaveable { mutableStateOf<SettingsSection?>(null) }
    val serverNow = now.serverTime.takeIf { it != Instant.EPOCH } ?: device.serverTime()
    val state = remember(version) { device.state() }
    val open = section
    if (open == null) {
        Page {
            Eyebrow("Settings")
            for (s in SettingsSection.entries) {
                Column(
                    Modifier.fillMaxWidth().clickable(role = Role.Button, onClickLabel = "Open ${s.title}") { section = s }
                        .heightIn(min = 48.dp).semantics(mergeDescendants = true) {},
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(s.title, style = Type.heading, color = c.ink)
                    Text(s.line, style = Type.detail, color = c.ink2)
                }
            }
        }
        return
    }
    BackHandler { section = null }
    Page {
        TextAction("All settings") { section = null }
        Text(open.title, style = Type.title, color = c.ink, modifier = Modifier.semantics { heading() })
        Text(open.line, style = Type.detail, color = c.ink2)
        when (open) {
            SettingsSection.Workday -> WorkdayPage(device, state, serverNow)
            SettingsSection.Blocking -> BlockingPage(device, state, serverNow)
            SettingsSection.Cloister -> CloisterPage(device, cloister, openFriendGarden)
            SettingsSection.CatAndGarden -> CatAndGardenPage(device, rewards, version)
            SettingsSection.DevicesAndAccount -> DevicesAndAccountPage(device, now, version, actions)
        }
    }
}

@Composable
private fun Note(text: String?) {
    text?.let { Text(it, style = Type.label, color = LocalColors.current.ink2) }
}

// --- Workday ---------------------------------------------------------------------------------

/** 12-hour ("1:00 PM", the default) or 24-hour time, on this phone only. Applies at once. */
@Composable
private fun ClockField() {
    val c = LocalColors.current
    val setting = CloisterApp.instance.clock
    var twentyFour by remember { mutableStateOf(setting.cycle == HourCycle.TwentyFour) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Clock", style = Type.heading, color = c.ink)
        SquareCheck("Use 24-hour time", twentyFour) {
            setting.set(if (it) HourCycle.TwentyFour else HourCycle.Twelve)
            setting.apply()
            twentyFour = it
        }
        Text("This phone only. Applies at once.", style = Type.detail, color = c.ink2)
    }
}

/** The Deep Hours a day aims for, 4 to 8 hours, on this phone only (ADR 0012). Applies at once. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DailyTargetField() {
    val c = LocalColors.current
    val app = CloisterApp.instance
    val hours by app.dailyTargetHours.collectAsState()
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Daily Deep Hours target", style = Type.heading, color = c.ink)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (h in DailyTarget.HOURS) Choice("$h h", h == hours) { app.setDailyTarget(h) }
        }
        Text("What the Today graph measures your day against. This phone only. Applies at once.", style = Type.detail, color = c.ink2)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WorkdayPage(device: Device, state: State, now: Instant) {
    val c = LocalColors.current
    val scope = rememberCoroutineScope()
    val zone = ZoneId.systemDefault()
    var form by remember(state) { mutableStateOf(WorkdaysForm.open(state, now, zone.id)) }
    val requestedTarget = state.pendingWeeklyTarget?.takeIf { it.effectiveAt.isAfter(now) }?.hours ?: Review.weeklyTargetAt(state, now)
    var target by remember(state) { mutableStateOf(requestedTarget?.toString() ?: "") }
    var notice by remember { mutableStateOf<Pair<String, Boolean>?>(null) }
    var saving by remember { mutableStateOf(false) }
    fun note(f: SettingsField) = SettingsNotes.loosening(f, state, now, zone)

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Eyebrow("Workdays", c.ink2)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (day in 1..7) Choice(WorkdaysForm.dayName(day), day in form.workdays) { form = form.toggle(day) }
        }
        Note(note(SettingsField.Workdays))
    }
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            LineField(form.workdayStart, { form = form.copy(workdayStart = it) }, "Workday Start", Type.figure, KeyboardOptions(keyboardType = KeyboardType.Number))
            Note(note(SettingsField.WorkdayStart))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            LineField(form.shutdownTime, { form = form.copy(shutdownTime = it) }, "Shutdown Time", Type.figure, KeyboardOptions(keyboardType = KeyboardType.Number))
            Note(note(SettingsField.ShutdownTime))
        }
    }
    Text("${form.summary()} Times are in ${form.timeZone}, set once with the first settings.", style = Type.detail, color = c.ink2)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        LineField(target, { target = it.filter(Char::isDigit).take(3) }, "Weekly Deep Hours target", Type.figure, KeyboardOptions(keyboardType = KeyboardType.Number))
        Note(note(SettingsField.DeepHoursTarget))
    }
    DailyTargetField()
    ClockField()
    val pending = SettingsNotes.pending(state, now, zone)
    if (pending.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Eyebrow("Waiting to take effect", c.ink2)
            for (line in pending) Text(line, style = Type.detail, color = c.ink)
        }
    }
    notice?.let { (text, recorded) -> Notice(text, recorded, arriving = true) }
    CommitButton("Save", enabled = !saving) {
        val settings = if (form.changed(state, now) || state.settings == null) form.command() else null
        settings?.exceptionOrNull()?.let { notice = (it.message ?: "") to false; return@CommitButton }
        val hours = target.toIntOrNull()
        val targetCmd = hours?.takeIf { it != requestedTarget }?.let { Command.SetWeeklyTarget(it) }
        val commands = listOfNotNull(settings?.getOrThrow(), targetCmd)
        if (commands.isEmpty()) { notice = "Nothing has changed." to false; return@CommitButton }
        saving = true
        scope.launch {
            var said: Pair<String, Boolean> = "Saved. Anything looser waits, as listed." to true
            for (cmd in commands) {
                val r = device.say(cmd, "Settings go through your account. Offline, nothing has changed.") { "" }
                if (!r.second) { said = r; break }
            }
            notice = said
            saving = false
        }
    }
}

// --- Blocking --------------------------------------------------------------------------------

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BlockingPage(device: Device, state: State, now: Instant) {
    val c = LocalColors.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val zone = ZoneId.systemDefault()
    val view = remember(state, now.epochSecond / 60) { BlocklistsPage.view(state, now, zone) }
    var pasted by rememberSaveable { mutableStateOf("") }
    var picking by rememberSaveable { mutableStateOf(false) }
    var query by rememberSaveable { mutableStateOf("") }
    var apps by remember { mutableStateOf<List<InstalledApp>>(emptyList()) }
    var moving by remember { mutableStateOf<Triple<String, EntryKind, String>?>(null) }
    var notice by remember { mutableStateOf<Pair<String, Boolean>?>(null) }
    LaunchedEffect(picking) { if (picking && apps.isEmpty()) apps = installedApps(context) }
    val names = remember(apps) { apps.associate { it.id to it.name } }
    fun shown(kind: EntryKind, entry: String) = if (kind == EntryKind.App) names[entry] ?: entry else entry
    val offlineLoosen = "Offline, still enforcing. Asking to loosen goes through your account and needs a connection."
    val offlineAdd = "Offline. It is blocked here now and reaches your account once online."
    fun run(cmd: Command, offline: String, said: (State) -> String) = scope.launch { notice = device.say(cmd, offline, said) }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Eyebrow("Add to Blocklists", c.ink2)
        LineField(pasted, { pasted = it }, "Paste a link, or type a site", keyboard = KeyboardOptions(keyboardType = KeyboardType.Uri))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            CommitButton("Add", enabled = pasted.isNotBlank()) {
                val cmd = BlocklistsPage.add(null, EntryKind.Domain, pasted)
                run(cmd, offlineAdd) { pasted = ""; BlocklistsPage.added(cmd) }
            }
            TextAction(if (picking) "Hide installed apps" else "Choose an installed app") { picking = !picking }
        }
        Text("New entries go to ${BlocklistsPage.title(dev.cloister.core.Catalog.builtin.defaultBlocklist)} and apply at once. Move them to another list any time.", style = Type.label, color = c.ink2)
    }
    if (picking) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            LineField(query, { query = it }, "Search installed apps")
            val choices = BlocklistsPage.appChoices(apps, query, state, now)
            if (choices.isEmpty()) Text(if (apps.isEmpty()) "Listing installed apps." else "No installed app has that name.", style = Type.detail, color = c.ink2)
            for (app in choices.take(40)) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp)
                        .clickable(enabled = !app.blocked, role = Role.Button, onClickLabel = "Block ${app.name}") {
                            val cmd = BlocklistsPage.add(app)
                            run(cmd, offlineAdd) { BlocklistsPage.added(cmd, shown = app.name) }
                        }
                        .semantics(mergeDescendants = true) {},
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(app.name, style = Type.body, color = c.ink)
                    Text(if (app.blocked) "Blocked" else "Add", style = Type.label, color = if (app.blocked) c.ink3 else c.accent)
                }
            }
        }
    }
    if (view.suggestions.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Eyebrow("Suggestions", c.ink2)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (s in view.suggestions) {
                    Choice("+ ${shown(s.kind, s.entry)}", chosen = false) {
                        val cmd = BlocklistsPage.add(s)
                        run(cmd, offlineAdd) { BlocklistsPage.added(cmd, shown = shown(s.kind, s.entry)) }
                    }
                }
            }
        }
    }
    notice?.let { (text, recorded) -> Notice(text, recorded, arriving = true) }
    Note(SettingsNotes.loosening(SettingsField.Blocklists, state, now, zone))
    if (view.pending.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Eyebrow("Pending", c.ink2)
            for (p in view.pending) Text("${p.what} ${p.whenText}", style = Type.detail, color = c.ink)
        }
    }
    val lists = view.distraction + view.work
    for (list in lists) {
        BlocklistSection(
            list, lists, moving, ::shown,
            onSwitch = { on ->
                if (on) run(Command.OptInToBlocklist(list.id), offlineAdd) { BlocklistsPage.optedIn(list.id) }
                else run(Command.OptOutOfBlocklist(list.id), offlineLoosen) { BlocklistsPage.optedOut(it, device.serverTime(), zone, list.id) }
            },
            onRemove = { kind, entry ->
                val cmd = BlocklistsPage.remove(list.id, kind, entry)
                run(cmd, offlineLoosen) { BlocklistsPage.removed(it, device.serverTime(), zone, cmd) }
            },
            onMove = { kind, entry -> moving = if (moving?.third == entry) null else Triple(list.id, kind, entry) },
            onMoveTo = { to ->
                val (from, kind, entry) = moving ?: return@BlocklistSection
                moving = null
                scope.launch {
                    val commands = BlocklistsPage.move(from, to, kind, entry)
                    if (commands.isEmpty()) { notice = BlocklistsPage.alreadyIn(to, entry) to false; return@launch }
                    var said: Pair<String, Boolean>? = null
                    for (cmd in commands) {
                        val r = device.say(cmd, offlineLoosen) { "" }
                        if (!r.second) { said = r; break }
                    }
                    notice = said ?: (BlocklistsPage.moved(device.state(), device.serverTime(), zone, from, to, kind, entry) to true)
                }
            },
        )
    }
    QuitSocial(view.quitSocialEnds) {
        scope.launch {
            notice = device.say(Command.StartQuitSocialBlock("quit-social-${UUID.randomUUID()}", confirmLong = true), "Offline. A Block starts once the phone reaches the backend.") { s ->
                BlocklistsPage.view(s, device.serverTime(), zone).quitSocialEnds
                    ?.let { "Quit-Social Block started. Ends on ${SettingsNotes.day(it, zone)} at ${Copy.clock(it)}." } ?: "Quit-Social Block started."
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BlocklistSection(
    list: ListView,
    all: List<ListView>,
    moving: Triple<String, EntryKind, String>?,
    shown: (EntryKind, String) -> String,
    onSwitch: (Boolean) -> Unit,
    onRemove: (EntryKind, String) -> Unit,
    onMove: (EntryKind, String) -> Unit,
    onMoveTo: (String) -> Unit,
) {
    val c = LocalColors.current
    Panel {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(list.title, style = Type.heading, color = c.ink, modifier = Modifier.weight(1f))
            if (list.switchingOff != null) Tag(BlocklistsPage.SWITCHING_OFF, c.brassTint, c.ink)
        }
        if (list.id == "work") {
            Text("Blocked in Evening Lockdown, on Rest Days and when a Block includes it.", style = Type.label, color = c.ink2)
        } else if (list.switchingOff == null) {
            TextAction(if (list.on) "Switch off" else "Switch on") { onSwitch(!list.on) }
        }
        val entries = list.domains.map { EntryKind.Domain to it } + list.apps.map { EntryKind.App to it }
        if (entries.isNotEmpty()) GroupedList(entries, nested = true) { (kind, e) ->
            Column(Modifier.padding(horizontal = 16.dp, vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(shown(kind, e.entry), style = Type.detail, color = c.ink, modifier = Modifier.weight(1f))
                    if (e.pending != null) {
                        Tag(BlocklistsPage.REMOVAL_PENDING, c.sunk, c.ink2)
                    } else {
                        TextAction("Move") { onMove(kind, e.entry) }
                        TextAction("Remove") { onRemove(kind, e.entry) }
                    }
                }
                if (moving?.first == list.id && moving.third == e.entry) {
                    FlowRow(Modifier.padding(bottom = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (to in all.filter { it.id != list.id }) Choice("To ${to.title}", chosen = false) { onMoveTo(to.id) }
                    }
                }
            }
        }
    }
}

@Composable
private fun QuitSocial(ends: Instant?, start: () -> Unit) {
    val c = LocalColors.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Quit-Social Block", style = Type.heading, color = c.ink)
        if (ends != null) {
            Tag("Ends ${SettingsNotes.day(ends, ZoneId.systemDefault())} at ${Copy.clock(ends)}", Depth.d1, Depth.d5)
        } else {
            Text("Thirty days without the Social list, on every Device. It can't be cancelled once it starts.", style = Type.detail, color = c.ink2)
            HoldToCommit("Hold to start the Quit-Social Block", onCommit = start)
        }
    }
}

// --- Cloister --------------------------------------------------------------------------------

@Composable
private fun CloisterPage(device: Device, cloister: CloisterParts, openFriendGarden: (CloisterFriend) -> Unit) {
    val c = LocalColors.current
    val scope = rememberCoroutineScope()
    var sharing by remember { mutableStateOf(GardenSharing()) }
    var notice by remember { mutableStateOf<Pair<String, Boolean>?>(null) }
    val offline = "Offline, still enforcing. Sharing your Garden needs a connection."
    LaunchedEffect(Unit) {
        runCatching { sharing = device.gardenSharing() }.onFailure { notice = offline to false }
    }
    // The cloister's Friends, managed as on the Cloister tab. A name opens a Garden only while its
    // Friend shares it: one at a time, never side by side.
    CloisterBody(device, cloister.feed, cloister.hold, friendsOnly = true) { f ->
        openFriendGarden(CloisterFriend(f.account, f.name, you = false))
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Your Garden", style = Type.heading, color = c.ink)
        SquareCheck("Friends can open my Garden", sharing.you) { on ->
            scope.launch {
                notice = runCatching { device.setGardenSharing(on) }.fold(
                    { outcome ->
                        if (outcome is CommandOutcome.Accepted) {
                            sharing = runCatching { device.gardenSharing() }.getOrDefault(sharing.copy(you = on))
                            (if (on) "Your Friends can now open your Garden from your name." else "Your Garden is hidden from your cloister again, starting now.") to true
                        } else "Your Garden's sharing didn't change." to false
                    },
                    { offline to false },
                )
            }
        }
        Text(
            if (sharing.you) "On: your Friends can open your Garden from your name, to look at, one at a time."
            else "Off: your Garden is yours alone. Your Receipts are shared either way.",
            style = Type.detail, color = c.ink2,
        )
    }
    notice?.let { (text, recorded) -> Notice(text, recorded, arriving = true) }
}

// --- Cat & Garden -----------------------------------------------------------------------------

@Composable
private fun CatAndGardenPage(device: Device, rewards: Rewards, version: Long) {
    val c = LocalColors.current
    val garden by rewards.garden.collectAsState()
    LaunchedEffect(version) { rewards.refresh() }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Your Cat", style = Type.heading, color = c.ink)
        garden?.let { CatFigure(dev.cloister.core.CatView.of(dev.cloister.core.CatScene.Garden, it.cat), size = 72.dp) }
        CatNameField(device, rewards, garden?.cat?.name, saveLabel = "Save the name")
    }
    var soundOn by remember { mutableStateOf(rewards.sounds.isOn) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Sound", style = Type.heading, color = c.ink)
        SquareCheck("Cloister's sounds on this phone", soundOn) { rewards.sounds.setOn(it); soundOn = it }
        Text("Celebrations sound, never during a Block. They follow the phone's volume and silent mode. This phone only.", style = Type.detail, color = c.ink2)
    }
}

/** Naming the Cat (blank clears it), on the Cat & Garden page and in onboarding. */
@Composable
fun CatNameField(device: Device, rewards: Rewards, current: String?, saveLabel: String, onSaved: () -> Unit = {}) {
    val scope = rememberCoroutineScope()
    var name by remember(current) { mutableStateOf(current.orEmpty()) }
    var notice by remember { mutableStateOf<Pair<String, Boolean>?>(null) }
    var saving by remember { mutableStateOf(false) }
    LineField(name, { name = it }, "Your Cat's name")
    notice?.let { (text, recorded) -> Notice(text, recorded, arriving = true) }
    CommitButton(saveLabel, enabled = !saving) {
        when (val checked = CatName.check(name)) {
            CatName.TooLong -> notice = CatName.TOO_LONG to false
            is CatName.Valid -> {
                saving = true
                scope.launch {
                    notice = runCatching { device.setCatName(checked.name) }.fold(
                        { outcome ->
                            when {
                                outcome is CommandOutcome.Accepted -> { rewards.renamed(checked.name); onSaved(); CatName.recorded(checked.name) to true }
                                (outcome as CommandOutcome.Rejected).reason == "invalid_cat_name" -> CatName.TOO_LONG to false
                                else -> Copy.reason(outcome.reason) to false
                            }
                        },
                        { CatName.OFFLINE to false },
                    )
                    saving = false
                }
            }
        }
    }
}

// --- Devices & Account -----------------------------------------------------------------------

@Composable
private fun DevicesAndAccountPage(device: Device, now: EnforcementNow, version: Long, actions: Actions) {
    val c = LocalColors.current
    var devices by remember { mutableStateOf<List<DeviceSummary>?>(null) }
    LaunchedEffect(version) { devices = runCatching { device.devices() }.getOrNull() ?: devices }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Devices", style = Type.heading, color = c.ink)
        val list = devices
        if (list == null) Text("Offline, still enforcing. The list of Devices needs a connection.", style = Type.detail, color = c.ink2)
        else for (d in list) {
            Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(if (d.thisDevice) "${d.name} (this phone)" else d.name, style = Type.body, color = c.ink)
                    Text("${d.platform}. Seen ${Copy.day(d.lastSeenAt, device.serverTime())} at ${Copy.clock(d.lastSeenAt)}.", style = Type.label, color = c.ink2)
                }
                Status(d.status, d.enforcing)
            }
        }
    }
    EnforcementSetup(device, now, actions)
}
