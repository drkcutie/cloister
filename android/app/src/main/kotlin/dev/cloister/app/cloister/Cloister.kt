package dev.cloister.app.cloister

import dev.cloister.sync.Bell
import dev.cloister.sync.CloisterCommand
import dev.cloister.sync.CloisterView
import dev.cloister.sync.CommandOutcome
import dev.cloister.sync.Device
import dev.cloister.sync.Friend
import dev.cloister.sync.InvitePreview
import dev.cloister.sync.Pose
import dev.cloister.sync.Receipt
import dev.cloister.sync.ReceiptRitual
import dev.cloister.sync.Verdict
import dev.cloister.sync.WeekFigures
import dev.cloister.sync.cloister
import dev.cloister.sync.previewInvite
import dev.cloister.sync.sendCloister
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.CancellationException

// The cloister screens: start a cloister (becoming its Host), the invite to share, joining from a
// link or pasted code with who's in and what Friends see first, each Friend's Cat, Receipts,
// Streak, the week, the Bell, leaving and removal. The backend decides all of
// it; this turns its view into what the screens show and its refusals into calm copy (the same
// copy as the desktop app's).

/** What a Friend sees about you, shown before you accept an invite. */
val FRIENDS_SEE = listOf(
    "Your display name, and that you're in this cloister.",
    "Each day's Receipt once that day closes: whether your Shutdown Ritual was done, deep minutes done against planned, whether you used a Shutdown Delay, or that it was a Rest Day.",
    "Your Streak, and each week your Locked In days, Missed Rituals, Shutdown Delays and a count of Breaches.",
    "Your Cat, whose pose follows your day: its Deep Session pose while you're in one (nothing more about it), calm once your ritual is done, asleep on a Rest Day or in Evening Lockdown, ears up when a Friend rang your Bell.",
)

/** What a Friend never sees. */
const val NEVER_SHARED = "Never your Intents, Slot labels, Depth Ratings, Loose Ends or Blocklists."

/** The most Friends a cloister holds. */
const val CLOISTER_SIZE = 8

/** Sunk for "what is so"; brass for "what was recorded". */
data class Notice(val text: String, val recorded: Boolean = false)

/** The account the screens talk to (the signed-in [Device]; a fake in tests). Throws when offline. */
interface CloisterAccount {
    suspend fun send(command: CloisterCommand): CommandOutcome
    suspend fun view(): CloisterView
    suspend fun preview(token: String): InvitePreview
}

fun Device.asCloisterAccount(): CloisterAccount = object : CloisterAccount {
    override suspend fun send(command: CloisterCommand) = sendCloister(command)
    override suspend fun view() = cloister()
    override suspend fun preview(token: String) = previewInvite(token)
}

/** The invite token in a link or pasted code (`cloister://join/<code>`, `…/join#<code>`, `?token=<code>`), or null. */
fun parseInvite(input: String): String? {
    val last = input.trim().split('/', '#', '=', '?', '&').last().lowercase()
    return last.takeIf { it.length == 32 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }
}

/** The link that opens the join flow in the Android app. */
fun inviteLink(token: String) = "cloister://join/$token"

private val dayFormat = DateTimeFormatter.ofPattern("EEE d MMM", Locale.ENGLISH)
private val clockFormat = DateTimeFormatter.ofPattern("HH:mm", Locale.ENGLISH)

/** "Fri 9 Jan" */
fun shortDate(d: LocalDate): String = dayFormat.format(d)

private fun day(t: Instant, zone: ZoneId) = dayFormat.format(t.atZone(zone))
private fun at(t: Instant, zone: ZoneId) = "${day(t, zone)} at ${clockFormat.format(t.atZone(zone))}"

// --- Cats ---------------------------------------------------------------------------------

/** A Friend's Cat as the screen shows it. The art is placeholder, keyed by [art]. */
data class CatRow(
    val pose: Pose,
    /** `cat-deep`, `cat-belled`, `cat-asleep`, `cat-calm`, `cat-away`, `cat-idle`. */
    val art: String,
    /** "Ada's Cat, Pumpkin: in a Deep Session"; "Ada's Cat: in a Deep Session" while unnamed. */
    val caption: String,
    /** The Cat's name, or null while it has none. */
    val name: String? = null,
)

