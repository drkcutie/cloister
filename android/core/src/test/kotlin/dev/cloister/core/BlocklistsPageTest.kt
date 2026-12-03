package dev.cloister.core

import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Blocklists page on the phone, as on the desktop: paste anything, the default list, moves,
 * suggestions, the installed-app picker and pending removals. Edits are decided by the rules
 * engine here (the backend runs the same rules: `fixtures/rules`).
 */
class BlocklistsPageTest {
    private val utc = ZoneOffset.UTC

    /** The account: every command decided by the rules at [now]. */
    private class Engine(var now: Instant) {
        var state = State(timeZone = "UTC")
        /** Null when accepted, else the refusal. */
        fun send(command: Command): Reason? {
            val d = RulesEngine.decide(state, command, now)
            state = d.state
            return (d.outcome as? Outcome.Rejected)?.reason
        }
        fun sendAll(commands: List<Command>) = commands.firstNotNullOfOrNull(::send)
    }

    private fun engine() = Engine(Instant.parse("2026-01-05T09:00:00Z"))
    private fun BlocklistsView.list(id: String) = (distraction + work).single { it.id == id }
    private fun ListView.entries() = (domains + apps).map { it.entry to it.pending }

    @Test
    fun everyDistractionCategoryIsOnByDefaultAndTheWorkListIsListed() {
        val view = BlocklistsPage.view(engine().state, engine().now, utc)
        assertEquals(listOf("Social", "News", "Video", "Shopping", "Forums"), view.distraction.map { it.title })
        assertTrue(view.distraction.all { it.on })
        assertEquals("Work List", view.work.title)
        assertTrue(view.list("video").domains.any { it.entry == "youtube.com" })
    }

    @Test
    fun anEntryAddedWithoutChoosingAListGoesToTheDefaultListAsItsBareDomain() {
        val e = engine()
        val add = BlocklistsPage.add(null, EntryKind.Domain, "https://user@www.ESPN.com:443/nba?x=1#top")
        assertEquals(Command.AddBlocklistEntry("social", EntryKind.Domain, "espn.com"), add)
        assertEquals(null, e.send(add))
        assertEquals("espn.com is in Social from now.", BlocklistsPage.added(add))
        assertTrue(BlocklistsPage.view(e.state, e.now, utc).list("social").entries().contains("espn.com" to null))

        // Not a domain: the rules refuse it, nothing is saved.
        assertEquals(Reason.InvalidEntry, e.send(BlocklistsPage.add(null, EntryKind.Domain, "https://localhost:3000/")))
    }

    @Test
    fun aRemovalIsPendingUntilTomorrowAndListedAsSuch() {
        val e = engine()
        val remove = BlocklistsPage.remove("forums", EntryKind.Domain, "https://www.reddit.com/r/all")
        assertEquals(null, e.send(remove))
        assertEquals("reddit.com leaves Forums. Takes effect tomorrow at 12:00 AM.", BlocklistsPage.removed(e.state, e.now, utc, remove))
        assertEquals(null, e.send(Command.OptOutOfBlocklist("news")))
        assertEquals("News is switched off. Takes effect tomorrow at 12:00 AM.", BlocklistsPage.optedOut(e.state, e.now, utc, "news"))

        val view = BlocklistsPage.view(e.state, e.now, utc)
        val midnight = Instant.parse("2026-01-06T00:00:00Z")
        assertTrue(view.list("forums").entries().contains("reddit.com" to Pending(midnight)))
        assertEquals("Takes effect tomorrow", BlocklistsPage.REMOVAL_PENDING)
        assertTrue("still on today", view.list("news").on)
        assertEquals(Pending(midnight), view.list("news").switchingOff)
        assertEquals("Off from tomorrow", BlocklistsPage.SWITCHING_OFF)
        assertEquals(null, view.list("social").switchingOff)
        assertEquals(
            listOf("News is switched off." to "Takes effect tomorrow at 12:00 AM.", "reddit.com leaves Forums." to "Takes effect tomorrow at 12:00 AM."),
            view.pending.map { it.what to it.whenText },
        )

        // Tomorrow: gone from the list, nothing pending, News off.
        e.now = e.now.plus(Duration.ofDays(1))
        val tomorrow = BlocklistsPage.view(e.state, e.now, utc)
        assertFalse(tomorrow.list("forums").domains.any { it.entry == "reddit.com" })
        assertTrue(tomorrow.pending.isEmpty())
        assertFalse(tomorrow.list("news").on)
        // Opting back in applies at once.
        assertEquals(null, e.send(Command.OptInToBlocklist("news")))
        assertTrue(BlocklistsPage.view(e.state, e.now, utc).list("news").on)
    }

