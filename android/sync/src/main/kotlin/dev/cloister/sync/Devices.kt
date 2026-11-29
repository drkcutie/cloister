package dev.cloister.sync

import dev.cloister.core.parseInstant
import io.github.jan.supabase.postgrest.from
import io.github.jan.supabase.postgrest.query.Columns
import io.github.jan.supabase.postgrest.query.Order
import java.time.Duration
import java.time.Instant
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** One Device on the account, as the Devices & Account page shows it (the desktop's `DeviceRow`). */
data class DeviceSummary(
    val name: String,
    /** "macOS", "Windows", "Linux" or "Android". */
    val platform: String,
    /** "Enforcing", "Enforcing with Hardcore Mode" or "Offline": a word beside a square. */
    val status: String,
    val enforcing: Boolean,
    val thisDevice: Boolean,
    val lastSeenAt: Instant,
) {
    companion object {
        /** A Device that hasn't reported for this long is shown offline (`cloister_sync::STALE_AFTER`). */
        val STALE_AFTER: Duration = Duration.ofSeconds(90)

        private fun platform(p: String) = when (p) {
            "macos" -> "macOS"
            "windows" -> "Windows"
            "linux" -> "Linux"
            "android" -> "Android"
            else -> p
        }

        /** `devices` rows, oldest first, with [thisDevice]'s id and server time [now]. */
        fun fromRows(rows: JsonElement, thisDevice: String, now: Instant): List<DeviceSummary> =
            (rows as? JsonArray).orEmpty().map {
                val o = it.jsonObject
                val seen = parseInstant(o.getValue("last_seen_at").jsonPrimitive.content)
                val enforcing = o["enforcing"]?.jsonPrimitive?.booleanOrNull == true && Duration.between(seen, now) <= STALE_AFTER
                val hardcore = o["hardcore"]?.jsonPrimitive?.booleanOrNull == true
                DeviceSummary(
                    name = o.getValue("name").jsonPrimitive.content,
                    platform = platform(o.getValue("platform").jsonPrimitive.content),
                    status = if (!enforcing) "Offline" else if (hardcore) "Enforcing with Hardcore Mode" else "Enforcing",
                    enforcing = enforcing,
                    thisDevice = o.getValue("id").jsonPrimitive.content == thisDevice,
                    lastSeenAt = seen,
                )
            }
    }
}

/** Every Device on the account with its status, oldest first. */
suspend fun Device.devices(): List<DeviceSummary> {
    val rows = supabase.from("devices").select(Columns.list("id", "name", "platform", "enforcing", "last_seen_at", "hardcore")) {
        order("created_at", Order.ASCENDING)
        order("id", Order.ASCENDING)
    }.decodeAs<JsonElement>()
    return DeviceSummary.fromRows(rows, mirror.deviceId, serverTime())
}