/** What a pose says, in a few words. [Pose.Deep] says nothing more about the session. */
fun poseWords(pose: Pose): String = when (pose) {
    Pose.Deep -> "in a Deep Session"
    Pose.Belled -> "ears up, someone rang the Bell"
    Pose.Asleep -> "asleep"
    Pose.Calm -> "calm, the day is closed"
    Pose.Away -> "out of view"
    Pose.Idle -> "around"
}

fun cat(name: String, pose: Pose, catName: String? = null) =
    CatRow(pose, "cat-${pose.key}", "$name's Cat${catName?.let { ", $it" } ?: ""}: ${poseWords(pose)}", catName)

// --- Receipts -----------------------------------------------------------------------------

enum class ReceiptVerdict(val label: String) { LockedIn("Locked In"), FellOff("Fell Off"), RestDay("Rest Day") }

/**
 * The wording of a Workday Receipt's verdict line key (`locked_in_1`..`6`, `fell_off_1`..`6`); a
 * Rest Day has no verdict, so no line. Lines are about the day, never the person. An unknown key
 * still reads as a line of its verdict.
 */
fun verdictLine(key: String): String = when (key) {
    "locked_in_1" -> "The plan held, start to finish."
    "locked_in_2" -> "A day that did what it said it would."
    "locked_in_3" -> "Deep work in, ritual done. Tidy."
    "locked_in_4" -> "That day ran on rails."
    "locked_in_5" -> "The plan showed up and the day kept it."
    "locked_in_6" -> "Planned, worked, closed. A good day's paperwork."
    "fell_off_1" -> "A slack day. It happens."
    "fell_off_2" -> "The plan and the day went separate ways."
    "fell_off_3" -> "That day wandered off somewhere."
    "fell_off_4" -> "A day with a leaky plan."
    "fell_off_5" -> "Not that day's finest hour."
    "fell_off_6" -> "The day slipped its leash."
    else -> when {
        key.startsWith("locked_in") -> "The plan held."
        key.startsWith("fell_off") -> "That day got away."
        else -> "A day in the cloister."
    }
}

/** Whether you can ring the Bell on a Receipt. */
enum class BellState {
    /** Not a Bell's Receipt: Locked In, a Rest Day, or your own. */
    None,
    /** A Friend's Fell Off Receipt: you may ring it, once. */
    Ring,
    /** You rang it. */
    Rung,
}

data class ReceiptRow(
    /** The Friend's local date, for ringing the Bell. */
    val day: LocalDate,
    val bell: BellState,
    /** "Fri 9 Jan": the Friend's own date. */
    val date: String,
    val verdict: ReceiptVerdict,
    /** The verdict's line; null on a Rest Day. */
    val line: String?,
    /** "1h 20m of 1h 40m deep", "Ritual done", "Used the Shutdown Delay"; empty on a Rest Day. */
    val details: List<String>,
)

/** A Friend's week, in counts only (no ranking: rows keep the cloister's order). */
data class WeekRow(
    val weekOf: String,
    val lockedIn: String,
    val missedRituals: String,
    val shutdownDelays: String,
    val breaches: String,
)

private fun hours(minutes: Int): String {
    val m = minutes.coerceAtLeast(0)
    return if (m < 60) "${m}m" else "%dh %02dm".format(m / 60, m % 60)
}

private fun count(n: Int, one: String, many: String) = "$n ${if (n == 1) one else many}"

fun receiptRow(r: Receipt): ReceiptRow {
    if (r.restDay) return ReceiptRow(r.date, BellState.None, shortDate(r.date), ReceiptVerdict.RestDay, null, emptyList())
    val line = r.line?.let(::verdictLine)
    val done = r.deepMinutes ?: 0
    val planned = r.plannedDeepMinutes ?: 0
    val details = buildList {
        add(if (planned == 0) "${hours(done)} deep, nothing planned" else "${hours(done)} of ${hours(planned)} deep")
        add(if (r.ritual == ReceiptRitual.Completed) "Ritual done" else "Missed Ritual")
        if (r.shutdownDelay) add("Used the Shutdown Delay")
    }
    val verdict = if (r.verdict == Verdict.LockedIn) ReceiptVerdict.LockedIn else ReceiptVerdict.FellOff
    return ReceiptRow(r.date, BellState.None, shortDate(r.date), verdict, line, details)
}

