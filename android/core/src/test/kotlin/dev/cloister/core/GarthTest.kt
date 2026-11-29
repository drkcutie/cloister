package dev.cloister.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The backend's Garden (`public.garth`, `fixtures/garth`) as the phone reads and shows it, as on the desktop. */
class GarthTest {
    private fun parse(s: String) = Garth.fromJson(Json.parseToJsonElement(s))

    @Test
    fun aGarthIsReadFromTheBackendsAnswer() {
        val garth = parse(
            """{"deep_minutes": 540,
                "pieces": [{"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                           {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00+00:00"}],
                "milestones": [{"streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z"}],
                "this_week": ["milestone_7"]}""",
        )
        assertEquals(540, garth.deepMinutes)
        assertEquals(listOf("flagstone_1", "milestone_7"), garth.pieces.map { it.id })
        assertEquals(Instant.parse("2026-01-13T17:10:00Z"), garth.pieces[1].earnedAt)
        assertEquals(LocalDate.parse("2026-01-13"), garth.milestones.single().date)
        assertEquals(7, garth.milestones.single().streak)
        assertEquals(listOf("milestone_7"), garth.thisWeek)
        assertEquals("no cat key: unnamed and idle", Cat(null, CatPose.Idle), garth.cat)
    }

    @Test
    fun theCatIsReadWithItsNameAndPose() {
        val garth = parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [], "cat": {"name": "Pumpkin", "pose": "away"}}""")
        assertEquals(Cat("Pumpkin", CatPose.Away), garth.cat)
        for ((wire, pose) in listOf("deep" to CatPose.Deep, "asleep" to CatPose.Asleep, "calm" to CatPose.Calm, "idle" to CatPose.Idle)) {
            val g = parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [], "cat": {"name": null, "pose": "$wire"}}""")
            assertEquals(pose, g.cat.pose)
        }
    }

    @Test
    fun aHiddenGarthReadsAsNull() {
        assertNull(Garth.fromJsonOrNull(Json.parseToJsonElement("null")))
    }

    private val grown = parse(
        """{"deep_minutes": 500,
            "pieces": [{"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                       {"id": "herb_bed_1", "earned_at": "2026-01-06T10:00:00Z"},
                       {"id": "climbing_rose_1", "earned_at": "2026-01-12T10:00:00Z"},
                       {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00Z"},
                       {"id": "flagstone_2", "earned_at": "2026-01-13T18:00:00Z"}],
            "milestones": [{"streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z"}],
            "this_week": ["climbing_rose_1", "milestone_7", "flagstone_2"],
            "cat": {"name": "Pumpkin", "pose": "calm"}}""",
    )

    @Test
    fun aPieceIsDrawnByItsKindWhateverItsLap() {
        assertEquals("flagstone", GarthPage.pieceKind("flagstone_2"))
        assertEquals("climbing_rose", GarthPage.pieceKind("climbing_rose_1"))
        assertEquals("milestone", GarthPage.pieceKind("milestone_30"))
        assertEquals("something_new", GarthPage.pieceKind("something_new"))
    }

    @Test
    fun theGarthShowsEveryPieceInTheOrderItWasEarned() {
        val page = GarthPage.of(grown, ZoneOffset.UTC)
        assertEquals(listOf("Flagstone", "Herb bed", "Climbing rose", "A Streak of 7", "Flagstone"), page.pieces.map { it.label })
        assertEquals("climbing_rose", page.pieces[2].kind)
        assertEquals("Mon 12 Jan", page.pieces[2].earned)
        assertEquals(listOf(false, false, false, true, false), page.pieces.map { it.milestone })
        assertEquals(listOf(false, false, true, true, true), page.pieces.map { it.newThisWeek })
        assertEquals("5 pieces from 8h 20m of deep work.", page.summary)
        assertEquals("40m of deep work to the next piece.", page.nextPiece)
        assertEquals("3 pieces this week.", page.thisWeek)
        assertEquals(listOf("A Streak of 7, reached Tue 13 Jan."), page.milestones)
        assertEquals(CatArt.Calm, page.cat.art)
        assertEquals("Pumpkin is settled and calm.", page.cat.description)
    }

    @Test
    fun anEmptyGarthSaysHowItGrowsAndNeverScolds() {
        val page = GarthPage.of(parse("""{"deep_minutes": 45, "pieces": [], "milestones": [], "this_week": []}"""), ZoneOffset.UTC)
        assertEquals("Your Garden grows a piece with every Deep Hour, and never loses one.", page.summary)
        assertEquals("15m of deep work to the next piece.", page.nextPiece)
        assertNull(page.thisWeek)
        assertEquals("Your Cat is wandering the Garden.", page.cat.description)
    }

    @Test
    fun aFriendsSharedGarthIsShownTheSameWayUnderTheirName() {
        val page = GarthPage.ofFriend(parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": []}"""), "Ana", ZoneOffset.UTC)
        assertEquals("Ana's Garden is just beginning.", page.summary)
        assertEquals("Ana's Garden", GarthPage.friendTitle("Ana"))
        assertEquals("Shared by Ana. Only to look at: Gardens are never compared.", GarthPage.friendLine("Ana"))
    }

    @Test
    fun theWeeklyReviewShowsThePiecesTheGarthGainedThisWeek() {
        val garth = parse(
            """{"deep_minutes": 540,
                "pieces": [{"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                           {"id": "olive_tree_1", "earned_at": "2026-01-12T10:00:00Z"},
                           {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00Z"}],
                "milestones": [{"streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z"}],
                "this_week": ["olive_tree_1", "milestone_7"]}""",
        )
        val growth = WeekGrowth.of(garth)
        assertEquals("Your Garden grew by 2 pieces this week.", growth.line)
        assertEquals(listOf("olive_tree" to "Olive tree", "milestone" to "A Streak of 7"), growth.pieces.map { it.kind to it.label })
        assertEquals(listOf(false, true), growth.pieces.map { it.milestone })

        val one = WeekGrowth.of(garth.copy(thisWeek = listOf("olive_tree_1")))
        assertEquals("Your Garden grew by 1 piece this week.", one.line)
        val none = WeekGrowth.of(garth.copy(thisWeek = emptyList()))
        assertEquals("No new pieces this week. Every Deep Hour adds one, and none are ever taken out.", none.line)
        assertEquals(emptyList<WeekGrowth.Piece>(), none.pieces)
    }
}
