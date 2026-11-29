package dev.cloister.sync

import dev.cloister.core.parseInstant
import io.github.jan.supabase.postgrest.postgrest
import java.time.Instant
import java.time.LocalDate
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put

// The signed-in account's cloister: its Friends, its Host, your open invites, each Friend's
// Receipts, Streak, decorations, week and Cat pose, and the Bells rung on your Receipts.
// Everything is decided by the backend (`public.command`, `public.cloister_view`,
// `public.invite_preview`); nothing here works offline, and nothing is mirrored.

/**
 * A cloister command, in the backend's JSON form. Rejection codes: `already_in_cloister`,
 * `invite_invalid`, `invite_expired`, `cloister_full`, `not_a_friend`, `not_host`,
 * `bell_not_allowed`, `bell_already_rung`, `invalid_command`.
 */
sealed interface CloisterCommand {
    fun toJson(): JsonObject

    /** Start a cloister and become its Host. Without a display name, the email's local part. */
    data class StartCloister(val displayName: String? = null) : CloisterCommand {
        override fun toJson() = command("start_cloister") { displayName?.let { put("display_name", it) } }
    }

    /** An invite for 7 days; it shows up in [CloisterInfo.invites]. */
    data object CreateInvite : CloisterCommand {
        override fun toJson() = command("create_invite") {}
    }

    data class AcceptInvite(val token: String, val displayName: String? = null) : CloisterCommand {
        override fun toJson() = command("accept_invite") {
            put("token", token)
            displayName?.let { put("display_name", it) }
        }
    }

    /** Takes effect at your next Workday Start. */
    data object LeaveCloister : CloisterCommand {
        override fun toJson() = command("leave_cloister") {}
    }

    /** Host only; at once. */
    data class RemoveFriend(val account: String) : CloisterCommand {
        override fun toJson() = command("remove_friend") { put("account", account) }
    }

    /** Forget "you were removed". */
    data object DismissRemovalNotice : CloisterCommand {
        override fun toJson() = command("dismiss_removal_notice") {}
    }

    /**
     * Ring the Bell on a Friend's Fell Off Receipt (their account, the Receipt's date): once per
     * Receipt, never on a Locked In or Rest Day one.
     */
    data class RingBell(val friend: String, val date: LocalDate) : CloisterCommand {
        override fun toJson() = command("ring_bell") {
            put("friend", friend)
            put("date", date.toString())
        }
    }
}

private fun command(type: String, rest: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit) =
    buildJsonObject { put("type", type); rest() }

/** What `public.cloister_view` returns. */
data class CloisterView(
    val cloister: CloisterInfo? = null,
    /** When the Host removed you, until dismissed or you join another cloister. */
    val removedAt: Instant? = null,
    /** The Bells Friends rang on your Receipts of the last 14 days, newest first. */
    val bells: List<Bell> = emptyList(),
) {
    companion object {
        fun fromJson(el: JsonElement): CloisterView {
            val o = el.obj()
            return CloisterView(
                cloister = o.nonNull("cloister")?.let(CloisterInfo::fromJson),
                removedAt = o.instant("removed_at"),
                bells = o.list("bells").map(Bell::fromJson),
            )
        }
    }
}

/** A Bell rung on one of your Receipts. */
data class Bell(
    /** The ringer's display name. */
    val by: String,
    /** Your Receipt's date. */
    val date: LocalDate,
    val rungAt: Instant,
) {
    companion object {
        fun fromJson(el: JsonElement) = el.obj().let {
            Bell(it.string("by")!!, it.date("date")!!, it.instant("rung_at")!!)
        }
    }
}

/**
 * What a Friend's Cat is doing, worked out by the backend (`fixtures/receipts/poses.json`).
 * [Deep] is the only live signal and says nothing more about the session.
 */
