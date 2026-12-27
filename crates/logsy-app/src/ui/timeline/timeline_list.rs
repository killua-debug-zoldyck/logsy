//! The list of the timeline: time, source, severity and first line. Only the
//! rows in view are drawn, and a task reads their text.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Ui, pos2};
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
/// A time as wide as most are.
const TIME_SAMPLE: &str = "0000-00-00T00:00:00.000000Z";
const LEVEL_SAMPLE: &str = "CRITICAL";

/// The list, and where it is in which timeline.
pub(super) struct TimelineList {
    list: RowList,
    /// The tab and the number of the timeline that the list shows.
    of: Option<(TabId, u64)>,
    /// The first row in view when it was drawn last.
    top: Option<u64>,
}

impl Default for TimelineList {
    fn default() -> Self {
        Self {
            list: RowList::new("timeline"),
            of: None,
            top: None,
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
        let look = RowLook::new(ui, palette, active, timeline);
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
    time_width: f32,
    name_width: f32,
    level_width: f32,
}

impl<'a> RowLook<'a> {
    fn new(
        ui: &Ui,
        palette: &'a Palette,
        active: &'a ActiveTimeline,
        timeline: &'a Timeline,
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
            time_width: width(TIME_SAMPLE, &mono),
            name_width: widest.min(sizes::LIST_NAME),
            level_width: width(LEVEL_SAMPLE, &mono),
            mono,
        }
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
        let mut x = place.min.x + 2.0 * sizes::SPACE;
        let time = text(x, &time(entry), &self.mono, self.palette.secondary_text);
        // A time with more digits than most pushes the rest of its row.
        x = (x + self.time_width).max(time.max.x) + gap;
        let name = safe(self.timeline.label(entry), NAME_COLUMNS);
        let color = self.palette.secondary_text;
        let job = self.plain(name, color);
        draw_cut(painter, pos2(x, middle), job, self.name_width, color);
        x += self.name_width + gap;
        if let Some(severity) = entry.severity() {
            self.draw_level(painter, pos2(x, middle), severity);
        }
        x += self.level_width + gap;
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

fn time(entry: &TimelineEntry) -> String {
    entry
        .timestamp()
        .map_or_else(|| "no time".to_owned(), |at| at.to_string())
}

fn safe(text: &str, columns: usize) -> String {
    DisplayText::new(text, 0, columns).text().to_owned()
}
