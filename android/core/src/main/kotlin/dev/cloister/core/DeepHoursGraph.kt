package dev.cloister.core

import java.io.File
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * The Daily Target (ADR 0012): the Deep Hours you aim for in one day, 4 to 8 whole hours. A
 * display preference kept per Device in a small JSON file, like [ClockSetting]: never a rule,
 * never synced. The twin of the desktop's `DailyTarget`.
 */
class DailyTarget(private val file: File) {
    var hours: Int = runCatching {
        Json.parseToJsonElement(file.readText()).jsonObject["hours"]!!.jsonPrimitive.int
    }.getOrNull()?.let(::clamp) ?: HOURS.first
        private set

    /** Kept on this Device, brought into 4 to 8. */
    fun set(hours: Int) {
        this.hours = clamp(hours)
        runCatching {
            file.parentFile?.mkdirs()
            file.writeText(JsonObject(mapOf("hours" to JsonPrimitive(this.hours))).toString())
        }
    }

    companion object {
        val HOURS = 4..8
        private fun clamp(h: Int) = h.coerceIn(HOURS)
    }
}

/**
 * The Deep Hours tile (#69): Today against the Daily Target, then the Week, Month and Year as
 * tally rows. The twin of the desktop's `today/graph.rs`; the same words and the same counting.
 */
object DeepHoursGraph {
    /** One hour of the Today bar: minutes of it worked (0 to 60), and whether it is past the target. */
    data class HourSegment(val filled: Int, val pastTarget: Boolean)

    /** A label under the Today bar: "0", "1", ... "6h target". */
    data class HourMark(val hour: Int, val text: String, val target: Boolean)

    /** The Today tab: the figure's hours and minutes, the line under it, the bar. */
    data class TodayGraph(
        val hours: String,
        val minutes: String,
        val line: String,
        val met: Boolean,
        val segments: List<HourSegment>,
        val marks: List<HourMark>,
    )

    /** A tally row: a day (Week), a week from its first day in the month (Month), a month (Year). */
    data class Row(
        val label: String,
        val minutes: Long,
        val figure: String,
        val today: Boolean,
        val future: Boolean,
        val restDay: Boolean,
        val targetMet: Boolean,
        val hover: String?,
    )

    /** A period: its total ("6"), what it counts ("of 15 Deep Hours this week"), its rows. */
    data class Period(val figure: String, val label: String, val rows: List<Row>)

    data class Tile(val today: TodayGraph, val week: Period, val month: Period, val year: Period)

    private fun local(pattern: String) = DateTimeFormatter.ofPattern(pattern, Locale.ENGLISH)

    /** "4.5": hours to one place, no ".0" (the scoreboard's rounding). */
    fun figure(minutes: Long): String {
        val tenths = (minutes * 10 + 30) / 60
        return if (tenths % 10 == 0L) "${tenths / 10}" else "${tenths / 10}.${tenths % 10}"
    }

    /** "3h 15m", "6h", "45m". */
    fun hoursMinutes(minutes: Long): String = when {
        minutes / 60 == 0L -> "${minutes % 60}m"
        minutes % 60 == 0L -> "${minutes / 60}h"
        else -> "${minutes / 60}h ${minutes % 60}m"
    }

    private fun metOn(days: Int) = if (days == 1) "target met on 1 day" else "target met on $days days"