    @Test
    fun movingAnEntryAddsItToTheNewListNowAndTakesItOffTheOldOneTomorrow() {
        val e = engine()
        e.send(BlocklistsPage.add(null, EntryKind.Domain, "espn.com"))
        val move = BlocklistsPage.move("social", "work", EntryKind.Domain, "espn.com")
        assertEquals(
            listOf(Command.AddBlocklistEntry("work", EntryKind.Domain, "espn.com"), Command.RemoveBlocklistEntry("social", EntryKind.Domain, "espn.com")),
            move,
        )
        assertEquals(null, e.sendAll(move))
        assertEquals(
            "espn.com is in Work List from now. It leaves Social tomorrow at 12:00 AM.",
            BlocklistsPage.moved(e.state, e.now, utc, "social", "work", EntryKind.Domain, "espn.com"),
        )
        val view = BlocklistsPage.view(e.state, e.now, utc)
        assertTrue(view.work.entries().contains("espn.com" to null))
        assertTrue(view.list("social").entries().contains("espn.com" to Pending(Instant.parse("2026-01-06T00:00:00Z"))))
        assertEquals(listOf("espn.com leaves Social." to "Takes effect tomorrow at 12:00 AM."), view.pending.map { it.what to it.whenText })
        // Onto the list it is on: nothing to send.
        assertEquals(emptyList<Command>(), BlocklistsPage.move("work", "work", EntryKind.Domain, "espn.com"))
        assertEquals("espn.com is already in Work List.", BlocklistsPage.alreadyIn("work", "espn.com"))
    }

    @Test
    fun suggestionsAreCommonDistractionsNotAlreadyInForceAndAddInOneTap() {
        val e = engine()
        fun suggested() = BlocklistsPage.view(e.state, e.now, utc).suggestions.map { it.entry }
        val first = suggested()
        assertTrue(first.toString(), "linkedin.com" in first && "espn.com" in first && "com.whatsapp" in first)
        // Nothing the built-in lists already block is suggested.
        for (builtin in listOf("youtube.com", "reddit.com", "x.com", "com.discord")) assertFalse(builtin, builtin in first)

        val espn = BlocklistsPage.view(e.state, e.now, utc).suggestions.single { it.entry == "espn.com" }
        assertEquals(null, e.send(BlocklistsPage.add(espn)))
        assertFalse("espn.com" in suggested())
        // Added by hand to any list, it is in force: not suggested.
        e.send(BlocklistsPage.add("work", EntryKind.Domain, "https://www.linkedin.com/feed"))
        assertFalse("linkedin.com" in suggested())
    }

    @Test
    fun theAppPickerListsInstalledAppsByNameAndAddsTheOneChosen() {
        val e = engine()
        val installed = listOf(
            InstalledApp("Telegram", "org.telegram.messenger"),
            InstalledApp("Discord", "com.discord"),
            InstalledApp("figma", "com.figma.mirror"),
            InstalledApp("Telegram", "org.telegram.messenger"),
        )
        assertEquals(
            listOf("Discord" to true, "figma" to false, "Telegram" to false),
            BlocklistsPage.appChoices(installed, "", e.state, e.now).map { it.name to it.blocked },
        )
        assertEquals(listOf("Telegram"), BlocklistsPage.appChoices(installed, " TELE ", e.state, e.now).map { it.name })

        val telegram = BlocklistsPage.appChoices(installed, "tele", e.state, e.now).single()
        val add = BlocklistsPage.add(telegram)
        assertEquals(Command.AddBlocklistEntry("social", EntryKind.App, "org.telegram.messenger"), add)
        assertEquals(null, e.send(add))
        assertEquals("Telegram is in Social from now.", BlocklistsPage.added(add, shown = telegram.name))
        assertTrue(BlocklistsPage.appChoices(installed, "tele", e.state, e.now).single().blocked)
        assertTrue(BlocklistsPage.view(e.state, e.now, utc).list("social").apps.any { it.entry == "org.telegram.messenger" })
    }

    @Test
    fun theQuitSocialBlockIsShownWithWhenItEnds() {
        val e = engine()
        assertEquals(null, BlocklistsPage.view(e.state, e.now, utc).quitSocialEnds)
        assertEquals(null, e.send(Command.StartQuitSocialBlock("quit-1", confirmLong = true)))
        assertEquals(Instant.parse("2026-02-04T09:00:00Z"), BlocklistsPage.view(e.state, e.now, utc).quitSocialEnds)
    }
}
