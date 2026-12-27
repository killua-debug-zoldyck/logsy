//! A picture of a chart as the screen drew it, cut out of a screenshot.

use super::ChartStamp;

/// The pixels of a chart, the state of it they show, and how its values
/// were drawn.
#[derive(Clone, Debug)]
pub struct ChartShot {
    pub(crate) stamp: ChartStamp,
    pub(crate) drawn: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Red, green, blue and alpha of every pixel, row by row.
    pub(crate) rgba: Vec<u8>,
}

impl ChartShot {
    /// Cuts the pixels from `(left, top)` to `(right, bottom)`, the end
    /// excluded, out of `screen`: its RGBA bytes, row by row, with its width
    /// and height. A part that reaches beyond the screen is cut at its edge.
    /// `None` if nothing is left, or the bytes are not those of the screen.
    pub fn cut(
        stamp: ChartStamp,
        drawn: String,
        screen: (&[u8], usize, usize),
        part: (usize, usize, usize, usize),
    ) -> Option<Self> {
        let (pixels, width, height) = screen;
        if pixels.len() != width.checked_mul(height)?.checked_mul(4)? {
            return None;
        }
        let (left, top) = (part.0, part.1);
        let (right, bottom) = (part.2.min(width), part.3.min(height));
        if left >= right || top >= bottom {
            return None;
        }
        let mut rgba = Vec::with_capacity((right - left) * (bottom - top) * 4);
        for row in top..bottom {
            let start = (row * width + left) * 4;
            rgba.extend_from_slice(pixels.get(start..start + (right - left) * 4)?);
        }
        Some(Self {
            stamp,
            drawn,
            width: u32::try_from(right - left).ok()?,
            height: u32::try_from(bottom - top).ok()?,
            rgba,
        })
    }
}
