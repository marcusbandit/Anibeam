//! What the subtitles look like: the desktop's sample picture with a line on it, drawn by mpv
//! with the player's own options and shown on the platform's settings page (`Settings.kt`).

#![cfg_attr(not(libmpv), allow(dead_code))]

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use anibeam_core::SubtitleDefaults;

static PICTURE: &[u8] = include_bytes!("../../desktop/assets/subtitle-preview.jpg");

/// Dropping it ends the thread, which closes mpv.
pub struct Sample {
    tx: Sender<SubtitleDefaults>,
}

impl Sample {
    pub fn open(data_dir: &Path) -> Option<Sample> {
        let (tx, rx) = channel();
        let path = data_dir.join("subtitle-preview.jpg");
        std::thread::Builder::new()
            .name("mpv-sample".into())
            .spawn(move || run(&path, rx))
            .ok()?;
        Some(Sample { tx })
    }

    pub fn show(&self, defaults: &SubtitleDefaults) {
        let _ = self.tx.send(defaults.clone());
    }
}

#[cfg(libmpv)]
fn run(path: &Path, rx: Receiver<SubtitleDefaults>) {
    use crate::mpv::ffi::*;
    use crate::thumbs::imp::{EVENT_PLAYBACK_RESTART, c, command, grab, wait_for};
    use anibeam_core::playback::options::subtitle_options;

    if std::fs::metadata(path).map_or(0, |m| m.len()) != PICTURE.len() as u64
        && let Err(e) = std::fs::write(path, PICTURE)
    {
        crate::local::log(&format!("sample: {e}"));
        return;
    }
    let h = unsafe { mpv_create() };
    if h.is_null() {
        return;
    }
    for (k, v) in [
        ("vo", "null"),
        ("ao", "null"),
        ("hwdec", "no"),
        ("pause", "yes"),
        ("idle", "yes"),
        ("terminal", "no"),
        ("image-display-duration", "inf"),
        ("vf", "scale=w=960:h=-2"),
    ] {
        let (k, v) = (c(k), c(v));
        unsafe { mpv_set_option_string(h, k.as_ptr(), v.as_ptr()) };
    }
    unsafe { mpv_request_log_messages(h, c"warn".as_ptr()) };
    let line = format!(
        "memory://1\n00:00:00,000 --> 10:00:00,000\n{}\n",
        tr!("subs-sample")
    );
    if unsafe { mpv_initialize(h) } >= 0
        && command(h, &["loadfile", &path.to_string_lossy()])
        && wait_for(h, EVENT_PLAYBACK_RESTART, 10.0)
        && command(h, &["sub-add", &line, "select"])
    {
        while let Some(defaults) = crate::thumbs::newest(&rx) {
            for (k, v) in subtitle_options(&defaults) {
                let (k, v) = (c(&k), c(&v));
                unsafe { mpv_set_property_string(h, k.as_ptr(), v.as_ptr()) };
            }
            if let Some(shot) = grab(h, "subtitles") {
                crate::platform::picture(&shot.rgba, shot.width, shot.height);
            }
        }
    }
    unsafe { mpv_terminate_destroy(h) };
}

#[cfg(not(libmpv))]
fn run(_path: &Path, _rx: Receiver<SubtitleDefaults>) {}
