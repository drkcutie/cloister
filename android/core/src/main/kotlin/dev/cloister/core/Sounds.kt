package dev.cloister.core

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * A sound of Cloister's own set (ADR 0006; the twin of `cloister_app_model::Sound`), keyed by
 * [id] so the designed set (#25) drops in by the same keys as the placeholders.
 */
enum class Sound(val id: String) {
    /** A Deep Session ended: its new piece, a stone settling into the Garden. */
    StoneSettles("stone_settles"),
    /** "Shutdown complete": a soft bell as the lamps light. */
    ShutdownBell("shutdown_bell"),
    /** The Weekly Review: a slow look over the week's new pieces. */
    LookBack("look_back"),
    /** A Milestone reached: a larger, rarer chime. */
    MilestoneChime("milestone_chime");

    companion object {
        fun of(kind: CelebrationKind) = when (kind) {
            CelebrationKind.DeepSessionEnded -> StoneSettles
            CelebrationKind.ShutdownComplete -> ShutdownBell
            CelebrationKind.WeeklyReview -> LookBack
            CelebrationKind.MilestoneReached -> MilestoneChime
        }
    }
}

/** Plays a sound (the app's adapter, through the system's sound stream; a fake in tests). */
fun interface SoundOutput {
    fun play(sound: Sound)
}

/**
 * Whether Cloister sounds on this Device, and what each celebration plays. On by default, one
 * switch on the Cat & Garden page, kept per Device in a small JSON file. Nothing sounds while a
 * Block is running.
 */
class Sounds(private val file: File) {
    var isOn: Boolean = runCatching {
        Json.parseToJsonElement(file.readText()).jsonObject["on"]?.jsonPrimitive?.booleanOrNull
    }.getOrNull() ?: true
        private set

    /** The switch on the Cat & Garden page: applies at once, on this Device only. */
    fun setOn(on: Boolean) {
        isOn = on
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(JsonObject(mapOf("on" to JsonPrimitive(on))).toString())
        }
    }

    /** The sound [celebration] plays now, if any: none with sound off or while a Block runs. */
    fun soundFor(celebration: Celebration, moment: Moment): Sound? =
        if (isOn && !moment.blockRunning) Sound.of(celebration.kind) else null

    /** Plays [celebration]'s sound through [output], if it sounds now. Returns what played. */
    fun play(celebration: Celebration, moment: Moment, output: SoundOutput): Sound? =
        soundFor(celebration, moment)?.also(output::play)
}
