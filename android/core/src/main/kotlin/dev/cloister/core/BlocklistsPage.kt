package dev.cloister.core

import java.time.Instant
import java.time.ZoneId

/** An app installed on this phone, for the app picker: no one has to know a package name. */
data class InstalledApp(
    /** What it is called on screen. */
    val name: String,
    /** Its package name: what goes on the Blocklist, as the app blocker matches it. */
    val id: String,
)

/** An installed app in the picker. */
data class AppChoice(val name: String, val id: String, /** Already blocked by a Blocklist that is on. */ val blocked: Boolean)

/** A common distraction not blocked yet, one tap from its Blocklist. */
data class Suggestion(val blocklist: String, val kind: EntryKind, val entry: String)

/** A loosening change asked for and not in force yet: it takes effect at [effectiveAt] (ADR 0001). */
data class Pending(val effectiveAt: Instant)

data class EntryView(val entry: String, /** Set while its removal is pending ([BlocklistsPage.REMOVAL_PENDING]). */ val pending: Pending?)

data class ListView(
    val id: String,
    val title: String,
    /** Included in every Block (a Distraction List category not opted out; never the Work List). */
    val on: Boolean,
    /** Set while switching it off is pending ([BlocklistsPage.SWITCHING_OFF]). */
    val switchingOff: Pending?,
    val domains: List<EntryView>,
    val apps: List<EntryView>,
)

data class PendingChange(
    /** "reddit.com leaves Forums." */
    val what: String,
    /** "Takes effect tomorrow at 00:00." */
    val whenText: String,
    val at: Instant,
)

/** What the Blocklists page shows. */
data class BlocklistsView(
    /** Social, News, Video, Shopping, Forums. */
    val distraction: List<ListView>,
    val work: ListView,
    /** Loosening changes not yet in force, soonest first. */
    val pending: List<PendingChange>,
    /** Common distractions not in force yet, one tap each. */
    val suggestions: List<Suggestion>,
    /** The running Quit-Social Block, if any: when it ends. */
    val quitSocialEnds: Instant?,
)

/**
 * The Blocklists page (the twin of `cloister_app_model::Blocklists`): the commands its edits send
 * and what it says about them, under **tighten now, loosen tomorrow** (ADR 0001). The rules
 * decide (the backend, or this phone's engine offline for additions); this only shapes the page.
 */
object BlocklistsPage {
    /** What an entry whose removal is pending says beside it. */
    const val REMOVAL_PENDING = "Takes effect tomorrow"

    /** What a Blocklist being switched off says beside its title. */
    const val SWITCHING_OFF = "Off from tomorrow"

    /**
     * The app's own list of common distractions the built-in Blocklists don't hold:
     * domains, and Android package names.
     */
    val SUGGESTIONS = listOf(
        Suggestion("social", EntryKind.Domain, "linkedin.com"),
        Suggestion("social", EntryKind.Domain, "discord.com"),
        Suggestion("social", EntryKind.Domain, "messenger.com"),
        Suggestion("social", EntryKind.Domain, "web.whatsapp.com"),
        Suggestion("news", EntryKind.Domain, "espn.com"),
        Suggestion("news", EntryKind.Domain, "buzzfeed.com"),
        Suggestion("news", EntryKind.Domain, "medium.com"),
        Suggestion("video", EntryKind.Domain, "dailymotion.com"),
        Suggestion("video", EntryKind.Domain, "kick.com"),
        Suggestion("forums", EntryKind.Domain, "imgur.com"),
        Suggestion("forums", EntryKind.Domain, "9gag.com"),
        Suggestion("shopping", EntryKind.Domain, "store.steampowered.com"),
        Suggestion("social", EntryKind.App, "com.instagram.android"),
        Suggestion("social", EntryKind.App, "com.zhiliaoapp.musically"),
        Suggestion("social", EntryKind.App, "com.twitter.android"),
        Suggestion("social", EntryKind.App, "com.whatsapp"),
        Suggestion("social", EntryKind.App, "org.telegram.messenger"),
        Suggestion("social", EntryKind.App, "com.facebook.orca"),
        Suggestion("video", EntryKind.App, "com.google.android.youtube"),
        Suggestion("forums", EntryKind.App, "com.reddit.frontpage"),
    )

    /** The name a Blocklist is shown under. */
    fun title(id: String) = if (id == "work") "Work List" else id.replaceFirstChar { it.uppercase() }

    /** What was typed or pasted for a site, as the rules store it: the bare domain of a URL. Left as typed when it isn't one, for the rules to refuse. */
    fun siteInput(input: String) = Blocklists.normalizeSite(input) ?: input.trim()

    private fun entryInput(kind: EntryKind, input: String) =
        if (kind == EntryKind.Domain) siteInput(input) else input.trim()

    /** Whether [entry] is held now by a Blocklist that is on (a category in force, or the Work List). */
    private fun heldNow(state: State, now: Instant, kind: EntryKind, entry: String): Boolean =
        (Blocklists.distractionIdsInForce(state, now) + Catalog.builtin.workIds()).any { list ->
            Blocklists.effectiveEntries(state, list, kind, now).any {
                if (kind == EntryKind.App) it.equals(entry, ignoreCase = true) else it == entry
            }
        }

