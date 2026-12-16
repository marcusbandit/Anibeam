//! libmpv, the desktop's player, over its C API: one core per open episode, its events on a
//! thread of their own, and the picture drawn through the render API by `video.rs`.
//!
//! The libraries come from mpv-android's releases on Android (`scripts/fetch-mpv.sh`) and
//! from MPVKit's on the iPhone (`scripts/fetch-mpv-ios.sh`). Where build.rs links no libmpv
//! (`cfg(libmpv)` unset: the desktop the tests run on), the same type opens nothing and
//! every call is a no-op; the rest of the app, and its tests, build on the desktop all the
//! same. What the platform has to do before mpv starts is
//! `crate::platform::prepare_mpv`'s.

// Without libmpv the types stand in for a player that never opens.
#![cfg_attr(not(libmpv), allow(dead_code))]

use std::sync::Arc;

/// A property the player watches, with its value as mpv sent it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Flag(bool),
    Double(f64),
    Text(String),
    /// The property has no value right now, such as `time-pos` before a file plays.
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MpvEvent {
    FileLoaded,
    /// The file ended or failed to open; `error` carries mpv's word when it failed.
    EndFile {
        error: Option<String>,
    },
    Property(&'static str, Value),
}

/// What the player observes, with the format each is read in. `track-list` comes as JSON
/// text, the same list the desktop parses.
pub const OBSERVED: [(&str, Format); 11] = [
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("pause", Format::Flag),
    ("eof-reached", Format::Flag),
    ("seeking", Format::Flag),
    ("paused-for-cache", Format::Flag),
    ("track-list", Format::Text),
    ("aid", Format::Text),
    ("sid", Format::Text),
    ("sub-delay", Format::Double),
    ("audio-delay", Format::Double),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Flag,
    Double,
    Text,
}

/// The options set before mpv starts, the phone's own: the picture goes through the render
/// API, decoding uses MediaCodec with a copy back, which works with any GL context, and
/// sound goes to AudioTrack. No GL interop for hardware frames: the copy does not need it,
/// and the AImageReader one wants a Surface the render API never gives it. Anibeam's owned
/// options and the subtitle table follow at load.
///
/// `sub-font-size` is the size of a plain subtitle (SRT), which libass draws in the default
/// font, Liberation Sans (`platform::fontconfig_conf`). libass sizes a font by its height
/// metrics and Liberation Sans is shorter than Roboto, the font those subtitles used to come
/// out in, so the default of the pinned libmpv, 38 (measured: a plain subtitle's width grows
/// as this option does), would draw them about a fifth larger; 32 keeps them as they were.
#[cfg(not(target_os = "ios"))]
pub const BOOT_OPTIONS: [(&str, &str); 8] = [
    ("sub-font-size", "32"),
    ("gpu-hwdec-interop", "no"),
    ("vo", "libmpv"),
    ("opengl-es", "yes"),
    ("hwdec", "mediacodec-copy"),
    ("ao", "audiotrack,opensles"),
    ("idle", "yes"),
    ("terminal", "no"),
];

/// The iPhone's: the picture goes through the render API on OpenGL ES, decoding uses
/// VideoToolbox with a copy back into ordinary textures. Without the copy, mpv's `ios-gl`
/// interop maps the frames as luminance textures and their colour comes out purple and green
/// (#977). Sound goes to an AudioUnit, which sets up the app's audio session itself. Film grain
/// is the decoder's to apply: left to the GL renderer, this build's software HEVC frames come
/// out black or in streaks.
#[cfg(target_os = "ios")]
pub const BOOT_OPTIONS: [(&str, &str); 6] = [
    ("vo", "libmpv"),
    ("hwdec", "videotoolbox-copy"),
    ("vd-lavc-film-grain", "cpu"),
    ("ao", "audiounit"),
    ("idle", "yes"),
    ("terminal", "no"),
];

#[cfg(not(libmpv))]
pub use host::Mpv;
#[cfg(libmpv)]
pub use imp::{Headless, Mpv};

/// A decoded frame as `screenshot-raw` hands it back: `format` is mpv's name for the pixel
/// layout, and each row is `stride` bytes.
pub struct RawFrame {
    pub width: i64,
    pub height: i64,
    pub stride: i64,
    pub format: String,
    pub bytes: Vec<u8>,
}

pub type Listener = Box<dyn Fn(MpvEvent) + Send + 'static>;

#[cfg(libmpv)]
pub(crate) mod ffi {
    #![allow(non_camel_case_types, dead_code)]
    use std::ffi::{c_char, c_int, c_void};

    #[repr(C)]
    pub struct mpv_handle {
        _p: [u8; 0],
    }
    #[repr(C)]
    pub struct mpv_render_context {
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
    #[repr(C)]
    pub struct mpv_render_param {
        pub kind: c_int,
        pub data: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_opengl_init_params {
        pub get_proc_address:
            Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
        pub get_proc_address_ctx: *mut c_void,
    }
    #[repr(C)]
    pub struct mpv_opengl_fbo {
        pub fbo: c_int,
        pub w: c_int,
        pub h: c_int,
        pub internal_format: c_int,
    }

    #[repr(C)]
    pub struct mpv_node {
        pub u: mpv_node_u,
        pub format: c_int,
    }
    #[repr(C)]
    pub union mpv_node_u {
        pub string: *mut c_char,
        pub flag: c_int,
        pub int64: i64,
        pub double: f64,
        pub list: *mut mpv_node_list,
        pub ba: *mut mpv_byte_array,
    }
    #[repr(C)]
    pub struct mpv_node_list {
        pub num: c_int,
        pub values: *mut mpv_node,
        pub keys: *mut *mut c_char,
    }
    #[repr(C)]
    pub struct mpv_byte_array {
        pub data: *mut c_void,
        pub size: usize,
    }

    pub const FORMAT_NONE: c_int = 0;
    pub const FORMAT_STRING: c_int = 1;
    pub const FORMAT_FLAG: c_int = 3;
    pub const FORMAT_INT64: c_int = 4;
    pub const FORMAT_DOUBLE: c_int = 5;
    pub const FORMAT_NODE_MAP: c_int = 8;
    pub const FORMAT_BYTE_ARRAY: c_int = 9;

    pub const EVENT_NONE: c_int = 0;
    pub const EVENT_SHUTDOWN: c_int = 1;
    pub const EVENT_LOG_MESSAGE: c_int = 2;
    pub const EVENT_SET_PROPERTY_REPLY: c_int = 4;
    pub const EVENT_COMMAND_REPLY: c_int = 5;
    pub const EVENT_END_FILE: c_int = 7;
    pub const EVENT_FILE_LOADED: c_int = 8;
    pub const EVENT_PLAYBACK_RESTART: c_int = 21;
    pub const EVENT_PROPERTY_CHANGE: c_int = 22;

    pub const END_FILE_REASON_ERROR: c_int = 4;

    pub const RENDER_PARAM_INVALID: c_int = 0;
    pub const RENDER_PARAM_API_TYPE: c_int = 1;
    pub const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
    pub const RENDER_PARAM_OPENGL_FBO: c_int = 3;
    pub const RENDER_PARAM_FLIP_Y: c_int = 4;
    pub const RENDER_UPDATE_FRAME: u64 = 1;

    unsafe extern "C" {
        pub fn mpv_create() -> *mut mpv_handle;
        pub fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
        pub fn mpv_terminate_destroy(ctx: *mut mpv_handle);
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
        pub fn mpv_command_ret(
            ctx: *mut mpv_handle,
            args: *mut *const c_char,
            result: *mut mpv_node,
        ) -> c_int;
        pub fn mpv_free_node_contents(node: *mut mpv_node);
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
        pub fn mpv_wakeup(ctx: *mut mpv_handle);
        pub fn mpv_request_log_messages(ctx: *mut mpv_handle, min_level: *const c_char) -> c_int;
        pub fn mpv_error_string(error: c_int) -> *const c_char;

        pub fn mpv_render_context_create(
            res: *mut *mut mpv_render_context,
            mpv: *mut mpv_handle,
            params: *mut mpv_render_param,
        ) -> c_int;
        pub fn mpv_render_context_set_update_callback(
            ctx: *mut mpv_render_context,
            callback: Option<unsafe extern "C" fn(*mut c_void)>,
            callback_ctx: *mut c_void,
        );
        pub fn mpv_render_context_update(ctx: *mut mpv_render_context) -> u64;
        pub fn mpv_render_context_render(
            ctx: *mut mpv_render_context,
            params: *mut mpv_render_param,
        ) -> c_int;
        pub fn mpv_render_context_report_swap(ctx: *mut mpv_render_context);
        pub fn mpv_render_context_free(ctx: *mut mpv_render_context);
    }
}

#[cfg(libmpv)]
mod imp {
    use super::*;
    use std::ffi::{CStr, CString, c_char};

    use ffi::*;

    pub struct Mpv {
        pub(crate) handle: *mut mpv_handle,
        events: std::sync::Mutex<Option<std::thread::JoinHandle<()>>>,
    }

    // SAFETY: libmpv's client API is thread safe: every call takes the core's own lock.
    // Only the event thread calls mpv_wait_event, and Drop joins it before destroying.
    unsafe impl Send for Mpv {}
    unsafe impl Sync for Mpv {}

    fn c(s: &str) -> CString {
        CString::new(s.replace('\0', "")).unwrap()
    }

    fn error(code: i32) -> String {
        // SAFETY: mpv_error_string returns a static NUL-terminated string for any code.
        unsafe { CStr::from_ptr(mpv_error_string(code)) }
            .to_string_lossy()
            .into_owned()
    }

    /// `args` as the NULL-ended array of C strings mpv's commands take. The strings own the
    /// memory the pointers point into, so both have to outlive the call.
    fn argv(args: &[&str]) -> (Vec<CString>, Vec<*const c_char>) {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        (owned, ptrs)
    }

    /// A blocking command on `handle`; true when mpv took it.
    fn command_sync(handle: *mut mpv_handle, args: &[&str]) -> bool {
        let (_owned, mut ptrs) = argv(args);
        // SAFETY: both callers pass their own live handle. ptrs is a NULL-ended array into
        // _owned, and both outlive this blocking call.
        unsafe { mpv_command(handle, ptrs.as_mut_ptr()) >= 0 }
    }

    /// Writes a log message event to the app's log, tagged `tag`.
    fn log_message(tag: &str, e: &mpv_event) {
        // SAFETY: callers pass only EVENT_LOG_MESSAGE events, whose data is a log message with
        // non-null prefix and text, valid until the next mpv_wait_event on that handle.
        let m = unsafe { &*(e.data as *const mpv_event_log_message) };
        let (prefix, text) = unsafe { (CStr::from_ptr(m.prefix), CStr::from_ptr(m.text)) };
        crate::local::log(&format!(
            "{tag}[{}] {}",
            prefix.to_string_lossy(),
            text.to_string_lossy().trim_end()
        ));
    }

    /// A new core with `options` set and warnings logged, initialized; None when mpv
    /// cannot start, with the reason.
    fn start<'a>(
        options: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<*mut mpv_handle, String> {
        // SAFETY: mpv_create takes no arguments; a null result is handled below.
        let handle = unsafe { mpv_create() };
        if handle.is_null() {
            return Err(tr!("player-mpv-no-start"));
        }
        for (k, v) in options {
            let (k, v) = (c(k), c(v));
            // SAFETY: handle is a fresh core not yet initialized, and k and v outlive the call.
            unsafe { mpv_set_option_string(handle, k.as_ptr(), v.as_ptr()) };
        }
        // mpv's own warnings and errors go to the log beside the app's.
        // SAFETY: handle is live and not yet initialized; the level is a static C string.
        unsafe { mpv_request_log_messages(handle, c"warn".as_ptr()) };
        let code = unsafe { mpv_initialize(handle) };
        if code < 0 {
            // SAFETY: initialize failed and nothing else holds handle, so it is destroyed once.
            unsafe { mpv_terminate_destroy(handle) };
            return Err(tr!("player-mpv-no-start-why", why = error(code)));
        }
        Ok(handle)
    }

    impl Mpv {
        pub fn new(listener: Listener) -> Result<Arc<Mpv>, String> {
            crate::platform::prepare_mpv();
            // The emulator's MediaCodec H.264 decoder (c2.goldfish) streaks the picture with
            // black lines through the copy, and the iOS Simulator has no dependable
            // VideoToolbox to GL path; software decoding is clean on both.
            let software = crate::platform::emulator();
            let handle = start(BOOT_OPTIONS.into_iter().map(|(k, v)| {
                if k == "hwdec" && software {
                    (k, "no")
                } else {
                    (k, v)
                }
            }))?;
            for (i, (name, format)) in OBSERVED.iter().enumerate() {
                let format = match format {
                    Format::Flag => FORMAT_FLAG,
                    Format::Double => FORMAT_DOUBLE,
                    Format::Text => FORMAT_STRING,
                };
                let name = c(name);
                // SAFETY: handle was just initialized, and mpv copies name before returning.
                unsafe { mpv_observe_property(handle, i as u64, name.as_ptr(), format) };
            }
            let mpv = Arc::new(Mpv {
                handle,
                events: std::sync::Mutex::new(None),
            });
            let raw = handle as usize;
            let thread = std::thread::Builder::new()
                .name("mpv-events".into())
                .spawn(move || pump(raw as *mut mpv_handle, listener))
                .map_err(|e| e.to_string())?;
            *mpv.events.lock().unwrap() = Some(thread);
            Ok(mpv)
        }

        /// Sets a property without waiting on the core, so a tap never holds the UI thread
        /// while a slow file opens. mpv copies the value and keeps the order of the calls.
        pub fn set(&self, name: &str, value: &str) {
            let (k, v) = (c(name), c(value));
            let mut p = v.as_ptr();
            // SAFETY: handle lives until Drop. For FORMAT_STRING mpv reads the char ** and copies
            // the string before returning, so k, v and p only need to outlive the call.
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
                crate::local::log(&format!("mpv: {name}={value}: {}", error(code)));
            }
        }

        pub fn command(&self, args: &[&str]) {
            let (_owned, mut ptrs) = argv(args);
            // Async, so a seek on a slow file never holds the UI thread; mpv keeps the order.
            // SAFETY: handle lives until Drop. mpv parses ptrs into its own command before it
            // returns, so the NULL-ended array and _owned only need to outlive the call.
            let code = unsafe { mpv_command_async(self.handle, 0, ptrs.as_mut_ptr()) };
            if code < 0 {
                crate::local::log(&format!("mpv: {args:?}: {}", error(code)));
            }
        }

        /// A blocking command, for the few whose effect the next line reads (sub-add).
        pub fn command_now(&self, args: &[&str]) -> bool {
            command_sync(self.handle, args)
        }

        pub fn get(&self, name: &str) -> Option<String> {
            let k = c(name);
            // SAFETY: handle lives until Drop, and k outlives the call.
            let p = unsafe { mpv_get_property_string(self.handle, k.as_ptr()) };
            if p.is_null() {
                return None;
            }
            // SAFETY: p is a non-null NUL-terminated string mpv allocated. It is copied, then
            // freed once with mpv_free.
            let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
            unsafe { mpv_free(p.cast()) };
            Some(s)
        }
    }

    impl Drop for Mpv {
        fn drop(&mut self) {
            // The event thread ends on the shutdown event that terminate sends; it must be
            // gone before the handle is, so it is woken and joined first.
            self.command(&["quit"]);
            // SAFETY: handle is still live; mpv_wakeup only wakes the event thread's wait.
            unsafe { mpv_wakeup(self.handle) };
            if let Some(t) = self.events.lock().unwrap().take() {
                let _ = t.join();
            }
            // SAFETY: the last Arc is gone and the event thread is joined, so nothing else uses
            // handle. It is destroyed once.
            unsafe { mpv_terminate_destroy(self.handle) };
        }
    }

    /// A core with no picture, no sound and no event thread, driven from the thread that
    /// owns it: the seek preview's. Dropping it destroys the core.
    pub struct Headless {
        handle: *mut mpv_handle,
        tag: &'static str,
    }

    impl Headless {
        /// A core with `options`, whose log lines carry `tag`.
        pub fn open(tag: &'static str, options: &[(&str, &str)]) -> Option<Headless> {
            let handle = start(options.iter().copied())
                .inspect_err(|e| crate::local::log(&format!("{tag}: {e}")))
                .ok()?;
            Some(Headless { handle, tag })
        }

        pub fn command(&self, args: &[&str]) -> bool {
            command_sync(self.handle, args)
        }

        /// Waits up to `secs` for an event of `id`; false on a timeout, an end or a
        /// shutdown. Log messages that come in meanwhile go to the log.
        pub fn wait_for(&self, id: std::ffi::c_int, secs: f64) -> bool {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(secs);
            loop {
                let left = deadline
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs_f64();
                if left <= 0.0 {
                    return false;
                }
                // SAFETY: mpv_wait_event never returns null. Headless is not Send, so this
                // thread is the only waiter, and e is not kept past this turn of the loop.
                let e = unsafe { &*mpv_wait_event(self.handle, left) };
                match e.event_id {
                    x if x == id => return true,
                    EVENT_LOG_MESSAGE => log_message(self.tag, e),
                    EVENT_SHUTDOWN | EVENT_END_FILE => return false,
                    _ => {}
                }
            }
        }

        /// `screenshot-raw video`: the decoded frame after any filter, copied out of mpv.
        pub fn screenshot_raw(&self) -> Option<RawFrame> {
            let (_owned, mut ptrs) = argv(&["screenshot-raw", "video"]);
            let mut node = mpv_node {
                u: mpv_node_u { int64: 0 },
                format: FORMAT_NONE,
            };
            // SAFETY: handle is live, ptrs is a NULL-ended array into _owned, and node is an out
            // slot mpv fills.
            let code = unsafe { mpv_command_ret(self.handle, ptrs.as_mut_ptr(), &mut node) };
            if code < 0 {
                crate::local::log(&format!("{}: screenshot-raw failed {code}", self.tag));
                return None;
            }
            // SAFETY: a successful mpv_command_ret filled node. It is read, then freed once.
            let frame = unsafe { raw_frame(&node) };
            unsafe { mpv_free_node_contents(&mut node) };
            frame
        }
    }

    impl Drop for Headless {
        fn drop(&mut self) {
            // SAFETY: Headless has no event thread and owns handle alone; it is destroyed once.
            unsafe { mpv_terminate_destroy(self.handle) };
        }
    }

    /// The fields of a `screenshot-raw` node map, copied out.
    ///
    /// # Safety
    /// `node` is a result mpv filled in and has not freed yet.
    unsafe fn raw_frame(node: &mpv_node) -> Option<RawFrame> {
        if node.format != FORMAT_NODE_MAP {
            return None;
        }
        // SAFETY: a FORMAT_NODE_MAP node's u.list points to its mpv_node_list, and the caller
        // promises mpv filled node and has not freed it.
        let list = unsafe { &*node.u.list };
        let mut frame = RawFrame {
            width: 0,
            height: 0,
            stride: 0,
            format: String::new(),
            bytes: Vec::new(),
        };
        for i in 0..list.num as usize {
            // SAFETY: i < num, and a map's keys and values arrays each hold num entries, every
            // key a NUL-terminated string.
            let key = unsafe { CStr::from_ptr(*list.keys.add(i)) }.to_string_lossy();
            let v = unsafe { &*list.values.add(i) };
            match (key.as_ref(), v.format) {
                // SAFETY: each union field is read only under the format that says it is set.
                ("w", FORMAT_INT64) => frame.width = unsafe { v.u.int64 },
                ("h", FORMAT_INT64) => frame.height = unsafe { v.u.int64 },
                ("stride", FORMAT_INT64) => frame.stride = unsafe { v.u.int64 },
                ("format", FORMAT_STRING) => {
                    // SAFETY: a FORMAT_STRING value is a NUL-terminated string.
                    frame.format = unsafe { CStr::from_ptr(v.u.string) }
                        .to_string_lossy()
                        .into_owned()
                }
                ("data", FORMAT_BYTE_ARRAY) => {
                    // SAFETY: a FORMAT_BYTE_ARRAY value points to an mpv_byte_array, whose data
                    // holds size bytes.
                    let ba = unsafe { &*v.u.ba };
                    frame.bytes =
                        unsafe { std::slice::from_raw_parts(ba.data as *const u8, ba.size) }
                            .to_vec();
                }
                _ => {}
            }
        }
        Some(frame)
    }

    fn pump(handle: *mut mpv_handle, listener: Listener) {
        loop {
            // SAFETY: mpv_wait_event never returns null, and this thread is the handle's only
            // waiter. Mpv::drop joins it before destroying the handle; e lives one turn.
            let e = unsafe { &*mpv_wait_event(handle, -1.0) };
            match e.event_id {
                EVENT_SHUTDOWN => return,
                EVENT_FILE_LOADED => listener(MpvEvent::FileLoaded),
                // The async sets and commands answer here; only a refusal is worth a line.
                EVENT_SET_PROPERTY_REPLY | EVENT_COMMAND_REPLY if e.error < 0 => {
                    crate::local::log(&format!(
                        "mpv: an async request failed: {}",
                        super::imp::error(e.error)
                    ));
                }
                EVENT_LOG_MESSAGE => log_message("mpv", e),
                EVENT_END_FILE => {
                    // SAFETY: an EVENT_END_FILE event's data is an mpv_event_end_file.
                    let end = unsafe { &*(e.data as *const mpv_event_end_file) };
                    let error =
                        (end.reason == END_FILE_REASON_ERROR).then(|| super::imp::error(end.error));
                    listener(MpvEvent::EndFile { error });
                }
                EVENT_PROPERTY_CHANGE => {
                    // SAFETY: an EVENT_PROPERTY_CHANGE event's data is an mpv_event_property.
                    let p = unsafe { &*(e.data as *const mpv_event_property) };
                    let Some((name, _)) = OBSERVED.get(e.reply_userdata as usize) else {
                        continue;
                    };
                    // SAFETY: p.data points to an int, a double or a char * as p.format says.
                    // FORMAT_NONE carries no data and falls to the last arm.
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
                    listener(MpvEvent::Property(name, value));
                }
                _ => {}
            }
        }
    }
}

#[cfg(not(libmpv))]
mod host {
    use super::*;

    /// No libmpv linked: nothing opens, so nothing plays.
    pub struct Mpv;

    impl Mpv {
        pub fn new(_listener: Listener) -> Result<Arc<Mpv>, String> {
            Err(tr!("player-android-only"))
        }
        pub fn set(&self, _name: &str, _value: &str) {}
        pub fn command(&self, _args: &[&str]) {}
        pub fn command_now(&self, _args: &[&str]) -> bool {
            false
        }
        pub fn get(&self, _name: &str) -> Option<String> {
            None
        }
    }
}
