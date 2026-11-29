package dev.cloister.sync

import java.io.File
import java.nio.file.Files
import java.sql.Connection
import java.sql.DriverManager
import java.time.LocalDate
import java.util.UUID
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * A cloister through two signed-in phones against a local Supabase (`backend/scripts/test.sh`
 * exports CLOISTER_API_URL, CLOISTER_ANON_KEY and CLOISTER_DB_URL; skipped otherwise). The
 * database connection only writes givens the phones can't (a past join date, a completed ritual);
 * everything observed goes through the phones.
 */
class CloisterSyncTest {
    private val url = System.getenv("CLOISTER_API_URL")
    private val key = System.getenv("CLOISTER_ANON_KEY")
    private val dbUrl = System.getenv("CLOISTER_DB_URL")
    private val dir: File = Files.createTempDirectory("cloister-friends").toFile()

    private suspend fun phone(name: String): Device {
        val mirror = Mirror(File(dir, "$name.json"))
        val device = Device(Device.client(url, key, mirror), mirror, "$name's phone")
        device.signInWithPassword("$name-${UUID.randomUUID()}@cloister.test", "correct horse battery", signUp = true)
        return device
    }

    /** `postgresql://user:pass@host:port/db` as a JDBC connection. */
    private fun db(): Connection {
        val u = java.net.URI(dbUrl)
        val (user, pass) = u.userInfo.split(":", limit = 2)
        return DriverManager.getConnection("jdbc:postgresql://${u.host}:${u.port}${u.path}", user, pass)
    }

    private fun Connection.run(sql: String) = createStatement().use { it.execute(sql) }

    private suspend fun waitFor(what: String, condition: suspend () -> Boolean) {
        try {
            withTimeout(15.seconds) { while (!condition()) delay(200) }
        } catch (e: Exception) {
            throw AssertionError("timed out waiting for $what", e)
        }
    }

    @Test
    fun aFriendJoinsWithAnInviteAndTheHostRemovesThem() = runBlocking {
        assumeTrue("needs a local Supabase", url != null && key != null)
        val ada = phone("ada")
        val ben = phone("ben")
        assertNull(ada.cloister().cloister)

        assertEquals(CommandOutcome.Accepted, ada.sendCloister(CloisterCommand.StartCloister("Ada")))
        assertEquals(CommandOutcome.Accepted, ada.sendCloister(CloisterCommand.CreateInvite))
        val invite = ada.cloister().cloister!!.invites.first()
        assertEquals(32, invite.token.length)

        val preview = ben.previewInvite(invite.token) as InvitePreview.Open
        assertEquals(listOf(PreviewFriend("Ada", host = true)), preview.friends)
        assertTrue(preview.yourDisplayName.startsWith("ben-"))
        assertEquals(InvitePreview.Refused("invite_invalid"), ben.previewInvite("0".repeat(32)))

        assertEquals(CommandOutcome.Accepted, ben.sendCloister(CloisterCommand.AcceptInvite(invite.token, "Ben")))
        assertEquals(
            CommandOutcome.Rejected("already_in_cloister"),
            ben.sendCloister(CloisterCommand.AcceptInvite(invite.token, null)),
        )
        val seen = ada.cloister().cloister!!
        assertEquals(listOf("Ada", "Ben"), seen.friends.map { it.displayName })
        assertTrue(seen.friends[0].you && seen.friends[0].host)
        assertFalse(seen.friends[1].you || seen.friends[1].host)
        assertEquals(0, seen.friends[1].streak)
        assertEquals(Pose.Idle, seen.friends[1].pose)

        val remove = CloisterCommand.RemoveFriend(seen.friends[1].account)
        assertEquals(CommandOutcome.Rejected("not_host"), ben.sendCloister(remove))
        assertEquals(CommandOutcome.Accepted, ada.sendCloister(remove))
        val bens = ben.cloister()
        assertNull(bens.cloister)
        assertNotNull("Ben is told", bens.removedAt)
        assertEquals(CommandOutcome.Accepted, ben.sendCloister(CloisterCommand.DismissRemovalNotice))
        assertNull(ben.cloister().removedAt)

        assertEquals(CommandOutcome.Accepted, ada.sendCloister(CloisterCommand.LeaveCloister))
        assertNotNull("leaving waits for the next Workday Start", ada.cloister().cloister?.friends?.single()?.leavingAt)
    }

