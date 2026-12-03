package dev.cloister.sync

import dev.cloister.core.CatPose
import dev.cloister.core.Command
import dev.cloister.core.Length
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
 * `fixtures/garden`; these check that the phone reads and sends what the desktop does.
 */
class GardenSyncTest {
    private val url = System.getenv("CLOISTER_API_URL")
    private val key = System.getenv("CLOISTER_ANON_KEY")
    private val dir: File = Files.createTempDirectory("cloister-garden").toFile()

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
    fun theGardenAndTheCatAreReadAndNamedFromThePhone() = runBlocking {
        assumeTrue("needs a local Supabase", url != null && key != null)
        val ada = account("ada")
        // The Devices & Account page lists this phone among the account's Devices.
        assertEquals("ada", ada.devices().single { it.thisDevice }.name)
        val fresh = ada.garden()
        assertEquals(0, fresh.deepMinutes)
        assertTrue(fresh.pieces.isEmpty())
        assertNull(fresh.cat.name)
        assertEquals("the Dachshund starts at 30 cm", Length(mm = 300, todayMm = 0), fresh.length)

        assertEquals(CommandOutcome.Accepted, ada.setCatName("  Pumpkin "))
        assertEquals("Pumpkin", ada.garden().cat.name)
        assertEquals(CommandOutcome.Rejected("invalid_cat_name"), ada.setCatName("x".repeat(41)))
        assertEquals("a refusal changes nothing", "Pumpkin", ada.garden().cat.name)
        assertEquals(CommandOutcome.Accepted, ada.setCatName(null))
        assertNull(ada.garden().cat.name)

        // A Deep Session running: the Cat's pose is the backend's.
        assertEquals(CommandOutcome.Accepted, ada.send(Command.StartBlock("blk-${UUID.randomUUID()}", 30, intent = "Draft")))
        assertEquals(CatPose.Deep, ada.garden().cat.pose)
    }

    @Test
    fun aFriendsGardenOpensOnlyWhileTheyShareIt() = runBlocking {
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
        assertEquals(GardenSharing(), ada.gardenSharing())
        assertNull(ben.friendGarden(adaId))

        assertEquals(CommandOutcome.Accepted, ada.setGardenSharing(true))
        assertEquals(GardenSharing(you = true), ada.gardenSharing())
        assertEquals(GardenSharing(friends = listOf(adaId)), ben.gardenSharing())
        assertEquals(0, ben.friendGarden(adaId)?.deepMinutes)

        // Stopping applies at once.
        assertEquals(CommandOutcome.Accepted, ada.setGardenSharing(false))
        assertNull(ben.friendGarden(adaId))
        assertEquals(GardenSharing(), ben.gardenSharing())
    }
}
