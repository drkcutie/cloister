package dev.cloister.sync

import dev.cloister.core.Garden
import io.github.jan.supabase.auth.auth
import io.github.jan.supabase.postgrest.from
import io.github.jan.supabase.postgrest.postgrest
import io.github.jan.supabase.postgrest.query.Columns
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/**
 * The Garden, the Cat's name and Garden sharing (the twin of `cloister_sync::garden`). The backend
 * derives the Garden every time it is read (`public.garden`), so it is the same on every Device:
 * nothing here works it out, works offline or is mirrored. Naming the Cat and sharing are
 * online only; the backend decides.
 */
object GardenCommands {
    /** Name the Cat, or clear its name with null. Refusal: `invalid_cat_name` (over 40 characters). */
    fun setCatName(name: String?): JsonObject = buildJsonObject {
        put("type", "set_cat_name")
        put("name", name?.let(::JsonPrimitive) ?: JsonNull)
    }

    /** Your cloister can open your Garden from your name. Applies at once. */
    val shareGarden: JsonObject = buildJsonObject { put("type", "share_garden") }

    /** Hide your Garden from your cloister again. Applies at once. */
    val stopSharingGarden: JsonObject = buildJsonObject { put("type", "stop_sharing_garden") }

    /** A `public.command` answer. */
    fun outcome(answer: JsonObject): CommandOutcome = when (answer["outcome"]?.jsonPrimitive?.content) {
        "accepted" -> CommandOutcome.Accepted
        else -> CommandOutcome.Rejected(answer["reason"]?.jsonPrimitive?.content ?: "invalid_command")
    }
}

/** Who shares a Garden, as far as you may know (row-level security shows nobody else's). */
data class GardenSharing(
    /** Your cloister can open your Garden. */
    val you: Boolean = false,
    /** The account ids of the Friends in your cloister whose Garden you can open. */
    val friends: List<String> = emptyList(),
) {
    companion object {
        /** `garden_shares` rows (`[{"user_id": ...}]`) as [you] see them. */
        fun fromRows(rows: JsonElement, you: String?): GardenSharing {
            val ids = (rows as? JsonArray).orEmpty().mapNotNull { it.jsonObject["user_id"]?.jsonPrimitive?.content }.sorted()
            return GardenSharing(you = you != null && you in ids, friends = ids.filter { it != you })
        }
    }
}

/** A Friend in your cloister, by the name they chose (from `public.cloister_view`). */
data class CloisterFriend(val account: String, val displayName: String, val you: Boolean) {
    companion object {
        /** Everyone in your cloister, you included; empty when you are in none. */
        fun fromView(view: JsonElement): List<CloisterFriend> {
            val cloister = (view as? JsonObject)?.get("cloister") as? JsonObject ?: return emptyList()
            return (cloister["friends"] as? JsonArray).orEmpty().map {
                val f = it.jsonObject
                CloisterFriend(
                    account = f.getValue("account").jsonPrimitive.content,
                    displayName = f.getValue("display_name").jsonPrimitive.content,
                    you = f["you"]?.jsonPrimitive?.booleanOrNull ?: false,
                )
            }
        }
    }
}

/** The signed-in account's id. */
val Device.accountId: String? get() = supabase.auth.currentUserOrNull()?.id

/** The account's Garden as the backend sees it now. */
suspend fun Device.garden(): Garden =
    Garden.fromJson(supabase.postgrest.rpc("garden").decodeAs<JsonElement>())

/** The Garden of Friend [account], or null unless they are in your cloister and share it. */
suspend fun Device.friendGarden(account: String): Garden? =
    Garden.fromJsonOrNull(supabase.postgrest.rpc("friend_garden", buildJsonObject { put("account", account) }).decodeAs<JsonElement>())

private suspend fun Device.command(cmd: JsonObject): CommandOutcome =
    GardenCommands.outcome(supabase.postgrest.rpc("command", buildJsonObject { put("cmd", cmd) }).decodeAs<JsonObject>())

/** Name the account's Cat (null clears it). Kept with the account, so the same on every Device. */
suspend fun Device.setCatName(name: String?): CommandOutcome = command(GardenCommands.setCatName(name))

/** Share your Garden with your cloister, or stop sharing it. Either way it applies at once. */
suspend fun Device.setGardenSharing(on: Boolean): CommandOutcome =
    command(if (on) GardenCommands.shareGarden else GardenCommands.stopSharingGarden)

/** Whether you share your Garden, and which Friends share theirs with you. */
suspend fun Device.gardenSharing(): GardenSharing =
    GardenSharing.fromRows(supabase.from("garden_shares").select(Columns.list("user_id")).decodeAs<JsonElement>(), accountId)

/** Your cloister's Friends, you included (empty outside a cloister). */
suspend fun Device.cloisterFriends(): List<CloisterFriend> =
    CloisterFriend.fromView(supabase.postgrest.rpc("cloister_view").decodeAs<JsonElement>())
