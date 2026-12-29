//! The menu bar at the top of the window, usable without a mouse.
//!
//! egui 0.38 moves between the items of an open menu with Up and Down, runs one
//! with Enter and closes the menu on Escape. This adds what a Windows menu bar
//! also does: F10 goes to the bar and back, Left and Right move between the
//! menus, Down, Enter and Space open a menu at its first item, and the keyboard
//! goes back to where it was once a menu closes. Screen readers hear a menu
//! bar, its menus and their items, and why an item cannot run.
//!
//! Alt by itself does not go to the bar: egui reports no key for it, and on
//! keyboards with AltGr, Ctrl and Alt come with every character typed with it.

use eframe::egui::accesskit::{HasPopup, Role, Toggled};
use eframe::egui::containers::menu::{MenuBar, MenuButton};
use eframe::egui::{Button, Context, FocusDirection, Id, Key, Modifiers, Popup, Ui, UiKind};

use super::dialog;
use super::focus_mark::mark_focus;
use super::{Palette, sizes};

/// What the bar remembers between frames. There is one bar in the window.
#[derive(Clone, Default)]
struct BarState {
    /// Where the keyboard was before it came to the bar.
    came_from: Option<Id>,
    /// The ids of the titles, from the last frame.
    titles: Vec<Id>,
    /// The menu whose first item that can run gets the keyboard.
    focus_first: Option<usize>,
    /// The menu being drawn.
    drawing: Option<usize>,
    /// The menu with the item that has the keyboard, in the last frame.
    in_menu: Option<usize>,
    /// Whether a menu was open in the last frame.
    was_open: bool,
    /// Whether an item ran in this frame.
    ran: bool,
    /// What had the keyboard at the end of the last frame. egui takes it from
    /// everything when Escape is pressed, before the bar sees the key.
    focused: Option<Id>,
}

fn state_id() -> Id {
    Id::unique("logsy menu bar")
}

fn with_state<R>(ctx: &Context, change: impl FnOnce(&mut BarState) -> R) -> R {
    ctx.data_mut(|data| change(data.get_temp_mut_or_default(state_id())))
}

/// One entry of a menu.
pub(super) struct MenuItem<'a> {
    pub label: &'a str,
    /// The keys that do the same, shown after the label.
    pub shortcut: Option<&'a str>,
    /// Why the item cannot run now, if it cannot.
    pub unavailable: Option<&'a str>,
    /// For an item that switches something on and off: whether it is on.
    pub checked: Option<bool>,
}

impl MenuItem<'_> {
    /// Draws the item in a menu of [`show_menu_bar`]. Returns whether it was
    /// chosen.
    pub(super) fn show(&self, ui: &mut Ui, palette: &Palette) -> bool {
        let mut button = Button::selectable(self.checked == Some(true), self.label);
        if let Some(shortcut) = self.shortcut {
            button = button.shortcut_text(shortcut);
        }
        let mut response = ui.add_enabled(self.unavailable.is_none(), button);
        if let Some(why) = self.unavailable {
            response = response.on_disabled_hover_text(why);
        }
        ui.ctx().accesskit_node_builder(response.id, |node| {
            match self.checked {
                Some(on) => {
                    node.set_role(Role::MenuItemCheckBox);
                    node.set_toggled(if on { Toggled::True } else { Toggled::False });
                }
                None => node.set_role(Role::MenuItem),
            }
            // The name without the keys, which a reader says as such.
            node.set_label(self.label);
            if let Some(shortcut) = self.shortcut {
                node.set_keyboard_shortcut(shortcut);
            }
            if let Some(why) = self.unavailable {
                node.set_description(why);
            }
        });
        mark_focus(ui, &response, palette);
        let chosen = response.clicked();
        if chosen {
            // The key that chose the item is not for where the keyboard goes
            // back to.
            ui.input_mut(|input| {
                input.consume_key(Modifiers::NONE, Key::Enter);
                input.consume_key(Modifiers::NONE, Key::Space);
            });
        }
        let has_focus = response.has_focus();
        let enabled = response.enabled();
        let first = with_state(ui.ctx(), |state| {
            let menu = state.drawing?;
            if has_focus {
                state.in_menu = Some(menu);
            }
            state.ran |= chosen;
            let first = state.focus_first == Some(menu) && enabled;
            first.then(|| state.focus_first = None)
        });
        if first.is_some() {
            response.request_focus();
        }
        chosen
    }
}

