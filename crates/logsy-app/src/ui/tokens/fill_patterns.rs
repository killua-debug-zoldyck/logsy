//! The fill patterns of a chart's blocks (DESIGN.md, chart fill patterns),
//! so that a block is never told by colour alone: in a contrast theme every
//! level has the text colour, and only the pattern is left.

use eframe::egui::{Pos2, Rect, pos2, vec2};

use super::sizes;

/// How a block of a chart is filled: its colour, in a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillPattern {
    /// The whole block.
    Solid,
    /// Level and upright lines crossing in a grid, edged: unlike
    /// [`Hatch`](Self::Hatch), it has no line in common with it.
    Crosshatch,
    /// Lines from top left to bottom right, edged.
    Hatch,
    /// Small squares in a grid, edged.
    Dots,
    /// The whole block, cut by lines of the background from bottom left to
    /// top right: critical within the errors.
    CutHatch,
}

/// What a line of a pattern is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillInk {
    /// The block's colour.
    Colour,
    /// The background, which takes the colour away.
    Background,
}

/// One mark of a pattern, painted in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FillMark {
    /// A rectangle in the block's colour.
    Block(Rect),
    /// A line [`sizes::THIN_LINE`] wide.
    Line([Pos2; 2], FillInk),
}

/// The pattern of each group of the Events chart's stack (DESIGN.md). Ink
/// falls with severity: Error solid, then crosshatch, hatch and dots.
#[derive(Clone, Copy, Debug)]
pub struct LevelFills {
    /// Critical events, at the bottom of the stack.
    pub critical: FillPattern,
    /// Errors.
    pub error: FillPattern,
    /// Warnings.
    pub warning: FillPattern,
    /// Information.
    pub information: FillPattern,
    /// Solid like Error: told apart by Muted text, its place at the top of
    /// the stack and its name.
    pub debug: FillPattern,
    /// Events without a level, at the top of the stack.
    pub no_level: FillPattern,
}

/// The patterns of the Events chart's groups, as DESIGN.md states them.
pub const LEVEL_FILLS: LevelFills = LevelFills {
    critical: FillPattern::CutHatch,
    error: FillPattern::Solid,
    warning: FillPattern::Crosshatch,
    information: FillPattern::Hatch,
    debug: FillPattern::Solid,
    no_level: FillPattern::Dots,
};

impl FillPattern {
    /// The marks that fill `place`. Lines may reach beyond it: draw them
    /// clipped to `place`. Their number grows with the area, at most one
    /// square per [`sizes::CHART_DOT_STEP`] squared.
    pub fn marks(self, place: Rect) -> Vec<FillMark> {
        let mut marks = Vec::new();
        match self {
            Self::Solid => marks.push(FillMark::Block(place)),
            Self::CutHatch => {
                marks.push(FillMark::Block(place));
                diagonals(
                    &mut marks,
                    place,
                    sizes::CHART_HATCH,
                    true,
                    FillInk::Background,
                );
            }
            Self::Crosshatch => {
                grid(&mut marks, place);
                edge(&mut marks, place);
            }
            Self::Hatch => {
                diagonals(
                    &mut marks,
                    place,
                    sizes::CHART_PATTERN_STEP,
                    false,
                    FillInk::Colour,
                );
                edge(&mut marks, place);
            }
            Self::Dots => {
                dots(&mut marks, place);
                edge(&mut marks, place);
            }
        }
        marks
    }
}

/// Lines at 45 degrees across `place`, `step` apart along its width:
/// rising from bottom left to top right, or falling.
fn diagonals(marks: &mut Vec<FillMark>, place: Rect, step: f32, rising: bool, ink: FillInk) {
    let height = place.height();
    let mut x = place.min.x - height;
    while x < place.max.x {
        let ends = if rising {
            [pos2(x, place.max.y), pos2(x + height, place.min.y)]
        } else {
            [pos2(x, place.min.y), pos2(x + height, place.max.y)]
        };
        marks.push(FillMark::Line(ends, ink));
        x += step;
    }
}

/// Level and upright lines a step apart, the first a step in from the
/// corner, so that they fall between the squares of [`dots`].
fn grid(marks: &mut Vec<FillMark>, place: Rect) {
    let step = sizes::CHART_PATTERN_STEP;
    let mut x = place.min.x + step;
    while x < place.max.x {
        marks.push(FillMark::Line(
            [pos2(x, place.min.y), pos2(x, place.max.y)],
            FillInk::Colour,
        ));
        x += step;
    }
    let mut y = place.min.y + step;
    while y < place.max.y {
        marks.push(FillMark::Line(
            [pos2(place.min.x, y), pos2(place.max.x, y)],
            FillInk::Colour,
        ));
        y += step;
    }
}

/// Squares on a grid, the first a half step in from the corner.
fn dots(marks: &mut Vec<FillMark>, place: Rect) {
    let step = sizes::CHART_DOT_STEP;
    let size = vec2(sizes::CHART_DOT, sizes::CHART_DOT);
    let mut y = place.min.y + step / 2.0;
    while y < place.max.y {
        let mut x = place.min.x + step / 2.0;
        while x < place.max.x {
            marks.push(FillMark::Block(Rect::from_center_size(pos2(x, y), size)));
            x += step;
        }
        y += step;
    }
}

/// The edge of a patterned block, inside it, so that a low block is still
/// seen and its ends in the stack are clear.
fn edge(marks: &mut Vec<FillMark>, place: Rect) {
    let inset = sizes::THIN_LINE / 2.0;
    let inner = place.shrink(inset);
    let corners = [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
    ];
    for (index, from) in corners.iter().enumerate() {
        let to = corners[(index + 1) % corners.len()];
        marks.push(FillMark::Line([*from, to], FillInk::Colour));
    }
}
