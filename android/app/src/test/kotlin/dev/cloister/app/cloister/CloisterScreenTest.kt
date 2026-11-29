package dev.cloister.app.cloister

import dev.cloister.sync.Bell
import dev.cloister.sync.CloisterCommand
import dev.cloister.sync.CloisterInfo
import dev.cloister.sync.CloisterView
import dev.cloister.sync.CommandOutcome
import dev.cloister.sync.Friend
import dev.cloister.sync.Invite
import dev.cloister.sync.InvitePreview
import dev.cloister.sync.Pose
import dev.cloister.sync.PreviewFriend
import dev.cloister.sync.Receipt
import dev.cloister.sync.ReceiptRitual
import dev.cloister.sync.Verdict
import dev.cloister.sync.WeekFigures
import java.io.IOException
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The cloister screens turn the backend's view into rows and its refusals into calm copy. */
class CloisterScreenTest {
    private val utc = ZoneId.of("UTC")
    private val t = Instant.parse("2026-01-05T09:00:00Z")
    private val token = "0123456789abcdef0123456789abcdef"

    private fun friend(name: String, you: Boolean = false, host: Boolean = false, vararg receipts: Receipt, youRang: List<LocalDate> = emptyList()) =
        Friend(
            account = "id-$name", displayName = name, host = host, you = you, joinedAt = t,
            streak = 3, receipts = receipts.toList(), pose = Pose.Belled, youRang = youRang,
            week = WeekFigures(LocalDate.parse("2026-01-05"), 2, 5, 1, 0, 3),
        )

    private val fellOff = Receipt(
        LocalDate.parse("2026-01-09"), restDay = false, verdict = Verdict.FellOff, line = "fell_off_1",
        deepMinutes = 79, plannedDeepMinutes = 100, ritual = ReceiptRitual.Missed, shutdownDelay = true,
    )
    private val restDay = Receipt(LocalDate.parse("2026-01-10"), restDay = true)
    private val nothingPlanned = Receipt(
        LocalDate.parse("2026-01-08"), restDay = false, verdict = Verdict.FellOff, line = "fell_off_x",
        deepMinutes = 30, plannedDeepMinutes = 0, ritual = ReceiptRitual.Completed,
    )

    private fun inside(vararg friends: Friend) =
        CloisterView(CloisterInfo("c1", t, friends.toList(), listOf(Invite(token, Instant.parse("2026-01-12T09:00:00Z")))))

    private class Fake(var view: CloisterView = CloisterView()) : CloisterAccount {
        val sent = mutableListOf<CloisterCommand>()
        var answer: CommandOutcome = CommandOutcome.Accepted
        var preview: InvitePreview = InvitePreview.Refused("invite_invalid")
        var online = true
        var afterSend: CloisterView? = null

        override suspend fun send(command: CloisterCommand): CommandOutcome {
            if (!online) throw IOException("offline")
            sent += command
            if (answer == CommandOutcome.Accepted) afterSend?.let { view = it }
            return answer
        }
        override suspend fun view(): CloisterView = if (online) view else throw IOException("offline")
        override suspend fun preview(token: String): InvitePreview = if (online) preview else throw IOException("offline")
    }

    @Test
    fun anInviteCodeIsFoundInALinkOrAPastedCode() {
        assertEquals(token, parseInvite("cloister://join/$token"))
        assertEquals(token, parseInvite("  ${token.uppercase()} "))
        assertEquals(token, parseInvite("https://cloister.dev/join#$token"))
        assertEquals(token, parseInvite("cloister://join?token=$token"))
        assertNull(parseInvite("cloister://join/1234"))
        assertNull(parseInvite("hello"))
    }

    @Test
    fun theCloisterListsEachFriendWithTheirCatStreakAndLatestReceipt() = runBlocking {
        val screen = CloisterScreen(utc)
        screen.refresh(Fake(inside(friend("Ada", you = true, host = true), friend("Ben", false, false, restDay, fellOff))))
        val page = screen.page() as CloisterPage.Inside
        assertEquals("2 of 8 Friends", page.count)
        assertTrue(page.youAreHost)
        val (ada, ben) = page.friends
        assertEquals(listOf("Host", "You"), ada.tags)
        assertEquals(false, ada.removable)
        assertEquals(true, ben.removable)
        assertEquals("Streak 3", ben.streak)
        assertEquals("cat-belled", ben.cat.art)
        assertEquals("Ben's Cat: ears up, someone rang the Bell", ben.cat.caption)
        assertNull(ada.latest)
        assertEquals(ReceiptVerdict.RestDay, ben.latest?.verdict)
        assertNull("a Rest Day has no verdict, so no line", ben.latest?.line)
        assertEquals("Sat 10 Jan", ben.latest?.date)
        assertEquals(2, ben.history.size)
        assertEquals("cloister://join/$token", page.invite?.link)
        assertEquals("Open until Mon 12 Jan at 09:00.", page.invite?.expires)
    }

