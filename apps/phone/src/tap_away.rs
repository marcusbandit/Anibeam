//! A tap outside the field that has the keys ends the editing (#1172). Slint keeps a TextInput
//! focused until something else takes the focus, and a tap on a label or a button takes none.
//! The iPhone tells of each finger that goes down and each tap (platform/ios.rs); the tests do
//! both by hand. The taps are only watched: what they land on still does its job.

use std::ops::ControlFlow;

use i_slint_core::cursor::MouseCursorInner;
use i_slint_core::item_tree::{ItemRc, ItemWeak, ParentItemTraversalMode};
use i_slint_core::items::{BuiltInMouseCursor, Clip, Flickable, TextInput, TouchArea};
use i_slint_core::lengths::{LogicalPoint, LogicalRect};
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

use crate::AppWindow;

/// What a finger went down on, read as it did: the page may move before the tap is told.
#[derive(Default)]
pub struct Down {
    /// The text of the field that showed under it.
    on: ItemWeak,
    /// The text that had the keys.
    typing: ItemWeak,
}

/// A finger went down at this point of the window.
pub fn down(window: &AppWindow, x: f32, y: f32) -> Down {
    let weak = |item: Option<ItemRc>| item.map(|i| i.downgrade()).unwrap_or_default();
    let typing = typing(window);
    // Nothing to end, so nothing to look for.
    let on = typing
        .as_ref()
        .and_then(|_| field_at(window, LogicalPoint::new(x, y)));
    Down {
        on: weak(on),
        typing: weak(typing),
    }
}

/// That finger lifted as a tap, and the page has had it: the field that had the keys gives
/// them back unless the finger went down on it. A field the tap gave the keys keeps them.
pub fn tapped(window: &AppWindow, down: &Down) {
    if let Some(field) = typing(window)
        && down.typing.upgrade().as_ref() == Some(&field)
        && down.on.upgrade().as_ref() != Some(&field)
    {
        window.invoke_drop_keyboard();
    }
}

/// The text that has the keys.
fn typing(window: &AppWindow) -> Option<ItemRc> {
    let item = WindowInner::from_pub(window.window())
        .focus_item
        .borrow()
        .upgrade()?;
    item.downcast::<TextInput>().is_some().then_some(item)
}

