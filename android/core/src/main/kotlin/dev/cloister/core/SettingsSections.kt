package dev.cloister.core

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** A setting, on the Settings page that holds it. */
enum class SettingsField {
    Workdays, WorkdayStart, ShutdownTime, TimeZone, DeepHoursTarget, Clock,
    Blocklists, QuitSocialBlock,
    Friends, GardenSharing,
    CatName, Sound,
    Devices, SignIn,
}

/**
 * The five Settings pages (the twin of `cloister_app_model::SettingsSection`), each with a
 * heading and one line saying what it controls.
 */
enum class SettingsSection(val title: String, val line: String, val fields: List<SettingsField>) {
    Workday(
        "Workday",
        "The shape of your day: your Workdays, when they start and end, your weekly Deep Hours, and how this Device writes the time.",
        listOf(SettingsField.Workdays, SettingsField.WorkdayStart, SettingsField.ShutdownTime, SettingsField.TimeZone, SettingsField.DeepHoursTarget, SettingsField.Clock),
    ),
    Blocking(
        "Blocking",
        "What a Block blocks: the Blocklists, and the 30-day Quit-Social Block.",
        listOf(SettingsField.Blocklists, SettingsField.QuitSocialBlock),
    ),
    Cloister(
        "Cloister",
        "Your Friends, and whether they can open your Garden.",
        listOf(SettingsField.Friends, SettingsField.GardenSharing),
    ),
    CatAndGarden(
        "Cat & Garden",
        "Your Cat's name, kept on every Device, and whether Cloister sounds on this one.",
        listOf(SettingsField.CatName, SettingsField.Sound),
    ),
    DevicesAndAccount(
        "Devices & Account",
        "The Devices that enforce your Blocks, and signing in on this one.",
        listOf(SettingsField.Devices, SettingsField.SignIn),
    ),
}

/** What the Settings pages say about changes that wait (tighten now, loosen tomorrow: ADR 0001). */
object SettingsNotes {
    private val DAY = DateTimeFormatter.ofPattern("EEE d MMM", Locale.ENGLISH)
    private val NAMES = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

    /** "Thu 8 Jan", in [zone]. */
    fun day(at: Instant, zone: ZoneId): String = DAY.format(at.atZone(zone))

    /** "tomorrow at 12:00 AM" / "on Wed 7 Jan at 12:00 AM", in [zone], as this Device writes times. */
    fun whenAt(at: Instant, now: Instant, zone: ZoneId): String {
        val date = at.atZone(zone).toLocalDate()
        val clock = Clock.clock(at, zone)
        return if (date == now.atZone(zone).toLocalDate().plusDays(1)) "tomorrow at $clock" else "on ${DAY.format(date)} at $clock"
    }

    /** "Takes effect tomorrow at 12:00 AM." */
    fun takesEffect(at: Instant, now: Instant, zone: ZoneId) = "Takes effect ${whenAt(at, now, zone)}."

    /**
     * What to say next to [field] about loosening it: exactly when a looser value would take
     * effect. Null when nothing about it waits (or nothing is in force yet, so the first value
     * applies at once).
     */
    fun loosening(field: SettingsField, state: State, now: Instant, zone: ZoneId): String? {
        val tomorrow = { whenAt(Blocklists.nextDayBoundary(state, now), now, zone) }
        val settings = WorkdaySettings.settingsAt(state, now) != null
        return when (field) {
            SettingsField.Workdays -> if (settings) "More Workdays take effect ${tomorrow()}." else null
            SettingsField.WorkdayStart -> if (settings) "An earlier Workday Start takes effect ${tomorrow()}." else null
            SettingsField.ShutdownTime -> if (settings) "A later Shutdown Time takes effect ${tomorrow()}." else null
            SettingsField.DeepHoursTarget -> if (Review.weeklyTargetAt(state, now) != null)
                "A lower target takes effect ${whenAt(Review.nextWeekBoundary(state, now), now, zone)}." else null
            SettingsField.Blocklists -> "Removals and switching a category off take effect ${tomorrow()}."
            else -> null
        }
    }

    /** Loosening changes still waiting, with when they take effect. */
    fun pending(state: State, now: Instant, zone: ZoneId): List<String> {
        val lines = mutableListOf<String>()
        val p = state.pendingSettings?.takeIf { it.effectiveAt.isAfter(now) }
        val inForce = WorkdaySettings.settingsAt(state, now)
        if (p != null && inForce != null) {
            val whenText = day(p.effectiveAt, zone)
            val s = p.settings
            if (s.workdays != inForce.workdays) {
                lines += "Workdays ${s.workdays.joinToString(", ") { NAMES[it - 1] }} take effect $whenText."
            }
            if (s.workdayStart != inForce.workdayStart) lines += "Workday Start ${Clock.hhmmText(s.workdayStart)} takes effect $whenText."
            if (s.shutdownTime != inForce.shutdownTime) lines += "Shutdown Time ${Clock.hhmmText(s.shutdownTime)} takes effect $whenText."
        }
        state.pendingWeeklyTarget?.takeIf { it.effectiveAt.isAfter(now) }?.let {
            lines += "A weekly target of ${it.hours} Deep Hours takes effect ${day(it.effectiveAt, zone)}."
        }
        return lines
    }
}
