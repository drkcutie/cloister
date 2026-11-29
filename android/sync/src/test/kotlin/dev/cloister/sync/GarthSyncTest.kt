package dev.cloister.sync

import dev.cloister.core.CatPose
import dev.cloister.core.Command
import io.github.jan.supabase.postgrest.postgrest
import java.io.File
import java.nio.file.Files
import java.util.UUID
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The Garden, the Cat's name and Garden sharing from the phone, against a local Supabase (run
 * through `backend/scripts/test.sh`; skipped otherwise). How a Garden grows is pinned by
 * `fixtures/garth`; these check that the phone reads and sends what the desktop does.
 */
class GarthSyncTest {
    private val url = System.getenv("CLOISTER_API_URL")
    private val key = System.getenv("CLOISTER_ANON_KEY")
    private val dir: File = Files.createTempDirectory("cloister-garth").toFile()

    private suspend fun account(name: String): Device {
        val mirror = Mirror(File(dir, "$name.json"))
        val device = Device(Device.client(url, key, mirror), mirror, name)
        device.signInWithPassword("$name-${UUID.randomUUID()}@cloister.test", "correct horse battery", signUp = true)
        return device
    }

    /** A cloister command, straight through `public.command`. */
    private suspend fun Device.cloister(cmd: JsonObject): JsonObject =
        supabase.postgrest.rpc("command", buildJsonObject { put("cmd", cmd) }).decodeAs<JsonObject>()

    @Test
    fun theGarthAndTheCatAreReadAndNamedFromThePhone() = runBlocking {
        assumeTrue("needs a local Supabase", url != null && key != null)
        val ada = account("ada")
        // The Devices & Account page lists this phone among the account's Devices.
        assertEquals("ada", ada.devices().single { it.thisDevice }.name)
        val fresh = ada.garth()
        assertEquals(0, fresh.deepMinutes)
        assertTrue(fresh.pieces.isEmpty())
        assertNull(fresh.cat.name)

        assertEquals(CommandOutcome.Accepted, ada.setCatName("  Pumpkin "))
        assertEquals("Pumpkin", ada.garth().cat.name)
        assertEquals(CommandOutcome.Rejected("invalid_cat_name"), ada.setCatName("x".repeat(41)))
        assertEquals("a refusal changes nothing", "Pumpkin", ada.garth().cat.name)
        assertEquals(CommandOutcome.Accepted, ada.setCatName(null))
        assertNull(ada.garth().cat.name)

        // A Deep Session running: the Cat's pose is the backend's.
        assertEquals(CommandOutcome.Accepted, ada.send(Command.StartBlock("blk-${UUID.randomUUID()}", 30, intent = "Draft")))
        assertEquals(CatPose.Deep, ada.garth().cat.pose)
    }

    @Test
    fun aFriendsGarthOpensOnlyWhileTheyShareIt() = runBlocking {
        assumeTrue("needs a local Supabase", url != null && key != null)
        val ada = account("ada")
        val ben = account("ben")
        assertEquals("accepted", ada.cloister(buildJsonObject { put("type", "start_cloister"); put("display_name", "Ada") })["outcome"]?.jsonPrimitive?.content)
        assertEquals("accepted", ada.cloister(buildJsonObject { put("type", "create_invite") })["outcome"]?.jsonPrimitive?.content)
        val view = ada.supabase.postgrest.rpc("cloister_view").decodeAs<JsonObject>()
        val token = view.getValue("cloister").jsonObject.getValue("invites").jsonArray.first().jsonObject.getValue("token").jsonPrimitive.content
        assertEquals("accepted", ben.cloister(buildJsonObject { put("type", "accept_invite"); put("token", token); put("display_name", "Ben") })["outcome"]?.jsonPrimitive?.content)

        val adaId = ada.accountId!!
        assertEquals(listOf("Ada", "Ben"), ben.cloisterFriends().map { it.displayName }.sorted())
        assertTrue(ben.cloisterFriends().single { it.you }.displayName == "Ben")

        // Ada's Cat shows by its name to her cloister.
        assertEquals(CommandOutcome.Accepted, ada.setCatName("Pumpkin"))
        val seen = ben.cloister().cloister!!.friends
        assertEquals("Pumpkin", seen.single { it.displayName == "Ada" }.catName)
        assertNull(seen.single { it.displayName == "Ben" }.catName)

        // Off by default: Ben can't open Ada's Garden.
        assertEquals(GarthSharing(), ada.garthSharing())
        assertNull(ben.friendGarth(adaId))

        assertEquals(CommandOutcome.Accepted, ada.setGarthSharing(true))
        assertEquals(GarthSharing(you = true), ada.garthSharing())
        assertEquals(GarthSharing(friends = listOf(adaId)), ben.garthSharing())
        assertEquals(0, ben.friendGarth(adaId)?.deepMinutes)

        // Stopping applies at once.
        assertEquals(CommandOutcome.Accepted, ada.setGarthSharing(false))
        assertNull(ben.friendGarth(adaId))
        assertEquals(GarthSharing(), ben.garthSharing())
    }
}
