package app.fander.fander

import android.content.Context
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Same .so Dart opens; gives Rust the JVM + app context that read-aloud audio (cpal) needs.
        System.loadLibrary("rust_lib_fander")
        initRust(applicationContext)
        super.onCreate(savedInstanceState)
    }

    private external fun initRust(context: Context)
}
