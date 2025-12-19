use std::io::Cursor;

use image::{codecs::jpeg::JpegEncoder, codecs::png::PngEncoder, DynamicImage, ImageEncoder};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Options, Tree};

use crate::handlers::OutputFormat;

use super::ProcessingError;

/// Load a raster image from bytes
pub fn load_raster_image(bytes: &[u8]) -> Result<DynamicImage, ProcessingError> {
    image::load_from_memory(bytes).map_err(|e| ProcessingError::DecodeError(e.to_string()))
}

/// Convert SVG to raster image using resvg
pub fn svg_to_raster(
    svg_bytes: &[u8],
    width: Option<u32>,
    height: Option<u32>,
) -> Result<DynamicImage, ProcessingError> {
    // Parse SVG
    let opts = Options::default();
    let tree = Tree::from_data(svg_bytes, &opts)
        .map_err(|e| ProcessingError::SvgError(e.to_string()))?;

    let orig_size = tree.size();

    // Calculate target dimensions
    let (target_width, target_height) = match (width, height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => {
            let ratio = orig_size.height() / orig_size.width();
            (w, (w as f32 * ratio) as u32)
        }
        (None, Some(h)) => {
            let ratio = orig_size.width() / orig_size.height();
            ((h as f32 * ratio) as u32, h)
        }
        (None, None) => (orig_size.width() as u32, orig_size.height() as u32),
    };

    // Create pixmap for rendering
    let mut pixmap = Pixmap::new(target_width, target_height)
        .ok_or_else(|| ProcessingError::SvgError("Failed to create pixmap".to_string()))?;

    // Calculate transform to fit SVG to target size
    let scale_x = target_width as f32 / orig_size.width();
    let scale_y = target_height as f32 / orig_size.height();
    let transform = resvg::tiny_skia::Transform::from_scale(scale_x, scale_y);

    // Render SVG
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert to image::DynamicImage
    let rgba_data = pixmap.data().to_vec();
    let img = image::RgbaImage::from_raw(target_width, target_height, rgba_data)
        .ok_or_else(|| ProcessingError::SvgError("Failed to create image from pixmap".to_string()))?;

    Ok(DynamicImage::ImageRgba8(img))
}

/// Encode image to the specified output format
pub fn encode_image(img: &DynamicImage, format: OutputFormat) -> Result<Vec<u8>, ProcessingError> {
    let mut buffer = Cursor::new(Vec::new());

    match format {
        OutputFormat::Png => {
            let encoder = PngEncoder::new(&mut buffer);
            let rgba = img.to_rgba8();
            encoder
                .write_image(
                    rgba.as_raw(),
                    img.width(),
                    img.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| ProcessingError::EncodeError(e.to_string()))?;
        }
        OutputFormat::Jpeg => {
            let encoder = JpegEncoder::new_with_quality(&mut buffer, 85);
            let rgb = img.to_rgb8();
            encoder
                .write_image(
                    rgb.as_raw(),
                    img.width(),
                    img.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| ProcessingError::EncodeError(e.to_string()))?;
        }
        OutputFormat::WebP => {
            let rgba = img.to_rgba8();
            let encoder = webp::Encoder::from_rgba(&rgba, img.width(), img.height());
            let webp_data = encoder.encode(85.0);
            return Ok(webp_data.to_vec());
        }
    }

    Ok(buffer.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_svg_conversion() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <rect width="100" height="100" fill="red"/>
        </svg>"#;

        let result = svg_to_raster(svg, Some(50), Some(50));
        assert!(result.is_ok());

        let img = result.unwrap();
        assert_eq!(img.width(), 50);
        assert_eq!(img.height(), 50);
    }
}
