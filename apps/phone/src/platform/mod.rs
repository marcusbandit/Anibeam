//! Everything that differs by platform, behind one door: the rest of the app calls
//! `crate::platform::*` and never names a platform itself.
//!
//! `android.rs` is the phone: its entry point and the calls only Java answers, over JNI.
//! `ios.rs` is the iPhone: its entry point and the hinge, with `other.rs`'s stand-ins for
//! the rest, which it names one by one. `other.rs` stands in on every other target (the
//! desktop the tests and host clippy run on, and any shell that has not brought its own yet)
//! and does the harmless thing: nothing, None, or the value a phone without the feature
//! would give. The target's file is re-exported through the one list below: the app reaches
//! only the calls named there, so a helper made `pub` in one file stays out of it, and a
//! listed call a target lacks fails that target's build. What every platform shares sits
//! here.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
use android as target;

#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
use ios as target;
#[cfg(target_os = "ios")]
pub use ios::ios_main;

#[cfg(not(target_os = "android"))]
mod other;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use other as target;

// The platform calls. A new call goes in this list and in every platform file.
pub use target::{
    app_icon, ask_notifications, bars, brightness, close_sign_in, copy_text, crease, device_name,
    episode_ready, fold, give_audio_focus, line_colours, log, multicast, notification_settings,
    notifications_allowed, open_sign_in, open_url, pick_file, player_awake, player_screen,
    relocalize, set_app_icon, set_brightness, set_volume, sign_in_answered, start_service,
    stop_service, system_dark, system_locale, take_audio_focus, take_link, unmetered,
    update_service, volume, window_up,
};
// Only the player calls these, and it links libmpv only where libmpv was fetched.
#[cfg_attr(not(libmpv), allow(unused_imports))]
pub use target::{emulator, prepare_mpv};
// Android only: the JNI that control over adb shares with the rest (src/control/android.rs).
#[cfg(all(target_os = "android", control))]
pub(crate) use android::{java_call, register_natives, sdk};

/// What the platform said to a request for the audio focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Off the phone every request is granted.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub enum FocusAsk {
    Granted,
    /// Refused, as during a call: the episode should not play.
    Refused,
    /// The request could not be made, so focus changes would never arrive.
    Unavailable,
}

/// The fontconfig configuration libass reads on Android: the system's font folders (the ones a
/// phone lacks are ignored, and `/data/fonts/files` holds the updated system fonts), the app's
/// own `fonts` folder, a cache in `cache`, and Liberation Sans as the family every request
/// ends with, and as `sans-serif`, the subtitle style's default font. libass asks for the
/// default font when the font a line names lacks a glyph, so those glyphs come from Liberation
/// Sans before any other font.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn fontconfig_conf(cache: &std::path::Path, fonts: &std::path::Path) -> String {
    let escape = |p: &std::path::Path| {
        p.to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (cache, fonts) = (escape(cache), escape(fonts));
    format!(
        r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/system/fonts</dir>
  <dir>/system_ext/fonts</dir>
  <dir>/product/fonts</dir>
  <dir>/vendor/fonts</dir>
  <dir>/odm/fonts</dir>
  <dir>/data/fonts/files</dir>
  <dir>{fonts}</dir>
  <cachedir>{cache}</cachedir>
  <alias>
    <family>sans-serif</family>
    <prefer><family>Liberation Sans</family></prefer>
  </alias>
  <match target="pattern">
    <edit name="family" mode="append_last"><string>Liberation Sans</string></edit>
  </match>
</fontconfig>
"#
    )
}

/// Bytes free and in total on the filesystem that holds `dir`.
pub fn space(dir: &std::path::Path) -> Option<(u64, u64)> {
    let s = rustix::fs::statvfs(dir).ok()?;
    Some((s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
}

/// Bytes the files under `dir` take.
pub fn used(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fontconfig_setup_falls_back_to_the_apps_own_liberation_sans() {
        let conf = fontconfig_conf(
            std::path::Path::new("/data/user/0/app/files/fontconfig/cache"),
            std::path::Path::new("/data/user/0/app/files/fontconfig/fonts"),
        );
        assert!(conf.contains("<dir>/system/fonts</dir>"));
        assert!(conf.contains("<dir>/data/fonts/files</dir>"));
        assert!(conf.contains("<dir>/data/user/0/app/files/fontconfig/fonts</dir>"));
        assert!(conf.contains("<cachedir>/data/user/0/app/files/fontconfig/cache</cachedir>"));
        // A family the phone lacks ends in Liberation Sans, and so does the default.
        assert!(conf.contains(r#"mode="append_last"><string>Liberation Sans</string>"#));
        assert!(conf.contains(
            "<family>sans-serif</family>\n    <prefer><family>Liberation Sans</family></prefer>"
        ));
    }

    #[test]
    fn a_folder_path_cannot_break_out_of_its_element() {
        let conf = fontconfig_conf(
            std::path::Path::new("/a&b/<c>"),
            std::path::Path::new("/d&e"),
        );
        assert!(conf.contains("<cachedir>/a&amp;b/&lt;c&gt;</cachedir>"));
        assert!(conf.contains("<dir>/d&amp;e</dir>"));
    }
}
