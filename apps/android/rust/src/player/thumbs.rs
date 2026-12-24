//! The seek preview, as the Slint app has it: a second libmpv core on the same file, with no
//! picture and no sound, that seeks to the keyframe under the finger and hands the page a
//! small frame for the bubble over the seek bar. It lives on a thread of its own, starts at
//! the first drag of an episode rather than with the episode, and only ever works on the
//! newest spot, so a fast drag never queues a backlog.
//!
//! The page asks through `PlayerThumbs.at` and hears through `PlayerThumbs.listen`
//! (`player/PlayerPreviews.kt`); nothing here goes through the door or the player's lock.

#![cfg_attr(not(libmpv), allow(dead_code))]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard};

/// One preview frame: `pixels` are ARGB, a row of `width` after another.
pub struct Shot {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<i32>,
    /// Where the frame was asked for, in seconds.
    pub at: f64,
}

/// The file the next drag previews, and the core working on it once one did.
#[derive(Default)]
struct Here {
    path: Option<String>,
    asks: Option<Sender<f64>>,
    /// Cores started for this file. One that ended early, such as a file slow to open, is
    /// started again at the next ask, a few times at most.
    tries: u8,
}

/// How many cores one file may start.
const TRIES: u8 = 3;

static HERE: Mutex<Here> = Mutex::new(Here {
    path: None,
    asks: None,
    tries: 0,
});

fn here() -> MutexGuard<'static, Here> {
    HERE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new episode: its file is previewed from its first drag. The last one's core ends.
pub fn prepare(path: &str) {
    let mut h = here();
    if h.path.as_deref() == Some(path) {
        return;
    }
    h.path = Some(path.to_string());
    // Dropping the sender ends the thread, which closes its core
    h.asks = None;
    h.tries = 0;
}

/// The player closed: nothing more to preview.
pub fn close() {
    *here() = Here::default();
}

/// The frame at `t` seconds; a newer ask replaces one not yet started.
pub fn at(t: f64) {
    let mut h = here();
    // A core that ended early hung up: the next one may start
    if let Some(tx) = &h.asks
        && tx.send(t).is_ok()
    {
        return;
    }
    h.asks = None;
    if h.tries >= TRIES {
        return;
    }
    let Some(path) = h.path.clone() else {
        return;
    };
    h.tries += 1;
    let (tx, rx) = channel();
    let started = std::thread::Builder::new()
        .name("mpv-thumbs".into())
        .spawn(move || imp::run(&path, rx, deliver));
    if started.is_ok() && tx.send(t).is_ok() {
        h.asks = Some(tx);
    }
}

/// Waits for an ask, then takes every ask already queued behind it and keeps the newest.
fn newest(rx: &Receiver<f64>) -> Option<f64> {
    let mut t = rx.recv().ok()?;
    while let Ok(n) = rx.try_recv() {
        t = n;
    }
    Some(t)
}

/// The width the frames are scaled to before they leave mpv.
const WIDTH: u32 = 320;

/// A frame as `screenshot-raw` hands it back.
struct Raw<'a> {
    width: i64,
    height: i64,
    stride: i64,
    format: &'a str,
    bytes: &'a [u8],
}

/// The frame as the page draws it: ARGB from mpv's `bgr0`, without the rows' padding. None,
/// with a log line, for anything else, such as a frame shorter than its own size says.
fn to_shot(raw: &Raw, at: f64) -> Option<Shot> {
    let (w, h, stride) = (raw.width, raw.height, raw.stride);
    if w <= 0
        || h <= 0
        || stride < w * 4
        || raw.bytes.len() < (stride * h) as usize
        || raw.format != "bgr0"
    {
        crate::log(&format!(
            "thumbs: odd frame {w}x{h} stride {stride} {} {} bytes",
            raw.format,
            raw.bytes.len()
        ));
        return None;
    }
    let (wu, hu, stride) = (w as usize, h as usize, stride as usize);
    let mut pixels = Vec::with_capacity(wu * hu);
    for row in raw.bytes.chunks(stride).take(hu) {
        for px in row[..wu * 4].as_chunks::<4>().0 {
            let (b, g, r) = (px[0] as u32, px[1] as u32, px[2] as u32);
            pixels.push((0xff00_0000 | (r << 16) | (g << 8) | b) as i32);
        }
    }
    Some(Shot {
        width: w as i32,
        height: h as i32,
        pixels,
        at,
    })
}

