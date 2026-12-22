//! A tap outside the field that has the keys ends the editing (#1172). The iPhone counts the
//! taps (platform/ios.rs) into the pages' `Typing`; these drive that count by hand.

use i_slint_backend_testing::ElementHandle;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};

use crate::{AppData, AppWindow, Nav, Settings, Tr, Typing};

/// A finger down and up at one point, then the tap the iPhone counts for it.
fn tap(page: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    page.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    page.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    page.window().dispatch_event(WindowEvent::PointerExited);
    slint::platform::update_timers_and_animations();
    let typing = page.global::<Typing>();
    typing.set_tap_x(x);
    typing.set_tap_y(y);
    typing.set_taps(typing.get_taps() + 1);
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
