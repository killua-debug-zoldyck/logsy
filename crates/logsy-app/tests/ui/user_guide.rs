//! Help ▸ User guide and F1 ask for the user guide, which the window opens in
//! the default browser. The tests take the request instead, so that no
//! browser starts.

use eframe::egui::Key;

use crate::log_window::{Window, key};
use crate::tabs::use_menu;

#[test]
fn f1_asks_for_the_user_guide_once() {
    let mut window = Window::new();
    assert!(!window.main.take_guide_request());
    window.act(vec![key(Key::F1)]);
    assert!(window.main.take_guide_request());
    assert!(!window.main.take_guide_request(), "asked again");
}

#[test]
fn help_user_guide_asks_for_it_too() {
    let mut window = Window::new();
    use_menu(&mut window, "Help", "User guide…");
    window.settle();
    assert!(window.main.take_guide_request());
}
