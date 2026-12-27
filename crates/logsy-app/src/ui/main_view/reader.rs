//! The window's part of the Reader settings: the fonts to choose from, the
//! font to load, and handing changes to the preference store.

use super::MainView;
use crate::PreferenceStore;
use crate::ui::ReaderSettings;
use crate::ui::reader_dialog::LogFonts;

impl MainView {
    /// Keeps the preferences in `store` and saves their changes there. The
    /// reader's preferences apply from the next frame on.
    pub fn keep_preferences(&mut self, store: PreferenceStore) {
        let reader = ReaderSettings::from_settings(store.settings());
        *self.log.reader_mut() = reader.clone();
        self.handed = reader;
        self.preferences = Some(store);
    }

    /// The log fonts that can be chosen in the Reader settings, and the one
    /// that is loaded. Logsy reads the font folder; this view reads no file.
    pub fn set_log_fonts(&mut self, installed: Vec<&'static str>, current: &'static str) {
        self.log_fonts = LogFonts { installed, current };
    }

    /// Takes the log font the user chose, to be loaded. Each choice is given
    /// once.
    pub fn take_font_choice(&mut self) -> Option<String> {
        self.font_choice.take()
    }

    /// The log font that is loaded now. `missing` is the one asked for, if it
    /// could not be used; the user is told.
    pub fn log_font_loaded(&mut self, current: &'static str, missing: Option<&str>) {
        self.log_fonts.current = current;
        if let Some(missing) = missing {
            let missing = crate::DisplayText::new(missing, 0, 64);
            self.notices.add(format!(
                "The log font {} is not installed or is not monospaced; log text is in {current}.",
                missing.text()
            ));
        }
    }

    /// Hands changed reader preferences, from the dialog or from zooming, to
    /// the store, and says what happened to earlier saves.
    pub(super) fn keep_reader_settings(&mut self) {
        let Some(store) = &mut self.preferences else {
            return;
        };
        if self.log.reader() != &self.handed {
            self.handed = self.log.reader().clone();
            let mut settings = store.settings().clone();
            self.handed.store_in(&mut settings);
            store.change(settings);
        }
        store.poll();
        for message in store.take_messages() {
            self.notices.add(message);
        }
    }
}