/// Draws a bar of menus called `titles`. `content` draws the items of the menu
/// with the index it is given, with [`MenuItem`].
pub(super) fn show_menu_bar(
    ui: &mut Ui,
    palette: &Palette,
    titles: &[&str],
    mut content: impl FnMut(usize, &mut Ui),
) {
    let ctx = ui.ctx().clone();
    if !dialog::is_open(ui) {
        use_keys(&ctx, titles.len());
    }
    let mut ids = Vec::with_capacity(titles.len());
    let before = with_state(&ctx, |state| {
        state.in_menu = None;
        state.titles.clone()
    });
    MenuBar::new().ui(ui, |ui| {
        ctx.accesskit_node_builder(ui.unique_id(), |node| node.set_role(Role::MenuBar));
        // Each title with the window's gap on either side inside its button
        // and 4 between buttons: 20 between the words in a roomy window, as
        // in Windows' own menu bars (owner: "way too tight").
        ui.spacing_mut().button_padding.x = ui.spacing().item_spacing.x;
        ui.spacing_mut().item_spacing.x = sizes::SPACE;
        for (index, title) in titles.iter().enumerate() {
            // The title of the open menu looks chosen, also when the keyboard
            // opened it.
            let is_open = before.get(index).is_some_and(|id| is_open(&ctx, *id));
            let button = MenuButton::from_button(Button::selectable(is_open, *title));
            let (response, menu) = button.ui(ui, |ui| {
                name_menu(ui, title);
                with_state(&ctx, |state| state.drawing = Some(index));
                content(index, ui);
                with_state(&ctx, |state| state.drawing = None);
            });
            ctx.accesskit_node_builder(response.id, |node| {
                node.set_role(Role::MenuItem);
                // Open or not is said by expanded, not as a switch.
                node.clear_toggled();
                node.set_has_popup(HasPopup::Menu);
                node.set_expanded(menu.is_some());
            });
            mark_focus(ui, &response, palette);
            ids.push(response.id);
        }
    });
    let open = ids.iter().any(|id| is_open(&ctx, *id));
    let ran = with_state(&ctx, |state| {
        // A menu opened from where the keyboard was, not from the bar: the
        // keyboard goes back there.
        let before = state.focused;
        if open && !state.was_open && before.is_none_or(|id| !ids.contains(&id)) {
            state.came_from = before;
        }
        state.was_open = open;
        std::mem::take(&mut state.ran)
    });
    // egui closes a menu on a click but not on Enter.
    if ran {
        close(&ctx, &ids);
    }
    with_state(&ctx, |state| state.titles = ids);
    let focused = ctx.memory(|memory| memory.focused());
    with_state(&ctx, |state| state.focused = focused);
}

/// Names the menu that `ui` is in: egui makes it a menu for screen readers,
/// but knows no name for it.
fn name_menu(ui: &Ui, title: &str) {
    let mut around = ui.stack().iter();
    if let Some(menu) = around.find(|stack| stack.kind() == Some(UiKind::Menu)) {
        ui.ctx()
            .accesskit_node_builder(menu.unique_id, |node| node.set_label(title));
    }
}

fn popup_of(title: Id) -> Id {
    title.with("popup")
}

fn is_open(ctx: &Context, title: Id) -> bool {
    Popup::is_id_open(ctx, popup_of(title))
}

/// Acts on the keys of the bar, before it is drawn, so that egui moves no
/// keyboard for them and nothing below the bar sees them.
fn use_keys(ctx: &Context, count: usize) {
    let (titles, in_menu, focused) = with_state(ctx, |state| {
        (state.titles.clone(), state.in_menu, state.focused)
    });
    if titles.len() != count || count == 0 {
        return;
    }
    let on_title = titles.iter().position(|id| Some(*id) == focused);
    let open = titles.iter().position(|id| is_open(ctx, *id));
    let pressed = |key| ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key));
    let near = |index: usize, step: isize| {
        let count = count as isize;
        (index as isize + step).rem_euclid(count) as usize
    };
    if pressed(Key::F10) {
        if on_title.is_some() || open.is_some() {
            close(ctx, &titles);
        } else {
            with_state(ctx, |state| state.came_from = focused);
            ctx.memory_mut(|memory| memory.request_focus(titles[0]));
        }
        return;
    }
    let menu = in_menu.or(on_title.filter(|index| open == Some(*index)));
    if let Some(index) = menu {
        for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
            if pressed(key) {
                open_at_first(ctx, &titles, near(index, step));
            }
        }
    } else if let Some(index) = on_title {
        for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
            if pressed(key) {
                stay(ctx);
                ctx.memory_mut(|memory| memory.request_focus(titles[near(index, step)]));
            }
        }
        for key in [Key::ArrowDown, Key::Enter, Key::Space] {
            if pressed(key) {
                open_at_first(ctx, &titles, index);
            }
        }
    }
    if (on_title.is_some() || open.is_some()) && pressed(Key::Escape) {
        close(ctx, &titles);
    }
}

/// Keeps egui from moving the keyboard for an arrow that the bar used.
fn stay(ctx: &Context) {
    ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
}

fn open_at_first(ctx: &Context, titles: &[Id], index: usize) {
    stay(ctx);
    Popup::open_id(ctx, popup_of(titles[index]));
    with_state(ctx, |state| state.focus_first = Some(index));
    ctx.request_repaint();
}

/// Closes the menus and gives the keyboard back.
fn close(ctx: &Context, titles: &[Id]) {
    stay(ctx);
    for title in titles {
        Popup::close_id(ctx, popup_of(*title));
    }
    give_back(ctx);
    ctx.request_repaint();
}

/// Gives the keyboard to where it was before it came to the bar.
fn give_back(ctx: &Context) {
    let came_from = with_state(ctx, |state| {
        state.focus_first = None;
        state.came_from.take()
    });
    ctx.memory_mut(|memory| match came_from {
        Some(id) => memory.request_focus(id),
        None => {
            if let Some(id) = memory.focused() {
                memory.surrender_focus(id);
            }
        }
    });
}
