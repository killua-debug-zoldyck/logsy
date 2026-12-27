//! "Load a profile file" in the drawer: a typed path (no native picker,
//! a deliberate choice), checked only when Load is pressed. A bad file is refused
//! with the key, line and column the engine reports; a good one joins Your
//! profiles.

use std::path::PathBuf;

use eframe::egui::accesskit::Live;
use eframe::egui::{Button, Id, Key, RichText, TextEdit, Ui};

use crate::ui::focus_mark::follow_focus;
use crate::ui::{Palette, sizes};
use crate::{ProfileFileStage, Workbench, YourProfile};

/// The path typed and the load that is waited for.
#[derive(Default)]
pub(super) struct LoadPane {
    path: String,
    /// The load waited for, and whether the profile is applied once loaded.
    loading: Option<(u64, bool)>,
    /// Why the last load failed.
    failed: Option<String>,
    takes_focus: bool,
}

/// What the pane asks the drawer for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LoadDone {
    /// Back to the cards.
    Cancel,
    /// The profile was loaded: choose it, and apply it if asked.
    Loaded { profile: YourProfile, applies: bool },
}

impl LoadPane {
    pub(super) fn new() -> Self {
        Self {
            takes_focus: true,
            ..Self::default()
        }
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        workbench: &mut Workbench,
    ) -> Option<LoadDone> {
        let mut done = self.take_load(workbench);
        ui.label(RichText::new("Load a profile file").heading());
        ui.label(
            "A TOML profile, as the user guide describes. The file is only read, never changed.",
        );
        let loading = self.loading.is_some();
        let mut asked = None;
        ui.horizontal_wrapped(|ui| {
            let field = TextEdit::singleline(&mut self.path)
                .id(Id::unique("profile file to load"))
                .hint_text("Path of the profile file")
                .desired_width(sizes::PATH_FIELD);
            let response = ui
                .add(field)
                .accessible_name("Path of the profile file to load");
            if std::mem::take(&mut self.takes_focus) {
                response.request_focus();
            }
            follow_focus(ui, &response, palette);
            let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let can = !self.path.trim().is_empty() && !loading;
            for (text, applies) in [("Load", false), ("Load and apply", true)] {
                let button = ui.add_enabled(can, Button::new(text));
                follow_focus(ui, &button, palette);
                if can && (button.clicked() || (entered && !applies)) {
                    asked = Some(applies);
                }
            }
            let cancel = ui.button("Cancel");
            follow_focus(ui, &cancel, palette);
            if cancel.clicked() {
                done = Some(LoadDone::Cancel);
            }
        });
        if let Some(applies) = asked {
            // Explorer's "Copy as path" puts it in quotes.
            let path = PathBuf::from(self.path.trim().trim_matches('"'));
            workbench.load_profile_file(path);
            let request = workbench.profile_file().map(|status| status.request);
            self.loading = request.map(|request| (request, applies));
            self.failed = None;
            ui.ctx().request_repaint();
        }
        let line = match (&self.failed, self.loading) {
            (Some(why), _) => why.clone(),
            (None, Some(_)) => "Checking the file…".to_owned(),
            (None, None) => {
                "Checked when you press Load. Nothing is opened while you type.".to_owned()
            }
        };
        let label = ui.label(line);
        ui.ctx()
            .accesskit_node_builder(label.id, |node| node.set_live(Live::Polite));
        done
    }

    /// Takes the answer of the load that is waited for.
    fn take_load(&mut self, workbench: &Workbench) -> Option<LoadDone> {
        let (request, applies) = self.loading?;
        let status = workbench
            .profile_file()
            .filter(|status| status.request == request);
        let Some(status) = status else {
            self.loading = None;
            return None;
        };
        match &status.stage {
            ProfileFileStage::Working => None,
            ProfileFileStage::Loaded(profile) => {
                self.loading = None;
                Some(LoadDone::Loaded {
                    profile: profile.clone(),
                    applies,
                })
            }
            ProfileFileStage::Failed(why) => {
                self.loading = None;
                self.failed = Some(why.clone());
                None
            }
            ProfileFileStage::Saved(_) => {
                self.loading = None;
                None
            }
        }
    }
}