#[cfg(target_os = "android")]
mod java {
    use jni::objects::{GlobalRef, JClass, JObject, JValue};
    use jni::sys::jdouble;
    use jni::{JNIEnv, JavaVM};
    use std::sync::Mutex;

    use super::Shot;

    /// The page's ear: `PlayerThumbs.Sink`.
    pub static SINK: Mutex<Option<(JavaVM, GlobalRef)>> = Mutex::new(None);

    pub fn deliver(shot: Shot) {
        let held = SINK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((vm, sink)) = held.as_ref() else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread_as_daemon() else {
            return;
        };
        let sent = env.with_local_frame(4, |env| {
            let pixels = env.new_int_array(shot.pixels.len() as i32)?;
            env.set_int_array_region(&pixels, 0, &shot.pixels)?;
            env.call_method(
                sink,
                "shot",
                "(II[ID)V",
                &[
                    JValue::Int(shot.width),
                    JValue::Int(shot.height),
                    JValue::Object(&pixels),
                    JValue::Double(shot.at),
                ],
            )?;
            Ok::<(), jni::errors::Error>(())
        });
        if let Err(e) = sent {
            let _ = env.exception_clear();
            crate::log(&format!("thumbs: the page did not hear: {e}"));
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerThumbs_listen<'a>(
        env: JNIEnv<'a>,
        _: JClass<'a>,
        sink: JObject<'a>,
    ) {
        let (Ok(vm), Ok(sink)) = (env.get_java_vm(), env.new_global_ref(sink)) else {
            return;
        };
        *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some((vm, sink));
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_marcusrosado_anibeam_player_PlayerThumbs_at<'a>(
        _: JNIEnv<'a>,
        _: JClass<'a>,
        at: jdouble,
    ) {
        let _ = std::panic::catch_unwind(|| super::at(at));
    }
}

#[cfg(target_os = "android")]
use java::deliver;

#[cfg(not(target_os = "android"))]
fn deliver(_: Shot) {}

#[cfg(libmpv)]
mod imp {
    #![allow(non_camel_case_types)]
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::time::{Duration, Instant};

    use super::{Raw, Receiver, Shot, WIDTH, newest, to_shot};

    #[repr(C)]
    struct mpv_handle {
        _p: [u8; 0],
    }
    #[repr(C)]
    struct mpv_event {
        event_id: c_int,
        error: c_int,
        reply_userdata: u64,
        data: *mut c_void,
    }
    #[repr(C)]
    struct mpv_node {
        u: mpv_node_u,
        format: c_int,
    }
    #[repr(C)]
    union mpv_node_u {
        string: *mut c_char,
        flag: c_int,
        int64: i64,
        double: f64,
        list: *mut mpv_node_list,
        ba: *mut mpv_byte_array,
    }
    #[repr(C)]
    struct mpv_node_list {
        num: c_int,
        values: *mut mpv_node,
        keys: *mut *mut c_char,
    }
    #[repr(C)]
    struct mpv_byte_array {
        data: *mut c_void,
        size: usize,
    }

    const EVENT_NONE: c_int = 0;
    const FORMAT_NONE: c_int = 0;
    const FORMAT_STRING: c_int = 1;
    const FORMAT_INT64: c_int = 4;
    const FORMAT_NODE_MAP: c_int = 8;
    const FORMAT_BYTE_ARRAY: c_int = 9;
    const EVENT_SHUTDOWN: c_int = 1;
    const EVENT_END_FILE: c_int = 7;
    const EVENT_FILE_LOADED: c_int = 8;
    const EVENT_PLAYBACK_RESTART: c_int = 21;

