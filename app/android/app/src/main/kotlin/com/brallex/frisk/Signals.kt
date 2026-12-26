package com.brallex.frisk

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.MediaDataSource
import android.media.MediaPlayer
import android.os.Build
import android.util.Log
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

/**
 * The sounds of a workout, and what the phone says by itself when it is locked or another
 * app shows. Dart: `training/signals.dart`.
 */
class Signals(private val activity: Activity, messenger: BinaryMessenger) {
    private var player: MediaPlayer? = null

    init {
        MethodChannel(messenger, "frisk/training").setMethodCallHandler { call, result ->
            when (call.method) {
                "sound" -> play(call.arguments as? ByteArray)
                "allow" -> allow()
                "alarms" -> plan(call.argument("sound") ?: true, call.argument("alarms") ?: listOf())
                "remind" -> Reminder.set(
                    activity,
                    (call.argument<Any>("at") as? Number)?.toLong(),
                    call.argument("title"),
                    call.argument("body"),
                )
                else -> return@setMethodCallHandler result.notImplemented()
            }
            result.success(null)
        }
    }

    private fun play(wav: ByteArray?) {
        if (wav == null) return
        player?.release()
        player = try {
            MediaPlayer().apply {
                setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build(),
                )
                setDataSource(Bytes(wav))
                prepare()
                start()
            }
        } catch (e: Exception) {
            Log.w("Frisk", "no sound", e)
            null
        }
    }

    private fun allow() {
        if (Build.VERSION.SDK_INT >= 33) {
            activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 7)
        }
    }

    /** In place of what was planned before. */
    private fun plan(loud: Boolean, alarms: List<Map<String, Any>>) {
        val alarm = activity.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        for (i in 0 until MOST) {
            val old = said(i, null, PendingIntent.FLAG_NO_CREATE)
            if (old != null) alarm.cancel(old)
        }
        (activity.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).cancel(1)
        val now = System.currentTimeMillis()
        for ((i, a) in alarms.take(MOST).withIndex()) {
            val at = (a["at"] as Number).toLong()
            if (at < now + 500) continue
            val words = Intent(activity, SayIt::class.java)
                .putExtra("title", a["title"] as? String)
                .putExtra("body", a["body"] as? String)
                .putExtra("loud", loud)
            val on = said(i, words, PendingIntent.FLAG_UPDATE_CURRENT) ?: continue
            try {
                alarm.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, on)
            } catch (e: SecurityException) {
                // not allowed to be exact: about then
                alarm.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, on)
            }
        }
    }

    private fun said(i: Int, words: Intent?, flag: Int): PendingIntent? = PendingIntent.getBroadcast(
        activity,
        i,
        words ?: Intent(activity, SayIt::class.java),
        flag or PendingIntent.FLAG_IMMUTABLE,
    )

    private class Bytes(private val data: ByteArray) : MediaDataSource() {
        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
            if (position >= data.size) return -1
            val n = minOf(size, data.size - position.toInt())
            System.arraycopy(data, position.toInt(), buffer, offset, n)
            return n
        }

        override fun getSize(): Long = data.size.toLong()
        override fun close() {}
    }

    companion object {
        /** As many as the core tells beforehand. */
        const val MOST = 40

        /** The app shows: it says it itself. */
        var showing = false
    }
}

/** "It has been a while": kept, since the phone forgets its alarms when it is turned off. */
object Reminder {
    fun set(context: Context, at: Long?, title: String?, body: String?) {
        val kept = context.getSharedPreferences("reminder", Context.MODE_PRIVATE).edit()
        if (at == null) {
            kept.clear().apply()
        } else {
            kept.putLong("at", at).putString("title", title).putString("body", body).apply()
        }
        plan(context)
    }

    fun plan(context: Context) {
        val alarm = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val kept = context.getSharedPreferences("reminder", Context.MODE_PRIVATE)
        val at = kept.getLong("at", 0)
        val say = PendingIntent.getBroadcast(
            context,
            1000,
            Intent(context, SayIt::class.java)
                .putExtra("reminder", true)
                .putExtra("title", kept.getString("title", ""))
                .putExtra("body", kept.getString("body", "")),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        // about then is good enough; one whose time has been isn't said late
        if (at > System.currentTimeMillis()) {
            alarm.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, say)
        } else {
            alarm.cancel(say)
        }
    }
}

/** The phone was turned on again. */
class Restarted : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) Reminder.plan(context)
    }
}

/** Says that a rest is over, or a time, or that it has been a while. */
class SayIt : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (Signals.showing) return
        val loud = intent.getBooleanExtra("loud", true)
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        val reminder = intent.getBooleanExtra("reminder", false)
        val id = if (reminder) "reminder" else if (loud) "training" else "training-quiet"
        manager.createNotificationChannel(
            NotificationChannel(
                id,
                "Frisk",
                if (loud) NotificationManager.IMPORTANCE_HIGH else NotificationManager.IMPORTANCE_LOW,
            ),
        )
        val open = PendingIntent.getActivity(
            context,
            0,
            context.packageManager.getLaunchIntentForPackage(context.packageName),
            PendingIntent.FLAG_IMMUTABLE,
        )
        manager.notify(
            if (reminder) 2 else 1,
            Notification.Builder(context, id)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(intent.getStringExtra("title"))
                .setContentText(intent.getStringExtra("body"))
                .setContentIntent(open)
                .setAutoCancel(true)
                .build(),
        )
    }
}
