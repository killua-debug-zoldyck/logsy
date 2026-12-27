use std::ops::Range;

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Event, EventFilter, Id, Key, Modifiers, Painter, Rect, Response, Sense, Ui, UiBuilder, pos2,
    vec2,
};

use super::focus_mark::mark_focus;
use super::scroll_bar::{Axis, ScrollBar};
use super::wheel::{ROWS_PER_NOTCH, notches};
use super::{Palette, sizes};

/// A list of any length of which only the rows in view are drawn. It counts in
/// rows and not in pixels, because egui's 32-bit floats cannot tell the rows
/// of a very long list apart.
///
/// One row is marked: the arrows, Page Up, Page Down, Home and End move the
/// mark, and Enter or a click picks a row.
pub(super) struct RowList {
    id: &'static str,
    /// The first row in view.
    first: u64,
    marked: Option<u64>,
    /// Whether the marked row has to come into view.
    reveals: bool,
    /// How many rows fitted when it was drawn last.
    fitting: u64,
    takes_focus: bool,
    /// Parts of a row that the wheel was turned and that are not scrolled yet.
    rest: f32,
}

/// What a list shows.
pub(super) struct Rows<'a> {
    /// Its name, for screen readers.
    pub(super) name: &'a str,
    pub(super) count: u64,
    /// Draws one row into its place.
    pub(super) draw: &'a dyn Fn(&Painter, Rect, u64),
    /// What a screen reader says for one row.
    pub(super) speak: &'a dyn Fn(u64) -> String,
}

/// What the user did in a list, and what it shows.
#[derive(Debug, Default, PartialEq)]
pub(super) struct ListDone {
    /// The rows in view.
    pub(super) shown: Range<u64>,
    pub(super) picked: Option<u64>,
    /// Delete was pressed for this row.
    pub(super) removed: Option<u64>,
    /// Escape was pressed.
    pub(super) left: bool,
}

impl RowList {
    /// A list; `id` tells it from the others.
    pub(super) fn new(id: &'static str) -> Self {
        Self {
            id,
            first: 0,
            marked: None,
            reveals: false,
            fitting: 0,
            takes_focus: false,
            rest: 0.0,
        }
    }

    /// Takes the keyboard when it is drawn next. At once would be too early
    /// after a click: egui takes the keyboard from whatever was not clicked.
    pub(super) fn take_focus(&mut self) {
        self.takes_focus = true;
    }

    /// The marked row.
    pub(super) fn marked(&self) -> Option<u64> {
        self.marked
    }

    /// Makes `row` the first one in view, as far as the list allows.
    pub(super) fn show_from(&mut self, row: u64) {
        self.first = row;
    }

    /// Marks `row` and brings it into view.
    pub(super) fn mark(&mut self, row: u64) {
        self.marked = Some(row);
        self.reveals = true;
    }

    fn widget_id(&self) -> Id {
        Id::unique(self.id)
    }

    /// What the list's rows answered when they were drawn last, so that a
    /// scrolled area around it can follow the keyboard to it.
    pub(super) fn response(&self, ui: &Ui) -> Option<Response> {
        ui.ctx().read_response(self.widget_id())
    }

