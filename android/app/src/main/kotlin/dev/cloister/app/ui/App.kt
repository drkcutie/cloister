package dev.cloister.app.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.horizontalScroll
import dev.cloister.app.cloister.CloisterFeed
import dev.cloister.app.cloister.InviteHold
import dev.cloister.app.enforce.Enforcer
import kotlinx.coroutines.flow.MutableStateFlow
import dev.cloister.core.Block
import dev.cloister.core.CatScene
import dev.cloister.core.CatView
import dev.cloister.core.Celebration
import dev.cloister.core.CelebrationKind
import dev.cloister.core.Celebrations
import dev.cloister.core.DayPlans
import dev.cloister.core.Moment
import dev.cloister.sync.Device
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** What the screens can ask of the Activity (permissions, system settings, Credential Manager). */
interface Actions {
    fun turnOnVpn()
    fun openAccessibilitySettings()
    fun turnOnDeviceAdmin()
    fun allowNotifications()
    val googleConfigured: Boolean
    suspend fun signInWithGoogle()
}

enum class Tab(val label: String) {
    Today("Today"), DayPlan("Day Plan"), Week("Week"), Cloister("Cloister"), Garden("Garden"), Settings("Settings"),
}

/** The cloister's parts of the process: the followed view, a held invite, and "show the cloister". */
class CloisterParts(val feed: CloisterFeed, val hold: InviteHold, val open: MutableStateFlow<Boolean>)

