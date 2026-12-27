//! The window's icon: the brand icon (`assets/brand/icon`), drawn by Windows
//! in the title bar, the taskbar and Alt + Tab.

use eframe::egui::IconData;

/// The 256-pixel export. eframe scales the one picture to the sizes Windows
/// asks for; the largest one keeps it sharp at every display scale. The
/// hand-drawn 16 and 24 pixel frames are used where Windows reads the
/// executable's own icon (`logsy.rc`).
const ICON_PNG: &[u8] = include_bytes!("../../../../assets/brand/icon/png/logsy-256.png");

/// The brand icon as eframe takes it: 8-bit RGBA pixels.
///
/// # Errors
///
/// Returns why, if the embedded PNG cannot be read as 8-bit RGBA.
pub(super) fn app_icon() -> Result<IconData, String> {
    let problem = |error: png::DecodingError| format!("the window icon could not be read: {error}");
    let mut reader = png::Decoder::new(std::io::Cursor::new(ICON_PNG))
        .read_info()
        .map_err(problem)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "the window icon is too large".to_owned())?;
    let mut rgba = vec![0; size];
    let frame = reader.next_frame(&mut rgba).map_err(problem)?;
    if (frame.color_type, frame.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(format!(
            "the window icon is {:?} {:?}, not 8-bit RGBA",
            frame.bit_depth, frame.color_type
        ));
    }
    rgba.truncate(frame.buffer_size());
    Ok(IconData {
        rgba,
        width: frame.width,
        height: frame.height,
    })
}

#[cfg(test)]
mod tests {
    use super::app_icon;
    use crate::ui::NEUTRAL_VIOLET;

    #[test]
    fn the_icon_is_the_256_pixel_brand_icon() {
        let icon = app_icon().unwrap_or_else(|error| panic!("{error}"));
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }

    #[test]
    fn its_corners_are_clear_and_its_centre_line_is_the_accent() {
        let icon = app_icon().unwrap_or_else(|error| panic!("{error}"));
        let pixel = |x: usize, y: usize| {
            let at = (y * 256 + x) * 4;
            [
                icon.rgba[at],
                icon.rgba[at + 1],
                icon.rgba[at + 2],
                icon.rgba[at + 3],
            ]
        };
        // The tile has rounded corners, so Windows' own background shows there.
        assert_eq!(pixel(0, 0)[3], 0);
        let accent = NEUTRAL_VIOLET.accent;
        assert_eq!(pixel(128, 128), [accent.r(), accent.g(), accent.b(), 255]);
    }
}
