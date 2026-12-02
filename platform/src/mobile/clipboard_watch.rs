use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};

use jni::objects::{JClass, JValue};
use jni::sys::jlong;
use jni::{JNIEnv, NativeMethod};

use super::{ClipboardWatch, ClipboardWatchError, Waker};
use crate::mobile::android::with_activity;

static NEXT: AtomicI64 = AtomicI64::new(0);
static CALLS: LazyLock<Mutex<HashMap<jlong, Waker>>> = LazyLock::new(Mutex::default);

extern "system" fn changed(_: JNIEnv<'_>, _: JClass<'_>, id: jlong) {
    let callback = CALLS.lock().unwrap().get(&id).cloned();
    if let Some(callback) = callback {
        callback();
    }
}

pub(super) fn watch(callback: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    CALLS.lock().unwrap().insert(id, callback);
    let listener = with_activity(|env, activity| {
        let loader = env
            .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name = env.new_string("dev.weft.platform.ClipboardWatch")?;
        // The APK, not the native library, provides the SDK listener class.
        let class = match env.call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        ) {
            Ok(value) => JClass::from(value.l()?),
            Err(jni::errors::Error::JavaException) => {
                env.exception_clear()?;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        env.register_native_methods(
            &class,
            &[NativeMethod {
                name: "changed".into(),
                sig: "(J)V".into(),
                fn_ptr: changed as *mut std::ffi::c_void,
            }],
        )?;
        let vm = env.get_java_vm()?;
        let listener = env.new_object(
            &class,
            "(Landroid/content/Context;J)V",
            &[JValue::Object(activity), JValue::Long(id)],
        )?;
        Ok(Some((vm, env.new_global_ref(listener)?)))
    });
    match listener {
        Some(Some((vm, listener))) => Ok(ClipboardWatch::new(move || {
            CALLS.lock().unwrap().remove(&id);
            if let Ok(mut env) = vm.attach_current_thread()
                && env
                    .call_method(listener.as_obj(), "stop", "()V", &[])
                    .is_err()
            {
                let _ = env.exception_clear();
            }
        })),
        other => {
            CALLS.lock().unwrap().remove(&id);
            Err(if other.is_some() {
                ClipboardWatchError::Unsupported
            } else {
                ClipboardWatchError::Unavailable
            })
        }
    }
}