fun weekRow(w: WeekFigures) = WeekRow(
    weekOf = "Week of ${shortDate(w.weekStart)}",
    lockedIn = "${w.lockedIn} of ${count(w.workdays, "Workday", "Workdays")} Locked In",
    missedRituals = count(w.missedRituals, "Missed Ritual", "Missed Rituals"),
    shutdownDelays = count(w.shutdownDelays, "Shutdown Delay", "Shutdown Delays"),
    breaches = count(w.breaches, "Breach", "Breaches"),
)

/** A Friend's Receipt as a row, with whether you can ring its Bell. */
private fun friendReceipt(f: Friend, r: Receipt): ReceiptRow = receiptRow(r).copy(
    bell = when {
        f.you || r.restDay || r.verdict != Verdict.FellOff -> BellState.None
        r.date in f.youRang -> BellState.Rung
        else -> BellState.Ring
    },
)

// --- Bells --------------------------------------------------------------------------------

/** The notification text for a Bell: "Ben rang your Bell for Fri 9 Jan." */
fun bellNotification(b: Bell) = "${b.by} rang your Bell for ${shortDate(b.date)}."

/**
 * The Bells this Device has already notified, kept in [file] so a Bell rung while the app wasn't
 * running still notifies at its next start, and none notifies twice.
 */
class BellLog(private val file: java.io.File) {
    private fun key(b: Bell) = "${b.rungAt}\t${b.date}\t${b.by.replace('\n', ' ')}"

    /** The notifications for the Bells in [view] not notified yet, which are from then on notified. */
    fun notifications(view: CloisterView): List<String> {
        val notified = runCatching { file.readLines() }.getOrDefault(emptyList()).toSet()
        val texts = view.bells.filter { key(it) !in notified }.map(::bellNotification)
        // The view holds the last 14 days of Bells, so the file never grows past them.
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(view.bells.joinToString("\n", transform = ::key))
        }
        return texts
    }
}

// --- the screen ---------------------------------------------------------------------------

sealed interface CloisterPage {
    /** Not in a cloister: start one, or join with a code. */
    data class Outside(
        /** "The Host removed you from your cloister on Wed 7 Jan." */
        val removed: String?,
    ) : CloisterPage

    /** An invite looked up, before accepting. */
    data class Preview(
        /** "Ada (Host)", "Ben". */
        val friends: List<String>,
        val expires: String,
        val friendsSee: List<String> = FRIENDS_SEE,
        val neverShared: String = NEVER_SHARED,
    ) : CloisterPage

    data class Inside(
        val friends: List<FriendRow>,
        /** Your newest open invite. */
        val invite: InviteRow?,
        val youAreHost: Boolean,
        /** "3 of 8 Friends" */
        val count: String,
    ) : CloisterPage
}

data class FriendRow(
    val account: String,
    val name: String,
    val cat: CatRow,
    /** "Host", "You". */
    val tags: List<String>,
    /** "Ben is leaving. It takes effect Mon 12 Jan at 09:00." */
    val leaving: String?,
    /** The Host may remove this Friend. */
    val removable: Boolean,
    /** Their name opens their Garden: another Friend who shares it with you. */
    val opensGarden: Boolean = false,
    /** "Streak 3": consecutive Locked In Workdays, theirs alone. */
    val streak: String,
    val latest: ReceiptRow?,
    /** Their recent Receipts, newest first. */
    val history: List<ReceiptRow>,
    val week: WeekRow?,
)

data class InviteRow(
    val code: String,
    /** `cloister://join/<code>`: opens the join flow on Android. */
    val link: String,
    /** "Open until Mon 12 Jan at 09:00." */
    val expires: String,
    /** What to send a friend. */
    val shareText: String,
)

private val OFFLINE = Notice("Offline, still enforcing. Your cloister needs a connection.")
private val NAME_REQUIRED = Notice("Choose the name your Friends will see. It's all they see of who you are.")
private val NOT_AN_INVITE = Notice("That isn't an invite code. Paste the whole code or link you were sent.")

