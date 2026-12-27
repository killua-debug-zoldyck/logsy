use eframe::egui::{Rangef, Rect};

/// Where the rows of the window are on screen in this frame, from the top:
/// the one table that drawing, the mouse, the line numbers and screen
/// readers share. Rows are all of one height unless lines wrap.
pub(super) struct RowPlaces {
    /// The part of the view that rows are drawn in.
    pub(super) area: Rect,
    /// Where each row starts, and after them where the last one ends.
    edges: Vec<f32>,
}

impl RowPlaces {
    /// Places for rows of the heights `heights`, in the window's order.
    pub(super) fn new(area: Rect, heights: impl IntoIterator<Item = f32>) -> Self {
        let mut edges = vec![area.min.y];
        let mut at = area.min.y;
        for height in heights {
            at += height;
            edges.push(at);
        }
        Self { area, edges }
    }

    /// The top and bottom of row `index`, if there is such a row.
    pub(super) fn span(&self, index: usize) -> Option<Rangef> {
        let top = *self.edges.get(index)?;
        let bottom = *self.edges.get(index + 1)?;
        Some(Rangef::new(top, bottom))
    }

    /// The row at height `y`: the first row above them, and the number of
    /// rows below them.
    pub(super) fn index_at(&self, y: f32) -> usize {
        let rows = self.edges.len().saturating_sub(1);
        let starts = self.edges.partition_point(|edge| *edge <= y);
        starts.saturating_sub(1).min(rows)
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{pos2, vec2};

    use super::*;

    fn places(heights: &[f32]) -> RowPlaces {
        let area = Rect::from_min_size(pos2(0.0, 100.0), vec2(500.0, 300.0));
        RowPlaces::new(area, heights.iter().copied())
    }

    #[test]
    fn rows_follow_each_other_from_the_top() {
        let places = places(&[20.0, 60.0, 20.0]);
        assert_eq!(places.span(0), Some(Rangef::new(100.0, 120.0)));
        assert_eq!(places.span(1), Some(Rangef::new(120.0, 180.0)));
        assert_eq!(places.span(2), Some(Rangef::new(180.0, 200.0)));
        assert_eq!(places.span(3), None);
    }

    #[test]
    fn a_height_leads_to_its_row_and_past_the_last_one_to_their_count() {
        let places = places(&[20.0, 60.0, 20.0]);
        for (y, index) in [
            (0.0, 0),
            (100.0, 0),
            (119.9, 0),
            (120.0, 1),
            (179.0, 1),
            (180.0, 2),
            (200.0, 3),
            (999.0, 3),
        ] {
            assert_eq!(places.index_at(y), index, "{y}");
        }
        assert_eq!(super::RowPlaces::new(places.area, []).index_at(150.0), 0);
    }
}
