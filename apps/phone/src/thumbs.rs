//! The seek preview: a second libmpv core on the same file, with no picture and no sound,
//! that seeks to the keyframe under the finger and hands back a small frame for the bubble
//! over the seek bar. It lives on a thread of its own and only ever works on the newest
//! spot, so a fast drag never queues a backlog.

#![cfg_attr(not(libmpv), allow(dead_code))]

use std::sync::mpsc::{Receiver, Sender, channel};

/// One preview frame, RGBA.
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The preview core for one open episode. Dropping it ends the thread, which closes the core.
pub struct Thumbs {
    tx: Sender<f64>,
}

impl Thumbs {
    pub fn open(path: &str, on_shot: impl Fn(Shot) + Send + 'static) -> Option<Thumbs> {
        let (tx, rx) = channel();
        let path = path.to_string();
        std::thread::Builder::new()
            .name("mpv-thumbs".into())
            .spawn(move || imp::run(&path, rx, on_shot))
            .ok()?;
        Some(Thumbs { tx })
    }

    /// Ask for the frame at `t` seconds; a newer ask replaces one not yet started.
    pub fn at(&self, t: f64) {
        let _ = self.tx.send(t);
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

/// The width the preview frames are scaled to before they leave mpv.
const WIDTH: u32 = 320;

/// The frame as the bubble draws it: RGBA at `width`, from mpv's `bgr0`. None, with a log
/// line, for anything else, such as a frame shorter than its own size says.
fn to_shot(raw: &crate::mpv::RawFrame) -> Option<Shot> {
    let (w, h, stride) = (raw.width, raw.height, raw.stride);
    if w <= 0
        || h <= 0
        || stride < w * 4
        || raw.bytes.len() < (stride * h) as usize
        || raw.format != "bgr0"
    {
        crate::local::log(&format!(
            "thumbs: odd frame {w}x{h} stride {stride} {} {} bytes",
            raw.format,
            raw.bytes.len()
        ));
        return None;
    }
    let (w, h, stride) = (w as usize, h as usize, stride as usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in raw.bytes.chunks(stride).take(h) {
        for px in row[..w * 4].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    Some(Shot {
        width: w as u32,
        height: h as u32,
        rgba,
    })
}

#[cfg(libmpv)]
mod imp {
    use super::*;
    use crate::mpv::Headless;
    use crate::mpv::ffi::{EVENT_FILE_LOADED, EVENT_PLAYBACK_RESTART};

    pub fn run(path: &str, rx: Receiver<f64>, on_shot: impl Fn(Shot)) {
        let scale = format!("scale=w={WIDTH}:h=-2");
        let options = [
            ("vo", "null"),
            ("ao", "null"),
            ("aid", "no"),
            ("sid", "no"),
            // Software decoding: a thumbnail needs the frame in memory, and the hardware
            // decoder (MediaCodec, VideoToolbox) is busy with the episode itself.
            ("hwdec", "no"),
            ("pause", "yes"),
            ("keep-open", "yes"),
            ("idle", "yes"),
            ("terminal", "no"),
            ("hr-seek", "no"),
            ("vd-lavc-skiploopfilter", "all"),
            ("vd-lavc-fast", "yes"),
            ("vd-lavc-threads", "2"),
            ("cache", "no"),
            ("vf", scale.as_str()),
        ];
        let Some(mpv) = Headless::open("thumbs", &options) else {
            return;
        };
        if !(mpv.command(&["loadfile", path]) && mpv.wait_for(EVENT_FILE_LOADED, 10.0)) {
            return;
        }
        while let Some(t) = newest(&rx) {
            if !mpv.command(&["seek", &t.to_string(), "absolute+keyframes"]) {
                continue;
            }
            if !mpv.wait_for(EVENT_PLAYBACK_RESTART, 3.0) {
                crate::local::log("thumbs: no restart after seek");
                continue;
            }
            match mpv.screenshot_raw() {
                Some(raw) => {
                    if let Some(shot) = to_shot(&raw) {
                        on_shot(shot);
                    }
                }
                None => crate::local::log("thumbs: no frame"),
            }
        }
    }
}

#[cfg(not(libmpv))]
mod imp {
    use super::*;

    /// No libmpv linked: the asks are drained and nothing comes back.
    pub fn run(_path: &str, rx: Receiver<f64>, _on_shot: impl Fn(Shot)) {
        while newest(&rx).is_some() {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpv::RawFrame;

    fn frame(width: i64, height: i64, stride: i64, format: &str, len: usize) -> RawFrame {
        RawFrame {
            width,
            height,
            stride,
            format: format.into(),
            bytes: (0..len).map(|i| i as u8).collect(),
        }
    }

    #[test]
    fn bgr0_rows_become_rgba_without_the_padding() {
        // 2x2 with 4 bytes of padding at the end of each row.
        let shot = to_shot(&frame(2, 2, 12, "bgr0", 24)).unwrap();
        assert_eq!((shot.width, shot.height), (2, 2));
        assert_eq!(
            shot.rgba,
            [2, 1, 0, 255, 6, 5, 4, 255, 14, 13, 12, 255, 18, 17, 16, 255]
        );
    }

    #[test]
    fn a_frame_that_does_not_add_up_is_dropped() {
        assert!(to_shot(&frame(2, 2, 8, "rgb24", 16)).is_none());
        assert!(to_shot(&frame(2, 2, 8, "bgr0", 15)).is_none());
        assert!(to_shot(&frame(2, 2, 4, "bgr0", 16)).is_none());
        assert!(to_shot(&frame(0, 2, 8, "bgr0", 16)).is_none());
    }
}
