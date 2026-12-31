package com.brallex.frisk

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.widget.RemoteViews

/**
 * A workout, or a clock, going on: what stays on the locked phone and over other apps, with its
 * clock and what can be done with one tap. It also keeps the app going, so that the signals
 * come from it, to the second. What it says comes from the core (`GlanceView`).
 */
class Going : Service() {
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACT) {
            Signals.now?.tapped(intent.getStringExtra("act") ?: "", intent.getIntExtra("index", -1))
            return START_NOT_STICKY
        }
        val what = shown
        if (what == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(ID, note(what), ServiceInfo.FOREGROUND_SERVICE_TYPE_HEALTH)
            } else {
                startForeground(ID, note(what))
            }
            here = this
            stayAwake()
            // now it is the app that gives them
            Signals.now?.plan()
        } catch (e: Exception) {
            // the phone says it by itself then
            Log.w("Frisk", "not kept going", e)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** Swiped away from the recent apps: the phone says the rest by itself. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        here = null
        Signals.now?.plan()
        stopSelf()
    }

    override fun onDestroy() {
        here = null
        awake?.let { if (it.isHeld) it.release() }
        awake = null
        super.onDestroy()
    }

    /** The processor too, but only for as long as there is a signal to give. */
    private fun stayAwake() {
        val left = until - System.currentTimeMillis()
        awake?.let { if (it.isHeld) it.release() }
        if (left <= 0) return
        val power = getSystemService(Context.POWER_SERVICE) as PowerManager
        awake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "frisk:training").apply {
            setReferenceCounted(false)
            acquire(left + 10_000)
        }
    }

    private fun note(what: Map<String, Any?>): Notification {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= 26) {
            // without a sound of its own, but not less important: such are not shown when it is locked
            manager.createNotificationChannel(
                NotificationChannel("workout", "Frisk", NotificationManager.IMPORTANCE_DEFAULT).apply {
                    setSound(null, null)
                    enableVibration(false)
                    lockscreenVisibility = Notification.VISIBILITY_PUBLIC
                },
            )
        }
        val now = (what["moments"] as? List<*>)?.firstOrNull() as? Map<*, *> ?: mapOf<Any, Any>()
        val words = what["words"] as? Map<*, *> ?: mapOf<Any, Any>()
        val paused = time(what["paused"])
        val from = time(now["from"])
        val until = time(now["until"]).takeIf { now["kind"] != "up" }
        val index = (now["index"] as? Number)?.toInt() ?: -1
        val open = PendingIntent.getActivity(
            this,
            0,
            packageManager.getLaunchIntentForPackage(packageName),
            PendingIntent.FLAG_IMMUTABLE,
        )
        @Suppress("DEPRECATION") // the one with a channel needs Android 8
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, "workout") else Notification.Builder(this)
        b.setSmallIcon(R.drawable.ic_note)
            .setColor(0xFF1D5B42.toInt())
            .setSubText(what["name"] as? String)
            .setContentTitle(now["title"] as? String)
            .setContentText(now["detail"] as? String)
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_SERVICE)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setShowWhen(false)
            .setStyle(Notification.DecoratedCustomViewStyle())
        val view = RemoteViews(packageName, R.layout.going)
        view.setTextViewText(R.id.title, now["title"] as? String)
        view.setTextViewText(R.id.detail, now["detail"] as? String)
        // without one of its own, how long the workout has been; nothing once all of it is done
        val at = until ?: from ?: time(what["started"]).takeIf { index >= 0 }
        val runs = at != null && paused == null
        view.setViewVisibility(R.id.clock, if (runs) View.VISIBLE else View.GONE)
        view.setViewVisibility(R.id.still, if (at != null && !runs) View.VISIBLE else View.GONE)
        if (at != null && paused != null) {
            view.setTextViewText(R.id.still, still(from ?: time(what["started"]), until, paused))
        } else if (at != null) {
            val base = SystemClock.elapsedRealtime() + at - System.currentTimeMillis()
            view.setChronometer(R.id.clock, base, null, true)
            view.setChronometerCountDown(R.id.clock, until != null)
        }
        b.setCustomContentView(view).setCustomBigContentView(view)
        for ((i, key) in listOf("act", "other").withIndex()) {
            val act = now[key] as? String ?: ""
            val word = words[act] as? String ?: continue
            val tap = PendingIntent.getService(
                this,
                1 + i,
                Intent(this, Going::class.java).setAction(ACT)
                    .putExtra("act", act)
                    .putExtra("index", index),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            b.addAction(Notification.Action.Builder(Icon.createWithResource(this, R.drawable.ic_note), word, tap).build())
        }
        if (Build.VERSION.SDK_INT >= 31) {
            b.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        return b.build()
    }

    /** What the clock says while it stands still. */
    private fun still(from: Long?, until: Long?, paused: Long): String {
        val s = when {
            until != null -> (until - paused + 999) / 1000
            from != null -> (paused - from) / 1000
            else -> return ""
        }
        return "%d:%02d".format(s / 60, s % 60)
    }

    companion object {
        private const val ID = 3
        private const val ACT = "act"

        /** The one running. */
        private var here: Going? = null
        private var shown: Map<String, Any?>? = null
        private var until = 0L

        /** The app is kept going. */
        val on get() = here != null

        private fun time(v: Any?): Long? = (v as? Number)?.toLong()

        /** `last`: when the last signal is. */
        fun show(context: Context, what: Map<String, Any?>?, last: Long) {
            shown = what
            until = last
            val service = Intent(context, Going::class.java)
            if (what == null) {
                here = null
                context.stopService(service)
                return
            }
            val running = here
            if (running != null) {
                (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
                    .notify(ID, running.note(what))
                running.stayAwake()
                return
            }
            try {
                if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(service) else context.startService(service)
            } catch (e: Exception) {
                // it can't be begun when another app shows
                Log.w("Frisk", "not kept going", e)
            }
        }
    }
}
