package dev.cloister.sync

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** The Garden commands and answers in the backend's JSON form, as `cloister_sync::garden` sends and reads them. */
class GardenFormsTest {
    private fun json(s: String) = Json.parseToJsonElement(s)

    @Test
    fun namingTheCatIsASetCatNameCommand() {
        assertEquals(json("""{"type": "set_cat_name", "name": "Pumpkin"}"""), GardenCommands.setCatName("Pumpkin"))
        assertEquals(json("""{"type": "set_cat_name", "name": null}"""), GardenCommands.setCatName(null))
    }

    @Test
    fun sharingCommandsAreSentInTheBackendsForm() {
        assertEquals(json("""{"type": "share_garden"}"""), GardenCommands.shareGarden)
        assertEquals(json("""{"type": "stop_sharing_garden"}"""), GardenCommands.stopSharingGarden)
        assertEquals(CommandOutcome.Accepted, GardenCommands.outcome(json("""{"outcome": "accepted"}""") as JsonObject))
        assertEquals(
            CommandOutcome.Rejected("invalid_cat_name"),
            GardenCommands.outcome(json("""{"outcome": "rejected", "reason": "invalid_cat_name"}""") as JsonObject),
        )
    }

    @Test
    fun whoSharesIsReadFromTheRowsYouMaySee() {
        val rows = json("""[{"user_id": "ben"}, {"user_id": "ada"}, {"user_id": "cy"}]""")
        assertEquals(GardenSharing(you = true, friends = listOf("ben", "cy")), GardenSharing.fromRows(rows, you = "ada"))
        assertEquals(GardenSharing(you = false, friends = listOf("ada", "ben", "cy")), GardenSharing.fromRows(rows, you = "dee"))
        assertEquals(GardenSharing(), GardenSharing.fromRows(json("[]"), you = "ada"))
    }

    @Test
    fun theCloistersFriendsAreReadFromTheCloisterView() {
        val view = json(
            """{"cloister": {"id": "c1", "created_at": "2026-03-02T09:00:00Z", "invites": [],
                "friends": [{"account": "ada", "display_name": "Ada", "host": true, "you": true, "joined_at": "2026-03-02T09:00:00Z", "streak": 2},
                            {"account": "ben", "display_name": "Ben", "host": false, "you": false, "joined_at": "2026-03-02T09:05:00Z"}]},
                "removed_at": null}""",
        )
        assertEquals(
            listOf(CloisterFriend("ada", "Ada", you = true), CloisterFriend("ben", "Ben", you = false)),
            CloisterFriend.fromView(view),
        )
        assertEquals(emptyList<CloisterFriend>(), CloisterFriend.fromView(json("""{"cloister": null, "removed_at": null}""")))
    }
}