enum class Pose(val key: String) {
    /** In a Deep Session now. */
    Deep("deep"),
    /** A Friend rang their Bell recently. */
    Belled("belled"),
    /** A Rest Day, or Evening Lockdown. */
    Asleep("asleep"),
    /** Today's ritual is done. */
    Calm("calm"),
    /** Their latest Receipt is Fell Off: the Cat is out of view. */
    Away("away"),
    Idle("idle");

    companion object {
        /** An unknown pose (a newer backend) shows as [Idle]. */
        fun of(key: String?) = entries.firstOrNull { it.key == key } ?: Idle
    }
}

data class CloisterInfo(
    val id: String,
    val createdAt: Instant,
    /** Longest-standing first. */
    val friends: List<Friend>,
    /** Your own invites that are still open, newest first. */
    val invites: List<Invite>,
) {
    companion object {
        fun fromJson(el: JsonElement) = el.obj().let { o ->
            CloisterInfo(
                id = o.string("id")!!,
                createdAt = o.instant("created_at")!!,
                friends = o.list("friends").map(Friend::fromJson),
                invites = o.list("invites").map { i -> i.obj().let { Invite(it.string("token")!!, it.instant("expires_at")!!) } },
            )
        }
    }
}

data class Friend(
    /** The account id, for [CloisterCommand.RemoveFriend] and [CloisterCommand.RingBell]. */
    val account: String,
    val displayName: String,
    val host: Boolean,
    val you: Boolean,
    val joinedAt: Instant,
    /** Set once they chose to leave: when it takes effect. */
    val leavingAt: Instant? = null,
    /** Consecutive Locked In Workdays up to their latest Receipt (theirs alone). */
    val streak: Int = 0,
    /** 0 to 9, from their Locked In days ever; it never goes down. */
    val decorationLevel: Int = 0,
    /** Their Receipts of the last 14 days that you may see, newest first. */
    val receipts: List<Receipt> = emptyList(),
    /** Their week so far, counting only what you may see. */
    val week: WeekFigures? = null,
    val pose: Pose = Pose.Idle,
    /** The dates of their Receipts you rang the Bell on, newest first. */
    val youRang: List<LocalDate> = emptyList(),
) {
    companion object {
        fun fromJson(el: JsonElement) = el.obj().let { o ->
            Friend(
                account = o.string("account")!!,
                displayName = o.string("display_name")!!,
                host = o.bool("host"),
                you = o.bool("you"),
                joinedAt = o.instant("joined_at")!!,
                leavingAt = o.instant("leaving_at"),
                streak = o.int("streak") ?: 0,
                decorationLevel = o.int("decoration_level") ?: 0,
                receipts = o.list("receipts").map(Receipt::fromJson),
                week = o.nonNull("week")?.let(WeekFigures::fromJson),
                pose = Pose.of(o.string("pose")),
                youRang = o.list("you_rang").map { LocalDate.parse((it as JsonPrimitive).content) },
            )
        }
    }
}

enum class Verdict { LockedIn, FellOff }
enum class ReceiptRitual { Completed, Missed }

/** One closed day of a Friend, as the cloister sees it (`fixtures/receipts`). */
data class Receipt(
    /** The Friend's local date. */
    val date: LocalDate,
    val restDay: Boolean,
    /** Null on a Rest Day. */
    val verdict: Verdict? = null,
    /** A copy key (`locked_in_3`, `fell_off_1`, `rest_day_2`...): the same for every viewer. */
    val line: String,
    val deepMinutes: Int? = null,
    val plannedDeepMinutes: Int? = null,
    val ritual: ReceiptRitual? = null,
    val shutdownDelay: Boolean = false,
) {
    companion object {
        fun fromJson(el: JsonElement) = el.obj().let { o ->
            Receipt(
                date = o.date("date")!!,
                restDay = o.bool("rest_day"),
                verdict = when (o.string("verdict")) {
                    "locked_in" -> Verdict.LockedIn
                    "fell_off" -> Verdict.FellOff
                    else -> null
                },
                line = o.string("line") ?: "",
                deepMinutes = o.int("deep_minutes"),
                plannedDeepMinutes = o.int("planned_deep_minutes"),
                ritual = when (o.string("ritual")) {
                    "completed" -> ReceiptRitual.Completed
                    "missed" -> ReceiptRitual.Missed
                    else -> null
                },
                shutdownDelay = o.bool("shutdown_delay"),
            )
        }
    }
}