/** Calm copy for a cloister refusal. */
fun cloisterRefusal(code: String): Notice = Notice(
    when (code) {
        "cloister_full" -> "This cloister already has 8 Friends, the most a cloister holds."
        "invite_expired" -> "This invite has expired. Invites last 7 days; ask for a new one."
        "invite_invalid" -> "Cloister doesn't know this invite. It may have been mistyped, or the cloister has ended."
        "already_in_cloister" -> "You're already in a cloister. Leave it first; leaving takes effect at your next Workday Start."
        "not_host" -> "Only the Host can remove a Friend."
        "not_a_friend" -> "That person isn't a Friend in your cloister."
        "bell_not_allowed" -> "The Bell only rings on a Friend's Fell Off Receipt."
        "bell_already_rung" -> "You've already rung the Bell on this Receipt. Once is enough."
        "display_name_required" -> NAME_REQUIRED.text
        "invalid_command" -> "A display name is 1 to 40 characters."
        else -> "Your cloister didn't change."
    },
)

private fun nameOf(input: String) = input.trim().ifEmpty { null }

/** An invite opened (link) or pasted before signing in, kept in app storage until sign-in completes. */
class InviteHold(val file: java.io.File) {
    /** Keep the invite in [input]. Returns why not, or null once it is kept. */
    fun hold(input: String): Notice? {
        val token = parseInvite(input) ?: return NOT_AN_INVITE
        return runCatching { file.parentFile?.mkdirs(); file.writeText(token) }
            .fold({ null }, { Notice("The invite couldn't be kept on this Device.") })
    }

    fun held(): String? = runCatching { file.readText() }.getOrNull()?.let(::parseInvite)

    fun release() {
        file.delete()
    }
}

/**
 * The cloister screen's state: the backend's last view, an invite being looked at, and the last
 * notice. Every action is sent to the backend; nothing is decided here.
 */
class CloisterScreen(private val zone: ZoneId = ZoneId.systemDefault()) {
    var view: CloisterView = CloisterView()
        private set
    private var lookingAt: Pair<String, InvitePreview.Open>? = null
    var notice: Notice? = null

    /** Whether an invite is being looked at. */
    val looking get() = lookingAt != null

    /** Take a view read elsewhere (re-read when Realtime says it changed). */
    fun setView(view: CloisterView) {
        this.view = view
    }

    /** The account ids whose Garden you can open (`garden_shares`, as row-level security shows it). */
    private var sharing: Set<String> = emptySet()

    /** Take who shares their Garden with you, read elsewhere. */
    fun setSharing(accounts: Set<String>) {
        sharing = accounts
    }

    private suspend fun <T> online(call: suspend () -> T): T? = try {
        call()
    } catch (e: Exception) {
        if (e is CancellationException) throw e
        notice = OFFLINE
        null
    }

    suspend fun refresh(account: CloisterAccount) {
        online { account.view() }?.let { view = it }
    }

    fun page(): CloisterPage {
        view.cloister?.let { c ->
            val host = c.friends.any { it.you && it.host }
            return CloisterPage.Inside(
                count = "${c.friends.size} of $CLOISTER_SIZE Friends",
                youAreHost = host,
                friends = c.friends.map { f ->
                    FriendRow(
                        account = f.account,
                        name = f.displayName,
                        cat = cat(f.displayName, f.pose, f.catName),
                        tags = listOfNotNull("Host".takeIf { f.host }, "You".takeIf { f.you }),
                        leaving = f.leavingAt?.let { t ->
                            val who = if (f.you) "You're" else "${f.displayName} is"
                            "$who leaving. It takes effect ${at(t, zone)}."
                        },
                        removable = host && !f.you,
                        opensGarden = !f.you && f.account in sharing,
                        streak = "Streak ${f.streak}",
                        latest = f.receipts.firstOrNull()?.let { friendReceipt(f, it) },
                        history = f.receipts.map { friendReceipt(f, it) },
                        week = f.week?.let(::weekRow),
                    )
                },
                invite = c.invites.firstOrNull()?.let { i ->
                    InviteRow(
                        code = i.token,
                        link = inviteLink(i.token),
                        expires = "Open until ${at(i.expiresAt, zone)}.",
                        shareText = "Join my cloister: ${inviteLink(i.token)}\n" +
                            "Or in Cloister, open Cloister, choose Join a cloister and paste this code: ${i.token}",
                    )
                },
            )
        }
        lookingAt?.let { (_, p) ->
            return CloisterPage.Preview(
                friends = p.friends.map { if (it.host) "${it.displayName} (Host)" else it.displayName },
                expires = "Open until ${at(p.expiresAt, zone)}.",
            )
        }
        return CloisterPage.Outside(view.removedAt?.let { "The Host removed you from your cloister on ${day(it, zone)}." })
    }

