//! The four functions `core/Native.kt` declares.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use anibeam_core::CoreError;
use anibeam_core::events::Subscription;
use anibeam_core::i18n::{self, Arg, Lang};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::{jbyteArray, jstring};

use crate::{door, events, open};

/// Writes `line` to logcat, under AnibeamCore.
pub fn log(line: &str) {
    use std::ffi::{CString, c_char};
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
    }
    let Ok(text) = CString::new(line.replace('\0', " ")) else {
        return;
    };
    // Priority 4 is INFO.
    // SAFETY: both are NUL-terminated and outlive the call, which copies them.
    unsafe { __android_log_write(4, c"AnibeamCore".as_ptr(), text.as_ptr()) };
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn java(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// Opens the core over `dir`. Null when it opened, else why it did not.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_core_Native_open<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
) -> jstring {
    let dir = PathBuf::from(text(&mut env, &dir));
    let done = std::panic::catch_unwind(|| open::open(&dir))
        .unwrap_or_else(|_| Err(CoreError::internal("opening panicked")));
    match done {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => {
            log(&format!("core did not open: {e}"));
            java(&env, &e.to_string())
        }
    }
}

/// Answers one ask. Blocks.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_core_Native_ask<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    name: JString<'a>,
    body: JByteArray<'a>,
) -> jbyteArray {
    let name = text(&mut env, &name);
    let body = env.convert_byte_array(&body).unwrap_or_default();
    let said = match open::opened() {
        Some(core) => door::ask(core, &name, &body),
        None => door::refuse(CoreError::internal("the core is not open")),
    };
    env.byte_array_from_slice(&said)
        .map_or(std::ptr::null_mut(), |a| a.into_raw())
}

/// Hands every event to `sink` from here on, for the life of the process.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_core_Native_listen<'a>(
    env: JNIEnv<'a>,
    _: JClass<'a>,
    sink: JObject<'a>,
) {
    static LISTENING: OnceLock<Arc<Subscription>> = OnceLock::new();
    let (Some(core), Ok(vm), Ok(sink)) =
        (open::opened(), env.get_java_vm(), env.new_global_ref(sink))
    else {
        return;
    };
    let say = move |bytes: &[u8]| {
        // The events thread attaches once and stays
        let Ok(mut env) = vm.attach_current_thread_as_daemon() else {
            return;
        };
        if let Err(e) = tell(&mut env, &sink, bytes) {
            let _ = env.exception_clear();
            log(&format!("events: {e}"));
        }
    };
    LISTENING.get_or_init(|| core.subscribe(events::Teller::new(say)));
}

fn tell(env: &mut JNIEnv, sink: &GlobalRef, bytes: &[u8]) -> jni::errors::Result<()> {
    env.with_local_frame(4, |env| {
        let line = env.byte_array_from_slice(bytes)?;
        env.call_method(sink, "say", "([B)V", &[JValue::Object(&line)])?;
        Ok(())
    })
}

/// Speaks `locale`, a catalog code or an Android language tag, and says which it took.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_core_Native_speak<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    locale: JString<'a>,
) -> jstring {
    let locale = text(&mut env, &locale);
    let lang =
        Lang::from_code(&locale).unwrap_or_else(|| Lang::from_locale(&locale.replace('-', "_")));
    i18n::set_lang(lang);
    java(&env, lang.code())
}

/// One line of the catalog. `args` is name, value, name, value; `numbers` has a bit set for
/// each value that is a number, which picks the plural.
#[unsafe(no_mangle)]
extern "system" fn Java_com_marcusrosado_anibeam_core_Native_word<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    id: JString<'a>,
    args: JObjectArray<'a>,
    numbers: i32,
) -> jstring {
    let id = text(&mut env, &id);
    let count = env.get_array_length(&args).unwrap_or(0);
    let mut held = Vec::with_capacity(count as usize);
    for i in 0..count {
        let s = env
            .get_object_array_element(&args, i)
            .map(JString::from)
            .map(|s| text(&mut env, &s));
        held.push(s.unwrap_or_default());
    }
    let args: Vec<(&str, Arg)> = held
        .as_chunks::<2>()
        .0
        .iter()
        .enumerate()
        .map(|(i, [name, value])| {
            let number = (numbers >> i) & 1 == 1;
            let value = match value.parse::<f64>() {
                Ok(n) if number => Arg::Num(n),
                _ => Arg::from(value.as_str()),
            };
            (name.as_str(), value)
        })
        .collect();
    java(&env, &i18n::tr(&id, &args))
}
