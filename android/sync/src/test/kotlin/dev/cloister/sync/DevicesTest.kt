package dev.cloister.sync

import java.time.Instant
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

/** The Devices & Account page's Devices, as the desktop's Devices screen shows them. */
class DevicesTest {
    @Test
    fun eachDeviceHasAStatusWordAndThisPhoneIsMarked() {
        val rows = Json.parseToJsonElement(
            """[{"id": "mac", "name": "Studio", "platform": "macos", "enforcing": true, "last_seen_at": "2026-01-05T09:59:30Z", "hardcore": false},
                {"id": "phone", "name": "Pixel", "platform": "android", "enforcing": true, "last_seen_at": "2026-01-05T09:59:50Z", "hardcore": true},
                {"id": "old", "name": "Laptop", "platform": "windows", "enforcing": true, "last_seen_at": "2026-01-05T09:58:00Z"}]""",
        )
        val now = Instant.parse("2026-01-05T10:00:00Z")
        assertEquals(
            listOf(
                DeviceSummary("Studio", "macOS", "Enforcing", enforcing = true, thisDevice = false, lastSeenAt = Instant.parse("2026-01-05T09:59:30Z")),
                DeviceSummary("Pixel", "Android", "Enforcing with Hardcore Mode", enforcing = true, thisDevice = true, lastSeenAt = Instant.parse("2026-01-05T09:59:50Z")),
                DeviceSummary("Laptop", "Windows", "Offline", enforcing = false, thisDevice = false, lastSeenAt = Instant.parse("2026-01-05T09:58:00Z")),
            ),
            DeviceSummary.fromRows(rows, thisDevice = "phone", now = now),
        )
    }
}
