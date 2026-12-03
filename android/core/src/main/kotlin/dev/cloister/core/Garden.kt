package dev.cloister.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject

/**
 * The signed-in account's own Garden (`public.garden`, `fixtures/garden`; the twin of
 * `cloister_sync::Garden`). The backend derives it from the account's Deep Sessions and Receipts
 * every time it is read, so it is the same on every Device and only ever grows: nothing here
 * works it out.
 */
data class Garden(
    /** Every deep minute ever, counted as the Weekly Review counts them. */
    val deepMinutes: Int = 0,
    /** Growth and Milestone pieces, in the order they were earned. */
    val pieces: List<GardenPiece> = emptyList(),
    /** The Milestones reached, first reached first. */
    val milestones: List<Milestone> = emptyList(),
    /** The ids of the pieces earned this local ISO week, in the order they were earned. */
    val thisWeek: List<String> = emptyList(),
    /** The account's Cat: its name and the pose the backend works out for it now. */
    val cat: Cat = Cat(),
    /** The Dachshund's length as the backend works it out (`fixtures/length`). */
    val length: Length = Length(Review.START_LENGTH_MM, 0),
) {
    fun isMilestone(id: String) = milestones.any { it.piece == id }

    companion object {
        /**
         * The backend's answer. Unknown keys are ignored (the backend may grow fields), unlike the
         * rules engine's strict forms.
         */
        fun fromJson(el: JsonElement): Garden {
            val o = el as? JsonObject ?: throw JsonFormException("garden: expected an object")
            return Fields(o, "garden").run {
                Garden(
                    deepMinutes = long("deep_minutes").toInt(),
                    pieces = objects("pieces") { p ->
                        Fields(p, "garden piece").run { GardenPiece(string("id"), instant("earned_at")) }
                    },
                    milestones = objects("milestones") { m ->
                        Fields(m, "milestone").run {
                            Milestone(long("streak").toInt(), string("piece"), date("date"), instant("earned_at"))
                        }
                    },
                    thisWeek = strings("this_week"),
                    cat = obj("cat") { c ->
                        Fields(c, "cat").run { Cat(stringOrNull("name"), CatPose.of(stringOrNull("pose"))) }
                    } ?: Cat(),
                    length = obj("length") { l ->
                        Fields(l, "length").run { Length(long("mm"), long("today_mm")) }
                    } ?: Length(Review.START_LENGTH_MM, 0),
                )
            }
        }

        /** `public.friend_garden`: null while the Friend doesn't share it with you. */
        fun fromJsonOrNull(el: JsonElement): Garden? = if (el is JsonNull) null else fromJson(el)
    }
}

data class GardenPiece(
    /** `flagstone_1`, `herb_bed_1`... or a Milestone's `milestone_7`: the key for its art. */
    val id: String,
    val earnedAt: Instant,
)

data class Milestone(
    /** The Streak length reached: 7, 30 or 100 Locked In Workdays. */
    val streak: Int,
    /** The id of its piece. */
    val piece: String,
    /** The local date the Streak first reached it. */
    val date: LocalDate,
    val earnedAt: Instant,
)

/** The account's Cat (GLOSSARY "Reward"). */
data class Cat(
    /** Null until you name it. */
    val name: String? = null,
    val pose: CatPose = CatPose.Idle,
)

/**
 * The pose the backend works out from what Cloister recorded, highest priority first: the one pose
 * derivation, for your own Cat in `public.garden()` and each Friend's in the cloister view
 * (`fixtures/receipts/poses.json`). None is negative: after a Fell Off day the Cat is simply away.
 */
enum class CatPose(val wire: String) {
    /** In a Deep Session right now. It says nothing more about the session. */
    Deep("deep"),
    /** A Friend rang their Bell recently. */
    Belled("belled"),
    /** Today's ritual is done, until local midnight. */
    Calm("calm"),
    /** A Rest Day or Evening Lockdown. */
    Asleep("asleep"),
    /** The latest Receipt is Fell Off: out of view, nothing more. */
    Away("away"),
    Idle("idle");

    /** The backend's name for it (the art key's suffix). */
    val key: String get() = wire

