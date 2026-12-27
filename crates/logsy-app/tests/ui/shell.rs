//! The empty window: a menu bar, the main area and a status bar.

use crate::log_window::Window;
use crate::support::texts;

#[test]
fn the_empty_window_says_how_to_open_a_file() {
    let text = Window::new().text();
    for expected in ["File", "Open a log", "Drop files", "Ctrl+O", "read-only"] {
        assert!(text.contains(expected), "{expected} not in {text}");
    }
}

#[test]
fn the_menu_bar_is_at_the_top_and_the_status_bar_at_the_bottom() {
    let texts = texts(&Window::new().settle());
    let first = texts
        .first()
        .map(|(rect, text)| (rect.min.y, text.as_str()));
    let last = texts.last().map(|(rect, text)| (rect.max.y, text.as_str()));
    assert!(matches!(first, Some((y, "File")) if y < 30.0), "{texts:?}");
    assert!(
        matches!(last, Some((y, text)) if y > 640.0 && text.contains("read-only")),
        "{texts:?}"
    );
}

#[test]
fn an_idle_window_asks_for_no_further_frame() {
    for contents in [None, Some(b"one\ntwo\n")] {
        let mut window = match contents {
            None => Window::new(),
            Some(contents) => Window::showing(contents),
        };
        let output = window.settle();
        for (id, viewport) in &output.viewport_output {
            assert!(
                viewport.repaint_delay > std::time::Duration::from_secs(3600),
                "{id:?} wants a frame in {:?}: {:?}",
                viewport.repaint_delay,
                window.ctx.repaint_causes()
            );
        }
    }
}