    @Test
    fun aNewReceiptAndABellReachTheOtherFriendOverRealtime() = runBlocking {
        assumeTrue("needs a local Supabase", url != null && key != null && dbUrl != null)
        val ada = phone("ada")
        val ben = phone("ben")
        ada.sendCloister(CloisterCommand.StartCloister("Ada"))
        ada.sendCloister(CloisterCommand.CreateInvite)
        val token = ada.cloister().cloister!!.invites.first().token
        assertEquals(CommandOutcome.Accepted, ben.sendCloister(CloisterCommand.AcceptInvite(token, "Ben")))
        val friends = ben.cloister().cloister!!.friends
        val adaId = friends[0].account
        val benId = friends[1].account

        // Givens, as if from days ago: both joined three days back, and every day is a Workday
        // for Ada with a ritual due at 00:01 UTC, so today's ritual (UTC, two minutes ago) is due.
        db().use { db ->
            db.run(
                """
                begin;
                set local session_replication_role = replica;
                update public.cloister_memberships set joined_at = now() - interval '3 days'
                  where user_id in ('$adaId', '$benId');
                update public.accounts set time_zone = 'UTC' where user_id = '$adaId';
                insert into public.settings (user_id, workdays, workday_start, shutdown_time, settings_since)
                  values ('$adaId', '{1,2,3,4,5,6,7}', '00:00', '00:01', now() - interval '3 days');
                commit;
                """.trimIndent(),
            )
        }

        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
        ada.startSync(scope)
        ben.startSync(scope)
        waitFor("both phones online") { ada.status.value == SyncStatus.Online && ben.status.value == SyncStatus.Online }
        delay(3.seconds) // let the Realtime subscriptions take hold

        // Ada's ritual completion reaches the backend, as a given: the guard that checks the whole
        // ritual is set aside for this one transaction; every other trigger runs as for her command.
        val bensBefore = ben.cloisterSignals.value
        val ritualDay = db().use { db ->
            val day = db.createStatement().use { s ->
                s.executeQuery("select ((now() - interval '2 minutes') at time zone 'UTC')::date").use { r ->
                    r.next(); r.getDate(1).toLocalDate()
                }
            }
            db.run(
                """
                begin;
                alter table public.rituals disable trigger ritual_inserting;
                insert into public.rituals (user_id, date, completed_at)
                  values ('$adaId', '$day', now() - interval '1 second');
                alter table public.rituals enable trigger ritual_inserting;
                commit;
                """.trimIndent(),
            )
            day
        }
        waitFor("Ada's new Receipt to be signalled to Ben") { ben.cloisterSignals.value > bensBefore }
        val adas = ben.cloister().cloister!!.friends.first { it.displayName == "Ada" }
        val receipt = adas.receipts.first()
        assertEquals(ritualDay, receipt.date)
        assertEquals("nothing was planned", Verdict.FellOff, receipt.verdict)
        assertEquals(ReceiptRitual.Completed, receipt.ritual)
        assertEquals(0, receipt.plannedDeepMinutes)
        assertTrue(receipt.line.startsWith("fell_off_"))
        assertNotNull("her week so far", adas.week)

        val adasBefore = ada.cloisterSignals.value
        val ring = CloisterCommand.RingBell(adaId, receipt.date)
        assertEquals(CommandOutcome.Accepted, ben.sendCloister(ring))
        assertEquals(CommandOutcome.Rejected("bell_already_rung"), ben.sendCloister(ring))
        waitFor("the Bell to be signalled to Ada") { ada.cloisterSignals.value > adasBefore }
        val adasView = ada.cloister()
        assertEquals(listOf("Ben"), adasView.bells.map { it.by })
        assertEquals(receipt.date, adasView.bells.single().date)
        val bensView = ben.cloister().cloister!!.friends.first { it.account == adaId }
        assertEquals("everyone sees her Cat's ears up", Pose.Belled, bensView.pose)
        assertEquals(listOf(receipt.date), bensView.youRang)
        assertEquals(
            CommandOutcome.Rejected("invalid_command"),
            ada.sendCloister(CloisterCommand.RingBell(adaId, LocalDate.parse("2026-01-09"))),
        )
        scope.cancel()
    }
}
