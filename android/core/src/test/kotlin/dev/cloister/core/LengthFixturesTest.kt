package dev.cloister.core

import java.io.File
import java.time.Instant
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Dachshund's length ([Review.length]) against the shared scenarios in `fixtures/length`, as the Rust engine runs them. */
class LengthFixturesTest {
    @Test
    fun everyLengthScenarioPasses() {
        val dir = File(System.getProperty("cloister.lengthFixtures") ?: "../../fixtures/length")
        val files = dir.listFiles { f -> f.extension == "json" }.orEmpty().sortedBy { it.name }
        assertTrue("no length fixtures found in $dir", files.isNotEmpty())
        val failures = files.mapNotNull { f ->
            val scenario = Json.parseToJsonElement(f.readText()).jsonObject
            val unknown = scenario.keys - setOf("name", "description", "state", "at", "expect")
            if (unknown.isNotEmpty()) return@mapNotNull "${f.name}: unknown keys $unknown"
            val state = State.fromJson(scenario.getValue("state"))
            val at = Instant.parse(scenario.getValue("at").jsonPrimitive.content)
            val got = Review.length(state, at).toJson()
            val want = scenario.getValue("expect")
            if (got != want) "${f.name}:\n want $want\n  got $got" else null
        }
        assertTrue(failures.joinToString("\n\n"), failures.isEmpty())
    }
}
