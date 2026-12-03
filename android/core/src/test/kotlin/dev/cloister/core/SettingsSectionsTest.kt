package dev.cloister.core

import java.time.Instant
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Settings in five sections, as on the desktop, each saying when a looser change takes effect. */
class SettingsSectionsTest {
    private val utc = ZoneOffset.UTC
    private fun t(s: String) = Instant.parse(s)

    private fun decide(state: State, command: Command, at: String): State {
        val d = RulesEngine.decide(state, command, t(at))
        assertEquals(Outcome.Accepted, d.outcome)
        return d.state
    }

    @Test
    fun settingsComeInSectionsEachWithAHeadingALineAndItsOwnFields() {
        assertEquals(
            listOf(
                "Workday" to listOf(SettingsField.Workdays, SettingsField.WorkdayStart, SettingsField.ShutdownTime, SettingsField.TimeZone, SettingsField.DeepHoursTarget, SettingsField.Clock),
                "Blocking" to listOf(SettingsField.Blocklists, SettingsField.QuitSocialBlock),
                "Cloister" to listOf(SettingsField.Friends, SettingsField.GardenSharing),
                "Cat & Garden" to listOf(SettingsField.CatName, SettingsField.Sound),
                "Devices & Account" to listOf(SettingsField.Devices, SettingsField.SignIn),
            ),
            SettingsSection.entries.map { it.title to it.fields },
        )
        assertEquals(
            "The shape of your day: your Workdays, when they start and end, your weekly Deep Hours, and how this Device writes the time.",
            SettingsSection.Workday.line,
        )
        for (s in SettingsSection.entries) assertTrue("one sentence: ${s.line}", s.line.endsWith('.') && ". " !in s.line)
    }

    @Test
    fun nextToEveryLooseningChangeThePageSaysExactlyWhenItTakesEffect() {
        // Wednesday. Before any settings, everything applies at once: nothing to say.
        val now = "2026-01-07T10:00:00Z"
        var state = State(timeZone = "UTC")
        assertNull(SettingsNotes.loosening(SettingsField.Workdays, state, t(now), utc))
        assertNull(SettingsNotes.loosening(SettingsField.DeepHoursTarget, state, t(now), utc))

        state = decide(state, Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "09:00", "17:00", "UTC"), now)
        state = decide(state, Command.SetWeeklyTarget(20), now)
        fun note(f: SettingsField) = SettingsNotes.loosening(f, state, t(now), utc)
        assertEquals("More Workdays take effect tomorrow at 12:00 AM.", note(SettingsField.Workdays))
        assertEquals("An earlier Workday Start takes effect tomorrow at 12:00 AM.", note(SettingsField.WorkdayStart))
        assertEquals("A later Shutdown Time takes effect tomorrow at 12:00 AM.", note(SettingsField.ShutdownTime))
        assertEquals("A lower target takes effect on Mon 12 Jan at 12:00 AM.", note(SettingsField.DeepHoursTarget))
        assertEquals("Removals and switching a category off take effect tomorrow at 12:00 AM.", note(SettingsField.Blocklists))
        for (f in listOf(SettingsField.TimeZone, SettingsField.Clock, SettingsField.QuitSocialBlock, SettingsField.Devices, SettingsField.SignIn)) {
            assertNull(f.name, note(f))
        }
    }

    @Test
    fun loosenedSettingsWaitAndAreListedWithWhenTheyTakeEffect() {
        val now = "2026-01-07T10:00:00Z"
        var state = decide(State(), Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "09:00", "17:00", "UTC"), now)
        state = decide(state, Command.SetWeeklyTarget(20), now)
        assertEquals(emptyList<String>(), SettingsNotes.pending(state, t(now), utc))
        state = decide(state, Command.ChangeSettings(listOf(1, 2, 3, 4, 5, 6), "08:00", "18:00"), now)
        state = decide(state, Command.SetWeeklyTarget(15), now)
        assertEquals(
            listOf(
                "Workdays Mon, Tue, Wed, Thu, Fri, Sat take effect Thu 8 Jan.",
                "Workday Start 8:00 AM takes effect Thu 8 Jan.",
                "Shutdown Time 6:00 PM takes effect Thu 8 Jan.",
                "A weekly target of 15 Deep Hours takes effect Mon 12 Jan.",
            ),
            SettingsNotes.pending(state, t(now), utc),
        )
    }

    @Test
    fun theWorkdayPageOpensOnTheLatestRequestAndKeepsTheTimeZoneOnceSet() {
        val now = "2026-01-07T10:00:00Z"
        val fresh = WorkdaysForm.open(State(), t(now), deviceZone = "Europe/Amsterdam")
        assertEquals(Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "09:00", "17:00", "Europe/Amsterdam"), fresh.command().getOrThrow())

        var state = decide(State(), Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "09:00", "17:00", "UTC"), now)
        state = decide(state, Command.ChangeSettings(listOf(1, 2, 3, 4, 5), "08:00", "17:00"), now)
        val form = WorkdaysForm.open(state, t(now), deviceZone = "Europe/Amsterdam")
        assertEquals("the pending request", "08:00", form.workdayStart)
        assertEquals("the account's time zone, which can't change", "UTC", form.timeZone)
        assertFalse(form.changed(state, t(now)))
        assertTrue(form.copy(shutdownTime = "16:00").changed(state, t(now)))
    }
}