    /** The tile at [now], times written in [zone], measured against [targetHours] (4 to 8). */
    fun tile(state: State, now: Instant, targetHours: Int, zone: ZoneId): Tile {
        val target = targetHours.coerceIn(DailyTarget.HOURS) * 60L
        val today = now.atZone(Blocklists.zone(state.timeZone) ?: zone).toLocalDate()
        val monday = Review.weekStart(today)
        val jan1 = LocalDate.of(today.year, 1, 1)
        val first = minOf(monday, jan1)
        val last = maxOf(monday.plusDays(6), LocalDate.of(today.year, 12, 31))
        val byDay = Review.deepMinutesByDay(state, first, last, now)
        fun minutes(d: LocalDate) = byDay[(d.toEpochDay() - first.toEpochDay()).toInt()]
        fun met(days: List<LocalDate>) = days.count { !it.isAfter(today) && minutes(it) >= target }
        fun restDay(d: LocalDate) = WorkdaySettings.workday(state, d, now) == Workday.RestDay

        val weekDays = (0L until 7L).map { monday.plusDays(it) }
        val weekTotal = weekDays.sumOf { minutes(it) }
        val week = Period(
            figure = figure(weekTotal),
            label = Review.weeklyTargetAt(state, now)?.let { "of $it Deep Hours this week" } ?: "Deep Hours this week",
            rows = weekDays.map { d ->
                val future = d.isAfter(today)
                val m = if (future) 0L else minutes(d)
                Row(
                    label = d.format(local("EEE")),
                    minutes = m,
                    figure = figure(m),
                    today = d == today,
                    future = future,
                    restDay = restDay(d),
                    targetMet = !future && m >= target,
                    hover = if (future) null else dayHover(d, m, restDay(d)),
                )
            },
        )

        val monthFirst = today.withDayOfMonth(1)
        val monthDays = generateSequence(monthFirst) { it.plusDays(1) }.takeWhile { it.month == today.month }.toList()
        val month = Period(
            figure = figure(monthDays.sumOf { minutes(it) }),
            label = "Deep Hours in ${today.format(local("MMMM"))}",
            rows = monthDays.groupBy { Review.weekStart(it) }.values.map { days ->
                val future = days.first().isAfter(today)
                val total = days.filter { !it.isAfter(today) }.sumOf { minutes(it) }
                Row(
                    label = days.first().dayOfMonth.toString(),
                    minutes = total,
                    figure = figure(total),
                    today = today in days,
                    future = future,
                    restDay = false,
                    targetMet = false,
                    hover = if (future) null else
                        "${days.first().dayOfMonth} to ${days.last().format(local("d MMM"))} · ${figure(total)} Deep Hours · ${metOn(met(days))}",
                )
            },
        )

        val months = (1..12).map { LocalDate.of(today.year, it, 1) }
        fun daysOf(m: LocalDate) = generateSequence(m) { it.plusDays(1) }.takeWhile { it.month == m.month }.toList()
        val year = Period(
            figure = figure(months.sumOf { m -> daysOf(m).sumOf { minutes(it) } }),
            label = "Deep Hours in ${today.year}",
            rows = months.map { m ->
                val future = m.isAfter(today)
                val total = daysOf(m).sumOf { minutes(it) }
                Row(
                    label = m.format(local("MMM")),
                    minutes = total,
                    figure = figure(total),
                    today = m.month == today.month,
                    future = future,
                    restDay = false,
                    targetMet = false,
                    hover = if (future) null else
                        "${m.format(local("MMMM"))} · ${figure(total)} Deep Hours · ${metOn(met(daysOf(m)))}",
                )
            },
        )

        return Tile(todayGraph(state, today, now, target, zone), week, month, year)
    }

    /** "Tue 6 Jan · 1 Deep Hours", "Sat 10 Jan · Rest Day". */
    private fun dayHover(date: LocalDate, minutes: Long, restDay: Boolean): String {
        val day = date.format(local("EEE d MMM"))
        return when {
            restDay && minutes > 0 -> "$day · ${figure(minutes)} Deep Hours · Rest Day"
            restDay -> "$day · Rest Day"
            else -> "$day · ${figure(minutes)} Deep Hours"
        }
    }

    private fun todayGraph(state: State, today: LocalDate, now: Instant, target: Long, zone: ZoneId): TodayGraph {
        fun workedBy(t: Instant) = Review.deepMinutesByDay(state, today, today, t)[0]
        val worked = workedBy(now)
        val line = when {
            worked >= target -> {
                val more = if (worked > target) " And ${hoursMinutes(worked - target)} more since." else ""
                "Your ${hoursMinutes(target)} target, met at ${Clock.clock(metAt(state, today, now, target, ::workedBy), zone)}.$more"
            }
            worked == 0L -> "Nothing deep yet. Your target today is ${hoursMinutes(target)}."
            else -> "${hoursMinutes(target - worked)} to your ${hoursMinutes(target)} target."
        }
        val end = maxOf(worked, target)
        return TodayGraph(
            hours = (worked / 60).toString(),
            minutes = "%02d".format(worked % 60),
            line = line,
            met = worked >= target,
            segments = (0 until (end + 59) / 60).map { h ->
                HourSegment((worked - h * 60).coerceIn(0, 60).toInt(), h * 60 >= target)
            },
            marks = (0..end / 60).map { h ->
                val isTarget = h * 60 == target
                HourMark(h.toInt(), if (isTarget) "${h}h target" else "$h", isTarget)
            },
        )
    }

    /** The first minute of today by which [workedBy] reached [target] (it only grows with time). */
    private fun metAt(state: State, today: LocalDate, now: Instant, target: Long, workedBy: (Instant) -> Long): Instant {
        val from = today.atStartOfDay(Blocklists.zone(state.timeZone) ?: ZoneId.of("UTC")).toInstant()
        var lo = 0L
        var hi = Duration.between(from, now).toMinutes()
        while (lo < hi) {
            val mid = (lo + hi) / 2
            if (workedBy(from.plusSeconds(mid * 60)) >= target) hi = mid else lo = mid + 1
        }
        return from.plusSeconds(lo * 60)
    }
}