@Composable
fun App(device: Device, enforcer: Enforcer, configured: Boolean, actions: Actions, cloister: CloisterParts) {
    val now by enforcer.now.collectAsState()
    val version by device.version.collectAsState()
    val status by device.status.collectAsState()
    var tab by rememberSaveable { mutableStateOf(Tab.Today) }
    val openCloister by cloister.open.collectAsState()
    var ratingLater by rememberSaveable { mutableStateOf(setOf<String>()) }
    val state = remember(version) { device.state() }
    val serverNow = now.serverTime.takeIf { it != Instant.EPOCH } ?: device.serverTime()
    val today = LocalDate.now(ZoneId.systemDefault())
    val plan = remember(version, today) { DayPlans.dayPlan(state, today) }
    // Day (Workday) or Night (after Shutdown Time / before Workday Start), driven by time.
    var tomorrow by rememberSaveable { mutableStateOf(false) }
    // During Evening Lockdown or a Rest Day: Begin was opened for a plain Block.
    var beginInLockdown by rememberSaveable { mutableStateOf(false) }
    val shownDate = if (tomorrow) today.plusDays(1) else today
    val shownPlan = remember(version, shownDate) { DayPlans.dayPlan(state, shownDate) }
    val night = now.lockdown != null ||
        (now.lockdown == null && state.settings == null && plan != null &&
            (serverNow.isBefore(plan.startsAt) || !serverNow.isBefore(plan.endsAt)))

    CloisterTheme(night = night) {
        val c = LocalColors.current
        Box(Modifier.fillMaxSize().background(c.ground).systemBarsPadding().imePadding()) {
            val signedIn = device.signedIn
            val unrated = remember(version, serverNow.epochSecond / 60) {
                unratedDeepSession(state, serverNow)?.takeIf { it.id !in ratingLater }
            }
            val context = androidx.compose.ui.platform.LocalContext.current
            var onboarded by remember { mutableStateOf(OnboardingMarker.isDone(context)) }
            var ritualDone by remember { mutableStateOf(false) }
            val ritualDue = now.enforcement.ritual == dev.cloister.core.RitualScreen.Due
            if (!ritualDue) ritualDone = false
            LaunchedEffect(now.lockdown, now.block) {
                if (now.lockdown == null || now.block != null) beginInLockdown = false
            }
            var friendGarden by remember { mutableStateOf<dev.cloister.sync.CloisterFriend?>(null) }
            // The celebration moment: a ritual just completed here or on another Device (the synced
            // state), or its Weekly Review open.
            var completedRitual by remember { mutableStateOf<LocalDate?>(null) }
            var weeklyReview by remember { mutableStateOf<LocalDate?>(null) }
            // An invite link or a Bell notification opened the app: show the cloister once signed in.
            LaunchedEffect(openCloister, signedIn) {
                if (openCloister && signedIn) {
                    tab = Tab.Cloister
                    cloister.open.value = false
                }
            }
            val screen = when {
                !onboarded -> "onboarding"
                !signedIn -> "sign-in"
                ritualDue && !ritualDone -> "ritual"
                now.block != null -> "active"
                unrated != null && tab == Tab.Today -> "rating"
                friendGarden != null && (tab == Tab.Settings || tab == Tab.Cloister) -> "friend-garden"
                else -> tab.name
            }
            val rewards = dev.cloister.app.CloisterApp.instance.rewards
            val cat = rewards.garden.collectAsState().value?.cat ?: dev.cloister.core.Cat()
            // A screen arrives as it fades in and rises (#55). The tabs count as one screen, so
            // the tab row stays still; only the tab's content arrives (below).
            val reduce = rememberReduceMotion()
            val rise = with(LocalDensity.current) { Motion.RISE.roundToPx() }
            val shown = if (screen == tab.name) "tabs" else screen
            AnimatedContent(
                shown,
                transitionSpec = {
                    (fadeIn(tween(Motion.ARRIVE, easing = Motion.EaseOut)) +
                        slideInVertically(tween(Motion.ARRIVE, easing = Motion.EaseOut)) { if (reduce) 0 else rise })
                        .togetherWith(fadeOut(tween(Motion.LEAVE)))
                        .using(null)
                },
                label = "screen",
            ) { s ->
                when (s) {
                    "onboarding" -> OnboardingScreen(device, now, version, configured, actions) {
                        OnboardingMarker.markDone(context)
                        onboarded = true
                    }
                    "sign-in" -> SignInScreen(device, configured, actions, inviteHeld = openCloister || cloister.hold.held() != null)
                    "ritual" -> RitualFlowScreen(
                        device, state, serverNow,
                        onWeeklyReview = { weeklyReview = dev.cloister.core.Review.weekStart(LocalDate.now(ZoneId.systemDefault())) },
                    ) {
                        weeklyReview = null
                        completedRitual = device.state().rituals.maxOfOrNull { it.date }
                        ritualDone = true
                    }
                    "active" -> ActiveScreen(now.block!!, now.vpnRunning && now.appBlockerOn, cat) { tab = Tab.Settings }
                    "rating" -> DepthRatingScreen(device, unrated!!, cat) { ratingLater = ratingLater + unrated.id }
                    "friend-garden" -> friendGarden?.let { f -> FriendGardenScreen(device, f.account, f.displayName) { friendGarden = null } }
                    else -> Column(Modifier.fillMaxSize()) {
                        TabRow(tab) { tab = it }
                        Arrive(tab, Modifier.fillMaxSize()) { when (tab) {
                            Tab.Today -> if (now.lockdown != null && !beginInLockdown) {
                                LockdownScreen(
                                    now,
                                    openTomorrow = { tomorrow = true; tab = Tab.DayPlan },
                                    beginBlock = { beginInLockdown = true },
                                )
                            } else {
                                BeginScreen(
                                    device, now, status.label,
                                    openSetup = { tab = Tab.Settings },
                                    back = if (now.lockdown != null) ({ beginInLockdown = false }) else null,
                                )
                            }
                            Tab.DayPlan -> DayPlanScreen(
                                shownPlan, saved = state.dayPlans.any { it.date == shownDate }, serverNow,
                                tomorrow = tomorrow, onToggleDay = { tomorrow = !tomorrow },
                            )
                            Tab.Week -> ScoreboardScreen(state, serverNow)
                            Tab.Cloister -> CloisterTabScreen(device, cloister.feed, cloister.hold) { f ->
                                friendGarden = dev.cloister.sync.CloisterFriend(f.account, f.name, you = false)
                            }
                            Tab.Garden -> GardenScreen(rewards, version)
                            Tab.Settings -> SettingsScreen(device, now, version, actions, rewards, cloister) { friendGarden = it }
                        } }
                    }
                }
            }
            if (onboarded && signedIn) {
                CelebrationHost(
                    rewards, version,
                    Moment(
                        blockRunning = now.block != null,
                        ratingPending = unrated != null,
                        ritualCompleted = completedRitual
                            ?: remember(version, serverNow.epochSecond / 60) { Celebrations.ritualCompletedToday(state, serverNow) },
                        weeklyReview = weeklyReview,
                    ),
                    onShutdownPlayed = { completedRitual = null },
                )
            }
        }
    }
}

