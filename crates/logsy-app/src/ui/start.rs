use std::ffi::OsString;
use std::path::PathBuf;

use eframe::egui::{IconData, ViewportBuilder};
use eframe::{CreationContext, NativeOptions};
use logsy_platform::{
    LoadedSettings, SettingsOrigin, default_recent_files_path, default_settings_path,
    load_settings, system_contrast,
};

use super::app_icon::app_icon;
use super::contrast_follower::ContrastFollower;
use super::logsy_window::LogsyWindow;
use super::renderer_strings::read_renderer_info;
use super::{
    CommandLine, FrameLoop, LoadedFonts, MainView, NEUTRAL_VIOLET, StartError, USAGE,
    installed_log_fonts, load_fonts, sizes, windows_font_folder,
};
use crate::applied_settings::workbench_config;
use crate::{
    CONTRAST_CHECK_INTERVAL, ContrastWatch, PreferenceStore, RecentList, SessionError, Workbench,
    WorkbenchConfig, check_opengl_version,
};

/// Runs Logsy with the arguments after the program's name, until its window
/// closes. Call it on the main thread.
///
/// # Errors
///
/// Returns [`StartError`] if the arguments have no meaning, or if the fonts,
/// the worker threads or the window are not available.
pub fn run(arguments: impl Iterator<Item = OsString>) -> Result<(), StartError> {
    run_with(arguments, &WindowOptions::default(), |window| {
        Box::new(window)
    })
}

/// How the window is presented. Logsy itself always uses the default; the
/// test tool `drive_window` can change it to measure frame pacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowOptions {
    /// Whether presenting a frame waits for the display (vsync). Logsy's own
    /// pacing caps frames at the refresh rate either way.
    pub vsync: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self { vsync: true }
    }
}

/// Like [`run`], with `options` and something around the window: the test
/// tool `drive_window` acts on it and takes pictures.
///
/// # Errors
///
/// As [`run`].
pub fn run_with(
    arguments: impl Iterator<Item = OsString>,
    options: &WindowOptions,
    wrap: impl FnOnce(LogsyWindow) -> Box<dyn eframe::App>,
) -> Result<(), StartError> {
    crate::install_quiet_panic_hook();
    match CommandLine::parse(arguments).map_err(StartError::Usage)? {
        CommandLine::ShowHelp => {
            print!("{USAGE}");
            Ok(())
        }
        CommandLine::OpenWindow { paths } => open_window(paths, options, wrap),
    }
}

fn open_window(
    paths: Vec<PathBuf>,
    options: &WindowOptions,
    wrap: impl FnOnce(LogsyWindow) -> Box<dyn eframe::App>,
) -> Result<(), StartError> {
    // A small file, read once before the window opens: the log font must be
    // known before the first frame.
    let settings_place = default_settings_path();
    let loaded = settings_place.as_deref().map(load_settings);
    let chosen = loaded
        .as_ref()
        .and_then(|one| one.settings.log_font.clone());
    let font_folder =
        windows_font_folder(|name| std::env::var_os(name)).map_err(StartError::Fonts)?;
    let fonts = load_fonts(&font_folder, chosen.as_deref()).map_err(StartError::Fonts)?;
    let options = native_options(options);
    let started = Started {
        fonts,
        font_folder,
        settings_place,
        loaded,
    };
    eframe::run_native(
        "logsy",
        options,
        Box::new(|context| {
            let window = prepare(context, started, &paths)?;
            Ok(wrap(window))
        }),
    )
    .map_err(StartError::from)
}

/// What is found before the window opens.
struct Started {
    fonts: LoadedFonts,
    font_folder: PathBuf,
    /// Where the preferences are kept; `None` keeps them for this session.
    settings_place: Option<PathBuf>,
    loaded: Option<LoadedSettings>,
}

