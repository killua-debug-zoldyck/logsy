//! Level words in their colours.

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Color32, FontDefinitions, FontFamily, FullOutput, Key, Modifiers, Shape, TextFormat,
};
use logsy_app::ui::{NEUTRAL_VIOLET, bold_log_family};

use crate::log_window::{Window, key, key_with};

pub const LOG: &[u8] = b"12:00 [INFO] a\n12:00 [WARN] b\n12:00 [ERROR] c\n12:00 [FATAL] d\n\
                     12:00 [DEBUG] e\n12:00 [TRACE] f\n12:00 no error found\n";

/// Every text drawn that holds `part`, as it was laid out.
pub fn jobs(output: &FullOutput, part: &str) -> Vec<LayoutJob> {
    let shapes = output.shapes.iter();
    let jobs = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Text(text) if text.galley.text().contains(part) => Some((*text.galley.job).clone()),
        _ => None,
    });
    jobs.collect()
}

/// How `word` is drawn in `job`; it must be a section of its own.
fn format_of(job: &LayoutJob, word: &str) -> TextFormat {
    let mut sections = job.sections.iter();
    let section = sections.find(|section| {
        let range = section.byte_range.start.0..section.byte_range.end.0;
        job.text.get(range) == Some(word)
    });
    match section {
        Some(section) => section.format.clone(),
        None => panic!("{word} is not drawn on its own in {:?}", job.sections),
    }
}

/// What a level word looks like in an unselected line.
fn look(window: &mut Window, word: &str) -> TextFormat {
    let drawn = jobs(&window.settle(), word);
    assert_eq!(drawn.len(), 1, "{word}");
    format_of(&drawn[0], word)
}

/// A window whose fonts include a bold one. Without any font file, egui draws
/// boxes, all equally wide.
fn window_with_bold() -> Window {
    let window = Window::new();
    let mut fonts = FontDefinitions::empty();
    for family in [
        FontFamily::Monospace,
        FontFamily::Proportional,
        bold_log_family(),
    ] {
        fonts.families.insert(family, Vec::new());
    }
    window.ctx.set_fonts(fonts);
    window.then_showing(LOG)
}

#[test]
fn each_level_has_its_colour_and_the_word_stays() {
    let mut window = Window::showing(LOG);
    for (word, color) in [
        ("INFO", NEUTRAL_VIOLET.information),
        ("WARN", NEUTRAL_VIOLET.warning),
        ("ERROR", NEUTRAL_VIOLET.error),
        ("FATAL", NEUTRAL_VIOLET.error),
        ("DEBUG", NEUTRAL_VIOLET.muted_text),
        ("TRACE", NEUTRAL_VIOLET.muted_text),
    ] {
        assert_eq!(look(&mut window, word).color, color, "{word}");
        let job = &jobs(&window.settle(), word)[0];
        for rest in ["12:00 [", &job.text[job.text.len() - 3..]] {
            let color = format_of(job, rest).color;
            assert_eq!(color, NEUTRAL_VIOLET.primary_text, "{rest:?}");
        }
    }
}

#[test]
fn a_line_without_a_level_is_plain() {
    let mut window = Window::showing(LOG);
    let job = &jobs(&window.settle(), "no error")[0];
    assert_eq!(job.sections.len(), 1);
    assert_eq!(job.sections[0].format.color, NEUTRAL_VIOLET.primary_text);
}

#[test]
fn warnings_and_worse_are_bold() {
    let mut window = window_with_bold();
    for (word, is_bold) in [
        ("INFO", false),
        ("DEBUG", false),
        ("TRACE", false),
        ("WARN", true),
        ("ERROR", true),
        ("FATAL", true),
    ] {
        let format = look(&mut window, word);
        let expected = if is_bold {
            bold_log_family()
        } else {
            FontFamily::Monospace
        };
        assert_eq!(format.font_id.family, expected, "{word}");
        assert_eq!(format.underline.width, 0.0, "{word}");
    }
}

#[test]
fn without_a_bold_font_they_are_underlined() {
    let mut window = Window::showing(LOG);
    for (word, is_underlined) in [("INFO", false), ("DEBUG", false), ("WARN", true)] {
        let format = look(&mut window, word);
        assert_eq!(format.font_id.family, FontFamily::Monospace, "{word}");
        assert_eq!(format.underline.width > 0.0, is_underlined, "{word}");
        if is_underlined {
            assert_eq!(format.underline.color, format.color);
        }
    }
}

#[test]
fn on_a_selection_the_colours_stay() {
    let mut window = window_with_bold();
    window.act(vec![key_with(Key::A, Modifiers::CTRL)]);
    for (word, color, family) in [
        ("INFO", NEUTRAL_VIOLET.information, FontFamily::Monospace),
        ("WARN", NEUTRAL_VIOLET.warning, bold_log_family()),
        ("ERROR", NEUTRAL_VIOLET.error, bold_log_family()),
        // Muted text has too little contrast there.
        (
            "DEBUG",
            NEUTRAL_VIOLET.secondary_text,
            FontFamily::Monospace,
        ),
    ] {
        let drawn = jobs(&window.settle(), word);
        assert_eq!(drawn.len(), 2, "{word} is drawn once more when selected");
        let format = format_of(&drawn[1], word);
        assert_eq!((format.color, format.font_id.family), (color, family));
        assert_eq!(format.background, Color32::TRANSPARENT);
    }
}

#[test]
fn a_level_that_is_scrolled_out_of_view_colours_nothing_else() {
    let line = format!("12:00 [ERROR] {}\n", "y".repeat(400));
    let mut window = Window::showing(line.as_bytes());
    // 8 columns to the right: the word begins at the 8th.
    window.act(vec![key(Key::ArrowRight)]);
    let job = &jobs(&window.settle(), "yyy")[0];
    assert_eq!(format_of(job, "RROR").color, NEUTRAL_VIOLET.error);
    window.act(vec![key(Key::ArrowRight)]);
    let job = &jobs(&window.settle(), "yyy")[0];
    assert!(
        job.sections
            .iter()
            .all(|section| section.format.color == NEUTRAL_VIOLET.primary_text)
    );
}

#[test]
fn a_tab_and_a_sign_before_the_level_do_not_move_the_colour() {
    let mut window = Window::showing(b"a\tb\0 [ERROR]\0 c\n");
    assert_eq!(look(&mut window, "ERROR").color, NEUTRAL_VIOLET.error);
}
