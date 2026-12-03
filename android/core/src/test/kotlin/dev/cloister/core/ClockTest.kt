package dev.cloister.core

import java.io.File
import java.nio.file.Files
import java.time.Instant
import java.time.ZoneOffset
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test

/** 12-hour by default ("1:00 PM"); 24-hour ("13:00") when this Device asks for it. As on the desktop. */
class ClockTest {
    private val utc = ZoneOffset.UTC
    private fun t(s: String) = Instant.parse(s)

    @After
    fun backToTheDefault() {
        Clock.hourCycle = HourCycle.Twelve
    }

    @Test
    fun aTimeOfDayIs12HourWithAmOrPm() {
        fun twelve(s: String) = Clock.format(t(s), utc, HourCycle.Twelve)
        assertEquals("1:00 PM", twelve("2026-01-05T13:00:00Z"))
        assertEquals("9:05 AM", twelve("2026-01-05T09:05:00Z"))
        assertEquals("12:30 AM", twelve("2026-01-05T00:30:00Z"))
        assertEquals("12:00 PM", twelve("2026-01-05T12:00:00Z"))
    }

    @Test
    fun aTimeOfDayIs24HourWhenAsked() {
        fun twentyFour(s: String) = Clock.format(t(s), utc, HourCycle.TwentyFour)
        assertEquals("13:00", twentyFour("2026-01-05T13:00:00Z"))
        assertEquals("09:05", twentyFour("2026-01-05T09:05:00Z"))
        assertEquals("00:30", twentyFour("2026-01-05T00:30:00Z"))
    }

    @Test
    fun aMinuteOfTheDayReadsTheSameWay() {
        assertEquals("5:00 PM", Clock.timeOfDay(17 * 60, HourCycle.Twelve))
        assertEquals("09:30", Clock.timeOfDay(9 * 60 + 30, HourCycle.TwentyFour))
        assertEquals("12:00 AM", Clock.timeOfDay(24 * 60, HourCycle.Twelve))
    }

    @Test
    fun everyClockFollowsThisDevicesChoiceAndStartsAt12Hour() {
        val at = t("2026-01-05T13:00:00Z")
        assertEquals("1:00 PM", Clock.clock(at, utc))
        assertEquals("5:30 PM", Clock.hhmmText("17:30"))
        Clock.hourCycle = HourCycle.TwentyFour
        assertEquals("13:00", Clock.clock(at, utc))
        assertEquals("17:30", Clock.hhmmText("17:30"))
        assertEquals("not a time", Clock.hhmmText("not a time"))
    }

    @Test
    fun timesAre12HourUntilThisDeviceAsksFor24Hour() {
        val file = File(Files.createTempDirectory("clock").toFile(), "clock.json")
        val setting = ClockSetting(file)
        assertEquals(HourCycle.Twelve, setting.cycle)
        setting.set(HourCycle.TwentyFour)
        assertEquals(HourCycle.TwentyFour, setting.cycle)
        assertEquals("kept on this Device", HourCycle.TwentyFour, ClockSetting(file).cycle)
        val other = File(Files.createTempDirectory("clock").toFile(), "clock.json")
        assertEquals("another Device keeps its own", HourCycle.Twelve, ClockSetting(other).cycle)
    }

    @Test
    fun anUnreadableClockSettingFallsBackTo12Hour() {
        val file = File(Files.createTempDirectory("clock").toFile(), "clock.json")
        file.writeText("not json")
        assertEquals(HourCycle.Twelve, ClockSetting(file).cycle)
    }
}
