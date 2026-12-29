//! The list of the timeline: time, source, severity and first line. Only the
//! rows in view are drawn, and a task reads their text.

use eframe::egui::text::{LayoutJob, TextFormat};
use std::cell::Cell;

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Ui, pos2, vec2};
use logsy_parser::{Placement, Severity, Timeline, TimelineEntry};

use crate::ui::cut_text::draw_cut;
use crate::ui::log_view::level_look::{Emphasis, level_color};
use crate::ui::row_list::{RowList, Rows};
use crate::ui::{Palette, sizes};
use crate::{ActiveTimeline, DisplayText, Freshness, TabId, Workbench};

/// Columns of a line that are laid out, and that a screen reader is given.
const COLUMNS: usize = 1_000;
/// Columns of the name of a source.
const NAME_COLUMNS: usize = 200;
/// A time as wide as most are: to the millisecond, which every time is
/// written to at least, so that the column lines up.
const TIME_SAMPLE: &str = "0000-00-00T00:00:00.000Z";
/// The names of the columns, over them.
const HEADINGS: [&str; 4] = ["Time (UTC)", "Source", "Level", "Event"];
const LEVEL_SAMPLE: &str = "CRITICAL";

/// The list, and where it is in which timeline.
pub(super) struct TimelineList {
    list: RowList,
    /// The tab and the number of the timeline that the list shows.
    of: Option<(TabId, u64)>,
    /// The first row in view when it was drawn last.
    top: Option<u64>,
    /// The widest time drawn in this timeline: a column only grows, so that
    /// times with more digits do not push their rows alone.
    time_width: Cell<f32>,
}

impl Default for TimelineList {
    fn default() -> Self {
        Self {
            list: RowList::new("timeline"),
            of: None,
            top: None,
            time_width: Cell::new(0.0),
        }
    }
}

impl TimelineList {
    /// The marked row, if the list still shows the timeline of `active`.
    pub(super) fn marked(&self, active: &ActiveTimeline) -> Option<usize> {
        let is_of = self.of == Some((active.tab(), active.build_number()));
        let marked = self.list.marked().filter(|_| is_of);
        marked.and_then(|row| usize::try_from(row).ok())
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, palette: &Palette, workbench: &mut Workbench) {
        let Some(active) = workbench.timeline() else {
            return;
        };
        let Some(timeline) = active.timeline() else {
            return;
        };
        self.place(active, timeline, workbench);
        if ui.memory(|memory| memory.focused().is_none()) {
            self.list.take_focus();
        }
        let look = RowLook::new(ui, palette, active, timeline, &self.time_width);
        look.draw_headings(ui);
        let draw = |painter: &Painter, place: Rect, index: u64| {
            look.draw_row(painter, place, index as usize);
        };
        let speak = |index: u64| look.spoken(index as usize);
        let rows = Rows {
            name: "Timeline",
            count: timeline.len() as u64,
            draw: &draw,
            speak: &speak,
        };
        let done = self.list.draw(ui, palette, &rows);
        let shown = done.shown.start as usize..done.shown.end as usize;
        workbench.read_timeline(shown);
        let top = done.shown.start;
        if self.top.is_some_and(|before| before != top) {
            workbench.set_timeline_at(top as usize);
        }
        self.top = Some(top);
        if let Some(picked) = done.picked {
            workbench.go_to_entry(picked as usize);
            ui.ctx().request_repaint();
        }
    }

    /// Starts a new timeline at the time that the tab keeps.
    fn place(&mut self, active: &ActiveTimeline, timeline: &Timeline, workbench: &Workbench) {
        let of = (active.tab(), active.build_number());
        if self.of == Some(of) {
            return;
        }
        *self = Self::default();
        self.of = Some(of);
        let tab = workbench.session().tab(active.tab());
        if let Some(crate::TabContent::Timeline(filter)) = tab.map(|tab| tab.content())
            && let Some(at) = filter.at
        {
            self.list.show_from(timeline.first_at_or_after(at) as u64);
        }
    }
}