    companion object {
        /** A pose this client doesn't know (or none) is idle. */
        fun of(wire: String?) = entries.firstOrNull { it.wire == wire } ?: Idle
    }
}

/** One piece as the Garden screen shows it. */
data class PieceTile(
    val id: String,
    /** The art key ([GardenPage.pieceKind]). */
    val kind: String,
    /** "Climbing rose", "A Streak of 7". */
    val label: String,
    /** "Mon 12 Jan": the day it was earned. */
    val earned: String,
    val milestone: Boolean,
    /** Earned this week (the Weekly Review's growth). */
    val newThisWeek: Boolean,
)

/**
 * The Garden's growth this week, as the Weekly Review shows it (story 23): the pieces earned this
 * local ISO week (`this_week`), in the order they were earned, and a line saying how many.
 */
data class WeekGrowth(
    /** "Your Garden grew by 2 pieces this week." */
    val line: String,
    val pieces: List<Piece>,
) {
    data class Piece(
        val id: String,
        /** The art key ([GardenPage.pieceKind]). */
        val kind: String,
        /** "Olive tree", "A Streak of 7". */
        val label: String,
        val milestone: Boolean,
    )

    companion object {
        fun of(g: Garden): WeekGrowth {
            val pieces = g.thisWeek.map { Piece(it, GardenPage.pieceKind(it), GardenPage.label(it, g), g.isMilestone(it)) }
            val line = when (pieces.size) {
                0 -> "No new pieces this week. Every Deep Hour adds one, and none are ever taken out."
                1 -> "Your Garden grew by 1 piece this week."
                else -> "Your Garden grew by ${pieces.size} pieces this week."
            }
            return WeekGrowth(line, pieces)
        }
    }
}

/** What the Garden screen shows (the twin of `cloister_app_model::GardenPage`). */
data class GardenPage(
    /** In the order they were earned. */
    val pieces: List<PieceTile>,
    /** "5 pieces from 8h 20m of deep work." */
    val summary: String,
    /** "40m of deep work to the next piece." */
    val nextPiece: String,
    /** "3 pieces this week.", or null when nothing has grown this week. */
    val thisWeek: String?,
    /** "A Streak of 7, reached Tue 13 Jan." */
    val milestones: List<String>,
    /** The Cat, living in the Garden, in the pose the backend worked out. */
    val cat: CatView,
) {
    companion object {
        /** Minutes of deep work per growth piece (`fixtures/garden`). */
        const val PIECE_MINUTES = 60

        private val DAY = DateTimeFormatter.ofPattern("EEE d MMM", Locale.ENGLISH)

        /** The art key of piece [id]: its kind, without the lap (`flagstone_2` is a `flagstone`). */
        fun pieceKind(id: String): String {
            val kind = id.substringBeforeLast('_', missingDelimiterValue = "")
            val lap = id.substringAfterLast('_')
            return if (kind.isNotEmpty() && lap.isNotEmpty() && lap.all { it in '0'..'9' }) kind else id
        }

        /** "Climbing rose", or a Milestone's "A Streak of 7". */
        fun label(id: String, garden: Garden): String {
            garden.milestones.firstOrNull { it.piece == id }?.let { return "A Streak of ${it.streak}" }
            return pieceKind(id).replace('_', ' ').replaceFirstChar { it.uppercase() }
        }

        /** "8h 20m", "40m" (the desktop's `format::hours`). */
        fun hours(minutes: Int): String {
            val m = minutes.coerceAtLeast(0)
            return if (m / 60 == 0) "${m}m" else "%dh %02dm".format(m / 60, m % 60)
        }

        private fun count(n: Int) = if (n == 1) "1 piece" else "$n pieces"

        /** Your Garden, in [zone]. */
        fun of(g: Garden, zone: ZoneId): GardenPage {
            val pieces = g.pieces.map { p ->
                PieceTile(
                    id = p.id,
                    kind = pieceKind(p.id),
                    label = label(p.id, g),
                    earned = DAY.format(p.earnedAt.atZone(zone)),
                    milestone = g.isMilestone(p.id),
                    newThisWeek = p.id in g.thisWeek,
                )
            }
            val toNext = PIECE_MINUTES - g.deepMinutes % PIECE_MINUTES
            return GardenPage(
                pieces = pieces,
                summary = if (pieces.isEmpty()) "Your Garden grows a piece with every Deep Hour, and never loses one."
                else "${count(pieces.size)} from ${hours(g.deepMinutes)} of deep work.",
                nextPiece = "${hours(toNext)} of deep work to the next piece.",
                thisWeek = g.thisWeek.takeIf { it.isNotEmpty() }?.let { "${count(it.size)} this week." },
                milestones = g.milestones.map { "A Streak of ${it.streak}, reached ${DAY.format(it.date)}." },
                cat = CatView.of(CatScene.Garden, g.cat),
            )
        }

        /** A Friend's Garden they share, opened from their name: shown alone, only to look at. */
        fun ofFriend(g: Garden, name: String, zone: ZoneId): GardenPage =
            of(g, zone).let { if (it.pieces.isEmpty()) it.copy(summary = "$name's Garden is just beginning.") else it }

        fun friendTitle(name: String) = "$name's Garden"

        fun friendLine(name: String) = "Shared by $name. Only to look at: Gardens are never compared."
    }
}