/// The text of the field that shows at a point, unless something over it takes the touch.
fn field_at(window: &AppWindow, point: LogicalPoint) -> Option<ItemRc> {
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    // Each field's box and its text, which comes after its area (widgets.slint's FieldArea).
    let mut boxes: Vec<(ItemRc, Option<ItemRc>)> = Vec::new();
    // Slint gives a touch to the last drawn of what takes one there.
    let mut top = None;
    root.visit_descendants(|item| {
        let area = item.downcast::<TouchArea>();
        let text = item.downcast::<TextInput>().is_some();
        if let Some(a) = &area
            && matches!(
                a.as_pin_ref().mouse_cursor(),
                MouseCursorInner::BuiltIn(BuiltInMouseCursor::Text)
            )
            && let Some(parent) = item.parent_item(ParentItemTraversalMode::StopAtPopups)
        {
            boxes.push((parent, None));
        }
        if text && let Some((_, t @ None)) = boxes.last_mut() {
            *t = Some(item.clone());
        }
        if (text || area.is_some_and(|a| a.as_pin_ref().enabled())) && shows_at(item, point) {
            top = Some(item.clone());
        }
        ControlFlow::<()>::Continue(())
    });
    let mut item = top;
    while let Some(i) = item {
        if let Some((_, text)) = boxes.iter().find(|(b, _)| *b == i) {
            return text.clone();
        }
        item = i.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    None
}

/// Whether the item reaches the point, and nothing around it cuts it off before there.
fn shows_at(item: &ItemRc, point: LogicalPoint) -> bool {
    let holds = |i: &ItemRc| {
        let g = i.geometry();
        LogicalRect::new(i.map_to_window(g.origin), g.size).contains(point)
    };
    if !holds(item) {
        return false;
    }
    let mut around = item.parent_item(ParentItemTraversalMode::StopAtPopups);
    while let Some(a) = around {
        let clips = a.downcast::<Clip>().is_some_and(|c| c.as_pin_ref().clip())
            || a.downcast::<Flickable>().is_some();
        if clips && !holds(&a) {
            return false;
        }
        around = a.parent_item(ParentItemTraversalMode::StopAtPopups);
    }
    true
}

#[cfg(test)]
mod tests {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};

    use super::*;
    use crate::{AppData, Nav, Settings, ShowData, Tr};

    /// A finger down and up at one point, then the tap the iPhone counts for it.
    fn tap(page: &AppWindow, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let on = down(page, x, y);
        page.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        page.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        page.window().dispatch_event(WindowEvent::PointerExited);
        slint::platform::update_timers_and_animations();
        tapped(page, &on);
        slint::platform::update_timers_and_animations();
    }

    fn type_text(page: &AppWindow, text: &str) {
        for c in text.chars() {
            let text: slint::SharedString = c.to_string().into();
            page.window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            page.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
    }

    fn centre(e: &ElementHandle) -> (f32, f32) {
        let p = e.absolute_position();
        let s = e.size();
        (p.x + s.width / 2.0, p.y + s.height / 2.0)
    }

    fn shown(label: &str, page: &AppWindow) -> ElementHandle {
        ElementHandle::find_by_accessible_label(page, label)
            .find(|e| e.size().width > 0.0 && e.size().height > 0.0)
            .unwrap_or_else(|| panic!("nothing labelled {label} shows"))
    }

    /// The first run's computer step, its address field focused and holding "a".
    fn typing_an_address() -> AppWindow {
        let page = AppWindow::new().unwrap();
        page.window()
            .set_size(slint::LogicalSize::new(400.0, 2400.0));
        // Each label reads as its catalog id, so a button can be found by it.
        page.global::<Tr>().on_lookup(|id, _rev, _args| id);
        let app = page.global::<AppData>();
        app.set_onboarding(true);
        app.set_step(7);
        slint::platform::update_timers_and_animations();
        let field = ElementHandle::find_by_element_type_name(&page, "Field")
            .find(|e| e.size().width > 0.0 && e.size().height > 0.0)
            .expect("no field on the computer step");
        let (x, y) = centre(&field);
        tap(&page, x, y);
        type_text(&page, "a");
        assert_eq!(
            app.get_host_address(),
            "a",
            "the tap did not focus the field"
        );
        page
    }

    #[test]
    fn a_tap_on_the_page_ends_editing() {
        i_slint_backend_testing::init_no_event_loop();
        let page = typing_an_address();
        let (x, y) = centre(&shown("onb-computer-title", &page));
        tap(&page, x, y);
        type_text(&page, "b");
        assert_eq!(
            page.global::<AppData>().get_host_address(),
            "a",
            "the field kept the keys after a tap outside it"
        );
    }

    #[test]
    fn a_tap_on_the_field_keeps_editing() {
        i_slint_backend_testing::init_no_event_loop();
        let page = typing_an_address();
        let glass = ElementHandle::find_by_element_type_name(&page, "Field")
            .find(|e| e.size().width > 0.0)
            .unwrap();
        let (_, y) = centre(&glass);
        // Just inside the glass's left edge, left of the text.
        tap(&page, glass.absolute_position().x + 2.0, y);
        type_text(&page, "b");
        assert_eq!(page.global::<AppData>().get_host_address(), "ab");
    }

    /// The tap that ends the editing still does what it was aimed at: Back steps back at once.
    #[test]
    fn a_tap_on_a_button_ends_editing_and_presses_it() {
        i_slint_backend_testing::init_no_event_loop();
        let page = typing_an_address();
        let (x, y) = centre(&shown("onb-back", &page));
        tap(&page, x, y);
        assert_eq!(
            page.global::<AppData>().get_step(),
            6,
            "Back did not take the tap"
        );
    }

    /// More's search: its clear key empties it and typing goes on, and a tab ends the editing and
    /// opens its page.
    #[test]
    fn the_search_keeps_the_keys_when_cleared_and_gives_them_to_a_tab() {
        i_slint_backend_testing::init_no_event_loop();
        let page = AppWindow::new().unwrap();
        page.window()
            .set_size(slint::LogicalSize::new(400.0, 2400.0));
        page.global::<Tr>().on_lookup(|id, _rev, _args| id);
        page.invoke_go(3);
        slint::platform::update_timers_and_animations();
        let search = ElementHandle::find_by_element_type_name(&page, "SearchField")
            .find(|e| e.size().width > 0.0 && e.size().height > 0.0)
            .expect("no search on More");
        let (x, y) = centre(&search);
        tap(&page, x, y);
        type_text(&page, "a");
        let query = || page.global::<Settings>().get_query();
        assert_eq!(query(), "a", "the tap did not focus the search");

        let right = search.absolute_position().x + search.size().width;
        tap(&page, right - 24.0, y);
        assert_eq!(query(), "", "the clear key did not clear");
        type_text(&page, "b");
        assert_eq!(query(), "b", "clearing took the keys away");

        let (x, y) = centre(&shown("phone-nav-library", &page));
        tap(&page, x, y);
        assert_ne!(page.global::<Nav>().get_page(), 3, "the tab was not taken");
        type_text(&page, "c");
        assert_eq!(query(), "b", "the search kept the keys after a tab");
    }

    /// The notes sheet's box, scrolled up under the sheet's title: a tap on the title is outside
    /// it, though the box's own bounds reach there.
    #[test]
    fn a_tap_over_the_part_scrolled_away_ends_editing() {
        i_slint_backend_testing::init_no_event_loop();
        let page = AppWindow::new().unwrap();
        page.window()
            .set_size(slint::LogicalSize::new(400.0, 500.0));
        page.global::<Tr>().on_lookup(|id, _rev, _args| id);
        let show = page.global::<ShowData>();
        show.set_notes_draft("line\n".repeat(40).into());
        show.set_sheet(4);
        for _ in 0..50 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
        }
        let (title_x, title_y) = centre(&shown("show-notes-title", &page));

        // Into the box, well below the title: the keys stay.
        let (x, y) = (200.0, title_y + 120.0);
        tap(&page, x, y);
        assert!(typing(&page).is_some(), "the tap did not focus the notes");

        page.window().dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(x, y),
            delta_x: 0.0,
            delta_y: -200.0,
        });
        for _ in 0..50 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
        }
        tap(&page, x, y);
        assert!(
            typing(&page).is_some(),
            "a tap on the part that shows ended the editing"
        );
        tap(&page, title_x, title_y);
        assert!(
            typing(&page).is_none(),
            "the box kept the keys under the title"
        );
    }

    /// A question over the page does not take the keys, but a tap on it where the field lies
    /// beneath is not a tap on the field.
    #[test]
    fn a_tap_on_what_covers_the_field_ends_editing() {
        i_slint_backend_testing::init_no_event_loop();
        let page = AppWindow::new().unwrap();
        page.window()
            .set_size(slint::LogicalSize::new(400.0, 900.0));
        page.invoke_go(3);
        slint::platform::update_timers_and_animations();
        let search = ElementHandle::find_by_element_type_name(&page, "SearchField")
            .find(|e| e.size().width > 0.0 && e.size().height > 0.0)
            .expect("no search on More");
        let (x, y) = centre(&search);
        tap(&page, x, y);
        assert!(typing(&page).is_some(), "the tap did not focus the search");
        page.global::<AppData>().set_notify_ask(true);
        slint::platform::update_timers_and_animations();
        assert!(typing(&page).is_some(), "the question took the keys");
        tap(&page, x, y);
        assert!(typing(&page).is_none(), "the search kept the keys under it");
    }

    /// What the finger went down on counts, wherever the tap then moves the field to.
    #[test]
    fn a_field_that_moves_under_the_tap_is_judged_where_it_was() {
        i_slint_backend_testing::init_no_event_loop();
        let page = typing_an_address();
        let place = || {
            let glass = ElementHandle::find_by_element_type_name(&page, "Field")
                .find(|e| e.size().width > 0.0)
                .unwrap();
            (glass.absolute_position().y, glass.size().height)
        };
        let (top, height) = place();
        let inside = down(&page, 100.0, top + 5.0);
        // Fingers down every few points below the field, one of them where it moves to.
        let below: Vec<(f32, Down)> = (1..60)
            .map(|n| top + height + 5.0 * n as f32)
            .map(|y| (y, down(&page, 100.0, y)))
            .collect();

        page.global::<Tr>().on_lookup(|id, _rev, _args| {
            if id == "onb-computer-title" {
                "a\nb\nc".into()
            } else {
                id
            }
        });
        slint::platform::update_timers_and_animations();
        let (moved, _) = place();
        assert!(moved > top + height, "{top} then {moved}");
        let (_, below) = below
            .iter()
            .find(|(y, _)| *y > moved && *y < moved + height)
            .expect("the field moved past every finger");

        tapped(&page, &inside);
        assert!(
            typing(&page).is_some(),
            "a tap on the field ended the editing"
        );
        tapped(&page, below);
        assert!(
            typing(&page).is_none(),
            "a tap below the field kept the keys"
        );
    }

    /// A field the tap itself gave the keys, a finger that then drifted off it or a button that
    /// opened it, keeps them.
    #[test]
    fn a_field_that_just_got_the_keys_keeps_them() {
        i_slint_backend_testing::init_no_event_loop();
        let page = typing_an_address();
        let elsewhere = Down::default();
        tapped(&page, &elsewhere);
        assert!(typing(&page).is_some());
    }
}
