mod all_sources_tabs;
mod bars;
mod controls;
mod empty;
mod events_area;
mod feedback;
mod menus;
mod not_stored;
mod reader;
mod setup;
mod welcome;
mod workspace;

pub use not_stored::NotStored;

use std::path::{Path, PathBuf};

use eframe::egui::{CentralPanel, Frame, Margin, Panel, Ui};
use logsy_model::SourceId;

use super::drop_text::{DROP_TEXT, drop_title};
use super::evidence_dialog::EvidenceDialog;
use super::folder_dialog::FolderDialog;
use super::frequency::FrequencyView;
use super::go_to_dialog::GoToDialog;
use super::highlight_dialog::HighlightDialog;
use super::keys_dialog::KeysDialog;
use super::list_panel::PanelLayout;
use super::lists::{ListKind, Lists};
use super::live_bar::LiveBar;
use super::log_view::LogView;
use super::metrics::MetricsView;
use super::notices::Notices;
use super::open_path_dialog::OpenPathDialog;
use super::reader_dialog::{LogFonts, ReaderDialog};
use super::scrolled_bars::ScrolledBars;
use super::search_bar::SearchBar;
use super::setup_drawer::SetupDrawer;
use super::shortcuts;
use super::source_reading_dialog::{SourceReadingDialog, TableDone};
use super::sources_sidebar::SourcesSidebar;
use super::status_bar::draw_status;
use super::timeline::TimelineView;
use super::tokens::font_choice::LOG_FONTS;
use super::workspace_paths::WorkspaceReview;
use super::{Palette, ReaderSettings, sizes};
use crate::command::Action;
use crate::{PreferenceStore, RecentList, Selection, Step, TabId, Workbench};

/// Everything in the window.
pub struct MainView {
    workbench: Workbench,
    recent: RecentList,
    /// The file that was recorded as used last.
    used: Option<SourceId>,
    log: LogView,
    palette: Palette,
    workspace: workspace::WorkspaceBar,
    open_path: OpenPathDialog,
    keys: KeysDialog,
    /// Whether the user guide was asked for, until the window opens it.
    guide_asked: bool,
    /// Commands chosen in a menu, acted on in the next frame.
    asked: Vec<Action>,
    /// How wide the log's controls in the row of tabs were in the last frame.
    tools_width: f32,
    notices: Notices,
    live: LiveBar,
    go_to: GoToDialog,
    highlights: HighlightDialog,
    evidence: EvidenceDialog,
    folder: FolderDialog,
    search: SearchBar,
    lists: Lists,
    timeline: TimelineView,
    events: FrequencyView,
    metrics: MetricsView,
    reading: SourceReadingDialog,
    sidebar: SourcesSidebar,
    drawer: SetupDrawer,
    reader: ReaderDialog,
    log_fonts: LogFonts,
    /// A log font the user chose, until it is taken to be loaded.
    font_choice: Option<String>,
    /// Where preferences are kept; `None` for this session only.
    preferences: Option<PreferenceStore>,
    /// The reader's preferences as last handed to `preferences`.
    handed: ReaderSettings,
    /// What happened to bookmarks, until the user does something else.
    said: Option<&'static str>,
    /// The last copy, as long as its text is selected.
    copied: Option<(Selection, String)>,
    /// The tab that was shown in the last frame.
    shown: Option<TabId>,
    /// The room of the bars above the log.
    bars: ScrolledBars,
    review: WorkspaceReview,
}

impl MainView {
    /// The window's content for `workbench` and the files that were open
    /// before.
    pub fn new(workbench: Workbench, recent: RecentList, palette: Palette) -> Self {
        Self {
            workbench,
            recent,
            used: None,
            log: LogView::default(),
            palette,
            workspace: Default::default(),
            open_path: OpenPathDialog::default(),
            keys: KeysDialog::default(),
            guide_asked: false,
            asked: Vec::new(),
            tools_width: 0.0,
            notices: Notices::default(),
            live: LiveBar::default(),
            go_to: GoToDialog::default(),
            highlights: HighlightDialog::default(),
            evidence: EvidenceDialog::default(),
            folder: FolderDialog::default(),
            search: SearchBar::default(),
            lists: Lists::default(),
            timeline: TimelineView::default(),
            events: FrequencyView::default(),
            metrics: MetricsView::default(),
            reading: SourceReadingDialog::default(),
            sidebar: SourcesSidebar::default(),
            drawer: SetupDrawer::default(),
            reader: ReaderDialog::default(),
            log_fonts: LogFonts {
                installed: Vec::new(),
                current: LOG_FONTS[0].regular.name,
            },
            font_choice: None,
            preferences: None,
            handed: ReaderSettings::default(),
            said: None,
            copied: None,
            shown: None,
            bars: ScrolledBars::default(),
            review: WorkspaceReview::default(),
        }
    }