/** Where the Cat is shown. */
enum class CatScene {
    /** A Deep Session is running. */
    DeepSession,
    /** A Block has just ended (the Depth Rating). */
    Ended,
    /** The Garden screen. */
    Garden,
    /** The Shutdown Ritual overlay at "Shutdown complete". */
    Ritual,
}

/** The art to draw, keyed for the placeholder and the commissioned art alike (`CatArt::key`). */
enum class CatArt(val key: String, val doing: String) {
    /** Asleep in a corner, breathing slowly. */
    AsleepInCorner("asleep_in_corner", "is asleep in the corner"),
    /** Waking and coming over. */
    Waking("waking", "wakes and comes over"),
    /** Curling up for the night. */
    CurledUp("curled_up", "curls up for the night"),
    /** Ears up: a Friend rang the Bell. */
    Belled("belled", "has its ears up: a Friend rang the Bell"),
    Asleep("asleep", "is asleep"),
    Calm("calm", "is settled and calm"),
    /** Out of view. */
    Away("away", "is out exploring"),
    Idle("idle", "is wandering the Garden");

    /** Whether it breathes in a slow loop (sleeping poses). */
    val breathing get() = this == AsleepInCorner || this == Asleep || this == CurledUp
}

/** The Cat as a screen shows it. */
data class CatView(
    /** Its name, or "Your Cat". */
    val name: String,
    val art: CatArt,
    /** What a screen reader says: "Pumpkin is asleep in the corner." */
    val description: String,
) {
    companion object {
        fun of(scene: CatScene, cat: Cat): CatView {
            val art = when (scene) {
                CatScene.DeepSession -> CatArt.AsleepInCorner
                CatScene.Ended -> CatArt.Waking
                CatScene.Ritual -> CatArt.CurledUp
                CatScene.Garden -> when (cat.pose) {
                    CatPose.Deep -> CatArt.AsleepInCorner
                    CatPose.Belled -> CatArt.Belled
                    CatPose.Asleep -> CatArt.Asleep
                    CatPose.Calm -> CatArt.Calm
                    CatPose.Away -> CatArt.Away
                    CatPose.Idle -> CatArt.Idle
                }
            }
            val name = cat.name ?: "Your Cat"
            return CatView(name, art, "$name ${art.doing}.")
        }
    }
}

/** Naming the Cat, in onboarding (a step you can skip) and on the Cat & Garden page. */
sealed interface CatName {
    /** What to send: the trimmed name, or null to clear it. */
    data class Valid(val name: String?) : CatName
    data object TooLong : CatName

    companion object {
        /** The longest name the backend keeps. */
        const val MAX = 40
        const val TOO_LONG = "A Cat's name is at most 40 characters."
        const val OFFLINE = "The backend can't be reached. Your Cat's name stays as it was."

        fun check(typed: String): CatName {
            val name = typed.trim()
            if (name.codePointCount(0, name.length) > MAX) return TooLong
            return Valid(name.ifEmpty { null })
        }

        fun recorded(name: String?) = if (name != null) "Your Cat is called $name." else "Your Cat has no name for now."
    }
}
