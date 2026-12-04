//! The navigation, drawn by the platform where it has its own: Material 3 Expressive on
//! Android (`Shell.kt`, #1698). The window says what the bar shows and where; a tap comes
//! back as `go`. Elsewhere Slint draws the bar itself.

use std::cell::RefCell;

use slint::{ComponentHandle, Weak};

use crate::{AppWindow, NavState};

thread_local! {
    static WINDOW: RefCell<Option<Weak<AppWindow>>> = const { RefCell::new(None) };
}

/// Hands the navigation to the platform, if it draws one. Once, at startup.
pub fn install(window: &AppWindow) {
    if !crate::platform::own_nav() {
        return;
    }
    WINDOW.with(|w| *w.borrow_mut() = Some(window.as_weak()));
    window.set_own_nav(true);
    let weak = window.as_weak();
    window.on_nav_changed(move |state| {
        if let Some(window) = weak.upgrade() {
            crate::platform::nav(&words(&state, window.window().scale_factor()));
        }
    });
    crate::platform::nav(&words(
        &window.get_nav_state(),
        window.window().scale_factor(),
    ));
}

/// A tap picked the tab of `page`. Called on the UI loop.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn picked(page: i32) {
    WINDOW.with(|w| {
        if let Some(window) = w.borrow().as_ref().and_then(Weak::upgrade) {
            window.invoke_go(page);
        }
    });
}

/// The state as `Shell.kt` reads it, its lengths in the screen's own pixels.
fn words(s: &NavState, scale: f32) -> String {
    let px = |length: f32| (length * scale).round() as i32;
    serde_json::json!({
        "page": s.page,
        "shown": s.shown,
        "rail": s.rail,
        "x": px(s.x),
        "y": px(s.y),
        "width": px(s.width),
        "height": px(s.height),
        "top": px(s.top),
        "bottom": px(s.bottom),
        "left": px(s.left),
        "dot": s.dot,
        "dark": s.dark,
        "ground": s.ground.as_argb_encoded(),
        "text": s.text.as_argb_encoded(),
        "dim": s.dim.as_argb_encoded(),
        "labels": [&*s.home, &*s.calendar, &*s.library, &*s.downloads, &*s.more],
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_go_out_in_the_screens_pixels() {
        let state = NavState {
            width: 360.0,
            height: 96.0,
            home: "Home".into(),
            ..Default::default()
        };
        let v: serde_json::Value = serde_json::from_str(&words(&state, 3.0)).unwrap();
        assert_eq!(v["width"], 1080);
        assert_eq!(v["height"], 288);
        assert_eq!(v["labels"][0], "Home");
    }
}