/** A Friend's ISO week (local) so far. */
data class WeekFigures(
    val weekStart: LocalDate,
    val lockedIn: Int,
    val workdays: Int,
    val missedRituals: Int,
    val shutdownDelays: Int,
    /** Only ever a count. */
    val breaches: Int,
) {
    companion object {
        fun fromJson(el: JsonElement) = el.obj().let { o ->
            WeekFigures(
                o.date("week_start")!!, o.int("locked_in") ?: 0, o.int("workdays") ?: 0,
                o.int("missed_rituals") ?: 0, o.int("shutdown_delays") ?: 0, o.int("breaches") ?: 0,
            )
        }
    }
}

data class Invite(val token: String, val expiresAt: Instant)

/** What an invited person sees before accepting. */
sealed interface InvitePreview {
    data class Open(
        val friends: List<PreviewFriend>,
        val expiresAt: Instant,
        /** The name Friends will see unless you choose another. */
        val yourDisplayName: String,
    ) : InvitePreview

    /** The code accepting would be refused with. */
    data class Refused(val reason: String) : InvitePreview

    companion object {
        fun fromJson(el: JsonElement): InvitePreview {
            val o = el.obj()
            return when (o.string("outcome")) {
                "accepted" -> Open(
                    friends = o.list("friends").map { f -> f.obj().let { PreviewFriend(it.string("display_name")!!, it.bool("host")) } },
                    expiresAt = o.instant("expires_at")!!,
                    yourDisplayName = o.nonNull("you")!!.obj().string("display_name")!!,
                )
                else -> Refused(o.string("reason") ?: "invite_invalid")
            }
        }
    }
}

data class PreviewFriend(val displayName: String, val host: Boolean)

// --- the Device's cloister calls ----------------------------------------------------------

/** Send a cloister command. Online only: the backend decides. */
suspend fun Device.sendCloister(command: CloisterCommand): CommandOutcome {
    val answer = supabase.postgrest.rpc("command", buildJsonObject { put("cmd", command.toJson()) })
        .decodeAs<JsonObject>()
    return when (answer.string("outcome")) {
        "accepted" -> CommandOutcome.Accepted
        else -> CommandOutcome.Rejected(answer.string("reason") ?: "invalid_command")
    }
}

/** The account's cloister as the backend sees it now. */
suspend fun Device.cloister(): CloisterView =
    CloisterView.fromJson(supabase.postgrest.rpc("cloister_view").decodeAs<JsonElement>())

/** Who is in the cloister [token] opens, or why it can't be joined. */
suspend fun Device.previewInvite(token: String): InvitePreview =
    InvitePreview.fromJson(
        supabase.postgrest.rpc("invite_preview", buildJsonObject { put("token", token) }).decodeAs<JsonElement>(),
    )

// --- reading the backend's JSON -----------------------------------------------------------

private fun JsonElement.obj() = this as? JsonObject ?: throw IllegalStateException("expected an object: $this")
private fun JsonObject.nonNull(key: String) = this[key]?.takeUnless { it is JsonNull }
private fun JsonObject.string(key: String) = (nonNull(key) as? JsonPrimitive)?.content
private fun JsonObject.int(key: String) = (nonNull(key) as? JsonPrimitive)?.intOrNull
private fun JsonObject.bool(key: String) = (nonNull(key) as? JsonPrimitive)?.booleanOrNull ?: false
private fun JsonObject.instant(key: String) = string(key)?.let(::parseInstant)
private fun JsonObject.date(key: String) = string(key)?.let(LocalDate::parse)
private fun JsonObject.list(key: String) = nonNull(key) as? JsonArray ?: JsonArray(emptyList())
