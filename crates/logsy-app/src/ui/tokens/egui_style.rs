use eframe::egui::style::{ScrollAnimation, ScrollStyle, Selection, WidgetVisuals, Widgets};
use eframe::egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, Style, TextStyle,
    Theme, Ui, Vec2, Visuals,
};

use super::{Palette, sizes};

/// Gives egui's own widgets the look of `palette` and the sizes of the
/// design. Calling it again with another palette replaces every colour.
///
/// Logsy is dark only: egui's style for a light Windows is the same one.
pub fn apply_tokens(ctx: &Context, palette: &Palette) {
    let mut style = style(palette);
    // Headings keep the face that installing Logsy's fonts gave them: a
    // family that egui's own fonts do not have.
    if let Some(heading) = ctx
        .style_of(Theme::Dark)
        .text_styles
        .get(&TextStyle::Heading)
        && matches!(heading.family, FontFamily::Name(_))
    {
        style
            .text_styles
            .insert(TextStyle::Heading, heading.clone());
    }
    ctx.set_theme(Theme::Dark);
    ctx.set_style_of(Theme::Dark, style.clone());
    ctx.set_style_of(Theme::Light, style);
    // Windows scales the interface; a second zoom on top would change the
    // sizes of the design.
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
}

/// Gives the things in a row 8 between them in a window at least
/// [`sizes::ROOMY_WINDOW`] wide, where 4 ran controls into one another
/// (owner, after phase 5), and 4 in a narrower one, which keeps its rows
/// from wrapping. Call it at the start of each frame: it sets `ui` for this
/// frame, and egui's style for the windows drawn on their own.
pub fn fit_spacing(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let gap = if ctx.content_rect().width() >= sizes::ROOMY_WINDOW {
        sizes::GAP
    } else {
        sizes::SPACE
    };
    ui.spacing_mut().item_spacing.x = gap;
    for theme in [Theme::Dark, Theme::Light] {
        if ctx.style_of(theme).spacing.item_spacing.x != gap {
            ctx.style_mut_of(theme, |style| style.spacing.item_spacing.x = gap);
        }
    }
}

fn style(palette: &Palette) -> Style {
    let mut style = Style {
        visuals: visuals(palette),
        // No motion of its own (DESIGN.md), and no frames for it.
        animation_time: 0.0,
        scroll_animation: ScrollAnimation::none(),
        ..Style::default()
    };
    let interface = |size| FontId::new(size, FontFamily::Proportional);
    style.text_styles = [
        (TextStyle::Small, interface(sizes::INTERFACE_TEXT)),
        (TextStyle::Body, interface(sizes::INTERFACE_TEXT)),
        (TextStyle::Button, interface(sizes::INTERFACE_TEXT)),
        (TextStyle::Heading, interface(sizes::HEADING)),
        (
            TextStyle::Monospace,
            FontId::new(sizes::LOG_TEXT, FontFamily::Monospace),
        ),
    ]
    .into();
    // Rows stay 4 apart, so that a small window keeps its room; a dialog
    // sets its own 8. Across, `fit_spacing` follows the window.
    style.spacing.item_spacing = Vec2::new(sizes::GAP, sizes::SPACE);
    style.spacing.button_padding = Vec2::new(2.0 * sizes::SPACE, sizes::SPACE);
    style.spacing.interact_size.y = sizes::CONTROL_HEIGHT;
    style.spacing.window_margin = Margin::same((2.0 * sizes::SPACE) as i8);
    style.spacing.scroll = ScrollStyle::solid();
    style
}

fn visuals(palette: &Palette) -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.widgets = widgets(palette);
    visuals.selection = Selection {
        bg_fill: palette.selection,
        // egui draws the text of a control that is switched on in this colour.
        stroke: Stroke::new(
            sizes::THIN_LINE,
            palette.text_on_selection.unwrap_or(palette.primary_text),
        ),
    };
    visuals.weak_text_color = Some(palette.secondary_text);
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.error;
    visuals.faint_bg_color = palette.hover;
    visuals.extreme_bg_color = palette.background;
    visuals.code.bg_color = palette.hover;
    visuals.code.text_color = None;
    visuals.code.stroke = Stroke::NONE;
    visuals.panel_fill = palette.surface;
    visuals.window_fill = palette.surface;
    visuals.window_stroke = Stroke::new(sizes::THIN_LINE, palette.border);
    visuals.window_corner_radius = CornerRadius::same(sizes::CORNER_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(sizes::CORNER_RADIUS);
    // A soft dark shadow, never a glow: under floating things only
    // (owner decision D1). The docked panels draw none.
    let shadow = |offset: i8, blur: u8, alpha: f32| {
        palette.shadow.map_or(Shadow::NONE, |color| Shadow {
            offset: [0, offset],
            blur,
            spread: 0,
            color: color.gamma_multiply(alpha),
        })
    };
    visuals.window_shadow = shadow(6, 24, sizes::WINDOW_SHADOW);
    visuals.popup_shadow = shadow(3, 12, sizes::POPUP_SHADOW);
    let cursor = Stroke::new(sizes::FOCUS_LINE, palette.accent);
    visuals.text_cursor.stroke = cursor;
    // A blinking cursor would wake an idle window twice a second.
    visuals.text_cursor.blink = false;
    visuals.ime_composition.active_underline_stroke = cursor;
    visuals.ime_composition.inactive_underline_stroke =
        Stroke::new(sizes::FOCUS_LINE, palette.secondary_text);
    visuals
}

/// The looks of a control. An edge is never the only sign of a state: the
/// border colour has too little contrast for that. An idle control has an
/// edge only where the palette gives one, as a contrast theme does.
fn widgets(palette: &Palette) -> Widgets {
    let look = |fill: Color32, edge: Stroke| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: edge,
        corner_radius: CornerRadius::same(sizes::CORNER_RADIUS),
        fg_stroke: Stroke::new(sizes::THIN_LINE, palette.primary_text),
        expansion: 0.0,
    };
    let focus = Stroke::new(sizes::FOCUS_LINE, palette.accent);
    Widgets {
        noninteractive: look(
            palette.surface,
            Stroke::new(sizes::THIN_LINE, palette.border),
        ),
        inactive: look(
            palette.hover,
            palette
                .control_edge
                .map_or(Stroke::NONE, |edge| Stroke::new(sizes::THIN_LINE, edge)),
        ),
        hovered: look(
            palette.hover,
            Stroke::new(sizes::THIN_LINE, palette.secondary_text),
        ),
        active: look(palette.hover, focus),
        open: look(palette.hover, focus),
    }
}