    @Test
    fun aFriendsCatShowsByItsName() = runBlocking {
        val screen = CloisterScreen(utc)
        screen.refresh(Fake(inside(friend("Ada", you = true), friend("Ben").copy(catName = "Pumpkin"))))
        val (ada, ben) = (screen.page() as CloisterPage.Inside).friends
        assertEquals("Pumpkin", ben.cat.name)
        assertEquals("Ben's Cat, Pumpkin: ears up, someone rang the Bell", ben.cat.caption)
        assertNull("unnamed", ada.cat.name)
        assertEquals("Ada's Cat: ears up, someone rang the Bell", ada.cat.caption)
    }

    @Test
    fun aFriendsNameOpensTheirGardenOnlyWhileTheyShareIt() = runBlocking {
        val screen = CloisterScreen(utc)
        screen.refresh(Fake(inside(friend("Ada", you = true), friend("Ben"), friend("Cy"))))
        // Ada shares too, but her own name never opens a Friend's Garden.
        screen.setSharing(setOf("id-Ada", "id-Ben"))
        val (ada, ben, cy) = (screen.page() as CloisterPage.Inside).friends
        assertEquals(false, ada.opensGarden)
        assertEquals(true, ben.opensGarden)
        assertEquals(false, cy.opensGarden)
        screen.setSharing(emptySet())
        assertEquals(false, (screen.page() as CloisterPage.Inside).friends[1].opensGarden)
    }

    @Test
    fun aReceiptShowsDeepMinutesAgainstThePlanTheRitualAndTheShutdownDelay() {
        val row = receiptRow(fellOff)
        assertEquals("Fell Off", row.verdict.label)
        assertEquals("A slack day. It happens.", row.line)
        assertEquals(listOf("1h 19m of 1h 40m deep", "Missed Ritual", "Used the Shutdown Delay"), row.details)
        val zero = receiptRow(nothingPlanned)
        assertEquals(listOf("30m deep, nothing planned", "Ritual done"), zero.details)
        assertEquals("an unknown key still reads as its kind", "That day got away.", zero.line)
        assertEquals(emptyList<String>(), receiptRow(restDay).details)
    }

    @Test
    fun theWeekIsCountsOnly() {
        val week = weekRow(WeekFigures(LocalDate.parse("2026-01-05"), 2, 5, 1, 0, 1))
        assertEquals("Week of Mon 5 Jan", week.weekOf)
        assertEquals("2 of 5 Workdays Locked In", week.lockedIn)
        assertEquals("1 Missed Ritual", week.missedRituals)
        assertEquals("0 Shutdown Delays", week.shutdownDelays)
        assertEquals("1 Breach", week.breaches)
    }

    @Test
    fun theBellRingsOnlyOnAFriendsFellOffReceiptAndOnce() = runBlocking {
        val screen = CloisterScreen(utc)
        val older = fellOff.copy(date = LocalDate.parse("2026-01-07"))
        val fake = Fake(inside(friend("Ada", true, true, fellOff), friend("Ben", false, false, restDay, fellOff, older, youRang = listOf(older.date))))
        screen.refresh(fake)
        val (ada, ben) = (screen.page() as CloisterPage.Inside).friends
        assertEquals("never on your own", BellState.None, ada.history.single().bell)
        assertEquals(listOf(BellState.None, BellState.Ring, BellState.Rung), ben.history.map { it.bell })

        screen.ring(fake, "id-Ben", fellOff.date)
        assertEquals(CloisterCommand.RingBell("id-Ben", fellOff.date), fake.sent.single())
        assertEquals(Notice("You rang Ben's Bell.", recorded = true), screen.notice)

        fake.answer = CommandOutcome.Rejected("bell_already_rung")
        screen.ring(fake, "id-Ben", fellOff.date)
        assertEquals(Notice("You've already rung the Bell on this Receipt. Once is enough."), screen.notice)
    }

    private fun bellFile() = java.io.File.createTempFile("notified-bells", "").also { it.delete(); it.deleteOnExit() }

    @Test
    fun aBellIsNotifiedOnceNamingWhoRang() {
        val log = BellLog(bellFile())
        val ben = Bell("Ben", LocalDate.parse("2026-01-09"), Instant.parse("2026-01-10T10:00:00Z"))
        assertEquals(emptyList<String>(), log.notifications(CloisterView()))
        assertEquals(listOf("Ben rang your Bell for Fri 9 Jan."), log.notifications(CloisterView(bells = listOf(ben))))
        assertEquals(emptyList<String>(), log.notifications(CloisterView(bells = listOf(ben))))
        val cy = Bell("Cy", LocalDate.parse("2026-01-09"), Instant.parse("2026-01-10T11:00:00Z"))
        assertEquals(listOf("Cy rang your Bell for Fri 9 Jan."), log.notifications(CloisterView(bells = listOf(cy, ben))))
    }