    /// Draws from the next frame on with `palette`, as when a contrast theme
    /// is switched on or off. egui's own widgets take it from `apply_tokens`.
    pub fn set_palette(&mut self, palette: Palette) {
        self.palette = palette;
    }

    /// Tells the user `text` until they close it, as for a problem found
    /// before the first frame.
    pub fn notice(&mut self, text: String) {
        self.notices.add(text);
    }

    /// What is open.
    pub fn workbench(&self) -> &Workbench {
        &self.workbench
    }

    /// What is open, to change it.
    pub fn workbench_mut(&mut self) -> &mut Workbench {
        &mut self.workbench
    }

    /// The files that were open before.
    pub fn recent(&self) -> &RecentList {
        &self.recent
    }

    /// The view of raw lines.
    pub fn log(&self) -> &LogView {
        &self.log
    }

    /// Opens `paths` in tabs and shows the first of them.
    pub fn open(&mut self, paths: &[impl AsRef<Path>]) {
        let session = self.workbench.session_mut();
        let mut first = None;
        for path in paths {
            match session.open(path.as_ref()) {
                Ok(tab) => {
                    first.get_or_insert(tab);
                }
                Err(error) => self
                    .notices
                    .add(format!("{}: {error}", path.as_ref().display())),
            }
        }
        if let Some(first) = first {
            session.activate(first);
        }
    }

