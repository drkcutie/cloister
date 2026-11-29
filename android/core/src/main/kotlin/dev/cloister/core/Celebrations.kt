package dev.cloister.core

import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Celebrations (ADR 0006; the twin of `cloister_app_model::celebrations`): which one, if any,
 * should play now. Four moments earn one: a Deep Session ended (its new piece settles into the
 * Garden), Shutdown complete (the lamps light and the Cat settles), the Weekly Review (a look
 * over the week's new pieces) and a Milestone reached. Each plays at most once on each Device,
 * never while a Block runs, and one owed by work on another Device plays the next time this one
 * opens.
 *
 * The backend keeps no celebration state. What is owed is decided here from the pieces this
 * Device has not celebrated yet, by id, not by earn time, because a Deep Session recorded
 * offline and synced late earns its pieces at an earlier time than pieces already shown.
 */
enum class CelebrationKind { DeepSessionEnded, ShutdownComplete, WeeklyReview, MilestoneReached }

/** Full motion, or a simple fade when the system asks for reduced motion. */
enum class Motion { Full, Fade }

/** A piece a celebration reveals. */
data class RevealedPiece(
    val id: String,
    /** The art key ([GardenPage.pieceKind]). */
    val kind: String,
    /** "Climbing rose", "A Streak of 7". */
    val label: String,
)

data class Celebration(
    val kind: CelebrationKind,
    /** The pieces it reveals, in the order they were earned. */
    val pieces: List<RevealedPiece>,
    /** Shutdown complete: the ritual's date. Weekly Review: the Monday of its week. */
    val day: LocalDate?,
    val motion: Motion,
    /** "A herb bed settles into your Garden." */
    val headline: String,
    /** The warm line under it: "Good, deep work." */
    val words: String,
    /** What TalkBack announces when it starts. */
    val announcement: String,
)

/** What is on screen now. */
data class Moment(
    /** A Block is running: nothing celebrates. */
    val blockRunning: Boolean = false,
    /** A Deep Session waits for its Depth Rating: its celebration comes after. */
    val ratingPending: Boolean = false,
    /** The ritual of this local date was just completed ("Shutdown complete"), here or elsewhere. */
    val ritualCompleted: LocalDate? = null,
    /** The Weekly Review of the week starting this Monday is open. */
    val weeklyReview: LocalDate? = null,
    /** The system asks for reduced motion (animator duration scale 0): celebrations fade. */
    val reduceMotion: Boolean = false,
)

/** This Device's celebrations, recorded in a small JSON file (app-private storage on the phone). */
class Celebrations(private val file: File) {
    /** What this Device has already celebrated. */
    private data class Celebrated(
        val pieces: Set<String> = emptySet(),
        val shutdowns: Set<LocalDate> = emptySet(),
        val weeks: Set<LocalDate> = emptySet(),
    )

    /** None until this Device first sees a Garden. */
    private var celebrated: Celebrated? = read()

    /**
     * The celebration owed now, if any, highest first: a Milestone reached, a Deep Session ended,
     * Shutdown complete, the Weekly Review. The first Garden this Device sees is its starting
     * point: what grew before is not replayed.
     */
    @Synchronized
    fun owed(moment: Moment, garden: Garden): Celebration? {
        // The app and the ritual overlay may each hold one of these: what either played is in the file.
        celebrated = read() ?: celebrated
        val seen = celebrated ?: run {
            celebrated = Celebrated(pieces = garden.pieces.map { it.id }.toSet())
            save()
            return null
        }
        if (moment.blockRunning || moment.ratingPending) return null
        val (milestones, growth) = garden.pieces.filter { it.id !in seen.pieces }
            .map { reveal(it.id, garden) }
            .partition { garden.isMilestone(it.id) }
        val motion = if (moment.reduceMotion) Motion.Fade else Motion.Full
        fun celebration(kind: CelebrationKind, pieces: List<RevealedPiece>, day: LocalDate?): Celebration {
            val (headline, words, announcement) = words(kind, pieces, garden)
            return Celebration(kind, pieces, day, motion, headline, words, announcement)
        }
        // A Milestone outranks a Deep Session ended; the new growth pieces play after it.
        if (milestones.isNotEmpty()) return celebration(CelebrationKind.MilestoneReached, milestones, null)
        if (growth.isNotEmpty()) return celebration(CelebrationKind.DeepSessionEnded, growth, null)
        moment.ritualCompleted?.takeIf { it !in seen.shutdowns }?.let {
            return celebration(CelebrationKind.ShutdownComplete, emptyList(), it)
        }
        moment.weeklyReview?.takeIf { it !in seen.weeks && garden.thisWeek.isNotEmpty() }?.let { monday ->
            return celebration(CelebrationKind.WeeklyReview, garden.thisWeek.map { reveal(it, garden) }, monday)
        }
        return null
    }

    /** [celebration] has played (or was dismissed): it never plays again on this Device. */
    @Synchronized
    fun played(celebration: Celebration) {
        val c = read() ?: celebrated ?: Celebrated()
        val day = celebration.day
        celebrated = c.copy(
            pieces = c.pieces + celebration.pieces.map { it.id },
            shutdowns = if (celebration.kind == CelebrationKind.ShutdownComplete && day != null) c.shutdowns + day else c.shutdowns,
            weeks = if (celebration.kind == CelebrationKind.WeeklyReview && day != null) c.weeks + day else c.weeks,
        )
        save()
    }

    /** The record on disk; null when there is none or it can't be read (a fresh start, nothing replayed). */
    private fun read(): Celebrated? = runCatching {
        if (!file.exists()) return null
        val o = Json.parseToJsonElement(file.readText()).jsonObject
        fun strings(key: String) = (o[key] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }
        Celebrated(
            pieces = strings("pieces").toSet(),
            shutdowns = strings("shutdowns").map(LocalDate::parse).toSet(),
            weeks = strings("weeks").map(LocalDate::parse).toSet(),
        )
    }.getOrNull()

    private fun save() {
        val c = celebrated ?: return
        fun arr(xs: Collection<Any>) = JsonArray(xs.map { JsonPrimitive(it.toString()) }.sortedBy { it.content })
        val text = JsonObject(mapOf("pieces" to arr(c.pieces), "shutdowns" to arr(c.shutdowns), "weeks" to arr(c.weeks))).toString()
        runCatching {
            file.parentFile?.mkdirs()
            val tmp = File(file.path + ".tmp")
            tmp.writeText(text)
            if (!tmp.renameTo(file)) file.writeText(text)
        }
    }

    companion object {
        /**
         * The ritual completed today in [state] (the synced state, so on any Device), as
         * [Moment.ritualCompleted]: one whose date is today's local date, or that was completed
         * today (after midnight, for the evening before). Null otherwise. Played once per date.
         */
        fun ritualCompletedToday(state: State, now: Instant): LocalDate? {
            val zone = ZoneId.of(state.timeZone)
            val today = now.atZone(zone).toLocalDate()
            return state.rituals
                .filter { !it.completedAt.isAfter(now) && (it.date == today || it.completedAt.atZone(zone).toLocalDate() == today) }
                .maxOfOrNull { it.date }
        }

        private fun reveal(id: String, garden: Garden) = RevealedPiece(id, GardenPage.pieceKind(id), GardenPage.label(id, garden))

        /** "a herb bed", "an olive tree", "a Streak of 7". */
        private fun withArticle(label: String): String {
            if (label.isEmpty()) return ""
            if (label.startsWith("A Streak")) return "a" + label.substring(1)
            val article = if (label.first().lowercaseChar() in "aeiou") "an" else "a"
            return "$article ${label.replaceFirstChar { it.lowercase() }}"
        }

        /** "a flagstone", "a flagstone and a herb bed", "a flagstone, a bench and a herb bed". */
        private fun listed(pieces: List<RevealedPiece>): String {
            val names = pieces.map { withArticle(it.label) }
            return when (names.size) {
                0 -> ""
                1 -> names[0]
                else -> names.dropLast(1).joinToString(", ") + " and " + names.last()
            }
        }

        private fun cap(s: String) = s.replaceFirstChar { it.uppercase() }

        private fun words(kind: CelebrationKind, pieces: List<RevealedPiece>, garden: Garden): Triple<String, String, String> {
            val cat = garden.cat.name
            val n = pieces.size
            return when (kind) {
                CelebrationKind.DeepSessionEnded -> Triple(
                    if (n == 1) "${cap(listed(pieces))} settles into your Garden." else "$n new pieces settle into your Garden.",
                    "Good, deep work.",
                    "Deep Session ended. ${cap(listed(pieces))} ${if (n == 1) "was" else "were"} added to your Garden.",
                )
                CelebrationKind.MilestoneReached -> Triple(
                    "${cap(listed(pieces))}.",
                    "A rare piece joins your Garden, and it stays for good.",
                    "Milestone reached: ${listed(pieces)}. A rare piece was added to your Garden.",
                )
                CelebrationKind.ShutdownComplete -> Triple(
                    "Shutdown complete. The lamps are lit.",
                    "${cat ?: "Your Cat"} settles in for the night. Well done today.",
                    "Shutdown complete. The lamps in your Garden are lit and ${cat ?: "your Cat"} settles in.",
                )
                CelebrationKind.WeeklyReview -> Triple(
                    if (n == 1) "Your Garden grew by 1 piece this week." else "Your Garden grew by $n pieces this week.",
                    "A week of deep work, and every piece of it stays.",
                    "Weekly Review. This week your Garden gained ${listed(pieces)}.",
                )
            }
        }
    }
}
