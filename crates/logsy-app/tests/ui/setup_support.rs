//! Helpers for the sources sidebar and the setup drawer (UI redesign phase
//! 5): logs in the owner's format, and ways to reach the drawer.

use eframe::egui::{Pos2, Rect};
use logsy_model::SourceId;

use crate::log_window::Window;
use crate::support::texts;
use crate::tabs::use_menu;

/// `count` lines in the owner's format, each time followed by `after_time`:
/// `Z` for UTC, nothing for a time with no zone.
pub fn web_log(count: u32, after_time: &str) -> Vec<u8> {
    (0..count)
        .map(|n| {
            format!(
                "2025-01-01 00:00:{:02}.000{after_time} [INFORMATION] WEB-04 w3wp[4004] \
                 Request starting PUT /api/v1/orders/{} time-taken-ms={}\n",
                n % 60,
                2_739_662 + n,
                2_000 + n
            )
        })
        .collect::<String>()
        .into_bytes()
}

/// The heading of the drawer of `name`.
pub fn drawer_heading(name: &str) -> String {
    format!("How {name} is read")
}

/// Where the entry of `name` is drawn in the sidebar, below its heading.
pub fn sidebar_entry(window: &mut Window, name: &str) -> Option<Rect> {
    let drawn = texts(&window.settle());
    let heading = drawn.iter().find(|(_, text)| text == "Sources")?.0;
    drawn
        .iter()
        .find(|(rect, text)| {
            text == name && rect.min.y > heading.max.y && rect.min.x < heading.min.x + 50.0
        })
        .map(|(rect, _)| *rect)
}

/// Opens the sidebar and clicks the entry of `name`, which opens its drawer.
pub fn open_drawer(window: &mut Window, name: &str) {
    if sidebar_entry(window, name).is_none() {
        window.open_sidebar();
    }
    let Some(entry) = sidebar_entry(window, name) else {
        panic!("{name} is not in the sidebar");
    };
    click_at(window, entry.center());
    crate::live::wait_for(window, &drawer_heading(name));
}

/// Opens the drawer of `name` from the table, as in a window too narrow
/// for the sidebar.
pub fn open_drawer_from_table(window: &mut Window, name: &str) {
    use_menu(window, "Analyze", "How sources are read…");
    crate::live::wait_for(window, "Use all suggestions");
    let rows = window.main.workbench().session().sources().len();
    let place = (0..rows)
        .find(|index| {
            let source = &window.main.workbench().session().sources()[*index];
            source.path().file_name().and_then(|one| one.to_str()) == Some(name)
        })
        .unwrap_or_else(|| panic!("{name} is not open"));
    crate::tabs::click_on(window, "Setup…", place);
    crate::live::wait_for(window, &drawer_heading(name));
}

pub fn click_at(window: &mut Window, at: Pos2) {
    use crate::log_window::press;
    use eframe::egui::Event;
    window.send(vec![Event::PointerMoved(at)]);
    window.send(vec![press(at, true)]);
    window.send(vec![press(at, false)]);
    window.settle();
}

/// The profile text `source` is read with now.
pub fn profile_of(window: &Window, source: SourceId) -> Option<String> {
    let session = window.main.workbench().session();
    session.source(source)?.reading().profile.clone()
}

/// The text of the card of the profile `name`, as drawn: its name, its
/// example and its count, a line each.
/// A card folded away (it reads no time in this file) is first shown, as
/// a user would, with the button that shows the folded cards.
pub fn card(window: &mut Window, name: &str) -> String {
    let find = |drawn: &[(eframe::egui::Rect, String)]| {
        drawn
            .iter()
            .find(|(_, text)| {
                text.split('\n')
                    .next()
                    .is_some_and(|first| first == name || first == format!("{name} · Suggested"))
            })
            .map(|(_, text)| text.clone())
    };
    let drawn = texts(&window.settle());
    if let Some(text) = find(&drawn) {
        return text;
    }
    let fold = drawn.iter().find(|(_, text)| {
        text.starts_with("Show ") && text.ends_with(" that read no time in this file")
    });
    if let Some((rect, _)) = fold {
        click_at(window, rect.center());
    }
    let drawn = texts(&window.settle());
    match find(&drawn) {
        Some(text) => text,
        None => panic!("no card {name:?} in {drawn:?}"),
    }
}

/// Clicks the card of the profile `name`.
pub fn click_card(window: &mut Window, name: &str) {
    let text = card(window, name);
    let drawn = texts(&window.settle());
    let place = drawn
        .iter()
        .find(|(_, one)| *one == text)
        .map(|(rect, _)| rect.center());
    click_at(window, place.unwrap_or_default());
}

/// Checks the whole zone field against the drawer's scroll clip, not just
/// the window: AccessKit also includes controls below the visible edge.
pub fn assert_zone_is_visible(window: &mut Window) {
    use eframe::egui::{Id, Shape};
    let output = window.settle();
    let field = window
        .ctx
        .read_response(Id::unique(("Time zone", "web.log")))
        .unwrap_or_else(|| panic!("the zone field is missing"));
    let clip = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text().starts_with("Time zone of this file:") => {
                Some(clipped.clip_rect)
            }
            _ => None,
        });
    assert!(
        clip.is_some_and(|clip| clip.contains_rect(field.rect)),
        "zone {:?} outside drawer clip {clip:?}",
        field.rect
    );
}

/// Opens the drawer of `name` from the table by the keyboard alone, as in
/// the smallest window, where most rows are scrolled away.
pub fn open_drawer_by_keys(window: &mut Window, name: &str) {
    use eframe::egui::Key;
    use_menu(window, "Analyze", "How sources are read…");
    crate::live::wait_for(window, "Use all suggestions");
    let button = format!("Open the setup of {name}");
    crate::timeline_room::walk_to(window, crate::log_window::key(Key::Tab), &button, |_| true);
    window.act(vec![crate::log_window::key(Key::Enter)]);
    crate::live::wait_for(window, &drawer_heading(name));
}
