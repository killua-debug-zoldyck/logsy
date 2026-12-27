use std::collections::BTreeSet;
use std::path::PathBuf;

use eframe::egui::Ui;

use super::Palette;
use super::bookmark_list::BookmarkList;
use super::list_panel::{ListPanel, PanelLayout, Room};
use super::list_tabs::{ListTab, ListTabAction, draw_list_tabs};
use super::moment_list::MomentList;
use super::recent_files_list::RecentFilesList;
use super::records_list::RecordsList;
use super::result_list::ResultList;
use super::search_bar::SearchBar;
use super::skipped_list::SkippedList;
use crate::{FolderReport, RecentList, RequestEpoch, Workbench};

/// The lists, in the order of their tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ListKind {
    /// What the search found.
    #[default]
    Results,
    Bookmarks,
    /// The records behind part of a chart.
    Records,
    /// The lists below are tabs only while they are asked for.
    RecentFiles,
    /// What was left out of folders.
    Skipped,
    /// What the other logs answer to a moment of the timeline, while there
    /// are answers.
    Moment,
}

impl ListKind {
    /// The lists that are always tabs.
    const ALWAYS: [Self; 3] = [Self::Results, Self::Bookmarks, Self::Records];

    fn name(self) -> &'static str {
        match self {
            Self::Results => "Matches",
            Self::Bookmarks => "Bookmarks",
            Self::RecentFiles => "Recent files",
            Self::Skipped => "Skipped files",
            Self::Moment => "Same moment",
            Self::Records => "Chart records",
        }
    }
}

/// The results panel below the search bar: the lists, as tabs, one shown at a
/// time. With nothing in any list it is only its row of tabs.
#[derive(Default)]
pub(super) struct Lists {
    panel: ListPanel,
    results: ResultList,
    bookmarks: BookmarkList,
    recent_files: RecentFilesList,
    skipped: SkippedList,
    moment: MomentList,
    records: RecordsList,
    /// The lists that are tabs only while asked for, and are now.
    open: BTreeSet<ListKind>,
    shown: ListKind,
    /// The tab that a search took the place of, to show again when it ends.
    before_search: Option<ListKind>,
    /// Whether the user asked for a list since all of them were left; the
    /// panel then shows it even with nothing in it.
    asked: bool,
    /// The search whose results were shown last.
    searched: Option<RequestEpoch>,
}

impl Lists {
    /// Shows a list and gives it the keyboard.
    pub(super) fn show(&mut self, kind: ListKind, workbench: &Workbench, recent: &mut RecentList) {
        self.choose(kind);
        match kind {
            ListKind::Results => self.results.take_focus(),
            ListKind::Bookmarks => self.bookmarks.take_focus(),
            ListKind::Skipped => self.skipped.take_focus(),
            ListKind::Moment => self.moment.take_focus(),
            ListKind::Records => self.records.take_focus(),
            ListKind::RecentFiles => {
                self.recent_files.take_focus();
                // The user asks for the files, so Logsy may look at them now.
                let files = recent.rows(workbench.session().history());
                recent.check(files.iter().map(|file| file.path.as_path()));
            }
        }
    }

    /// Shows a list without giving it the keyboard.
    fn choose(&mut self, kind: ListKind) {
        if !ListKind::ALWAYS.contains(&kind) {
            self.open.insert(kind);
        }
        self.shown = kind;
        self.before_search = None;
        self.asked = true;
    }

    /// Whether the user asked, in the list of bookmarks, to export them as
    /// evidence since the last call.
    pub(super) fn take_evidence_asked(&mut self) -> bool {
        self.bookmarks.take_export_asked()
    }

    /// Shows the answers to a moment and gives them the keyboard.
    pub(super) fn show_moment(&mut self) {
        self.choose(ListKind::Moment);
        // Nothing is marked in the answers to a new moment.
        self.moment = MomentList::default();
        self.moment.take_focus();
    }

    /// Shows the records of a chart and gives them the keyboard.
    pub(super) fn show_records(&mut self) {
        self.choose(ListKind::Records);
        // Nothing is marked in new records.
        self.records = RecordsList::default();
        self.records.take_focus();
    }

    /// Keeps what `report` left out, for its list.
    pub(super) fn add_skipped(&mut self, report: FolderReport) {
        self.skipped.add(report);
    }

    fn close(&mut self, kind: ListKind, recent: &mut RecentList) {
        self.open.remove(&kind);
        if kind == ListKind::RecentFiles {
            recent.stop_checking();
        }
    }

