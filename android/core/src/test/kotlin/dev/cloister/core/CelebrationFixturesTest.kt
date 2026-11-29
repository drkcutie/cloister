package dev.cloister.core

import java.io.File
import java.nio.file.Files
import java.time.LocalDate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The shared celebration scenarios in `fixtures/celebrations` (fixtures/README.md) against core
 * [Celebrations], as the desktop app model runs them: which celebration is owed on each Device at
 * each step, and its copy.
 */
class CelebrationFixturesTest {
    private val kinds = mapOf(
        CelebrationKind.DeepSessionEnded to "deep_session_ended",
        CelebrationKind.ShutdownComplete to "shutdown_complete",
        CelebrationKind.WeeklyReview to "weekly_review",
        CelebrationKind.MilestoneReached to "milestone_reached",
    )

    private fun JsonObject.flag(key: String) = this[key]?.jsonPrimitive?.booleanOrNull ?: false
    private fun JsonObject.date(key: String) =
        this[key]?.takeIf { it !is JsonNull }?.let { LocalDate.parse(it.jsonPrimitive.content) }

    private fun moment(el: JsonElement?): Moment {
        val m = el?.jsonObject ?: JsonObject(emptyMap())
        val unknown = m.keys - setOf("block_running", "rating_pending", "ritual_completed", "weekly_review", "reduce_motion")
        require(unknown.isEmpty()) { "moment: unknown keys $unknown" }
        return Moment(
            blockRunning = m.flag("block_running"),
            ratingPending = m.flag("rating_pending"),
            ritualCompleted = m.date("ritual_completed"),
            weeklyReview = m.date("weekly_review"),
            reduceMotion = m.flag("reduce_motion"),
        )
    }

    /** The keys `want` holds, compared exactly (`kind` and `pieces` always). */
    private fun check(got: Celebration, want: JsonObject): String? {
        val unknown = want.keys - setOf("kind", "pieces", "day", "motion", "headline", "words", "announcement")
        if (unknown.isNotEmpty()) return "owed: unknown keys $unknown"
        val actual = mapOf(
            "kind" to kinds.getValue(got.kind),
            "day" to got.day?.toString(),
            "motion" to if (got.motion == Motion.Fade) "fade" else "full",
            "headline" to got.headline,
            "words" to got.words,
            "announcement" to got.announcement,
        )
        val ids = got.pieces.map { it.id }
        val wantIds = want.getValue("pieces").jsonArray.map { it.jsonPrimitive.content }
        if (ids != wantIds) return "pieces: want $wantIds, got $ids"
        for ((key, value) in actual) {
            val w = want[key] ?: if (key == "kind") return "owed: no kind" else continue
            val wv = if (w is JsonNull) null else w.jsonPrimitive.content
            if (wv != value) return "$key: want $wv, got $value"
        }
        return null
    }

    private fun run(f: File): String? {
        val scenario = Json.parseToJsonElement(f.readText()).jsonObject
        val unknown = scenario.keys - setOf("name", "description", "steps")
        if (unknown.isNotEmpty()) return "${f.name}: unknown keys $unknown"
        val name = scenario.getValue("name").jsonPrimitive.content
        val dir = Files.createTempDirectory("celebrations").toFile()
        val devices = mutableMapOf<String, Celebrations>()
        var garden: Garden? = null
        (scenario.getValue("steps") as JsonArray).forEachIndexed { i, el ->
            val step = el.jsonObject
            fun at(msg: String) = "$name step $i: $msg"
            val stepUnknown = step.keys - setOf("device", "reopen", "moment", "garden", "owed", "play")
            if (stepUnknown.isNotEmpty()) return at("unknown keys $stepUnknown")
            step["garden"]?.let { garden = Garden.fromJson(it) }
            val g = garden ?: return at("no Garden read yet")
            val device = step["device"]?.jsonPrimitive?.content ?: "this"
            if (step.flag("reopen")) devices.remove(device)
            val celebrations = devices.getOrPut(device) { Celebrations(File(dir, "$device.json")) }
            val got = celebrations.owed(moment(step["moment"]), g)
            val want = step["owed"]?.takeIf { it !is JsonNull }?.jsonObject
            when {
                want == null && got != null -> return at("want nothing, got $got")
                want != null && got == null -> return at("want ${want["kind"]}, got nothing")
                want != null && got != null -> check(got, want)?.let { return at(it) }
            }
            val play = step["play"]?.jsonPrimitive?.booleanOrNull ?: true
            if (got != null && play) celebrations.played(got)
        }
        return null
    }

    @Test
    fun everyCelebrationScenarioPasses() {
        val dir = File(System.getProperty("cloister.celebrationFixtures") ?: "../../fixtures/celebrations")
        val files = dir.listFiles { f -> f.extension == "json" }.orEmpty().sortedBy { it.name }
        assertTrue("no celebration fixtures found in $dir", files.isNotEmpty())
        val failures = files.mapNotNull { run(it) }
        assertTrue(failures.joinToString("\n\n"), failures.isEmpty())
    }
}
