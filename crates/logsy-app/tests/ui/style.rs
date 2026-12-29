//! egui's own widgets take their look from the tokens.

use std::collections::BTreeSet;

use eframe::egui::style::ScrollAnimation;
use eframe::egui::{Color32, Context, FontFamily, TextStyle, Theme, ThemePreference};
use logsy_app::ui::{HighlightTints, NEUTRAL_VIOLET, Palette, apply_tokens, sizes};

/// Every colour in egui's style, found through its debug text, so that a
/// colour that nobody thought of is found too.
pub fn colours_of(ctx: &Context, theme: Theme) -> BTreeSet<String> {
    let text = format!("{:?}", ctx.style_of(theme).visuals);
    text.match_indices('#')
        .filter_map(|(start, _)| text.get(start..start + 12))
        .map(str::to_owned)
        .collect()
}

fn palette_colours(palette: &Palette) -> BTreeSet<String> {
    [
        palette.background,
        palette.sidebar,
        palette.surface,
        palette.hover,
        palette.border,
        palette.accent,
        palette.selection,
        palette.primary_text,
        palette.secondary_text,
        palette.muted_text,
        palette.information,
        palette.warning,
        palette.error,
        palette.search_match,
        Color32::TRANSPARENT,
    ]
    .iter()
    .chain(&palette.text_on_selection)
    .chain(&palette.control_edge)
    .copied()
    .chain(palette.shadow.into_iter().flat_map(|shadow| {
        [sizes::WINDOW_SHADOW, sizes::POPUP_SHADOW].map(|strength| shadow.gamma_multiply(strength))
    }))
    .map(|color| format!("{color:?}"))
    .collect()
}

#[test]
fn no_colour_of_egui_is_left() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    for theme in [Theme::Dark, Theme::Light] {
        let foreign: Vec<_> = colours_of(&ctx, theme)
            .difference(&palette_colours(&NEUTRAL_VIOLET))
            .cloned()
            .collect();
        assert!(foreign.is_empty(), "{theme:?}: {foreign:?}");
    }
}

#[test]
fn another_palette_replaces_every_colour() {
    let grey = |level| Color32::from_gray(level);
    let other = Palette {
        shadow: Some(grey(1)),
        background: grey(0),
        sidebar: grey(1),
        surface: grey(2),
        hover: grey(3),
        border: grey(4),
        accent: grey(250),
        selection: grey(5),
        primary_text: grey(251),
        secondary_text: grey(252),
        muted_text: grey(253),
        information: grey(247),
        warning: grey(248),
        error: grey(249),
        search_match: grey(6),
        text_on_selection: Some(grey(246)),
        highlight: HighlightTints {
            critical: grey(13),
            important: grey(14),
            notice: grey(15),
            positive: grey(16),
        },
        control_edge: Some(grey(245)),
        series: [7, 8, 9, 10, 11, 12].map(grey),
    };
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    apply_tokens(&ctx, &other);
    let colours = colours_of(&ctx, Theme::Dark);
    assert!(colours.is_subset(&palette_colours(&other)), "{colours:?}");
}

#[test]
fn the_light_setting_of_windows_changes_nothing() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let dark = ctx.style_of(Theme::Dark).visuals.clone();
    assert_eq!(ctx.style_of(Theme::Light).visuals, dark);
    assert!(dark.dark_mode);
    let preference = ctx.options(|options| options.theme_preference);
    assert_eq!(preference, ThemePreference::Dark);
}

#[test]
fn only_windows_scales_the_interface() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    assert!(!ctx.options(|options| options.zoom_with_keyboard));
}

#[test]
fn text_has_the_designed_sizes_and_families() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let style = ctx.style_of(Theme::Dark);
    for (text_style, family, size) in [
        (TextStyle::Body, FontFamily::Proportional, 13.0),
        (TextStyle::Button, FontFamily::Proportional, 13.0),
        (TextStyle::Small, FontFamily::Proportional, 13.0),
        (TextStyle::Heading, FontFamily::Proportional, 14.0),
        (TextStyle::Monospace, FontFamily::Monospace, 14.0),
    ] {
        let font = text_style.resolve(&style);
        assert_eq!((font.family, font.size), (family, size), "{text_style:?}");
    }
    assert_eq!(sizes::LOG_TEXT, 14.0);
    assert_eq!(sizes::LINE_NUMBERS, 12.0);
}

#[test]
fn nothing_moves_or_blinks_by_itself() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let style = ctx.style_of(Theme::Dark);
    assert_eq!(style.animation_time, 0.0);
    assert_eq!(style.scroll_animation, ScrollAnimation::none());
    assert!(!style.visuals.text_cursor.blink);
}

#[test]
fn focus_is_visible_without_its_colour() {
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let widgets = &ctx.style_of(Theme::Dark).visuals.widgets;
    // egui draws the focused widget with the `active` look.
    assert!(widgets.active.bg_stroke.width >= 2.0);
    assert!(widgets.active.bg_stroke.width > widgets.hovered.bg_stroke.width);
    assert_eq!(widgets.inactive.bg_stroke.width, 0.0);
}

/// Floating things have a soft dark shadow in Neutral violet (owner
/// decision D1), and none where only the theme's colours may be drawn.
#[test]
fn dialogs_and_menus_cast_a_shadow_except_in_a_contrast_theme() {
    use eframe::egui::Shadow;
    let ctx = Context::default();
    apply_tokens(&ctx, &NEUTRAL_VIOLET);
    let visuals = ctx.style_of(Theme::Dark).visuals.clone();
    for shadow in [visuals.window_shadow, visuals.popup_shadow] {
        assert_ne!(shadow, Shadow::NONE);
        assert!(shadow.blur > 0 && shadow.offset[1] > 0, "{shadow:?}");
        // Dark, never a glow: no light in it.
        let [r, g, b, _] = shadow.color.to_array();
        assert_eq!((r, g, b), (0, 0, 0), "{shadow:?}");
    }
    let contrast = Palette {
        shadow: None,
        ..NEUTRAL_VIOLET
    };
    apply_tokens(&ctx, &contrast);
    let visuals = ctx.style_of(Theme::Dark).visuals.clone();
    assert_eq!(visuals.window_shadow, Shadow::NONE);
    assert_eq!(visuals.popup_shadow, Shadow::NONE);
}
