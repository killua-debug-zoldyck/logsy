use eframe::egui::accesskit::{Node, Role};
use eframe::egui::{Rect, Ui, UiBuilder, accesskit};

use super::LogView;
use super::row_layout::selected_text;
use super::row_marks_in_view::{bookmarked_lines, highlights_in};
use super::row_places::RowPlaces;
use super::select_mouse::shown_selection;
use crate::ui::number_text::grouped;
use crate::{DisplayText, OpenView, Row, RowSlot, Selection};

/// Columns of a line that a screen reader is given. Nobody listens to more at
/// once, and lines can be very long.
const SPOKEN_COLUMNS: usize = 1_000;

/// Tells screen readers about the log, through AccessKit and Windows UI
/// Automation: a list whose items are the lines in view. Does nothing while
/// nothing asks for it.
///
/// - **The line of the marked place** is the list's active item, so moving it
///   is announced. Scrolling and lines that arrive move nothing that is
///   announced, however many there are.
/// - **The lines that are not in view** are not items. The list says how many
///   there are, and each item its number among them.
pub(super) fn speak_log(ui: &mut Ui, view: &OpenView<'_>, places: &RowPlaces) {
    let described = describe(view);
    let is_wanted = ui.ctx().accesskit_node_builder(LogView::id(), |node| {
        node.set_role(Role::ListBox);
        node.set_multiselectable();
        node.set_label(format!("Log {}", name(view)));
        node.set_description(described);
        node.set_size_of_set(count(view.now.line_count));
    });
    if is_wanted.is_none() {
        return;
    }
    let selection = shown_selection(view);
    let active = selection.and_then(|selection| view.rows.row_with(selection.active()));
    let active = active.map(Row::start);
    let bookmarked = bookmarked_lines(view, &view.rows.window());
    for (index, slot) in view.rows.window().iter().enumerate() {
        let RowSlot::Read { row, line } = slot else {
            continue;
        };
        let Some(span) = places.span(index) else {
            continue;
        };
        let place = Rect::from_x_y_ranges(places.area.x_range(), span);
        let item = UiBuilder::new()
            .id_salt(("log line", row.start().get()))
            .max_rect(place)
            .accessibility_parent(LogView::id())
            .accessibility_role(Role::ListBoxOption)
            .accessibility_label(spoken_line(
                row,
                *line,
                bookmarked.contains(&row.start()),
                &highlight_labels(view, row),
            ));
        let id = ui.new_child(item).unique_id();
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_bounds(accesskit::Rect {
                x0: place.min.x.into(),
                y0: place.min.y.into(),
                x1: place.max.x.into(),
                y1: place.max.y.into(),
            });
            fill_item(node, row, *line, selection.as_ref());
        });
        if active == Some(row.start()) {
            ui.ctx().accesskit_node_builder(LogView::id(), |node| {
                node.set_active_descendant(id.accesskit_id());
            });
        }
    }
}

fn fill_item(node: &mut Node, row: &Row, line: Option<u64>, selection: Option<&Selection>) {
    if let Some(line) = line {
        node.set_position_in_set(count(line.saturating_sub(1)));
    }
    let is_selected = selection.is_some_and(|selection| selected_text(row, selection).is_some());
    node.set_selected(is_selected);
}

/// The labels of the highlight styles in `row`, each once, in line order.
fn highlight_labels(view: &OpenView<'_>, row: &Row) -> Vec<&'static str> {
    let mut labels = Vec::new();
    for (style, _) in highlights_in(view.highlights.as_deref(), row) {
        if !labels.contains(&style.label()) {
            labels.push(style.label());
        }
    }
    labels
}

/// The number first, so that it can be told from digits in the text. Then
/// its bookmark and the styles that highlight rules give parts of it, which
/// a reader cannot see.
fn spoken_line(row: &Row, line: Option<u64>, is_bookmarked: bool, styles: &[&str]) -> String {
    let number = line.map_or_else(
        || "Line number not known yet".to_owned(),
        |line| format!("Line {line}"),
    );
    let mut bookmark = if is_bookmarked { ", bookmark" } else { "" }.to_owned();
    if !styles.is_empty() {
        bookmark.push_str(", highlighted ");
        bookmark.push_str(&styles.join(", "));
    }
    let text = DisplayText::new(row.text(), 0, SPOKEN_COLUMNS);
    let text = match text.text() {
        "" => "empty",
        text => text,
    };
    let is_whole = !row.is_cut_off() && DisplayText::columns(row.text()) <= SPOKEN_COLUMNS;
    let rest = if is_whole { "" } else { ", and more" };
    format!("{number}{bookmark}: {text}{rest}")
}

/// What is in view, for who asks; it is not announced by itself.
fn describe(view: &OpenView<'_>) -> String {
    let total = grouped(view.now.line_count);
    let window = view.rows.window();
    let shown = window.iter().filter_map(|slot| match slot {
        RowSlot::Read { line, .. } => *line,
        RowSlot::Waiting => None,
    });
    let (first, last) = (shown.clone().min(), shown.max());
    let place = match (first, last) {
        (Some(first), Some(last)) => {
            format!("Lines {} to {} of {total}", grouped(first), grouped(last))
        }
        _ => format!("{total} lines"),
    };
    let follows = if view.follow.is_following() {
        "following the newest line"
    } else {
        "paused"
    };
    format!("{place}, {follows}")
}

fn name(view: &OpenView<'_>) -> String {
    let path = view.source.path();
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn count(lines: u64) -> usize {
    usize::try_from(lines).unwrap_or(usize::MAX)
}
