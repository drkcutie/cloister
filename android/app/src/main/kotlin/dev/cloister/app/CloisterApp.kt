package dev.cloister.app

import android.app.Application
import android.os.Build
import dev.cloister.app.cloister.CloisterFeed
import dev.cloister.app.cloister.InviteHold
import dev.cloister.app.enforce.AndroidClock
import dev.cloister.app.enforce.Enforcer
import dev.cloister.core.ClockSetting
import dev.cloister.core.DailyTarget
import dev.cloister.sync.Device
import dev.cloister.sync.Mirror
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow

/** Holds the one [Device] and starts enforcement for the life of the process. */
class CloisterApp : Application() {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    lateinit var device: Device
        private set
    lateinit var enforcer: Enforcer
        private set
    /** The Garden as last read, celebrations owed on this phone, and its sound. */
    lateinit var rewards: Rewards
        private set
    lateinit var cloister: CloisterFeed
        private set
    /** An invite opened before signing in (or before the cloister screen), until it is looked up. */
    lateinit var inviteHold: InviteHold
        private set
    /** 12- or 24-hour time on this phone (the switch on the Workday page). */
    lateinit var clock: ClockSetting
        private set
    /** The Deep Hours a day aims for, 4 to 8, on this phone only (ADR 0012). */
    private lateinit var dailyTarget: DailyTarget
    val dailyTargetHours = MutableStateFlow(DailyTarget.HOURS.first)

    /** Keep a new Daily Target on this phone; open screens follow it at once. */
    fun setDailyTarget(hours: Int) {
        dailyTarget.set(hours)
        dailyTargetHours.value = dailyTarget.hours
    }
    /** Set when an invite link or a Bell notification opened the app: show the cloister. */
    val openCloister = MutableStateFlow(false)

    /** False when the build has no backend key (the app still enforces its cached state). */
    val configured get() = BuildConfig.ANON_KEY.isNotEmpty()

    override fun onCreate() {
        super.onCreate()
        instance = this
        // Every time the app writes follows this phone's 12/24-hour choice (12-hour by default).
        clock = ClockSetting(File(filesDir, "clock.json")).also { it.apply() }
        dailyTarget = DailyTarget(File(filesDir, "daily-target.json")).also { dailyTargetHours.value = it.hours }
        val mirror = Mirror(File(filesDir, "mirror.json"), AndroidClock(contentResolver))
        val url = BuildConfig.API_URL
        val key = BuildConfig.ANON_KEY.ifEmpty { "not-configured" }
        device = Device(Device.client(url, key, mirror), mirror, Build.MODEL ?: "Android phone")
        enforcer = Enforcer(this, device, scope)
        rewards = Rewards(this, device)
        enforcer.start()
        cloister = CloisterFeed(this, device)
        cloister.start(scope)
        inviteHold = InviteHold(File(filesDir, "held-invite"))
    }

    companion object {
        lateinit var instance: CloisterApp
            private set
    }
}
