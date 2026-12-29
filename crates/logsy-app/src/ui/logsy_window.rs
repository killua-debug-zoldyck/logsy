use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::Ui;
use eframe::{Frame, glow};

use super::closing::{CLOSING_LIMIT, within};
use super::contrast_follower::ContrastFollower;
use super::picker::{answer_pick, take_pick};
use super::{FrameLoop, MainView, load_fonts};
use crate::user_guide::find_user_guide;
use crate::{ContrastWatch, UpdateSignal};

/// The window while it is open, as the application that eframe runs.
pub struct LogsyWindow {
    /// `None` once the window is closing.
    main: Option<MainView>,
    frames: FrameLoop,
    contrast: ContrastFollower,
    /// Where a log font the user chooses is loaded from.
    font_folder: PathBuf,
}

impl LogsyWindow {
    pub(super) fn new(
        main: MainView,
        frames: FrameLoop,
        contrast: ContrastFollower,
        font_folder: PathBuf,
    ) -> Self {
        Self {
            main: Some(main),
            frames,
            contrast,
            font_folder,
        }
    }

    /// Where other threads report that something visible changed.
    pub fn update_signal(&self) -> Arc<UpdateSignal> {
        self.frames.signal()
    }

    /// Takes the colours from `watch` from the next frame on, in place of
    /// Windows' setting. The test tool `drive_window` shows a contrast theme
    /// with it, without changing the system's settings.
    pub fn watch_contrast(&mut self, watch: ContrastWatch) {
        self.contrast.replace(watch);
    }
}

impl eframe::App for LogsyWindow {
    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        self.frames.begin_frame(ui.ctx());
        let palette = self.contrast.follow(ui.ctx());
        if let Some(main) = &mut self.main {
            if let Some(palette) = palette {
                main.set_palette(palette);
            }
            main.draw(ui);
            if let Some(chosen) = main.take_font_choice() {
                // At most a few MB from the local font folder, once per choice.
                match load_fonts(&self.font_folder, Some(&chosen)) {
                    Ok(fonts) => {
                        main.log_font_loaded(fonts.log_font(), fonts.missing_choice());
                        fonts.install(ui.ctx());
                    }
                    Err(error) => main.notice(error.to_string()),
                }
                ui.ctx().request_repaint();
            }
            if main.take_guide_request() {
                open_user_guide(main);
                ui.ctx().request_repaint();
            }
            // A picker asked for in this frame, over the window, which owns
            // it: Windows keeps it in front and gives the keyboard back.
            if let Some(request) = take_pick(ui.ctx()) {
                let path = logsy_platform::pick_path(&request, frame);
                answer_pick(ui.ctx(), path);
            }
        }
    }

    /// Stores the list of recent files, cancels every task and joins every
    /// thread. They stop after at most one
    /// bounded read. If one hangs in a read that Windows does not finish, as on
    /// a share that went away, Logsy says so and closes without it.
    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        self.contrast.stop();
        let Some(main) = self.main.take() else {
            return;
        };
        let shutdown = move || {
            if let Err(error) = main.shutdown() {
                eprintln!("logsy: {error}");
            }
        };
        match within(CLOSING_LIMIT, shutdown) {
            Ok(true) => {}
            Ok(false) => eprintln!(
                "logsy: a file does not answer, as on a network share that went away; closing \
                 without waiting for it"
            ),
            Err(error) => eprintln!("logsy: closing without waiting for open files: {error}"),
        }
    }
}

/// Opens the first page of the user guide in the default browser, or says
/// why it cannot.
fn open_user_guide(main: &mut MainView) {
    // Without the program's place, the guide can still be found in the
    // repository, and the message names where it was looked for.
    let program = std::env::current_exe().ok();
    match find_user_guide(program.as_deref()) {
        Ok(page) => {
            if let Err(error) = logsy_platform::open_with_default_app(&page) {
                main.notice(format!("The user guide could not be opened: {error}."));
            }
        }
        Err(missing) => main.notice(missing.to_string()),
    }
}