    /// Keeps the room of the panel, if a log is shown or a list has
    /// something; [`Self::draw`] fills it once the search bar above it is
    /// drawn.
    pub(super) fn reserve(
        &mut self,
        ui: &mut Ui,
        layout: PanelLayout,
        workbench: &mut Workbench,
    ) -> Option<Room> {
        self.follow_search(workbench);
        if workbench
            .timeline()
            .is_none_or(|one| one.moment().is_none())
        {
            self.open.remove(&ListKind::Moment);
        }
        if !ListKind::ALWAYS.contains(&self.shown) && !self.open.contains(&self.shown) {
            self.shown = ListKind::Results;
        }
        let has_any = workbench.active_search().is_some()
            || workbench.has_listed_bookmarks()
            || workbench.chart_records().is_some()
            || !self.open.is_empty();
        if has_any || self.asked {
            Some(self.panel.reserve(ui, layout))
        } else if workbench.view().is_some() {
            Some(ListPanel::reserve_row(ui, layout))
        } else {
            None
        }
    }

    /// Draws the panel into its room. Returns a file to open.
    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        room: Room,
        workbench: &mut Workbench,
        recent: &mut RecentList,
        search: &mut SearchBar,
    ) -> Option<PathBuf> {
        let tabs: Vec<ListTab<ListKind>> = ListKind::ALWAYS
            .iter()
            .chain(self.open.iter())
            .map(|kind| ListTab {
                kind: *kind,
                name: kind.name(),
                closes: !ListKind::ALWAYS.contains(kind),
            })
            .collect();
        let shown = self.shown;
        let mut panel = std::mem::take(&mut self.panel);
        let (action, done) = panel.fill(ui, palette, room, |ui| {
            let action = draw_list_tabs(ui, palette, &tabs, shown);
            let done = if room.is_row() {
                Done::default()
            } else {
                self.draw_list(ui, palette, workbench, recent)
            };
            (action, done)
        });
        self.panel = panel;
        match action {
            Some(ListTabAction::Show(kind)) => self.choose(kind),
            Some(ListTabAction::Close(kind)) => self.close(kind, recent),
            None => {}
        }
        if done.left {
            self.leave(ui, shown, workbench, recent, search);
        }
        done.open
    }

    /// Draws the list that is shown.
    fn draw_list(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
        recent: &mut RecentList,
    ) -> Done {
        let left = match self.shown {
            ListKind::Results => self.results.draw(ui, palette, workbench),
            ListKind::Bookmarks => self.bookmarks.draw(ui, palette, workbench),
            ListKind::Skipped => self.skipped.draw(ui, palette),
            ListKind::Moment => self.moment.draw(ui, palette, workbench),
            ListKind::Records => self.records.draw(ui, palette, workbench),
            ListKind::RecentFiles => {
                let history = workbench.session().history();
                let done = self.recent_files.draw(ui, palette, recent, history);
                let left = done.left || done.open.is_some();
                return Done {
                    left,
                    open: done.open,
                };
            }
        };
        Done { left, open: None }
    }

    /// The user leaves the list `kind` with Escape, or by opening a file from
    /// it. The log has the keyboard then.
    fn leave(
        &mut self,
        ui: &Ui,
        kind: ListKind,
        workbench: &mut Workbench,
        recent: &mut RecentList,
        search: &mut SearchBar,
    ) {
        self.asked = false;
        match kind {
            ListKind::Results => search.end(ui, workbench),
            ListKind::Records => workbench.close_chart_records(),
            ListKind::Bookmarks => {}
            ListKind::RecentFiles | ListKind::Skipped | ListKind::Moment => {
                self.close(kind, recent);
            }
        }
        ui.ctx().request_repaint();
    }

    /// How many recent files the empty window shows: none while the panel
    /// has them. Nothing looks at the files for this.
    pub(super) fn recent_in_welcome(&self, workbench: &Workbench, recent: &RecentList) -> usize {
        if self.open.contains(&ListKind::RecentFiles) {
            return 0;
        }
        recent.rows(workbench.session().history()).len()
    }

    /// Draws the recent files where no file is shown, unless the panel has
    /// them. Nothing looks at the files for this. Returns a file to open.
    pub(super) fn draw_in_empty_window(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &Workbench,
        recent: &mut RecentList,
    ) -> Option<PathBuf> {
        let history = workbench.session().history();
        if self.open.contains(&ListKind::RecentFiles) || recent.rows(history).is_empty() {
            return None;
        }
        ui.heading(ListKind::RecentFiles.name());
        self.recent_files.draw(ui, palette, recent, history).open
    }

    /// Shows the matches of a new search, and the tab from before when the
    /// search ends.
    fn follow_search(&mut self, workbench: &Workbench) {
        let epoch = workbench.active_search().and_then(|search| search.epoch());
        if epoch == self.searched {
            return;
        }
        if epoch.is_some() {
            // The user has started a search and waits for what it finds.
            if self.shown != ListKind::Results {
                self.before_search = Some(self.shown);
            }
            self.shown = ListKind::Results;
        } else if self.shown == ListKind::Results
            && let Some(before) = self.before_search.take()
        {
            self.shown = before;
        }
        self.searched = epoch;
    }
}

/// What a list was left with.
#[derive(Default)]
struct Done {
    /// Escape was pressed, or a file was picked to open.
    left: bool,
    open: Option<PathBuf>,
}
