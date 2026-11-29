package dev.cloister.sync

import dev.cloister.core.Garth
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
 * The Garden, the Cat's name and Garden sharing (the twin of `cloister_sync::garth`). The backend
 * derives the Garden every time it is read (`public.garth`), so it is the same on every Device:
 * nothing here works it out, works offline or is mirrored. Naming the Cat and sharing are
 * online only; the backend decides.
 */
object GarthCommands {
    /** Name the Cat, or clear its name with null. Refusal: `invalid_cat_name` (over 40 characters). */
    fun setCatName(name: String?): JsonObject = buildJsonObject {
        put("type", "set_cat_name")
        put("name", name?.let(::JsonPrimitive) ?: JsonNull)
    }

    /** Your cloister can open your Garden from your name. Applies at once. */
    val shareGarth: JsonObject = buildJsonObject { put("type", "share_garth") }

    /** Hide your Garden from your cloister again. Applies at once. */
    val stopSharingGarth: JsonObject = buildJsonObject { put("type", "stop_sharing_garth") }

    /** A `public.command` answer. */
    fun outcome(answer: JsonObject): CommandOutcome = when (answer["outcome"]?.jsonPrimitive?.content) {
        "accepted" -> CommandOutcome.Accepted
        else -> CommandOutcome.Rejected(answer["reason"]?.jsonPrimitive?.content ?: "invalid_command")
    }
}

/** Who shares a Garden, as far as you may know (row-level security shows nobody else's). */
data class GarthSharing(
    /** Your cloister can open your Garden. */
    val you: Boolean = false,
    /** The account ids of the Friends in your cloister whose Garden you can open. */
    val friends: List<String> = emptyList(),
) {
    companion object {
        /** `garth_shares` rows (`[{"user_id": ...}]`) as [you] see them. */
        fun fromRows(rows: JsonElement, you: String?): GarthSharing {
            val ids = (rows as? JsonArray).orEmpty().mapNotNull { it.jsonObject["user_id"]?.jsonPrimitive?.content }.sorted()
            return GarthSharing(you = you != null && you in ids, friends = ids.filter { it != you })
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
suspend fun Device.garth(): Garth =
    Garth.fromJson(supabase.postgrest.rpc("garth").decodeAs<JsonElement>())

/** The Garden of Friend [account], or null unless they are in your cloister and share it. */
suspend fun Device.friendGarth(account: String): Garth? =
    Garth.fromJsonOrNull(supabase.postgrest.rpc("friend_garth", buildJsonObject { put("account", account) }).decodeAs<JsonElement>())

private suspend fun Device.command(cmd: JsonObject): CommandOutcome =
    GarthCommands.outcome(supabase.postgrest.rpc("command", buildJsonObject { put("cmd", cmd) }).decodeAs<JsonObject>())

/** Name the account's Cat (null clears it). Kept with the account, so the same on every Device. */
suspend fun Device.setCatName(name: String?): CommandOutcome = command(GarthCommands.setCatName(name))

/** Share your Garden with your cloister, or stop sharing it. Either way it applies at once. */
suspend fun Device.setGarthSharing(on: Boolean): CommandOutcome =
    command(if (on) GarthCommands.shareGarth else GarthCommands.stopSharingGarth)

/** Whether you share your Garden, and which Friends share theirs with you. */
suspend fun Device.garthSharing(): GarthSharing =
    GarthSharing.fromRows(supabase.from("garth_shares").select(Columns.list("user_id")).decodeAs<JsonElement>(), accountId)

/** Your cloister's Friends, you included (empty outside a cloister). */
suspend fun Device.cloisterFriends(): List<CloisterFriend> =
    CloisterFriend.fromView(supabase.postgrest.rpc("cloister_view").decodeAs<JsonElement>())
