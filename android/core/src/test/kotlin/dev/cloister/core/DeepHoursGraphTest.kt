package dev.cloister.core

import java.io.File
import java.nio.file.Files
import java.time.Instant
import java.time.ZoneOffset
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Deep Hours tile against a Daily Target (#69, ADR 0012): the twin of the desktop's
 * `tests/today.rs` cases for the Today tab and the tally rows, on the same days and times.
 */
class DeepHoursGraphTest {
    private val utc = ZoneOffset.UTC
    private fun t(s: String) = Instant.parse(s)

    @After
    fun backToTheDefault() {
        Clock.hourCycle = HourCycle.Twelve
    }

    /** Workdays Monday to Friday, 09:00 to 17:00 UTC, set the Thursday before, with deep Blocks. */
    private fun day(vararg deep: Pair<String, String>): State {
        val d = RulesEngine.decide(State(), Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "09:00", "17:00", "UTC"), t("2026-01-01T12:00:00Z"))
        assertEquals(Outcome.Accepted, d.outcome)
        return d.state.copy(
            blocks = deep.mapIndexed { i, (from, to) -> Block("b$i", t(from), t(to), emptyList(), deep = true) },
        )
    }

    private fun tile(now: String, target: Int, vararg deep: Pair<String, String>) =
        DeepHoursGraph.tile(day(*deep), t(now), target, utc)

    @Test
    fun theDailyTargetIs4To8HoursKeptOnThisDevice() {
        val file = File(Files.createTempDirectory("daily-target").toFile(), "daily-target.json")
        val target = DailyTarget(file)
        assertEquals(4, target.hours)
        target.set(6)
        assertEquals(6, DailyTarget(file).hours)
        target.set(9)
        assertEquals(8, target.hours)
        target.set(2)
        assertEquals(4, target.hours)
        file.writeText("""{"hours": 30}""")
        assertEquals(8, DailyTarget(file).hours)
        file.writeText("not json")
        assertEquals(4, DailyTarget(file).hours)
    }

    @Test
    fun theTodayTabSaysHowFarTodayIsFromTheTarget() {
        val today = tile("2026-01-07T15:00:00Z", 6, "2026-01-07T09:00:00Z" to "2026-01-07T11:45:00Z").today
        assertEquals("2" to "45", today.hours to today.minutes)
        assertEquals("3h 15m to your 6h target.", today.line)
        assertFalse(today.met)

        val nothing = tile("2026-01-07T10:00:00Z", 6).today
        assertEquals("0" to "00", nothing.hours to nothing.minutes)
        assertEquals("Nothing deep yet. Your target today is 6h.", nothing.line)
    }

    @Test
    fun theTodayTabSaysWhenTheTargetWasMetAndHowMuchMoreSince() {
        val met = tile(
            "2026-01-07T17:30:00Z", 6,
            "2026-01-07T08:00:00Z" to "2026-01-07T11:00:00Z",
            "2026-01-07T12:00:00Z" to "2026-01-07T16:10:00Z",
        ).today
        assertTrue(met.met)
        assertEquals("7" to "10", met.hours to met.minutes)
        assertEquals("Your 6h target, met at 3:00 PM. And 1h 10m more since.", met.line)
        val exactly = tile("2026-01-07T17:30:00Z", 4, "2026-01-07T09:00:00Z" to "2026-01-07T13:00:00Z").today
        assertEquals("Your 4h target, met at 1:00 PM.", exactly.line)
    }

    @Test
    fun theTodayBarHasAnHourSegmentUpToTheTargetOrPastIt() {
        val under = tile("2026-01-07T15:00:00Z", 6, "2026-01-07T09:00:00Z" to "2026-01-07T11:45:00Z").today
        assertEquals(listOf(60, 60, 45, 0, 0, 0), under.segments.map { it.filled })
        assertTrue(under.segments.none { it.pastTarget })
        assertEquals(listOf("0", "1", "2", "3", "4", "5", "6h target"), under.marks.map { it.text })
        assertEquals(listOf(6), under.marks.filter { it.target }.map { it.hour })

        val over = tile("2026-01-07T16:00:00Z", 4, "2026-01-07T09:00:00Z" to "2026-01-07T14:20:00Z").today
        assertEquals(listOf(60, 60, 60, 60, 60, 20), over.segments.map { it.filled })
        assertEquals(listOf(false, false, false, false, true, true), over.segments.map { it.pastTarget })
        assertEquals(listOf("0", "1", "2", "3", "4h target", "5"), over.marks.map { it.text })
    }

    @Test
    fun theWeekIsATallyRowPerDayMarkingTheDaysThatMetTheTarget() {
        val week = tile(
            "2026-01-07T15:00:00Z", 4,
            "2026-01-05T09:00:00Z" to "2026-01-05T13:30:00Z",
            "2026-01-06T09:00:00Z" to "2026-01-06T10:00:00Z",
        ).week
        assertEquals(listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"), week.rows.map { it.label })
        assertEquals(listOf(270L, 60L, 0L, 0L, 0L, 0L, 0L), week.rows.map { it.minutes })
        assertEquals("4.5", week.rows[0].figure)
        assertEquals(listOf(true, false, false, false, false, false, false), week.rows.map { it.targetMet })
        assertTrue(week.rows[2].today)
        assertTrue(week.rows[3].future)
        assertTrue(week.rows[5].restDay)
        assertEquals("5.5", week.figure)
        assertEquals("Deep Hours this week", week.label)
    }

    @Test
    fun theMonthIsARowPerWeekAndTheYearARowPerMonth() {
        val tile = tile(
            "2026-01-14T15:00:00Z", 4,
            "2026-01-02T09:00:00Z" to "2026-01-02T11:00:00Z",
            "2026-01-05T09:00:00Z" to "2026-01-05T13:00:00Z",
            "2026-01-06T09:00:00Z" to "2026-01-06T13:30:00Z",
        )
        assertEquals(listOf("1", "5", "12", "19", "26"), tile.month.rows.map { it.label })
        assertEquals(listOf(120L, 510L, 0L, 0L, 0L), tile.month.rows.map { it.minutes })
        assertEquals(listOf(false, false, true, false, false), tile.month.rows.map { it.today })
        assertTrue(tile.month.rows[3].future)
        assertEquals("5 to 11 Jan · 8.5 Deep Hours · target met on 2 days", tile.month.rows[1].hover)
        assertEquals("Deep Hours in January", tile.month.label)

        val year = tile.year.rows
        assertEquals(12, year.size)
        assertEquals("Jan", year[0].label)
        assertEquals(630L, year[0].minutes)
        assertTrue(year[0].today)
        assertTrue(year[1].future)
        assertEquals("January · 10.5 Deep Hours · target met on 2 days", year[0].hover)
        assertEquals("Deep Hours in 2026", tile.year.label)
    }
}
