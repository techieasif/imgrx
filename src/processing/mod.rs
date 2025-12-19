mod resize;
mod convert;

pub use resize::resize_image;
pub use convert::{encode_image, svg_to_raster, load_raster_image};

use image::DynamicImage;
use std::{error::Error as StdError, fmt};

use crate::handlers::OutputFormat;

/// Errors that can occur during image processing
#[derive(Debug)]
pub enum ProcessingError {
    DecodeError(String),
    EncodeError(String),
    SvgError(String),
    ResizeError(String),
    UnsupportedConversion,
}

impl fmt::Display for ProcessingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecodeError(msg) => write!(f, "Failed to decode image: {msg}"),
            Self::EncodeError(msg) => write!(f, "Failed to encode image: {msg}"),
            Self::SvgError(msg) => write!(f, "Failed to process SVG: {msg}"),
            Self::ResizeError(msg) => write!(f, "Failed to resize image: {msg}"),
            Self::UnsupportedConversion => write!(f, "Unsupported format conversion"),
        }
    }
}

impl StdError for ProcessingError {}

/// Process an image with the given parameters
pub fn process_image(
    source_bytes: &[u8],
    is_svg: bool,
    width: Option<u32>,
    height: Option<u32>,
    output_format: OutputFormat,
) -> Result<Vec<u8>, ProcessingError> {
    let img: DynamicImage = if is_svg {
        // SVG needs special handling with resvg
        svg_to_raster(source_bytes, width, height)?
    } else {
        // Load raster image
        let mut img = load_raster_image(source_bytes)?;

        // Resize if dimensions specified
        if width.is_some() || height.is_some() {
            img = resize_image(img, width, height)?;
        }

        img
    };

    // Encode to output format
    encode_image(&img, output_format)
}
