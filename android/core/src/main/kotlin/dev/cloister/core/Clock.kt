package dev.cloister.core

import java.io.File
import java.time.Instant
import java.time.ZoneId
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** How a time of day is written: "1:00 PM" (the default) or "13:00". The twin of `format::HourCycle`. */
enum class HourCycle(val id: String) {
    Twelve("twelve"),
    TwentyFour("twenty_four"),
}

/**
 * Times of day as this Device writes them (the twin of the desktop's `format::clock`). A display
 * choice kept per Device in [ClockSetting], never a rule; every [clock] follows [hourCycle].
 */
object Clock {
    /** The app's choice, set from this Device's [ClockSetting] at start and when it changes. */
    @Volatile
    var hourCycle: HourCycle = HourCycle.Twelve

    /** "1:00 PM" (or "13:00"): [t] in [zone], as this Device writes times. */
    fun clock(t: Instant, zone: ZoneId): String = format(t, zone, hourCycle)

    /** "1:00 PM" or "13:00": [t] in [zone], in [cycle]. */
    fun format(t: Instant, zone: ZoneId, cycle: HourCycle): String {
        val local = t.atZone(zone)
        return timeOfDay(local.hour * 60 + local.minute, cycle)
    }

    /** "5:00 PM" or "17:00": [minute] minutes after midnight, in [cycle]. A day's end (24:00) reads as midnight. */
    fun timeOfDay(minute: Int, cycle: HourCycle): String {
        val m = Math.floorMod(minute, 24 * 60)
        val h = m / 60
        return when (cycle) {
            HourCycle.TwentyFour -> "%02d:%02d".format(h, m % 60)
            HourCycle.Twelve -> "%d:%02d %s".format(if (h % 12 == 0) 12 else h % 12, m % 60, if (h < 12) "AM" else "PM")
        }
    }

    /** A stored "17:30" (Workday Start, Shutdown Time) as this Device writes times; anything else as it is. */
    fun hhmmText(hhmm: String): String {
        val parts = hhmm.trim().split(":")
        val h = parts.getOrNull(0)?.toIntOrNull()
        val m = parts.getOrNull(1)?.takeIf { it.length == 2 }?.toIntOrNull()
        if (parts.size != 2 || h == null || m == null || h !in 0..23 || m !in 0..59) return hhmm
        return timeOfDay(h * 60 + m, hourCycle)
    }
}

/**
 * Whether this Device writes times 12-hour (the default) or 24-hour: a switch on the Workday
 * page, kept per Device in a small JSON file, like the sound switch.
 */
class ClockSetting(private val file: File) {
    var cycle: HourCycle = runCatching {
        val id = Json.parseToJsonElement(file.readText()).jsonObject["hour_cycle"]?.jsonPrimitive?.contentOrNull
        HourCycle.entries.firstOrNull { it.id == id }
    }.getOrNull() ?: HourCycle.Twelve
        private set

    /** The switch on the Workday page: kept on this Device only. */
    fun set(cycle: HourCycle) {
        this.cycle = cycle
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(JsonObject(mapOf("hour_cycle" to JsonPrimitive(cycle.id))).toString())
        }
    }

    /** Make every time the app writes from now on follow this setting. */
    fun apply() {
        Clock.hourCycle = cycle
    }
}
