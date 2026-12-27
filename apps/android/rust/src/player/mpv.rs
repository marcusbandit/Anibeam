//! libmpv over its C API: one core for the life of the process, its events on a thread of
//! their own, the picture drawn by mpv itself straight into the page's Surface (`wid`).
//!
//! The library is mpv-android's (`scripts/fetch-mpv.sh`). Where build.rs links none
//! (`cfg(libmpv)` unset: the tests, on the desktop), [`Mpv::new`] refuses and the rest of
//! the crate builds all the same.

#![cfg_attr(not(libmpv), allow(dead_code))]

/// A property the player watches, with its value as mpv sent it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Flag(bool),
    Double(f64),
    Text(String),
    /// No value right now, such as `time-pos` before a file plays.
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    FileLoaded,
    /// The file ended or failed to open; `error` is mpv's word when it failed.
    EndFile {
        error: Option<String>,
    },
    /// The first frame after a load or a seek is on its way out.
    Restarted,
    Property(&'static str, Value),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Flag,
    Double,
    Text,
}

/// What the player observes. `track-list` comes as JSON text, the list the desktop parses.
pub const OBSERVED: [(&str, Format); 10] = [
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("pause", Format::Flag),
    ("eof-reached", Format::Flag),
    ("seeking", Format::Flag),
    ("paused-for-cache", Format::Flag),
    ("demuxer-cache-time", Format::Double),
    ("track-list", Format::Text),
    ("aid", Format::Text),
    ("sid", Format::Text),
];

pub type Listener = Box<dyn Fn(Event) + Send + 'static>;

#[cfg(not(libmpv))]
pub use host::Mpv;
#[cfg(libmpv)]
pub use imp::Mpv;

#[cfg(libmpv)]
mod ffi {
    #![allow(non_camel_case_types, dead_code)]
    use std::ffi::{c_char, c_int, c_void};

