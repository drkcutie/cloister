package dev.cloister.core

import java.io.File
import java.nio.file.Files
import java.time.Instant
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Celebrations (ADR 0006), as on the desktop: which one, if any, is owed now, from the moment on
 * screen, the backend's Garden (a plain value) and this Device's record of what it already
 * celebrated (a file, as on a real phone).
 */
class CelebrationsTest {
    private fun garden(vararg pieces: Pair<String, String>) = Garden(
        deepMinutes = 60 * pieces.size,
        pieces = pieces.map { (id, at) -> GardenPiece(id, Instant.parse(at)) },
    )

    /** This Device's record, in a fresh directory. */
    private class DeviceDir {
        val file: File = File(Files.createTempDirectory("celebrated").toFile(), "celebrated.json")
        /** The app opening on this Device. */
        fun open() = Celebrations(file)
    }

    private val idle = Moment()
    private val first = "flagstone_1" to "2026-01-05T10:00:00Z"
    private val second = "herb_bed_1" to "2026-01-06T10:00:00Z"
    private fun shutdown(day: String) = Moment(ritualCompleted = LocalDate.parse(day))
    private fun review(monday: String) = Moment(weeklyReview = LocalDate.parse(monday))

    private fun milestoneGarden() = garden(first, second, "milestone_7" to "2026-01-06T17:10:00Z").copy(
        milestones = listOf(Milestone(7, "milestone_7", LocalDate.parse("2026-01-06"), Instant.parse("2026-01-06T17:10:00Z"))),
    )

    @Test
    fun aNewPieceFromADeepSessionSettlesOnceOnThisDevice() {
        val device = DeviceDir()
        val celebrations = device.open()
        assertNull(celebrations.owed(idle, garden(first)))
        val owed = celebrations.owed(idle, garden(first, second))!!
        assertEquals(CelebrationKind.DeepSessionEnded, owed.kind)
        assertEquals(listOf("herb_bed_1"), owed.pieces.map { it.id })
        celebrations.played(owed)
        assertNull(celebrations.owed(idle, garden(first, second)))
        // Reopening the app doesn't play it again.
        assertNull(device.open().owed(idle, garden(first, second)))
    }

