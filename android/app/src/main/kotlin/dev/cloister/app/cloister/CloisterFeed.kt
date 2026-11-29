package dev.cloister.app.cloister

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import dev.cloister.app.MainActivity
import dev.cloister.app.R
import dev.cloister.sync.CloisterView
import dev.cloister.sync.Device
import dev.cloister.sync.cloister
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * The cloister view for the life of the process, while signed in: re-read whenever Realtime
 * signals a change ([Device.cloisterSignals]), every minute for changes that come from the clock
 * alone, and on [refresh]. Each Bell rung on your Receipts that this Device hasn't notified yet
 * (also one rung while the app wasn't running) becomes an Android notification naming who rang,
 * whether or not the app is open.
 */
class CloisterFeed(private val context: Context, private val device: Device) {
    private val _view = MutableStateFlow<CloisterView?>(null)
    /** The last view read, or null before the first. */
    val view: StateFlow<CloisterView?> = _view.asStateFlow()
    private val bells = BellLog(java.io.File(context.filesDir, "notified-bells"))
    private val nudge = Channel<Unit>(Channel.CONFLATED)
    private var job: Job? = null

    /** Starts following the cloister (once). */
    fun start(scope: CoroutineScope) {
        if (job != null) return
        job = scope.launch {
            launch { device.cloisterSignals.collect { nudge.trySend(Unit) } }
            while (isActive) {
                runCatching { read() }
                withTimeoutOrNull(60.seconds) { nudge.receive() }
            }
        }
    }

    /** Re-read soon (after an action of yours, or when a screen opens). */
    fun refresh() {
        nudge.trySend(Unit)
    }

    /** Adopt a view read elsewhere, so its Bells are notified once and screens share it. */
    fun adopt(view: CloisterView) {
        for (text in bells.notifications(view)) notify(text)
        _view.value = view
    }

    private suspend fun read() {
        if (!device.signedIn) return
        adopt(device.cloister())
    }

    private fun notify(text: String) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Bells", NotificationManager.IMPORTANCE_DEFAULT))
        val open = Intent(context, MainActivity::class.java).setAction(MainActivity.ACTION_OPEN_CLOISTER)
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(text)
            .setAutoCancel(true)
            .setContentIntent(PendingIntent.getActivity(context, 1, open, PendingIntent.FLAG_IMMUTABLE))
            .build()
        runCatching { nm.notify(text.hashCode(), notification) } // no permission: nothing to show
    }

    private companion object {
        const val CHANNEL = "bells"
    }
}