/// What the rows have in common.
struct RowLook<'a> {
    palette: &'a Palette,
    active: &'a ActiveTimeline,
    timeline: &'a Timeline,
    /// Of every column, so that they share a baseline.
    mono: FontId,
    emphasis: Emphasis,
    time_width: &'a Cell<f32>,
    name_width: f32,
    level_width: f32,
}

impl<'a> RowLook<'a> {
    fn new(
        ui: &Ui,
        palette: &'a Palette,
        active: &'a ActiveTimeline,
        timeline: &'a Timeline,
        time_width: &'a Cell<f32>,
    ) -> Self {
        let mono = FontId::monospace(sizes::LOG_TEXT);
        let width = |text: &str, font: &FontId| {
            let painter = ui.painter();
            let galley =
                painter.layout_no_wrap(text.to_owned(), font.clone(), palette.primary_text);
            galley.size().x
        };
        let sources = active.read_sources().iter();
        let widest = sources
            .map(|one| width(&safe(&one.label, NAME_COLUMNS), &mono))
            .fold(0.0, f32::max);
        Self {
            palette,
            active,
            timeline,
            emphasis: Emphasis::for_font(ui, &mono),
            time_width: {
                time_width.set(time_width.get().max(width(TIME_SAMPLE, &mono)));
                time_width
            },
            name_width: widest.min(sizes::LIST_NAME),
            level_width: width(LEVEL_SAMPLE, &mono),
            mono,
        }
    }

    /// Where the time, the source, the level and the event start in a row
    /// whose left edge is `left`.
    fn columns(&self, left: f32) -> [f32; 4] {
        let gap = 3.0 * sizes::SPACE;
        let time = left + 2.0 * sizes::SPACE;
        let source = time + self.time_width.get() + gap;
        let level = source + self.name_width + gap;
        [time, source, level, level + self.level_width + gap]
    }

    /// The names of the columns, in a row over the list (owner: one table).
    fn draw_headings(&self, ui: &mut Ui) {
        let width = ui.available_width() - sizes::SCROLL_BAR;
        let (place, _) = ui.allocate_exact_size(vec2(width, sizes::LIST_ROW), Sense::hover());
        let painter = ui.painter();
        let font = FontId::proportional(sizes::INTERFACE_TEXT);
        for (x, heading) in self.columns(place.min.x).into_iter().zip(HEADINGS) {
            let at = pos2(x, place.center().y);
            let color = self.palette.secondary_text;
            painter.text(at, Align2::LEFT_CENTER, heading, font.clone(), color);
        }
        let bottom = place.max.y - sizes::THIN_LINE / 2.0;
        painter.hline(
            place.x_range(),
            bottom,
            (sizes::THIN_LINE, self.palette.border),
        );
    }

    fn draw_row(&self, painter: &Painter, place: Rect, index: usize) {
        let Some(entry) = self.timeline.entry(index) else {
            return;
        };
        let middle = place.center().y;
        let gap = 3.0 * sizes::SPACE;
        let text = |x: f32, text: &str, font: &FontId, color: Color32| {
            let at = pos2(x, middle);
            painter.text(at, Align2::LEFT_CENTER, text, font.clone(), color)
        };
        let [time_x, source_x, level_x, event_x] = self.columns(place.min.x);
        let time = text(
            time_x,
            &time(entry),
            &self.mono,
            self.palette.secondary_text,
        );
        // A time with more digits than the column widens it from the next
        // frame on.
        let drawn = time.width();
        if drawn > self.time_width.get() {
            self.time_width.set(drawn);
        }
        let name = safe(self.timeline.label(entry), NAME_COLUMNS);
        let color = self.palette.secondary_text;
        let job = self.plain(name, color);
        draw_cut(painter, pos2(source_x, middle), job, self.name_width, color);
        if let Some(severity) = entry.severity() {
            self.draw_level(painter, pos2(level_x, middle), severity);
        }
        let mut x = event_x;
        if entry.placement() == Placement::OutOfOrder {
            let note = text(x, "(out of order)", &self.mono, self.palette.muted_text);
            x = note.max.x + gap;
        }
        let (line, color) = match self.line(index, entry) {
            Ok(line) => (line, self.palette.primary_text),
            Err(note) => (note, self.palette.muted_text),
        };
        let width = place.max.x - x - sizes::SPACE;
        let job = self.plain(line, color);
        draw_cut(painter, pos2(x, middle), job, width, color);
    }