    /// Draws one frame and handles its input. It reads no file: it draws what
    /// the tasks have found, and starts the next ones.
    pub fn draw(&mut self, ui: &mut Ui) {
        crate::ui::fit_spacing(ui);
        self.forget_said(ui);
        let editing_note = ui.memory(|m| m.has_focus(super::note_editor::field_id()));
        let mut actions = std::mem::take(&mut self.asked);
        actions.extend(shortcuts::pressed(ui, editing_note));
        for action in &actions {
            self.act(ui, *action);
        }
        let dropped: Vec<PathBuf> = ui.input(|input| {
            let files = input.raw.dropped_files.iter();
            files.map(|file| file.path().to_owned()).collect()
        });
        self.open(&dropped);

        self.workbench.poll();
        self.keep_recent_files();
        if let Some(message) = self.workbench.take_workspace_message() {
            self.notices
                .add(crate::DisplayText::new(&message, 0, 4096).text().to_owned());
        }
        for report in self.workbench.session_mut().take_folder_reports() {
            self.notices.add_folder(&report);
            self.lists.add_skipped(report);
        }
        if let Some(fault) = self.workbench.fault().map(str::to_owned) {
            self.notices.add(fault);
        }
        self.hand_over_copied(ui);
        self.say_about_bookmarks(ui);
        if let Some(notice) = self.workbench.take_jump_notice() {
            self.notices.add(format!("Not gone to: {notice}."));
        }
        let session = self.workbench.session();
        self.log.keep_only(|tab| session.tab(tab).is_some());
        self.live
            .keep_only(|source| session.source(source).is_some());

        let palette = self.palette;
        let bar = Frame::new()
            .fill(palette.surface)
            .inner_margin(Margin::symmetric(
                (2.0 * sizes::SPACE) as i8,
                sizes::SPACE as i8,
            ));
        // The status bar, the results panel and the search bar come first, so
        // that they keep their room at the bottom of a small window; the bars
        // above the log scroll in what is left (#77).
        Panel::bottom("status").frame(bar).show(ui, |ui| {
            let view = self.workbench.view();
            draw_status(ui, view.as_ref(), self.copied.as_ref(), self.said);
        });
        // In a narrow window the setup drawer takes the place of the log
        // and of the panels below it, so that its controls have room.
        // The profile editor takes the place of the log in any window.
        let is_wide =
            ui.ctx().content_rect().width() >= sizes::DRAWER_WINDOW && !self.drawer.is_editing();
        let drawer_fills = self.drawer.source().is_some() && !is_wide;
        let log = self.log.least_height(ui);
        if !drawer_fills {
            let search = self.search.height();
            let layout = PanelLayout {
                frame: bar,
                above: self.bars.height() + search,
                log: log + search,
            };
            // The panel's room first, so that it stays below the search
            // bar; its content after it, so that Tab comes to the search bar
            // first.
            let room = self.lists.reserve(ui, layout, &mut self.workbench);
            self.draw_search(ui, bar);
            if let Some(room) = room {
                let picked = self.lists.draw(
                    ui,
                    &palette,
                    room,
                    &mut self.workbench,
                    &mut self.recent,
                    &mut self.search,
                );
                self.open(picked.as_slice());
            }
            if self.lists.take_evidence_asked() {
                self.evidence.open();
            }
        }
        let below = if drawer_fills {
            sizes::DRAWER_LEAST.max(log)
        } else {
            log
        };
        self.draw_bars(ui, bar, &actions, below);
        let chosen = self.draw_sidebar_and_drawer(ui, is_wide);
        let content = Frame::new().fill(palette.background);
        let shows_timeline = self.is_timeline_shown();
        let shows_metrics = self.is_metrics_shown();
        CentralPanel::default().frame(content).show(ui, |ui| {
            if chosen.is_some() && !is_wide {
                self.draw_drawer_in_place(ui);
                return;
            }
            // The Metrics tab is a chart of its own: the Events strip
            // waits for the other tabs (P39).
            if self.workbench.is_frequency_shown() && !shows_metrics {
                self.draw_events(ui, log);
            }
            match self.workbench.view() {
                _ if ui.input(|input| !input.raw.hovered_files.is_empty()) => {
                    let title = ui.input(|input| {
                        let hovered = input.raw.hovered_files.iter();
                        drop_title(hovered.filter_map(|file| file.path.as_deref()))
                    });
                    self.message(ui, &title, DROP_TEXT);
                }
                Some(mut view) => {
                    let asked = self.log.draw(ui, &palette, &mut view);
                    if let Some(selection) = asked.copy {
                        self.workbench.copy(selection);
                    }
                    if let Some(line) = asked.bookmark {
                        self.workbench.toggle_line(line);
                        ui.ctx().request_repaint();
                    }
                }
                None if shows_timeline => {
                    let asked = self.timeline.draw(ui, &palette, &mut self.workbench);
                    if asked.chooses_sources {
                        self.reading.open(&self.workbench);
                        ui.ctx().request_repaint();
                    }
                    if asked.shows_moment {
                        self.show_moment();
                        ui.ctx().request_repaint();
                    }
                }
                None if shows_metrics => {
                    let asked = self.metrics.draw(ui, &palette, &mut self.workbench);
                    if asked.chooses_sources {
                        self.reading.open(&self.workbench);
                        ui.ctx().request_repaint();
                    }
                    if let Some(source) = asked.sets_up {
                        self.drawer.open(&mut self.workbench, source);
                        ui.ctx().request_repaint();
                    }
                    if asked.lists_records {
                        self.lists.show_records();
                        ui.ctx().request_repaint();
                    }
                    if let Some(notice) = asked.notice {
                        self.notices.add(notice);
                    }
                }
                None => self.draw_nothing_to_show(ui),
            }
        });
        self.go_to.draw(ui, &palette, &mut self.workbench);
        let fonts = &self.log_fonts;
        if let Some(font) = self.reader.draw(ui, &palette, self.log.reader_mut(), fonts) {
            self.log.reader_mut().set_log_font(Some(font.to_owned()));
            self.font_choice = Some(font.to_owned());
        }
        self.keep_reader_settings();
        self.highlights.draw(ui, &palette, &mut self.workbench);
        self.evidence.draw(ui, &palette, &mut self.workbench);
        match self.reading.draw(ui, &palette, &mut self.workbench) {
            Some(TableDone::Applied(changed)) => self.read_again(changed),
            Some(TableDone::OpensDrawer(source, draft)) => {
                self.drawer.open_with(&mut self.workbench, source, draft);
            }
            None => {}
        }
        if let Some(path) = self.open_path.draw(ui, &palette) {
            self.open(&[path]);
        }
        self.keys.draw(ui, &palette);
        let session = self.workbench.session_mut();
        self.folder.draw(ui, &palette, session);
        self.review.draw(ui, &palette, &mut self.workbench);
        self.workspace
            .guard_close(ui, &palette, &mut self.workbench);
        self.workbench.read_ahead();
    }

    /// Stores the list of recent files and the preferences, cancels every
    /// task and joins the threads.
    ///
    /// # Errors
    ///
    /// Returns [`NotStored`] if the list or the preferences could not be
    /// stored. The rest is done all the same.
    pub fn shutdown(self) -> Result<(), NotStored> {
        // First, because a file that hangs on a dead share would hold it up.
        let recent_files = self.recent.shutdown().err().map(Box::new);
        let settings = self.preferences.map(PreferenceStore::shutdown);
        self.workbench.shutdown();
        NotStored::check(recent_files, settings.and_then(Result::err))
    }

    /// Records the file that the user looks at, and says what happened to the
    /// stored list.
    fn keep_recent_files(&mut self) {
        if let Some(view) = self.workbench.view() {
            let source = view.source.id();
            if self.used != Some(source) {
                self.used = Some(source);
                self.recent.used(view.source.path());
            }
        } else {
            self.used = None;
        }
        self.recent.poll();
        for message in self.recent.take_messages() {
            self.notices.add(message);
        }
    }
}
