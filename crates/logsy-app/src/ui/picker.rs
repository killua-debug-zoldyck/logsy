//! The Windows pickers, asked for by a dialog's Browse… and shown by the
//! window once the frame is drawn, over the window, which owns them (UI
//! polish D5). A dialog asks with [`ask`] and finds the answer with
//! [`answer`] in a later frame; the window takes the request with
//! [`take_pick`] and gives the path with [`answer_pick`]. Tests answer as
//! the user would, so that the flow is tested without Windows' dialog.

use std::path::PathBuf;

use eframe::egui::{Context, Id, Ui};
use logsy_platform::PickRequest;

/// The field a picker fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickFor {
    OpenPath,
    Folder,
    OpenWorkspace,
    SaveWorkspace,
}

/// The one picker that is asked for, shown or answered: a picker is modal,
/// so there is never more than one.
#[derive(Clone, Debug, Default)]
struct Slot {
    asked: Option<(PickFor, PickRequest)>,
    shown: Option<PickFor>,
    answered: Option<(PickFor, Option<PathBuf>)>,
}

fn slot_id() -> Id {
    Id::unique("file picker")
}

fn with_slot<R>(ctx: &Context, change: impl FnOnce(&mut Slot) -> R) -> R {
    ctx.data_mut(|data| change(data.get_temp_mut_or_default::<Slot>(slot_id())))
}

/// Asks for the picker `request` for `field`, unless one is open.
pub(super) fn ask(ui: &Ui, field: PickFor, request: PickRequest) {
    with_slot(ui.ctx(), |slot| {
        if slot.asked.is_none() && slot.shown.is_none() {
            slot.asked = Some((field, request));
        }
    });
    ui.ctx().request_repaint();
}

/// The answer of the picker for `field`, once: `Some(None)` if the user
/// cancelled it.
pub(super) fn answer(ui: &Ui, field: PickFor) -> Option<Option<PathBuf>> {
    with_slot(ui.ctx(), |slot| match slot.answered.take() {
        Some((of, path)) if of == field => Some(path),
        other => {
            slot.answered = other;
            None
        }
    })
}

/// The picker asked for in this frame, which the window shows now.
pub fn take_pick(ctx: &Context) -> Option<PickRequest> {
    with_slot(ctx, |slot| {
        let (field, request) = slot.asked.take()?;
        slot.shown = Some(field);
        Some(request)
    })
}

/// What the user chose in the picker that [`take_pick`] gave, `None` if
/// they cancelled: the dialog that asked takes it in the next frame.
pub fn answer_pick(ctx: &Context, path: Option<PathBuf>) {
    with_slot(ctx, |slot| {
        if let Some(field) = slot.shown.take() {
            slot.answered = Some((field, path));
        }
    });
    ctx.request_repaint();
}
