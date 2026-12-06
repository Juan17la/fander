//! cpal (read-aloud audio) reads the JVM and app context from `ndk-context`, which only
//! Java-side loading would set. Dart dlopens us, so MainActivity calls this once at startup.

use jni_sys::{JNI_OK, JNIEnv, JavaVM, jclass, jobject};

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_fander_fander_MainActivity_initRust(env: *mut JNIEnv, _class: jclass, context: jobject) {
    unsafe {
        let mut vm: *mut JavaVM = std::ptr::null_mut();
        if ((**env).v1_1.GetJavaVM)(env, &mut vm) != JNI_OK {
            log::error!("initRust: GetJavaVM failed");
            return;
        }
        // Global ref: the context must outlive this call; it is the app context, kept for the process lifetime.
        let ctx = ((**env).v1_1.NewGlobalRef)(env, context);
        ndk_context::initialize_android_context(vm.cast(), ctx.cast());
    }
}