/// The window as eframe opens it.
fn native_options(options: &WindowOptions) -> NativeOptions {
    let mut native = NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Logsy")
            .with_icon(window_icon())
            .with_inner_size(sizes::WINDOW)
            .with_min_inner_size(sizes::MIN_WINDOW),
        // The colours of the tokens exactly; there are no gradients to smooth.
        dithering: false,
        ..NativeOptions::default()
    };
    native.glow_options.vsync = options.vsync;
    native
}

/// The brand icon; if it cannot be read, no icon rather than egui's own, and
/// the window still opens.
fn window_icon() -> IconData {
    app_icon().unwrap_or_else(|problem| {
        eprintln!("logsy: {problem}");
        IconData::default()
    })
}

/// Runs once the window exists and before its first frame.
fn prepare(
    context: &CreationContext<'_>,
    started: Started,
    paths: &[PathBuf],
) -> Result<LogsyWindow, StartError> {
    let Started {
        fonts,
        font_folder,
        settings_place,
        loaded,
    } = started;
    let gl = context.gl.as_ref().ok_or_else(|| StartError::NoOpenGl {
        cause: "the window has no renderer".to_owned(),
    })?;
    let driver = read_renderer_info(gl);
    // Diagnostics: the driver's own words, never log text.
    println!("logsy: {driver}");
    check_opengl_version(&driver.version)
        .map_err(|problem| StartError::UnusableOpenGl { problem, driver })?;
    println!(
        "logsy: log text in {}, interface in {}",
        fonts.log_font(),
        fonts.interface_font()
    );
    let log_font = fonts.log_font();
    let missing_font = fonts.missing_choice().map(str::to_owned);
    fonts.install(&context.egui_ctx);
    let frames = FrameLoop::new(&context.egui_ctx);
    // Without the watch, Logsy still works, in the designed colours.
    let watch = ContrastWatch::start(system_contrast, CONTRAST_CHECK_INTERVAL, frames.signal())
        .inspect_err(|error| eprintln!("logsy: High Contrast is not followed: {error}"))
        .ok();
    let mut contrast = ContrastFollower::new(watch);
    // Before the first frame: Windows' colours from the start.
    let palette = contrast.follow(&context.egui_ctx).unwrap_or(NEUTRAL_VIOLET);
    let (settings, origin) = match loaded {
        Some(loaded) => (loaded.settings, Some(loaded.origin)),
        None => Default::default(),
    };
    let (config, unapplied) = match workbench_config(&settings) {
        Ok(config) => (config, None),
        Err(error) => (WorkbenchConfig::default(), Some(error)),
    };
    let workbench = Workbench::start(config, frames.signal()).map_err(StartError::Workers)?;
    let recent = RecentList::start(default_recent_files_path(), frames.signal())
        .map_err(|error| StartError::Workers(SessionError::Workers(error)))?;
    let mut main = MainView::new(workbench, recent, palette);
    if let Some(error) = unapplied {
        main.notice(format!("Logsy uses its default limits: {error}."));
    }
    match origin {
        Some(SettingsOrigin::Unusable(reason)) => main.notice(format!(
            "Logsy uses its default settings: {reason}. The file is kept aside when settings are \
             saved."
        )),
        Some(SettingsOrigin::File | SettingsOrigin::Missing) => {}
        None => main.notice(
            "Settings last for this session only: APPDATA does not name a folder.".to_owned(),
        ),
    }
    let preferences = PreferenceStore::start(settings_place, settings, frames.signal())
        .map_err(|error| StartError::Workers(SessionError::Workers(error)))?;
    main.keep_preferences(preferences);
    main.set_log_fonts(installed_log_fonts(&font_folder), log_font);
    main.log_font_loaded(log_font, missing_font.as_deref());
    main.open(paths);
    Ok(LogsyWindow::new(main, frames, contrast, font_folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_waits_for_vsync_unless_told_not_to() {
        let usual = native_options(&WindowOptions::default());
        assert!(usual.glow_options.vsync);
        let unpaced = native_options(&WindowOptions { vsync: false });
        assert!(!unpaced.glow_options.vsync);
        // The rest stays as Logsy draws it.
        assert!(!unpaced.dithering);
    }
}