/**
 * Plays what is owed now, if anything, over every screen (the model decides: [Rewards]): re-reads
 * the Garden when the account changes or the moment does, plays one celebration and its sound,
 * and once it is dismissed looks again (a Milestone plays before the Deep Session it came with,
 * and both before the lamps).
 */
@Composable
private fun CelebrationHost(rewards: dev.cloister.app.Rewards, version: Long, moment: Moment, onShutdownPlayed: () -> Unit) {
    val context = androidx.compose.ui.platform.LocalContext.current
    var playing by remember { mutableStateOf<Celebration?>(null) }
    var dismissed by remember { mutableStateOf(0) }
    val garden by rewards.garden.collectAsState()
    LaunchedEffect(version, moment, dismissed) {
        if (playing != null) return@LaunchedEffect
        val g = rewards.refresh() ?: return@LaunchedEffect // offline: nothing decided from a stale Garden
        val m = moment.copy(reduceMotion = reduceMotion(context))
        playing = rewards.celebrations.owed(m, g)?.also { rewards.sounds.play(it, m, rewards.speaker) }
    }
    val p = playing ?: return
    val scene = when (p.kind) {
        CelebrationKind.ShutdownComplete -> CatScene.Ritual
        CelebrationKind.DeepSessionEnded -> CatScene.Ended
        else -> CatScene.Garden
    }
    CelebrationLayer(p, CatView.of(scene, garden?.cat ?: dev.cloister.core.Cat())) {
        rewards.celebrations.played(p)
        if (p.kind == CelebrationKind.ShutdownComplete) onShutdownPlayed()
        playing = null
        dismissed++
    }
}

/** The latest ended Deep Session (Block or deep Slot) without a Depth Rating, within a day. */
fun unratedDeepSession(state: dev.cloister.core.State, now: Instant): Block? =
    (state.blocks + DayPlans.plannedDeepSessions(state, now))
        .filter { it.deep && it.depthRating == null && !it.endsAt.isAfter(now) && Duration.between(it.endsAt, now) < Duration.ofHours(24) }
        .maxByOrNull { it.endsAt }

@Composable
private fun TabRow(selected: Tab, onSelect: (Tab) -> Unit) {
    val c = LocalColors.current
    // Scrolls sideways: five tabs don't fit every phone's width.
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        for (t in Tab.entries) {
            Column(horizontalAlignment = Alignment.Start) {
                TextLabel(t.label, active = t == selected) { onSelect(t) }
            }
        }
    }
    Box(Modifier.fillMaxWidth().padding(horizontal = 20.dp).height(1.dp).background(c.line))
}

@Composable
private fun TextLabel(text: String, active: Boolean, onClick: () -> Unit) {
    val c = LocalColors.current
    Column(
        Modifier
            .clickable(role = Role.Tab, onClick = onClick)
            .semantics { selected = active }
            .heightIn(min = 48.dp),
        verticalArrangement = Arrangement.Bottom,
    ) {
        Text(
            text,
            style = Type.detail.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold),
            color = if (active) c.ink else c.ink2,
            modifier = Modifier.padding(top = 12.dp, bottom = 8.dp),
        )
        // The active tab is marked by a rule as well as by ink, never by colour alone.
        Box(Modifier.width(24.dp).height(2.dp).background(if (active) Depth.d4 else Color.Transparent))
    }
}

/** A centred column of at most 560 dp with 28 dp gutters, scrollable. */
@Composable
fun Page(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = 560.dp).fillMaxWidth().verticalScroll(rememberScrollState())
                .padding(horizontal = 28.dp, vertical = 24.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp),
        ) { content() }
    }
}
