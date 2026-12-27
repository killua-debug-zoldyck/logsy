//! A chart's pixels as PNG.

/// `rgba`, `width` by `height` pixels, as an 8-bit RGBA PNG.
pub(crate) fn encode(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let problem = |error: png::EncodingError| format!("the picture could not be made: {error}");
    let mut writer = encoder.write_header().map_err(problem)?;
    writer.write_image_data(rgba).map_err(problem)?;
    writer.finish().map_err(problem)?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn the_pixels_read_back_and_a_wrong_size_is_an_error() {
        let pixels: Vec<u8> = (0..16).collect();
        let png = encode(2, 2, &pixels).unwrap_or_else(|error| panic!("{error}"));
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let mut reader = decoder
            .read_info()
            .unwrap_or_else(|error| panic!("{error}"));
        let mut read = vec![0; reader.output_buffer_size().unwrap_or(0)];
        reader
            .next_frame(&mut read)
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(read, pixels);
        let error = encode(3, 2, &pixels).expect_err("too few bytes");
        assert!(
            error.starts_with("the picture could not be made"),
            "{error}"
        );
    }
}
