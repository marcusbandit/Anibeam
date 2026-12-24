//! The functions `player/PlayerNative.kt` declares: the Surface's comings and goings, and
//! the sink the player speaks to. Everything else the page asks goes through the door.

use std::sync::{Arc, Mutex, Once};

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::sys::{jboolean, jint};
use jni::{JNIEnv, JavaVM};

use super::{Sink, surface};

/// A system property, None when it is unset or empty.
pub(super) fn prop(name: &std::ffi::CStr) -> Option<String> {
    use std::ffi::{CStr, c_char};
    unsafe extern "C" {
        fn __system_property_get(name: *const c_char, value: *mut c_char) -> i32;
    }
    let mut buf = [0 as c_char; 92];
    // SAFETY: a property value is at most 92 bytes with its NUL, and buf has 92.
    let n = unsafe { __system_property_get(name.as_ptr(), buf.as_mut_ptr()) };
    (n > 0).then(|| {
        // SAFETY: the call wrote a NUL-terminated string into buf.
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    })
}

/// Whether this is the Android emulator rather than a phone, from the system's properties.
pub(super) fn emulator() -> bool {
    prop(c"ro.kernel.qemu").as_deref() == Some("1")
        || prop(c"ro.hardware").is_some_and(|h| h.contains("ranchu") || h.contains("goldfish"))
}

/// The Surface mpv draws into, held while it does: `wid` is this reference.
static SURFACE: Mutex<Option<GlobalRef>> = Mutex::new(None);

struct JavaSink {
    vm: JavaVM,
    sink: GlobalRef,
}

impl JavaSink {
    fn with(&self, f: impl FnOnce(&mut JNIEnv) -> jni::errors::Result<()>) {
        // A thread of the player's attaches once and stays
        let Ok(mut env) = self.vm.attach_current_thread_as_daemon() else {
            return;
        };
        if let Err(e) = f(&mut env) {
            let _ = env.exception_clear();
            crate::log(&format!("player: the page did not hear: {e}"));
        }
    }
}

impl Sink for JavaSink {
    fn shown(&self, json: &[u8]) {
        self.with(|env| {
            env.with_local_frame(4, |env| {
                let bytes = env.byte_array_from_slice(json)?;
                env.call_method(&self.sink, "shown", "([B)V", &[JValue::Object(&bytes)])?;
                Ok(())
            })
        });
    }

    fn at(&self, position: f64, cached: f64) {
        self.with(|env| {
            env.call_method(
                &self.sink,
                "at",
                "(DD)V",
                &[JValue::Double(position), JValue::Double(cached)],
            )?;
            Ok(())
        });
    }
}

/// Hands MediaCodec the Java VM, which ffmpeg needs before mpv opens a decoder.
fn give_ffmpeg_the_vm(vm: &JavaVM) {
    static GIVEN: Once = Once::new();
    GIVEN.call_once(|| {
        unsafe extern "C" {
            fn av_jni_set_java_vm(vm: *mut std::ffi::c_void, log_ctx: *mut std::ffi::c_void)
            -> i32;
        }
        // SAFETY: the pointer is the process's JavaVM, valid for its life; ffmpeg keeps it.
        unsafe { av_jni_set_java_vm(vm.get_java_vm_pointer().cast(), std::ptr::null_mut()) };
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_listen<'a>(
    env: JNIEnv<'a>,
    _: JClass<'a>,
    sink: JObject<'a>,
) {
    let (Ok(vm), Ok(sink)) = (env.get_java_vm(), env.new_global_ref(sink)) else {
        return;
    };
    give_ffmpeg_the_vm(&vm);
    super::listen(Arc::new(JavaSink { vm, sink }));
}

/// A debug build says so, and `debug.anibeam.mpv` may then set mpv's log level; a release
/// build never calls this.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_debugBuild<'a>(
    _: JNIEnv<'a>,
    _: JClass<'a>,
) {
    super::debug_build();
}

/// Android's default network changed, what it costs did, or Android validated it.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_network<'a>(
    _: JNIEnv<'a>,
    _: JClass<'a>,
    metered: jboolean,
    ready: jboolean,
) {
    super::stream::network(metered != 0, ready != 0);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_attach<'a>(
    env: JNIEnv<'a>,
    _: JClass<'a>,
    view: JObject<'a>,
    width: jint,
    height: jint,
) {
    let Ok(held) = env.new_global_ref(view) else {
        return;
    };
    let wid = held.as_obj().as_raw() as i64;
    // The old one, if any, goes once mpv holds the new
    let old = SURFACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(held);
    let _ = std::panic::catch_unwind(|| surface::attach(wid, width, height));
    drop(old);
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_resize<'a>(
    _: JNIEnv<'a>,
    _: JClass<'a>,
    width: jint,
    height: jint,
) {
    let _ = std::panic::catch_unwind(|| surface::resize(width, height));
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerNative_detach<'a>(
    _: JNIEnv<'a>,
    _: JClass<'a>,
) {
    let _ = std::panic::catch_unwind(surface::detach);
    // mpv has let go: the reference can go too
    SURFACE.lock().unwrap_or_else(|e| e.into_inner()).take();
}
