package com.brallex.frisk

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.util.Log
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.UUID
import kotlin.concurrent.thread

/**
 * Files opened with Frisk, or shared to it (a recipe someone sent), are copied to the
 * cache, since they may only be read now, and Dart (`files/incoming.dart`) is told where.
 */
class MainActivity : FlutterActivity() {
    private var channel: MethodChannel? = null
    private var signals: Signals? = null
    private var listening = false

    /** One that came before Dart listened. */
    private var waiting: String? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "frisk/files").apply {
            setMethodCallHandler { call, result ->
                if (call.method == "first") {
                    listening = true
                    result.success(waiting)
                    waiting = null
                } else {
                    result.notImplemented()
                }
            }
        }
        signals = Signals(this, flutterEngine.dartExecutor.binaryMessenger)
    }

    override fun onRequestPermissionsResult(code: Int, what: Array<String>, may: IntArray) {
        super.onRequestPermissionsResult(code, what, may)
        signals?.answered(code)
    }

    override fun onDestroy() {
        if (Signals.now === signals) Signals.now = null
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        Signals.showing = true
    }

    override fun onPause() {
        Signals.showing = false
        super.onPause()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // not again when Android makes the screen anew, or from the list of recent apps
        val again = (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0
        if (savedInstanceState == null && !again) open(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        open(intent)
    }

    @Suppress("DEPRECATION") // the typed one needs Android 13
    private fun open(intent: Intent) {
        val uri = when (intent.action) {
            Intent.ACTION_VIEW -> intent.data
            Intent.ACTION_SEND -> intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
            else -> null
        }
        // only what another app hands over, never a path of our own
        if (uri == null || uri.scheme != "content") return
        thread {
            val copy = File(cacheDir, "opened-${UUID.randomUUID()}.frisk")
            try {
                contentResolver.openInputStream(uri)!!.use { from ->
                    copy.outputStream().use { from.copyTo(it) }
                }
            } catch (e: Exception) {
                Log.w("Frisk", "could not read the opened file", e)
                return@thread
            }
            runOnUiThread {
                if (listening) channel?.invokeMethod("open", copy.path) else waiting = copy.path
            }
        }
    }
}
