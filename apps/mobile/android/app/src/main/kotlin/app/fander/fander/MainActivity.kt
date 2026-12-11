package app.fander.fander

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import com.ryanheise.audioservice.AudioServiceActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

// AudioServiceActivity: shares one Flutter engine with the background read-aloud service.
class MainActivity : AudioServiceActivity() {
    private var share: MethodChannel? = null

    /// Text shared to the app before Dart asked for it (the share that launched the app).
    private var pendingShare: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // Same .so Dart opens; gives Rust the JVM + app context that read-aloud audio (cpal) needs.
        System.loadLibrary("rust_lib_fander")
        initRust(applicationContext)
        if (savedInstanceState == null) pendingShare = sharedText(intent)
        super.onCreate(savedInstanceState)
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        share = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "fander/share").apply {
            setMethodCallHandler { call, result ->
                when (call.method) {
                    "initial" -> {
                        result.success(pendingShare)
                        pendingShare = null
                    }
                    "open" -> try {
                        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(call.arguments as String)))
                        result.success(null)
                    } catch (e: ActivityNotFoundException) {
                        result.error("no_browser", "No browser to open this link.", null)
                    }
                    else -> result.notImplemented()
                }
            }
        }
    }

    // A share while the app is already running.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        sharedText(intent)?.let { share?.invokeMethod("shared", it) }
    }

    private fun sharedText(intent: Intent?): String? =
        if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") intent.getStringExtra(Intent.EXTRA_TEXT) else null

    private external fun initRust(context: Context)
}
