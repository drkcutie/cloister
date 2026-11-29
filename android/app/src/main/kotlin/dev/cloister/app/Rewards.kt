package dev.cloister.app

import android.content.Context
import android.content.pm.PackageManager
import android.content.Intent
import android.media.AudioAttributes
import android.media.SoundPool
import dev.cloister.core.Celebrations
import dev.cloister.core.Garden
import dev.cloister.core.InstalledApp
import dev.cloister.core.Sound
import dev.cloister.core.SoundOutput
import dev.cloister.core.Sounds
import dev.cloister.sync.Device
import dev.cloister.sync.garden
import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * This phone's side of the rewards (ADR 0006): the Garden as last read from the backend, what this
 * Device has celebrated, its sound setting and the speaker. The decisions are `core`'s
 * ([Celebrations], [Sounds]); this keeps them in app-private storage.
 */
class Rewards(context: Context, private val device: Device) {
    val celebrations = Celebrations(File(context.filesDir, "celebrated.json"))
    val sounds = Sounds(File(context.filesDir, "sound.json"))
    val speaker: SoundOutput = Speaker(context)

    private val _garden = MutableStateFlow<Garden?>(null)
    /** The Garden as last read (null until the first read); offline the last one stays. */
    val garden: StateFlow<Garden?> = _garden.asStateFlow()

    /** Re-read the Garden. Null when the backend can't be reached (nothing is decided from a stale one). */
    suspend fun refresh(): Garden? {
        if (!device.signedIn) return null
        return runCatching { device.garden() }.getOrNull()?.also { _garden.value = it }
    }

    /** After naming the Cat: show the new name before the next read. */
    fun renamed(name: String?) {
        _garden.value = _garden.value?.let { it.copy(cat = it.cat.copy(name = name)) }
    }
}

/**
 * Plays the placeholder sounds (`desktop/crates/cloister-app/assets/sounds`, copied in as raw
 * resources) on the system's sonification stream, so the system volume and silent mode apply.
 */
private class Speaker(context: Context) : SoundOutput {
    private val pool = SoundPool.Builder()
        .setMaxStreams(2)
        .setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                .build(),
        )
        .build()
    private val ids: Map<Sound, Int> = mapOf(
        Sound.StoneSettles to R.raw.stone_settles,
        Sound.ShutdownBell to R.raw.shutdown_bell,
        Sound.LookBack to R.raw.look_back,
        Sound.MilestoneChime to R.raw.milestone_chime,
    ).mapValues { (_, res) -> pool.load(context, res, 1) }

    override fun play(sound: Sound) {
        ids[sound]?.let { pool.play(it, 1f, 1f, 1, 0, 1f) }
    }
}

/** The apps a person can open on this phone (launcher entries), for the Blocklists app picker. */
fun installedApps(context: Context): List<InstalledApp> {
    val pm = context.packageManager
    val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
    val activities = if (android.os.Build.VERSION.SDK_INT >= 33) {
        pm.queryIntentActivities(launcher, PackageManager.ResolveInfoFlags.of(0))
    } else {
        @Suppress("DEPRECATION") pm.queryIntentActivities(launcher, 0)
    }
    return activities
        .map { InstalledApp(it.loadLabel(pm).toString(), it.activityInfo.packageName) }
        .filter { it.id != context.packageName }
}