    @Test
    fun aBellRungWhileTheAppWasClosedNotifiesAtTheNextStart() {
        val file = bellFile()
        val ben = Bell("Ben", LocalDate.parse("2026-01-08"), Instant.parse("2026-01-09T10:00:00Z"))
        assertEquals(1, BellLog(file).notifications(CloisterView(bells = listOf(ben))).size)
        // The app is closed; Ada rings; the app starts again and reads the view for the first time.
        val ada = Bell("Ada", LocalDate.parse("2026-01-09"), Instant.parse("2026-01-10T08:00:00Z"))
        assertEquals(
            "the Bell notified before closing isn't repeated",
            listOf("Ada rang your Bell for Fri 9 Jan."),
            BellLog(file).notifications(CloisterView(bells = listOf(ada, ben))),
        )
    }

    @Test
    fun startingOrJoiningAsksForTheNameFriendsWillSee() = runBlocking {
        val screen = CloisterScreen(utc)
        val fake = Fake()
        screen.start(fake, "   ")
        assertTrue("nothing sent without a name", fake.sent.isEmpty())
        assertEquals(Notice("Choose the name your Friends will see. It's all they see of who you are."), screen.notice)
        screen.start(fake, "  Ada ")
        assertEquals(CloisterCommand.StartCloister("Ada"), fake.sent.single())
        assertEquals(
            Notice("Choose the name your Friends will see. It's all they see of who you are."),
            cloisterRefusal("display_name_required"),
        )
    }

    @Test
    fun joiningShowsWhosInAndWhatFriendsSeeBeforeAccepting() = runBlocking {
        val screen = CloisterScreen(utc)
        val fake = Fake()
        fake.preview = InvitePreview.Open(listOf(PreviewFriend("Ada", true), PreviewFriend("Ben", false)), Instant.parse("2026-01-12T09:00:00Z"))
        screen.lookUp(fake, "cloister://join/$token")
        val preview = screen.page() as CloisterPage.Preview
        assertEquals(listOf("Ada (Host)", "Ben"), preview.friends)
        assertTrue(preview.friendsSee.any { "Receipt" in it })
        assertTrue("Intents" in preview.neverShared)

        fake.afterSend = inside(friend("Ada", host = true), friend("Cy", you = true))
        assertEquals(false, screen.join(fake, "  "))
        assertTrue("nothing sent without a name", fake.sent.isEmpty())
        assertTrue("the invite stays open", screen.looking)
        assertTrue(screen.join(fake, " Cy "))
        assertEquals(CloisterCommand.AcceptInvite(token, "Cy"), fake.sent.single())
        assertTrue(screen.page() is CloisterPage.Inside)
        assertEquals(Notice("You're in the cloister.", recorded = true), screen.notice)
    }

    @Test
    fun aRefusedInviteSaysWhyInCalmCopy() = runBlocking {
        val screen = CloisterScreen(utc)
        val fake = Fake()
        fake.preview = InvitePreview.Refused("cloister_full")
        screen.lookUp(fake, token)
        assertTrue(screen.page() is CloisterPage.Outside)
        assertEquals(Notice("This cloister already has 8 Friends, the most a cloister holds."), screen.notice)
        screen.lookUp(fake, "nope")
        assertEquals(Notice("That isn't an invite code. Paste the whole code or link you were sent."), screen.notice)
        fake.online = false
        screen.lookUp(fake, token)
        assertEquals(Notice("Offline, still enforcing. Your cloister needs a connection."), screen.notice)
    }

    @Test
    fun leavingNamesWhenItTakesEffectAndTheCloisterSeesIt() = runBlocking {
        val screen = CloisterScreen(utc)
        val leaving = Instant.parse("2026-01-12T09:00:00Z")
        val fake = Fake(inside(friend("Ada", you = true, host = true), friend("Ben")))
        fake.afterSend = inside(friend("Ada", you = true, host = true).copy(leavingAt = leaving), friend("Ben").copy(leavingAt = leaving))
        screen.refresh(fake)
        screen.leave(fake)
        assertEquals(
            Notice("You're leaving your cloister. It takes effect at your next Workday Start, Mon 12 Jan at 09:00.", recorded = true),
            screen.notice,
        )
        val (ada, ben) = (screen.page() as CloisterPage.Inside).friends
        assertEquals("You're leaving. It takes effect Mon 12 Jan at 09:00.", ada.leaving)
        assertEquals("Ben is leaving. It takes effect Mon 12 Jan at 09:00.", ben.leaving)
    }

    @Test
    fun aRemovedFriendIsToldUntilTheyDismissIt() = runBlocking {
        val screen = CloisterScreen(utc)
        val fake = Fake(CloisterView(removedAt = Instant.parse("2026-01-07T12:00:00Z")))
        screen.refresh(fake)
        assertEquals(CloisterPage.Outside("The Host removed you from your cloister on Wed 7 Jan."), screen.page())
        fake.afterSend = CloisterView()
        screen.dismissRemoval(fake)
        assertEquals(CloisterCommand.DismissRemovalNotice, fake.sent.single())
        assertEquals(CloisterPage.Outside(null), screen.page())
    }
}