    fn plain(&self, text: String, color: Color32) -> LayoutJob {
        let format = TextFormat::simple(self.mono.clone(), color);
        LayoutJob::single_section(text, format)
    }

    fn draw_level(&self, painter: &Painter, at: Pos2, severity: Severity) {
        let color = level_color(self.palette, severity);
        let mut format = TextFormat::simple(self.mono.clone(), color);
        self.emphasis.apply(&mut format, color, severity);
        let word = severity.name().to_uppercase();
        let galley = painter.layout_job(LayoutJob::single_section(word, format));
        let top = at.y - galley.size().y / 2.0;
        painter.galley(pos2(at.x, top), galley, color);
    }

    /// The first line of the event, or what stands in its place.
    fn line(&self, index: usize, entry: &TimelineEntry) -> Result<String, String> {
        match self.active.freshness(entry.event().provenance().source()) {
            Freshness::Replaced => return Err("from the old file".to_owned()),
            Freshness::Closed => return Err("its source was closed".to_owned()),
            Freshness::Unchanged | Freshness::Grown => {}
        }
        match self.active.text(index) {
            Some(Ok(line)) => {
                let mut text = safe(&line.text, COLUMNS);
                if line.is_cut_off {
                    text.push_str(" (cut off)");
                }
                Ok(text)
            }
            Some(Err(why)) => Err(safe(&format!("cannot be read: {why}"), COLUMNS)),
            None => Err("...".to_owned()),
        }
    }

    fn spoken(&self, index: usize) -> String {
        let Some(entry) = self.timeline.entry(index) else {
            return String::new();
        };
        let level = entry.severity().map_or("no level", Severity::name);
        let order = if entry.placement() == Placement::OutOfOrder {
            "out of order, "
        } else {
            ""
        };
        let line = self.line(index, entry).unwrap_or_else(|note| note);
        let name = safe(self.timeline.label(entry), NAME_COLUMNS);
        format!("{}, {name}, {level}, {order}{line}", time(entry))
    }
}

/// The time of `entry`, to the millisecond at least, and to every digit it
/// has: `00:00:01Z` is written `00:00:01.000Z`, so that the column lines up.
fn time(entry: &TimelineEntry) -> String {
    entry
        .timestamp()
        .map_or_else(|| "no time".to_owned(), |at| to_millis(&at.to_string()))
}

/// `written` with three digits after the seconds if it has none.
fn to_millis(written: &str) -> String {
    match written.strip_suffix('Z') {
        Some(whole) if !whole.contains('.') => format!("{whole}.000Z"),
        _ => written.to_owned(),
    }
}

fn safe(text: &str, columns: usize) -> String {
    DisplayText::new(text, 0, columns).text().to_owned()
}

#[cfg(test)]
mod tests {
    use super::to_millis;

    #[test]
    fn a_time_has_three_digits_at_least_and_keeps_more() {
        assert_eq!(
            to_millis("2026-01-01T00:00:01Z"),
            "2026-01-01T00:00:01.000Z"
        );
        assert_eq!(
            to_millis("2026-01-01T00:00:01.100Z"),
            "2026-01-01T00:00:01.100Z"
        );
        assert_eq!(
            to_millis("2026-01-01T00:00:01.000001Z"),
            "2026-01-01T00:00:01.000001Z"
        );
        assert_eq!(to_millis("no time"), "no time");
    }
}
