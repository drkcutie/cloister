package dev.cloister.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The backend's Garden (`public.garden`, `fixtures/garden`) as the phone reads and shows it, as on the desktop. */
class GardenTest {
    private fun parse(s: String) = Garden.fromJson(Json.parseToJsonElement(s))

    @Test
    fun aGardenIsReadFromTheBackendsAnswer() {
        val garden = parse(
            """{"deep_minutes": 540,
                "pieces": [{"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                           {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00+00:00"}],
                "milestones": [{"streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z"}],
                "this_week": ["milestone_7"]}""",
        )
        assertEquals(540, garden.deepMinutes)
        assertEquals(listOf("flagstone_1", "milestone_7"), garden.pieces.map { it.id })
        assertEquals(Instant.parse("2026-01-13T17:10:00Z"), garden.pieces[1].earnedAt)
        assertEquals(LocalDate.parse("2026-01-13"), garden.milestones.single().date)
        assertEquals(7, garden.milestones.single().streak)
        assertEquals(listOf("milestone_7"), garden.thisWeek)
        assertEquals("no cat key: unnamed and idle", Cat(null, CatPose.Idle), garden.cat)
    }

    @Test
    fun theCatIsReadWithItsNameAndPose() {
        val garden = parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [], "cat": {"name": "Pumpkin", "pose": "away"}}""")
        assertEquals(Cat("Pumpkin", CatPose.Away), garden.cat)
        for ((wire, pose) in listOf("deep" to CatPose.Deep, "asleep" to CatPose.Asleep, "calm" to CatPose.Calm, "idle" to CatPose.Idle)) {
            val g = parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": [], "cat": {"name": null, "pose": "$wire"}}""")
            assertEquals(pose, g.cat.pose)
        }
    }

    @Test
    fun theDachshundsLengthIsReadFromTheBackendsAnswer() {
        val garden = parse("""{"deep_minutes": 228, "pieces": [], "milestones": [], "this_week": [], "length": {"mm": 338, "today_mm": 15}}""")
        assertEquals(Length(mm = 338, todayMm = 15), garden.length)
        val older = parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": []}""")
        assertEquals("no length key: 30 cm, nothing today", Length(mm = 300, todayMm = 0), older.length)
    }

    @Test
    fun aHiddenGardenReadsAsNull() {
        assertNull(Garden.fromJsonOrNull(Json.parseToJsonElement("null")))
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
        assertEquals("flagstone", GardenPage.pieceKind("flagstone_2"))
        assertEquals("climbing_rose", GardenPage.pieceKind("climbing_rose_1"))
        assertEquals("milestone", GardenPage.pieceKind("milestone_30"))
        assertEquals("something_new", GardenPage.pieceKind("something_new"))
    }

    @Test
    fun theGardenShowsEveryPieceInTheOrderItWasEarned() {
        val page = GardenPage.of(grown, ZoneOffset.UTC)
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
    fun anEmptyGardenSaysHowItGrowsAndNeverScolds() {
        val page = GardenPage.of(parse("""{"deep_minutes": 45, "pieces": [], "milestones": [], "this_week": []}"""), ZoneOffset.UTC)
        assertEquals("Your Garden grows a piece with every Deep Hour, and never loses one.", page.summary)
        assertEquals("15m of deep work to the next piece.", page.nextPiece)
        assertNull(page.thisWeek)
        assertEquals("Your Cat is wandering the Garden.", page.cat.description)
    }

    @Test
    fun aFriendsSharedGardenIsShownTheSameWayUnderTheirName() {
        val page = GardenPage.ofFriend(parse("""{"deep_minutes": 0, "pieces": [], "milestones": [], "this_week": []}"""), "Ana", ZoneOffset.UTC)
        assertEquals("Ana's Garden is just beginning.", page.summary)
        assertEquals("Ana's Garden", GardenPage.friendTitle("Ana"))
        assertEquals("Shared by Ana. Only to look at: Gardens are never compared.", GardenPage.friendLine("Ana"))
    }

    @Test
    fun theWeeklyReviewShowsThePiecesTheGardenGainedThisWeek() {
        val garden = parse(
            """{"deep_minutes": 540,
                "pieces": [{"id": "flagstone_1", "earned_at": "2026-01-05T10:00:00Z"},
                           {"id": "olive_tree_1", "earned_at": "2026-01-12T10:00:00Z"},
                           {"id": "milestone_7", "earned_at": "2026-01-13T17:10:00Z"}],
                "milestones": [{"streak": 7, "piece": "milestone_7", "date": "2026-01-13", "earned_at": "2026-01-13T17:10:00Z"}],
                "this_week": ["olive_tree_1", "milestone_7"]}""",
        )
        val growth = WeekGrowth.of(garden)
        assertEquals("Your Garden grew by 2 pieces this week.", growth.line)
        assertEquals(listOf("olive_tree" to "Olive tree", "milestone" to "A Streak of 7"), growth.pieces.map { it.kind to it.label })
        assertEquals(listOf(false, true), growth.pieces.map { it.milestone })

        val one = WeekGrowth.of(garden.copy(thisWeek = listOf("olive_tree_1")))
        assertEquals("Your Garden grew by 1 piece this week.", one.line)
        val none = WeekGrowth.of(garden.copy(thisWeek = emptyList()))
        assertEquals("No new pieces this week. Every Deep Hour adds one, and none are ever taken out.", none.line)
        assertEquals(emptyList<WeekGrowth.Piece>(), none.pieces)
    }
}
