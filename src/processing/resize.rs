use image::{imageops::FilterType, DynamicImage};

use super::ProcessingError;

/// Resize an image while preserving aspect ratio
pub fn resize_image(
    img: DynamicImage,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<DynamicImage, ProcessingError> {
    let (orig_width, orig_height) = (img.width(), img.height());

    let (new_width, new_height) = calculate_dimensions(
        orig_width,
        orig_height,
        width,
        height,
    );

    // Use Lanczos3 for high-quality downscaling
    let resized = img.resize_exact(new_width, new_height, FilterType::Lanczos3);

    Ok(resized)
}

/// Calculate target dimensions while preserving aspect ratio
fn calculate_dimensions(
    orig_width: u32,
    orig_height: u32,
    target_width: Option<u32>,
    target_height: Option<u32>,
) -> (u32, u32) {
    match (target_width, target_height) {
        // Both dimensions specified - use as-is (may stretch)
        (Some(w), Some(h)) => (w, h),

        // Only width specified - calculate height to preserve aspect ratio
        (Some(w), None) => {
            let ratio = orig_height as f64 / orig_width as f64;
            let h = (w as f64 * ratio).round() as u32;
            (w, h.max(1))
        }

        // Only height specified - calculate width to preserve aspect ratio
        (None, Some(h)) => {
            let ratio = orig_width as f64 / orig_height as f64;
            let w = (h as f64 * ratio).round() as u32;
            (w.max(1), h)
        }

        // Neither specified - keep original dimensions
        (None, None) => (orig_width, orig_height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_dimensions_both() {
        assert_eq!(calculate_dimensions(1000, 500, Some(200), Some(100)), (200, 100));
    }

    #[test]
    fn test_calculate_dimensions_width_only() {
        // 1000x500 -> 200x? should be 200x100
        assert_eq!(calculate_dimensions(1000, 500, Some(200), None), (200, 100));
    }

    #[test]
    fn test_calculate_dimensions_height_only() {
        // 1000x500 -> ?x100 should be 200x100
        assert_eq!(calculate_dimensions(1000, 500, None, Some(100)), (200, 100));
    }

    #[test]
    fn test_calculate_dimensions_none() {
        assert_eq!(calculate_dimensions(1000, 500, None, None), (1000, 500));
    }
}