    @Test
    fun nothingPlaysWhileABlockIsRunning() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        // A piece earned on another Device mid-Block waits for the Block to end.
        assertNull(celebrations.owed(Moment(blockRunning = true), garden(first, second)))
        assertNull(celebrations.owed(Moment(blockRunning = true, ritualCompleted = LocalDate.parse("2026-01-06")), garden(first, second)))
        assertEquals(CelebrationKind.DeepSessionEnded, celebrations.owed(idle, garden(first, second))?.kind)
    }

    @Test
    fun theDeepSessionCelebrationNeverSkipsTheDepthRating() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        assertNull(celebrations.owed(Moment(ratingPending = true), garden(first, second)))
        assertNotNull(celebrations.owed(idle, garden(first, second)))
    }

    @Test
    fun aPieceGrownOnAnotherDevicePlaysTheNextTimeThisOneOpens() {
        val laptop = DeviceDir()
        val phone = DeviceDir()
        laptop.open().owed(idle, garden(first))
        phone.open().owed(idle, garden(first))
        // The Deep Session ends on the laptop, which celebrates it there.
        val onLaptop = laptop.open()
        onLaptop.played(onLaptop.owed(idle, garden(first, second))!!)
        // The phone opens later: still owed there, once.
        val onPhone = phone.open()
        val owed = onPhone.owed(idle, garden(first, second))!!
        assertEquals(CelebrationKind.DeepSessionEnded, owed.kind)
        assertEquals("herb_bed_1", owed.pieces.single().id)
        onPhone.played(owed)
        assertNull(phone.open().owed(idle, garden(first, second)))
    }

    @Test
    fun theRitualOverlayAndTheAppShareThisDevicesRecord() {
        val device = DeviceDir()
        device.open().owed(idle, garden(first))
        val app = device.open()
        val overlay = device.open()
        overlay.played(overlay.owed(shutdown("2026-01-05"), garden(first))!!)
        assertNull(app.owed(shutdown("2026-01-05"), garden(first)))
    }

    @Test
    fun aDeviceFirstOpeningOnAGrownGardenDoesNotReplayIt() {
        val device = DeviceDir()
        assertNull(device.open().owed(idle, garden(first, second)))
        assertNull(device.open().owed(idle, garden(first, second)))
    }

    @Test
    fun aLateSyncedOfflineSessionIsStillCelebratedThoughEarnedEarlier() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden("flagstone_1" to "2026-01-07T10:00:00Z"))
        val synced = garden("flagstone_1" to "2026-01-06T10:00:00Z", "herb_bed_1" to "2026-01-07T10:00:00Z")
        val owed = celebrations.owed(idle, synced)!!
        assertEquals("herb_bed_1", owed.pieces.single().id)
        assertEquals("Herb bed", owed.pieces.single().label)
        assertEquals("herb_bed", owed.pieces.single().kind)
    }

    @Test
    fun aMilestoneOutranksADeepSessionEndedAndBothPlay() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        val milestone = celebrations.owed(idle, milestoneGarden())!!
        assertEquals(CelebrationKind.MilestoneReached, milestone.kind)
        assertEquals("A Streak of 7", milestone.pieces.single().label)
        celebrations.played(milestone)
        val then = celebrations.owed(idle, milestoneGarden())!!
        assertEquals(CelebrationKind.DeepSessionEnded, then.kind)
        assertEquals("herb_bed_1", then.pieces.single().id)
        celebrations.played(then)
        assertNull(celebrations.owed(idle, milestoneGarden()))
    }

    @Test
    fun shutdownCompleteLightsTheLampsOncePerRitualOnThisDevice() {
        val device = DeviceDir()
        val celebrations = device.open()
        val g = garden(first)
        celebrations.owed(idle, g)
        val owed = celebrations.owed(shutdown("2026-01-05"), g)!!
        assertEquals(CelebrationKind.ShutdownComplete, owed.kind)
        assertEquals(LocalDate.parse("2026-01-05"), owed.day)
        assertEquals(emptyList<RevealedPiece>(), owed.pieces)
        celebrations.played(owed)
        assertNull(celebrations.owed(shutdown("2026-01-05"), g))
        assertNull(device.open().owed(shutdown("2026-01-05"), g))
        // The next day's ritual earns its own.
        assertEquals(CelebrationKind.ShutdownComplete, device.open().owed(shutdown("2026-01-06"), g)?.kind)
    }

    @Test
    fun aMilestoneReachedAtShutdownPlaysBeforeTheLamps() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first, second))
        val firstOwed = celebrations.owed(shutdown("2026-01-06"), milestoneGarden())!!
        assertEquals(CelebrationKind.MilestoneReached, firstOwed.kind)
        celebrations.played(firstOwed)
        assertEquals(CelebrationKind.ShutdownComplete, celebrations.owed(shutdown("2026-01-06"), milestoneGarden())?.kind)
    }

    @Test
    fun theWeeklyReviewLooksOverTheWeeksNewPiecesOncePerWeek() {
        val device = DeviceDir()
        val celebrations = device.open()
        val g = garden(first, second).copy(thisWeek = listOf("flagstone_1", "herb_bed_1"))
        celebrations.owed(idle, g)
        val owed = celebrations.owed(review("2026-01-05"), g)!!
        assertEquals(CelebrationKind.WeeklyReview, owed.kind)
        assertEquals(listOf("Flagstone", "Herb bed"), owed.pieces.map { it.label })
        celebrations.played(owed)
        assertNull(device.open().owed(review("2026-01-05"), g))
        assertNull(device.open().owed(idle, g))
    }

    @Test
    fun aWeekThatGrewNothingHasNoLookBack() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        assertNull(celebrations.owed(review("2026-01-12"), garden(first)))
    }

    @Test
    fun reduceMotionTurnsEveryCelebrationIntoAFade() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        assertEquals(Motion.Full, celebrations.owed(idle, garden(first, second))!!.motion)
        val faded = celebrations.owed(Moment(reduceMotion = true), garden(first, second))!!
        assertEquals(Motion.Fade, faded.motion)
        celebrations.played(faded)
        val lamps = celebrations.owed(Moment(reduceMotion = true, ritualCompleted = LocalDate.parse("2026-01-06")), garden(first, second))!!
        assertEquals(Motion.Fade, lamps.motion)
    }

    @Test
    fun eachCelebrationHasWarmWordsAndTellsTalkBackWhatHappened() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        val piece = celebrations.owed(idle, garden(first, second))!!
        assertEquals("A herb bed settles into your Garden.", piece.headline)
        assertEquals("Good, deep work.", piece.words)
        assertEquals("Deep Session ended. A herb bed was added to your Garden.", piece.announcement)
        celebrations.played(piece)

        var named = milestoneGarden().copy(cat = Cat("Pumpkin"))
        val milestone = celebrations.owed(idle, named)!!
        assertEquals("A Streak of 7.", milestone.headline)
        assertEquals("A rare piece joins your Garden, and it stays for good.", milestone.words)
        assertEquals("Milestone reached: a Streak of 7. A rare piece was added to your Garden.", milestone.announcement)
        celebrations.played(milestone)

        val lamps = celebrations.owed(shutdown("2026-01-06"), named)!!
        assertEquals("Shutdown complete. The lamps are lit.", lamps.headline)
        assertEquals("Pumpkin settles in for the night. Well done today.", lamps.words)
        assertEquals("Shutdown complete. The lamps in your Garden are lit and Pumpkin settles in.", lamps.announcement)
        celebrations.played(lamps)

        named = named.copy(thisWeek = listOf("herb_bed_1", "milestone_7"))
        val week = celebrations.owed(review("2026-01-05"), named)!!
        assertEquals("Your Garden grew by 2 pieces this week.", week.headline)
        assertEquals("Weekly Review. This week your Garden gained a herb bed and a Streak of 7.", week.announcement)
        for (words in listOf(week.headline, week.words)) assertFalse(words, "only" in words || "failed" in words)
    }

    @Test
    fun severalNewPiecesAreListedAndAnOliveTreeTakesAn() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        val owed = celebrations.owed(idle, garden(first, second, "olive_tree_1" to "2026-01-06T11:00:00Z"))!!
        assertEquals("2 new pieces settle into your Garden.", owed.headline)
        assertEquals("Deep Session ended. A herb bed and an olive tree were added to your Garden.", owed.announcement)
    }

    @Test
    fun anUnnamedCatIsYourCat() {
        val celebrations = DeviceDir().open()
        celebrations.owed(idle, garden(first))
        assertEquals("Your Cat settles in for the night. Well done today.", celebrations.owed(shutdown("2026-01-05"), garden(first))!!.words)
    }

    @Test
    fun anUnreadableRecordStartsOverWithoutReplaying() {
        val device = DeviceDir()
        device.file.writeText("not json")
        assertNull(device.open().owed(idle, garden(first, second)))
    }

    @Test
    fun aRitualCompletedOnAnotherDeviceIsTodaysShutdownCompleteOnThisOne() {
        val evening = Instant.parse("2026-01-05T18:00:00Z")
        val laptop = State(timeZone = "Europe/Berlin", rituals = listOf(Ritual(LocalDate.parse("2026-01-05"), Instant.parse("2026-01-05T17:10:00Z"))))
        assertEquals(LocalDate.parse("2026-01-05"), Celebrations.ritualCompletedToday(laptop, evening))
        // Completed after local midnight: still that evening's ritual.
        val late = State(timeZone = "Europe/Berlin", rituals = listOf(Ritual(LocalDate.parse("2026-01-05"), Instant.parse("2026-01-05T23:30:00Z"))))
        assertEquals(LocalDate.parse("2026-01-05"), Celebrations.ritualCompletedToday(late, Instant.parse("2026-01-05T23:45:00Z")))
        // The next day it is history, not a moment.
        assertNull(Celebrations.ritualCompletedToday(laptop, Instant.parse("2026-01-06T12:00:00Z")))
        assertNull(Celebrations.ritualCompletedToday(State(), evening))

        // Played once per date on this phone, from the synced state.
        val phone = DeviceDir().open()
        assertNull(phone.owed(idle, garden(first)))
        val moment = Moment(ritualCompleted = Celebrations.ritualCompletedToday(laptop, evening))
        val owed = phone.owed(moment, garden(first))!!
        assertEquals(CelebrationKind.ShutdownComplete, owed.kind)
        phone.played(owed)
        assertNull(phone.owed(moment, garden(first)))
    }
}