    /** Send [command]; on acceptance re-read the cloister and show [done]. */
    private suspend fun send(account: CloisterAccount, command: CloisterCommand, done: (CloisterView) -> String?): Boolean =
        when (val outcome = online { account.send(command) }) {
            null -> false
            is CommandOutcome.Rejected -> {
                notice = cloisterRefusal(outcome.reason)
                false
            }
            CommandOutcome.Accepted -> {
                refresh(account)
                notice = done(view)?.let { Notice(it, recorded = true) }
                true
            }
        }

    /** Start a cloister as its Host, seen by Friends as [displayName]. */
    suspend fun start(account: CloisterAccount, displayName: String) {
        val name = nameOf(displayName) ?: run {
            notice = NAME_REQUIRED
            return
        }
        send(account, CloisterCommand.StartCloister(name)) {
            "Your cloister has begun. You're its Host. Create an invite to bring Friends in."
        }
    }

    suspend fun createInvite(account: CloisterAccount) {
        send(account, CloisterCommand.CreateInvite) { "Invite created. It's open for 7 days." }
    }

    /** Look up a link or pasted code, to show who's in before accepting. */
    suspend fun lookUp(account: CloisterAccount, input: String) {
        lookingAt = null
        val token = parseInvite(input) ?: run {
            notice = NOT_AN_INVITE
            return
        }
        when (val p = online { account.preview(token) }) {
            null -> Unit
            is InvitePreview.Refused -> notice = cloisterRefusal(p.reason)
            is InvitePreview.Open -> {
                notice = null
                lookingAt = token to p
            }
        }
    }

    /** Put the invite down without joining. */
    fun cancelJoin() {
        lookingAt = null
        notice = null
    }

    /** Accept the invite being looked at, seen by Friends as [displayName]. Returns whether you joined. */
    suspend fun join(account: CloisterAccount, displayName: String): Boolean {
        val (token, _) = lookingAt ?: return false
        val name = nameOf(displayName) ?: run {
            notice = NAME_REQUIRED
            return false
        }
        val joined = send(account, CloisterCommand.AcceptInvite(token, name)) { "You're in the cloister." }
        if (joined) lookingAt = null
        return joined
    }

    /** Leave, at your next Workday Start. */
    suspend fun leave(account: CloisterAccount) {
        send(account, CloisterCommand.LeaveCloister) { v ->
            v.cloister?.friends?.firstOrNull { it.you }?.leavingAt
                ?.let { "You're leaving your cloister. It takes effect at your next Workday Start, ${at(it, zone)}." }
                ?: "You've left your cloister."
        }
    }

    private fun friendName(account: String) = view.cloister?.friends?.firstOrNull { it.account == account }?.displayName

    /** Remove a Friend (Host only), at once. */
    suspend fun remove(account: CloisterAccount, friend: String) {
        val name = friendName(friend) ?: "That Friend"
        send(account, CloisterCommand.RemoveFriend(friend)) { "$name is no longer in your cloister." }
    }

    /** Ring the Bell on [friend]'s Fell Off Receipt of [date]. */
    suspend fun ring(account: CloisterAccount, friend: String, date: LocalDate) {
        val whose = friendName(friend)?.let { "$it's" } ?: "their"
        send(account, CloisterCommand.RingBell(friend, date)) { "You rang $whose Bell." }
    }

    suspend fun dismissRemoval(account: CloisterAccount) {
        send(account, CloisterCommand.DismissRemovalNotice) { null }
        notice = null
    }
}