    fun view(state: State, now: Instant, zone: ZoneId): BlocklistsView {
        val inForce = Blocklists.distractionIdsInForce(state, now)
        fun list(id: String, on: Boolean): ListView {
            fun entries(kind: EntryKind) = Blocklists.effectiveEntries(state, id, kind, now).map { entry ->
                val removal = state.blocklistRemovals.filter { it.matches(id, kind, entry) && it.isPending(now) }.minOfOrNull { it.effectiveAt }
                EntryView(entry, removal?.let(::Pending))
            }
            val optingOut = state.blocklistOptOuts.filter { it.blocklist == id && it.isPending(now) }.minOfOrNull { it.effectiveAt }
            return ListView(id, title(id), on, optingOut?.let(::Pending), entries(EntryKind.Domain), entries(EntryKind.App))
        }
        val pending = (
            state.blocklistRemovals.filter { it.isPending(now) }.map {
                PendingChange("${it.entry} leaves ${title(it.blocklist)}.", SettingsNotes.takesEffect(it.effectiveAt, now, zone), it.effectiveAt)
            } + state.blocklistOptOuts.filter { it.isPending(now) }.map {
                PendingChange("${title(it.blocklist)} is switched off.", SettingsNotes.takesEffect(it.effectiveAt, now, zone), it.effectiveAt)
            }
            ).sortedWith(compareBy<PendingChange> { it.at }.thenBy { it.what })
        return BlocklistsView(
            distraction = Catalog.builtin.distractionIds().map { list(it, it in inForce) },
            work = list("work", false),
            pending = pending,
            suggestions = SUGGESTIONS.filterNot { heldNow(state, now, it.kind, it.entry) },
            quitSocialEnds = state.blocks.filter { it.quitSocial && it.endsAt.isAfter(now) }.maxOfOrNull { it.endsAt },
        )
    }

    /** The installed apps whose name holds [query] (ignoring case), by name, each once. */
    fun appChoices(installed: List<InstalledApp>, query: String, state: State, now: Instant): List<AppChoice> {
        val q = query.trim().lowercase()
        return installed.distinct()
            .sortedWith(compareBy<InstalledApp> { it.name.lowercase() }.thenBy { it.id })
            .filter { q in it.name.lowercase() }
            .map { AppChoice(it.name, it.id, heldNow(state, now, EntryKind.App, it.id)) }
    }

    /** Add a site (as pasted: a URL is fine) or an app. Without a Blocklist, to the default one. Applies at once. */
    fun add(blocklist: String?, kind: EntryKind, input: String) =
        Command.AddBlocklistEntry(blocklist ?: Catalog.builtin.defaultBlocklist, kind, entryInput(kind, input))

    /** A suggestion, to its Blocklist. */
    fun add(suggestion: Suggestion) = add(suggestion.blocklist, suggestion.kind, suggestion.entry)

    /** An app chosen in the picker, to the default Blocklist. */
    fun add(app: AppChoice) = add(null, EntryKind.App, app.id)

    /** "espn.com is in Social from now." ([shown]: an app's name instead of its package). */
    fun added(cmd: Command.AddBlocklistEntry, shown: String = cmd.entry) = "$shown is in ${title(cmd.blocklist)} from now."

    /** Ask to remove a site or app: it waits until tomorrow. */
    fun remove(blocklist: String, kind: EntryKind, entry: String) =
        Command.RemoveBlocklistEntry(blocklist, kind, entryInput(kind, entry))

    private fun removalAt(state: State, blocklist: String, kind: EntryKind, entry: String) =
        state.blocklistRemovals.firstOrNull { it.matches(blocklist, kind, entry) }?.effectiveAt

    /** "reddit.com leaves Forums. Takes effect tomorrow at 00:00.", from the state after the removal. */
    fun removed(state: State, now: Instant, zone: ZoneId, cmd: Command.RemoveBlocklistEntry): String {
        val whenText = removalAt(state, cmd.blocklist, cmd.kind, cmd.entry)?.let { SettingsNotes.takesEffect(it, now, zone) } ?: "Takes effect tomorrow."
        return "${cmd.entry} leaves ${title(cmd.blocklist)}. $whenText"
    }

    /**
     * Moving an entry is an addition to [to] (now) and a removal from [from] (tomorrow), sent in
     * that order, so moving never loosens anything at once. Nothing to send onto the same list.
     */
    fun move(from: String, to: String, kind: EntryKind, entry: String): List<Command> {
        if (from == to) return emptyList()
        val e = entryInput(kind, entry)
        return listOf(Command.AddBlocklistEntry(to, kind, e), Command.RemoveBlocklistEntry(from, kind, e))
    }

    fun alreadyIn(blocklist: String, entry: String) = "$entry is already in ${title(blocklist)}."

    /** "espn.com is in Work List from now. It leaves Social tomorrow at 00:00." */
    fun moved(state: State, now: Instant, zone: ZoneId, from: String, to: String, kind: EntryKind, entry: String): String {
        val e = entryInput(kind, entry)
        val whenText = removalAt(state, from, kind, e)?.let { SettingsNotes.whenAt(it, now, zone) } ?: "tomorrow"
        return "$e is in ${title(to)} from now. It leaves ${title(from)} $whenText."
    }

    /** "News is switched off. Takes effect tomorrow at 00:00.", from the state after the opt-out. */
    fun optedOut(state: State, now: Instant, zone: ZoneId, blocklist: String): String {
        val whenText = state.blocklistOptOuts.firstOrNull { it.blocklist == blocklist }
            ?.let { SettingsNotes.takesEffect(it.effectiveAt, now, zone) } ?: "Takes effect tomorrow."
        return "${title(blocklist)} is switched off. $whenText"
    }

    fun optedIn(blocklist: String) = "${title(blocklist)} is on."
}
