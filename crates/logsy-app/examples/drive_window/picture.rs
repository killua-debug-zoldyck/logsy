//! Pictures of the window, as egui takes them.

use std::error::Error;
use std::fs;
use std::path::Path;

use eframe::egui::ColorImage;

/// Writes an uncompressed 32-bit bitmap.
pub(crate) fn write_bmp(path: &Path, image: &ColorImage) -> Result<(), Box<dyn Error>> {
    const HEADERS: u32 = 54;
    let width = u32::try_from(image.width())?;
    let height = u32::try_from(image.height())?;
    let pixels = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(4))
        .ok_or("the picture is too large")?;
    let mut bytes = b"BM".to_vec();
    for value in [HEADERS + pixels, 0, HEADERS, 40, width, height] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(32_u16.to_le_bytes());
    bytes.extend([0; 24]);
    for row in image.pixels().chunks(image.width().max(1)).rev() {
        for pixel in row {
            bytes.extend([pixel.b(), pixel.g(), pixel.r(), 255]);
        }
    }
    fs::write(path, bytes)?;
    Ok(())
}