    unsafe extern "C" {
        fn mpv_create() -> *mut mpv_handle;
        fn mpv_initialize(ctx: *mut mpv_handle) -> c_int;
        fn mpv_terminate_destroy(ctx: *mut mpv_handle);
        fn mpv_set_option_string(
            ctx: *mut mpv_handle,
            name: *const c_char,
            data: *const c_char,
        ) -> c_int;
        fn mpv_command(ctx: *mut mpv_handle, args: *mut *const c_char) -> c_int;
        fn mpv_command_ret(
            ctx: *mut mpv_handle,
            args: *mut *const c_char,
            result: *mut mpv_node,
        ) -> c_int;
        fn mpv_free_node_contents(node: *mut mpv_node);
        fn mpv_wait_event(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
    }

    fn c(s: &str) -> CString {
        CString::new(s.replace('\0', "")).unwrap_or_default()
    }

    fn argv(args: &[&str]) -> (Vec<CString>, Vec<*const c_char>) {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        (owned, ptrs)
    }

    /// A core with no picture, no sound and no event thread, driven from the thread that owns
    /// it. Dropping it destroys the core.
    struct Headless {
        handle: *mut mpv_handle,
    }

    impl Headless {
        fn open(options: &[(&str, &str)]) -> Option<Headless> {
            // SAFETY: mpv_create takes no arguments; a null result is handled.
            let handle = unsafe { mpv_create() };
            if handle.is_null() {
                crate::log("thumbs: mpv did not start");
                return None;
            }
            for (k, v) in options {
                let (ck, cv) = (c(k), c(v));
                // SAFETY: handle is a fresh core not yet initialized; both strings outlive
                // the call, which copies them.
                unsafe { mpv_set_option_string(handle, ck.as_ptr(), cv.as_ptr()) };
            }
            // SAFETY: handle is live and not yet initialized.
            if unsafe { mpv_initialize(handle) } < 0 {
                // SAFETY: initialize failed and nothing else holds handle.
                unsafe { mpv_terminate_destroy(handle) };
                crate::log("thumbs: mpv did not initialize");
                return None;
            }
            Some(Headless { handle })
        }

        fn command(&self, args: &[&str]) -> bool {
            let (_owned, mut ptrs) = argv(args);
            // SAFETY: handle is live, and ptrs is a NULL-ended array into _owned, both alive
            // through this blocking call.
            unsafe { mpv_command(self.handle, ptrs.as_mut_ptr()) >= 0 }
        }

        /// Waits up to `secs` for an event of `id`; false on a timeout, an end or a shutdown.
        fn wait_for(&self, id: c_int, secs: f64) -> bool {
            let deadline = Instant::now() + Duration::from_secs_f64(secs);
            loop {
                let left = deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64();
                if left <= 0.0 {
                    return false;
                }
                // SAFETY: mpv_wait_event never returns null. This thread is the core's only
                // waiter, and e is not kept past this turn of the loop.
                let e = unsafe { &*mpv_wait_event(self.handle, left) };
                match e.event_id {
                    x if x == id => return true,
                    EVENT_SHUTDOWN | EVENT_END_FILE => return false,
                    _ => {}
                }
            }
        }

        /// Lets go of every event already waiting, so the next wait hears only what follows.
        fn drain(&self) {
            loop {
                // SAFETY: as in wait_for; a timeout of 0 returns at once.
                let e = unsafe { &*mpv_wait_event(self.handle, 0.0) };
                if e.event_id == EVENT_NONE {
                    return;
                }
            }
        }

        /// `screenshot-raw video`: the decoded frame after the scale filter, as a shot.
        fn shot(&self, at: f64) -> Option<Shot> {
            let (_owned, mut ptrs) = argv(&["screenshot-raw", "video"]);
            let mut node = mpv_node {
                u: mpv_node_u { int64: 0 },
                format: FORMAT_NONE,
            };
            // SAFETY: handle is live, ptrs is a NULL-ended array into _owned, and node is an
            // out slot mpv fills.
            let code = unsafe { mpv_command_ret(self.handle, ptrs.as_mut_ptr(), &mut node) };
            if code < 0 {
                crate::log(&format!("thumbs: screenshot-raw failed {code}"));
                return None;
            }
            // SAFETY: a successful mpv_command_ret filled node. It is read, then freed once.
            let shot = unsafe { read(&node, at) };
            unsafe { mpv_free_node_contents(&mut node) };
            shot
        }
    }

    impl Drop for Headless {
        fn drop(&mut self) {
            // SAFETY: Headless owns handle alone and has no event thread; it is destroyed once.
            unsafe { mpv_terminate_destroy(self.handle) };
        }
    }

    /// The fields of a `screenshot-raw` node map, made into a shot before mpv frees them.
    ///
    /// # Safety
    /// `node` is a result mpv filled in and has not freed yet.
    unsafe fn read(node: &mpv_node, at: f64) -> Option<Shot> {
        if node.format != FORMAT_NODE_MAP {
            return None;
        }
        // SAFETY: a FORMAT_NODE_MAP node's u.list points to its mpv_node_list.
        let list = unsafe { &*node.u.list };
        let (mut width, mut height, mut stride) = (0, 0, 0);
        let mut format = String::new();
        let mut bytes: &[u8] = &[];
        for i in 0..list.num as usize {
            // SAFETY: i < num, and a map's keys and values arrays each hold num entries, every
            // key a NUL-terminated string.
            let key = unsafe { CStr::from_ptr(*list.keys.add(i)) }.to_string_lossy();
            let v = unsafe { &*list.values.add(i) };
            match (key.as_ref(), v.format) {
                // SAFETY: each union field is read only under the format that says it is set.
                ("w", FORMAT_INT64) => width = unsafe { v.u.int64 },
                ("h", FORMAT_INT64) => height = unsafe { v.u.int64 },
                ("stride", FORMAT_INT64) => stride = unsafe { v.u.int64 },
                ("format", FORMAT_STRING) => {
                    // SAFETY: a FORMAT_STRING value is a NUL-terminated string.
                    format = unsafe { CStr::from_ptr(v.u.string) }
                        .to_string_lossy()
                        .into_owned()
                }
                ("data", FORMAT_BYTE_ARRAY) => {
                    // SAFETY: a FORMAT_BYTE_ARRAY value points to an mpv_byte_array whose
                    // data holds size bytes, alive until the node is freed after this read.
                    let ba = unsafe { &*v.u.ba };
                    if ba.size > 0 && !ba.data.is_null() {
                        bytes =
                            unsafe { std::slice::from_raw_parts(ba.data as *const u8, ba.size) };
                    }
                }
                _ => {}
            }
        }
        to_shot(
            &Raw {
                width,
                height,
                stride,
                format: &format,
                bytes,
            },
            at,
        )
    }

    pub fn run(path: &str, rx: Receiver<f64>, deliver: impl Fn(Shot)) {
        let scale = format!("scale=w={WIDTH}:h=-2");
        let options = [
            ("vo", "null"),
            ("ao", "null"),
            ("aid", "no"),
            ("sid", "no"),
            // Software decoding: a preview needs the frame in memory, and MediaCodec is busy
            // with the episode itself
            ("hwdec", "no"),
            ("pause", "yes"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("terminal", "no"),
            ("config", "no"),
            ("load-scripts", "no"),
            ("osc", "no"),
            ("ytdl", "no"),
            ("load-stats-overlay", "no"),
            ("load-console", "no"),
            ("load-auto-profiles", "no"),
            ("load-select", "no"),
            ("load-commands", "no"),
            ("load-positioning", "no"),
            ("hr-seek", "no"),
            ("vd-lavc-skiploopfilter", "all"),
            ("vd-lavc-fast", "yes"),
            ("vd-lavc-threads", "2"),
            ("cache", "no"),
            ("vf", scale.as_str()),
        ];
        let Some(mpv) = Headless::open(&options) else {
            return;
        };
        if !(mpv.command(&["loadfile", path]) && mpv.wait_for(EVENT_FILE_LOADED, 10.0)) {
            crate::log("thumbs: the file did not open");
            return;
        }
        // The load's own first frame, which a seek must not take for its own
        mpv.wait_for(EVENT_PLAYBACK_RESTART, 5.0);
        while let Some(t) = newest(&rx) {
            // A seek that timed out may still answer: its restart is not this one's
            mpv.drain();
            if !mpv.command(&["seek", &t.to_string(), "absolute+keyframes"]) {
                continue;
            }
            if !mpv.wait_for(EVENT_PLAYBACK_RESTART, 3.0) {
                crate::log("thumbs: no picture after a seek");
                continue;
            }
            if let Some(shot) = mpv.shot(t) {
                deliver(shot);
            }
        }
    }
}

#[cfg(not(libmpv))]
mod imp {
    use super::{Receiver, Shot, newest};

    /// No libmpv linked: the asks are drained and nothing comes back.
    pub fn run(_path: &str, rx: Receiver<f64>, _deliver: impl Fn(Shot)) {
        while newest(&rx).is_some() {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(width: i64, height: i64, stride: i64, format: &'static str, bytes: &[u8]) -> Shot {
        to_shot(
            &Raw {
                width,
                height,
                stride,
                format,
                bytes,
            },
            1.5,
        )
        .unwrap()
    }

    #[test]
    fn bgr0_rows_become_argb_without_the_padding() {
        // Two pixels a row, a row of 12 bytes: 4 of padding
        let bytes = [
            1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 9, 9, //
            7, 8, 9, 0, 10, 11, 12, 0, 9, 9, 9, 9,
        ];
        let s = raw(2, 2, 12, "bgr0", &bytes);
        assert_eq!((s.width, s.height, s.at), (2, 2, 1.5));
        assert_eq!(s.pixels[0], 0xff03_0201_u32 as i32);
        assert_eq!(s.pixels[3], 0xff0c_0b0a_u32 as i32);
        assert_eq!(s.pixels.len(), 4);
    }

    #[test]
    fn a_frame_that_does_not_add_up_is_dropped() {
        let at = |w, h, stride, format, len: usize| {
            to_shot(
                &Raw {
                    width: w,
                    height: h,
                    stride,
                    format,
                    bytes: &vec![0; len],
                },
                0.0,
            )
        };
        assert!(at(2, 2, 8, "bgr0", 15).is_none());
        assert!(at(2, 2, 4, "bgr0", 16).is_none());
        assert!(at(2, 2, 8, "rgba", 16).is_none());
        assert!(at(0, 2, 8, "bgr0", 16).is_none());
        assert!(at(2, 2, 8, "bgr0", 16).is_some());
    }

    #[test]
    fn the_newest_ask_wins() {
        let (tx, rx) = channel();
        for t in [1.0, 2.0, 3.0] {
            tx.send(t).unwrap();
        }
        assert_eq!(newest(&rx), Some(3.0));
        drop(tx);
        assert_eq!(newest(&rx), None);
    }

    /// The two tests below share the one preview there is.
    static ONE: Mutex<()> = Mutex::new(());

    #[test]
    fn a_new_file_drops_the_old_core_and_closing_forgets_the_file() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        prepare("/s/a.mkv");
        assert_eq!(here().path.as_deref(), Some("/s/a.mkv"));
        at(3.0);
        assert!(here().asks.is_some());
        prepare("/s/b.mkv");
        assert!(here().asks.is_none());
        close();
        assert!(here().path.is_none());
        at(3.0);
        assert!(here().asks.is_none());
    }

    #[test]
    fn a_core_that_ended_is_started_again_a_few_times() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        prepare("/s/c.mkv");
        // Without libmpv the core drains its asks and lives on; a hung up one is stood in
        // for by a sender whose receiver is gone
        for _ in 0..5 {
            let (tx, rx) = channel::<f64>();
            drop(rx);
            here().asks = Some(tx);
            at(1.0);
        }
        assert_eq!(here().tries, TRIES);
        close();
    }
}