    /// Draws the list into the rest of `ui`.
    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, rows: &Rows<'_>) -> ListDone {
        let area = ui.available_rect_before_wrap();
        let rows_area = Rect::from_min_max(area.min, area.max - vec2(sizes::SCROLL_BAR, 0.0));
        let response = ui.interact(rows_area, self.widget_id(), Sense::click());
        let takes = std::mem::take(&mut self.takes_focus);
        // A key that was pressed as the keyboard moved here was meant for what
        // had it, such as Enter for a text field.
        let arrives = takes && !response.has_focus();
        if takes {
            response.request_focus();
        }
        let fitting = (rows_area.height() / sizes::LIST_ROW).floor().max(1.0) as u64;
        // Room taken by something that opens below must not hide the marked
        // row; one that the user scrolled away from stays away.
        let was_shown = self.first..self.first.saturating_add(self.fitting);
        if fitting < self.fitting && self.marked.is_some_and(|row| was_shown.contains(&row)) {
            self.reveals = true;
        }
        self.fitting = fitting;
        let mut done = ListDone::default();
        self.marked = self.marked.filter(|marked| *marked < rows.count);
        if !arrives {
            self.read_keys(ui, &response, fitting, rows.count, &mut done);
        }
        self.read_wheel(ui, &response);
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            response.request_focus();
            let row = self.first + ((pointer.y - area.min.y) / sizes::LIST_ROW).max(0.0) as u64;
            if row < rows.count {
                self.marked = Some(row);
                done.picked = Some(row);
            }
        }
        if std::mem::take(&mut self.reveals)
            && let Some(marked) = self.marked
        {
            let lowest = (marked + 1).saturating_sub(fitting);
            self.first = self.first.clamp(lowest, marked);
        }
        let last_first = rows.count.saturating_sub(fitting);
        self.first = self.first.min(last_first);

        let bar = ScrollBar {
            id: self.widget_id().with("scroll bar"),
            name: rows.name,
            axis: Axis::Vertical,
            track: Rect::from_min_max(pos2(rows_area.max.x, area.min.y), area.max),
            fraction: self.first as f64 / last_first.max(1) as f64,
            shown: fitting as f64 / rows.count.max(fitting) as f64,
        };
        if let Some(fraction) = bar.draw(ui, palette) {
            self.first = (fraction * last_first as f64).round() as u64;
        }

        done.shown = self.first..(self.first + fitting).min(rows.count);
        let painter = ui.painter_at(rows_area);
        for row in done.shown.clone() {
            let place = place(rows_area, row - self.first);
            if self.marked == Some(row) {
                mark_row(&painter, palette, place);
            }
            (rows.draw)(&painter, place, row);
        }
        mark_focus(ui, &response, palette);
        self.speak(ui, rows, rows_area, &done.shown);
        done
    }

    fn read_keys(
        &mut self,
        ui: &Ui,
        response: &Response,
        fitting: u64,
        count: u64,
        done: &mut ListDone,
    ) {
        if !response.has_focus() {
            return;
        }
        // These keys act here; elsewhere egui moves or drops the focus with
        // them.
        let filter = EventFilter {
            vertical_arrows: true,
            escape: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
        let last = count.saturating_sub(1);
        let page = fitting.saturating_sub(1).max(1);
        ui.input(|input| {
            for event in &input.events {
                let Event::Key {
                    key,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                    ..
                } = event
                else {
                    continue;
                };
                // The first press of an arrow marks the first row in view.
                let from = |step: i64| match self.marked {
                    Some(marked) => marked.saturating_add_signed(step).min(last),
                    None => self.first.min(last),
                };
                let to = match key {
                    Key::ArrowDown => from(1),
                    Key::ArrowUp => from(-1),
                    Key::PageDown => from(page as i64),
                    Key::PageUp => from(-(page as i64)),
                    Key::Home => 0,
                    Key::End => last,
                    Key::Enter => {
                        done.picked = self.marked;
                        continue;
                    }
                    Key::Delete => {
                        done.removed = self.marked;
                        continue;
                    }
                    Key::Escape => {
                        done.left = true;
                        continue;
                    }
                    _ => continue,
                };
                if count > 0 {
                    self.marked = Some(to);
                    self.reveals = true;
                }
            }
        });
    }

    fn read_wheel(&mut self, ui: &Ui, response: &Response) {
        if !response.contains_pointer() {
            return;
        }
        ui.input(|input| {
            for event in &input.events {
                if let Event::MouseWheel { unit, delta, .. } = event
                    && let Some(notches) = notches(*unit, *delta)
                {
                    self.rest -= notches.y * ROWS_PER_NOTCH;
                }
            }
        });
        let whole = self.rest.trunc();
        self.rest -= whole;
        self.first = self.first.saturating_add_signed(whole as i64);
    }

    /// Tells screen readers about the list and its rows in view. The marked
    /// row is its active item, so moving the mark is announced. Rows that are
    /// added are not.
    fn speak(&self, ui: &mut Ui, rows: &Rows<'_>, area: Rect, shown: &Range<u64>) {
        let size = usize::try_from(rows.count).unwrap_or(usize::MAX);
        let id = self.widget_id();
        let is_wanted = ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(Role::ListBox);
            node.set_label(rows.name);
            node.set_size_of_set(size);
        });
        if is_wanted.is_none() {
            return;
        }
        for row in shown.clone() {
            let item = UiBuilder::new()
                .id_salt((self.id, row))
                .max_rect(place(area, row - self.first))
                .accessibility_parent(id)
                .accessibility_role(Role::ListBoxOption)
                .accessibility_label((rows.speak)(row));
            let item = ui.new_child(item).unique_id();
            ui.ctx().accesskit_node_builder(item, |node| {
                node.set_position_in_set(usize::try_from(row).unwrap_or(usize::MAX));
                node.set_selected(self.marked == Some(row));
            });
            if self.marked == Some(row) {
                ui.ctx().accesskit_node_builder(id, |node| {
                    node.set_active_descendant(item.accesskit_id());
                });
            }
        }
    }
}

/// Where the row is that is `index` rows below the first one.
fn place(area: Rect, index: u64) -> Rect {
    let top = area.min.y + index as f32 * sizes::LIST_ROW;
    Rect::from_min_size(pos2(area.min.x, top), vec2(area.width(), sizes::LIST_ROW))
}

