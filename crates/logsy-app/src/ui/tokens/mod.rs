//! The design tokens of DESIGN.md: the only place with colours, fonts, sizes
//! and spacing (ADR 0001, requirement 6).

mod egui_style;
mod fill_patterns;
pub(super) mod font_choice;
mod palette;
pub mod sizes;
mod system_palette;

pub use egui_style::{apply_tokens, fit_spacing};
pub use fill_patterns::{FillInk, FillMark, FillPattern, LEVEL_FILLS, LevelFills};
pub use palette::{HighlightTints, NEUTRAL_VIOLET, Palette};