    #[repr(C)]
    pub struct mpv_handle {
        _p: [u8; 0],
    }
    #[repr(C)]
    pub struct mpv_event {
        pub event_id: c_int,
        pub error: c_int,
        pub reply_userdata: u64,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_event_property {
        pub name: *const c_char,
        pub format: c_int,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_event_log_message {
        pub prefix: *const c_char,
        pub level: *const c_char,
        pub text: *const c_char,
        pub log_level: c_int,
    }
    #[repr(C)]
    pub struct mpv_event_end_file {
        pub reason: c_int,
        pub error: c_int,
        pub playlist_entry_id: i64,
        pub playlist_insert_id: i64,
        pub playlist_insert_num_entries: c_int,
    }

    pub const FORMAT_STRING: c_int = 1;
    pub const FORMAT_FLAG: c_int = 3;
    pub const FORMAT_INT64: c_int = 4;
    pub const FORMAT_DOUBLE: c_int = 5;

    pub const EVENT_SHUTDOWN: c_int = 1;
    pub const EVENT_LOG_MESSAGE: c_int = 2;
    pub const EVENT_SET_PROPERTY_REPLY: c_int = 4;
    pub const EVENT_COMMAND_REPLY: c_int = 5;
    pub const EVENT_END_FILE: c_int = 7;
    pub const EVENT_FILE_LOADED: c_int = 8;
    pub const EVENT_PLAYBACK_RESTART: c_int = 21;
    pub const EVENT_PROPERTY_CHANGE: c_int = 22;

    pub const END_FILE_REASON_ERROR: c_int = 4;

    unsafe extern "C" {
        pub fn mpv_create() -> *mut mpv_handle;
        pub fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
        pub fn mpv_terminate_destroy(ctx: *mut mpv_handle);
        pub fn mpv_set_option(
            ctx: *mut mpv_handle,
            name: *const c_char,
            format: c_int,
            data: *mut c_void,
        ) -> c_int;
        pub fn mpv_set_option_string(
            ctx: *mut mpv_handle,
            name: *const c_char,
            data: *const c_char,
        ) -> c_int;
        pub fn mpv_set_property_string(
            ctx: *mut mpv_handle,
            name: *const c_char,
            data: *const c_char,
        ) -> c_int;
        pub fn mpv_set_property_async(
            ctx: *mut mpv_handle,
            reply_userdata: u64,
            name: *const c_char,
            format: c_int,
            data: *mut c_void,
        ) -> c_int;
        pub fn mpv_get_property_string(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char;
        pub fn mpv_free(data: *mut c_void);
        pub fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
        pub fn mpv_command_async(
            ctx: *mut mpv_handle,
            reply_userdata: u64,
            args: *mut *const c_char,
        ) -> c_int;
        pub fn mpv_observe_property(
            ctx: *mut mpv_handle,
            reply_userdata: u64,
            name: *const c_char,
            format: c_int,
        ) -> c_int;
        pub fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
        pub fn mpv_request_log_messages(ctx: *mut mpv_handle, min_level: *const c_char) -> c_int;
        pub fn mpv_error_string(error: c_int) -> *const c_char;
    }
}

#[cfg(libmpv)]
mod imp {
    use super::*;
    use std::ffi::{CStr, CString, c_char};
    use std::sync::Arc;

    use ffi::*;

    pub struct Mpv {
        handle: *mut mpv_handle,
    }

    // SAFETY: libmpv's client API is thread safe: every call takes the core's own lock. Only
    // the event thread calls mpv_wait_event, and the core lives as long as the process.
    unsafe impl Send for Mpv {}
    unsafe impl Sync for Mpv {}

    fn c(s: &str) -> CString {
        CString::new(s.replace('\0', "")).unwrap_or_default()
    }

    pub(super) fn error(code: i32) -> String {
        // SAFETY: mpv_error_string returns a static NUL-terminated string for any code.
        unsafe { CStr::from_ptr(mpv_error_string(code)) }
            .to_string_lossy()
            .into_owned()
    }

    /// `args` as the NULL-ended array of C strings mpv's commands take. The strings own the
    /// memory the pointers point into, so both outlive the call.
    fn argv(args: &[&str]) -> (Vec<CString>, Vec<*const c_char>) {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        (owned, ptrs)
    }

    impl Mpv {
        /// A core with `options` set before it starts, its properties observed and its
        /// events handed to `listener` on a thread of its own.
        /// mpv's own log lines from `level` up go to the app's log.
        pub fn new(
            options: &[(&str, String)],
            level: &str,
            listener: Listener,
        ) -> Result<Arc<Mpv>, String> {
            // SAFETY: mpv_create takes no arguments; a null result is handled.
            let handle = unsafe { mpv_create() };
            if handle.is_null() {
                return Err(crate::player::word("player-mpv-no-start", &[]));
            }
            for (k, v) in options {
                let (ck, cv) = (c(k), c(v));
                // SAFETY: handle is a fresh core not yet initialized; both strings outlive
                // the call, which copies them.
                let code = unsafe { mpv_set_option_string(handle, ck.as_ptr(), cv.as_ptr()) };
                if code < 0 {
                    crate::log(&format!("mpv: option {k}={v}: {}", error(code)));
                }
            }
            let level = c(level);
            // SAFETY: handle is live and not yet initialized; level outlives the call.
            unsafe { mpv_request_log_messages(handle, level.as_ptr()) };
            let code = unsafe { mpv_initialize(handle) };
            if code < 0 {
                // SAFETY: initialize failed and nothing else holds handle.
                unsafe { mpv_terminate_destroy(handle) };
                return Err(crate::player::word(
                    "player-mpv-no-start-why",
                    &[("why", error(code))],
                ));
            }
            for (i, (name, format)) in OBSERVED.iter().enumerate() {
                let format = match format {
                    Format::Flag => FORMAT_FLAG,
                    Format::Double => FORMAT_DOUBLE,
                    Format::Text => FORMAT_STRING,
                };
                let name = c(name);
                // SAFETY: handle is initialized, and mpv copies name before returning.
                unsafe { mpv_observe_property(handle, i as u64, name.as_ptr(), format) };
            }
            let raw = handle as usize;
            std::thread::Builder::new()
                .name("mpv-events".into())
                .spawn(move || pump(raw as *mut mpv_handle, listener))
                .map_err(|e| e.to_string())?;
            Ok(Arc::new(Mpv { handle }))
        }

        /// Sets a property without waiting on the core, so no ask waits on a slow file. mpv
        /// copies the value and keeps the order of the calls.
        pub fn set(&self, name: &str, value: &str) {
            let (k, v) = (c(name), c(value));
            let mut p = v.as_ptr();
            // SAFETY: handle lives for the process. For FORMAT_STRING mpv reads the char **
            // and copies the string before returning.
            let code = unsafe {
                mpv_set_property_async(
                    self.handle,
                    0,
                    k.as_ptr(),
                    FORMAT_STRING,
                    (&mut p as *mut *const c_char).cast(),
                )
            };
            if code < 0 {
                crate::log(&format!("mpv: {name}={value}: {}", error(code)));
            }
        }

        /// Sets a property and waits until mpv has: the Surface's comings and goings, which
        /// must be done before Android takes the Surface away.
        pub fn set_now(&self, name: &str, value: &str) -> bool {
            let (k, v) = (c(name), c(value));
            // SAFETY: handle lives for the process, and both strings outlive the call.
            let code = unsafe { mpv_set_property_string(self.handle, k.as_ptr(), v.as_ptr()) };
            if code < 0 {
                crate::log(&format!("mpv: {name}={value}: {}", error(code)));
            }
            code >= 0
        }

        /// Hands mpv the window to draw into: a JNI global reference to a Surface, or 0.
        pub fn set_wid(&self, wid: i64) {
            let mut wid = wid;
            // SAFETY: handle lives for the process; FORMAT_INT64 reads one i64 from data,
            // which outlives the call.
            let code = unsafe {
                mpv_set_option(
                    self.handle,
                    c"wid".as_ptr(),
                    FORMAT_INT64,
                    (&mut wid as *mut i64).cast(),
                )
            };
            if code < 0 {
                crate::log(&format!("mpv: wid: {}", error(code)));
            }
        }

        /// A command, without waiting: a seek on a slow file never holds the caller. mpv
        /// keeps the order.
        pub fn command(&self, args: &[&str]) {
            let (_owned, mut ptrs) = argv(args);
            // SAFETY: handle lives for the process. mpv parses ptrs into its own command
            // before it returns.
            let code = unsafe { mpv_command_async(self.handle, 0, ptrs.as_mut_ptr()) };
            if code < 0 {
                crate::log(&format!("mpv: {args:?}: {}", error(code)));
            }
        }

        /// A command whose effect the next line reads (`sub-add`).
        pub fn command_now(&self, args: &[&str]) -> bool {
            let (_owned, mut ptrs) = argv(args);
            // SAFETY: handle lives for the process; ptrs and _owned outlive the call.
            unsafe { mpv_command(self.handle, ptrs.as_mut_ptr()) >= 0 }
        }

        pub fn get(&self, name: &str) -> Option<String> {
            let k = c(name);
            // SAFETY: handle lives for the process, and k outlives the call.
            let p = unsafe { mpv_get_property_string(self.handle, k.as_ptr()) };
            if p.is_null() {
                return None;
            }
            // SAFETY: p is a NUL-terminated string mpv allocated; copied, then freed once.
            let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
            unsafe { mpv_free(p.cast()) };
            Some(s)
        }
    }

    fn log_message(e: &mpv_event) {
        // SAFETY: only EVENT_LOG_MESSAGE events come here, whose data is a log message with
        // non-null prefix and text, valid until the next mpv_wait_event.
        let m = unsafe { &*(e.data as *const mpv_event_log_message) };
        let (prefix, text) = unsafe { (CStr::from_ptr(m.prefix), CStr::from_ptr(m.text)) };
        crate::log(&format!(
            "mpv[{}] {}",
            prefix.to_string_lossy(),
            text.to_string_lossy().trim_end()
        ));
    }

    fn pump(handle: *mut mpv_handle, listener: Listener) {
        loop {
            // SAFETY: mpv_wait_event never returns null, and this thread is the only
            // waiter. e lives one turn of the loop.
            let e = unsafe { &*mpv_wait_event(handle, -1.0) };
            match e.event_id {
                EVENT_SHUTDOWN => return,
                EVENT_FILE_LOADED => listener(Event::FileLoaded),
                EVENT_PLAYBACK_RESTART => listener(Event::Restarted),
                EVENT_SET_PROPERTY_REPLY | EVENT_COMMAND_REPLY if e.error < 0 => {
                    crate::log(&format!("mpv: a request failed: {}", error(e.error)));
                }
                EVENT_LOG_MESSAGE => log_message(e),
                EVENT_END_FILE => {
                    // SAFETY: an EVENT_END_FILE event's data is an mpv_event_end_file.
                    let end = unsafe { &*(e.data as *const mpv_event_end_file) };
                    let error = (end.reason == END_FILE_REASON_ERROR).then(|| error(end.error));
                    listener(Event::EndFile { error });
                }
                EVENT_PROPERTY_CHANGE => {
                    // SAFETY: an EVENT_PROPERTY_CHANGE event's data is an mpv_event_property.
                    let p = unsafe { &*(e.data as *const mpv_event_property) };
                    let Some((name, _)) = OBSERVED.get(e.reply_userdata as usize) else {
                        continue;
                    };
                    // SAFETY: p.data points to an int, a double or a char * as p.format
                    // says; FORMAT_NONE carries no data and falls to the last arm.
                    let value = unsafe {
                        match p.format {
                            FORMAT_FLAG => Value::Flag(*(p.data as *const i32) != 0),
                            FORMAT_DOUBLE => Value::Double(*(p.data as *const f64)),
                            FORMAT_STRING => Value::Text(
                                CStr::from_ptr(*(p.data as *const *const c_char))
                                    .to_string_lossy()
                                    .into_owned(),
                            ),
                            _ => Value::None,
                        }
                    };
                    listener(Event::Property(name, value));
                }
                _ => {}
            }
        }
    }
}

#[cfg(not(libmpv))]
mod host {
    use super::*;
    use std::sync::Arc;

    /// No libmpv linked: nothing opens, so nothing plays.
    pub struct Mpv;

    impl Mpv {
        pub fn new(
            _options: &[(&str, String)],
            _level: &str,
            _listener: Listener,
        ) -> Result<Arc<Mpv>, String> {
            Err(crate::player::word("player-android-only", &[]))
        }
        pub fn set(&self, _name: &str, _value: &str) {}
        pub fn set_now(&self, _name: &str, _value: &str) -> bool {
            false
        }
        pub fn set_wid(&self, _wid: i64) {}
        pub fn command(&self, _args: &[&str]) {}
        pub fn command_now(&self, _args: &[&str]) -> bool {
            false
        }
        pub fn get(&self, _name: &str) -> Option<String> {
            None
        }
    }
}