/// A background and, so that it does not depend on that alone, a bar at the
/// left.
fn mark_row(painter: &Painter, palette: &Palette, place: Rect) {
    painter.rect_filled(place, 0.0, palette.hover);
    let bar = Rect::from_min_size(place.min, vec2(sizes::FOCUS_LINE, place.height()));
    painter.rect_filled(bar, 0.0, palette.accent);
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, PointerButton, Pos2, RawInput};

    use super::*;
    use crate::ui::NEUTRAL_VIOLET;

    /// A list of 1,000 rows in a window of ten, unless told otherwise.
    struct Listed {
        ctx: Context,
        list: RowList,
        count: u64,
        fitting: f32,
    }

    impl Listed {
        fn new() -> Self {
            let listed = Self {
                ctx: Context::default(),
                list: RowList::new("test"),
                count: 1_000,
                fitting: 10.0,
            };
            let id = listed.list.widget_id();
            listed.ctx.memory_mut(|memory| memory.request_focus(id));
            listed
        }

        fn send(&mut self, events: Vec<Event>) -> ListDone {
            let height = self.fitting * sizes::LIST_ROW;
            let window = Rect::from_min_size(Pos2::ZERO, vec2(300.0, height));
            let input = RawInput {
                screen_rect: Some(window),
                events,
                ..RawInput::default()
            };
            let rows = Rows {
                name: "test",
                count: self.count,
                draw: &|_, _, _| {},
                speak: &|row| row.to_string(),
            };
            let mut done = ListDone::default();
            let mut output = self.ctx.run_ui(input, |ui| {
                done = self.list.draw(ui, &NEUTRAL_VIOLET, &rows);
            });
            output.textures_delta.clear();
            done
        }

        fn press(&mut self, key: Key) -> ListDone {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            self.send(vec![event]);
            self.send(Vec::new())
        }

        fn mouse(&mut self, pos: Pos2, pressed: bool) -> ListDone {
            self.send(vec![Event::PointerMoved(pos)]);
            self.send(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }])
        }
    }

    #[test]
    fn the_first_arrow_marks_the_first_row_in_view() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        listed.list.first = 500;
        listed.press(Key::ArrowDown);
        assert_eq!(listed.list.marked, Some(500));
        listed.press(Key::ArrowDown);
        assert_eq!(listed.list.marked, Some(501));
        assert_eq!(listed.press(Key::End).shown, 990..1_000);
        assert_eq!(listed.press(Key::Home).shown, 0..10);
    }

    #[test]
    fn a_list_that_becomes_shorter_has_no_mark_beyond_its_end() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        listed.press(Key::End);
        listed.count = 5;
        assert_eq!(listed.send(Vec::new()).shown, 0..5);
        assert_eq!(listed.list.marked, None);
        listed.count = 0;
        assert_eq!(listed.press(Key::ArrowDown).shown, 0..0);
        assert_eq!(listed.list.marked, None);
    }

    #[test]
    fn the_scroll_bar_moves_through_all_rows() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        let x = 300.0 - sizes::SCROLL_BAR / 2.0;
        listed.mouse(pos2(x, 100.0), true);
        let middle = listed.send(Vec::new()).shown.start;
        assert!((450..550).contains(&middle), "{middle}");
        listed.send(vec![Event::PointerMoved(pos2(x, 500.0))]);
        assert_eq!(listed.send(Vec::new()).shown, 990..1_000);
    }

    #[test]
    fn a_key_pressed_as_the_keyboard_arrives_is_not_for_the_list() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        listed.press(Key::ArrowDown);
        let id = listed.list.widget_id();
        listed.ctx.memory_mut(|memory| memory.surrender_focus(id));
        listed.list.take_focus();
        let enter = |listed: &mut Listed| {
            listed.send(vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }])
        };
        assert_eq!(enter(&mut listed).picked, None);
        assert_eq!(enter(&mut listed).picked, Some(0));
    }

    #[test]
    fn a_click_picks_a_row_and_takes_the_keyboard() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        let id = listed.list.widget_id();
        listed.ctx.memory_mut(|memory| memory.surrender_focus(id));
        let at = pos2(50.0, 3.5 * sizes::LIST_ROW);
        listed.mouse(at, true);
        assert_eq!(listed.mouse(at, false).picked, Some(3));
        listed.press(Key::ArrowDown);
        assert_eq!(listed.list.marked, Some(4));
    }

    #[test]
    fn a_list_that_loses_room_keeps_its_marked_row_in_view() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        listed.list.mark(8);
        assert_eq!(listed.send(Vec::new()).shown, 0..10);
        listed.fitting = 4.0;
        assert_eq!(listed.send(Vec::new()).shown, 5..9);
        listed.fitting = 10.0;
        assert_eq!(listed.send(Vec::new()).shown, 5..15, "nothing moves back");
    }

    #[test]
    fn a_marked_row_scrolled_out_of_view_stays_out_when_the_list_loses_room() {
        let mut listed = Listed::new();
        listed.send(Vec::new());
        listed.list.mark(8);
        listed.send(Vec::new());
        listed.list.show_from(500);
        assert_eq!(listed.send(Vec::new()).shown, 500..510);
        listed.fitting = 4.0;
        assert_eq!(listed.send(Vec::new()).shown, 500..504);
    }
}
