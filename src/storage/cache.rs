use sha2::{Digest, Sha256};

use crate::handlers::{ImageParams, OutputFormat};

/// Represents a cache key for storing processed images
#[derive(Debug, Clone)]
pub struct CacheKey {
    key: String,
    format: OutputFormat,
}

impl CacheKey {
    /// Generate a deterministic cache key from image params
    pub fn from_params(params: &ImageParams, source_format: Option<OutputFormat>) -> Self {
        let output_format = params.output_format(source_format);

        // Create hash of source URL
        let mut hasher = Sha256::new();
        hasher.update(params.source_url.as_bytes());
        let url_hash = hasher.finalize();
        let url_hash_hex = hex_encode(&url_hash[..8]);

        // Build dimensions string
        let dims = match (params.width, params.height) {
            (Some(w), Some(h)) => format!("{}x{}", w, h),
            (Some(w), None) => format!("{}xauto", w),
            (None, Some(h)) => format!("autox{}", h),
            (None, None) => "original".to_string(),
        };

        // Build key: dims/hash.ext
        let key = format!("{}/{}.{}", dims, url_hash_hex, output_format.extension());

        Self {
            key,
            format: output_format,
        }
    }

    /// Get the S3 object key
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Get the output format
    pub fn format(&self) -> OutputFormat {
        self.format
    }

    /// Get the content type for this cached object
    pub fn content_type(&self) -> &'static str {
        self.format.content_type()
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_key_generation() {
        let params = ImageParams {
            source_url: "https://example.com/image.png".to_string(),
            width: Some(200),
            height: Some(150),
            format: Some(OutputFormat::WebP),
            auto_format: false,
        };

        let key = CacheKey::from_params(&params, None);
        assert!(key.key().starts_with("200x150/"));
        assert!(key.key().ends_with(".webp"));
        assert_eq!(key.format(), OutputFormat::WebP);
    }

    #[test]
    fn test_cache_key_auto_dimension() {
        let params = ImageParams {
            source_url: "https://example.com/image.png".to_string(),
            width: Some(200),
            height: None,
            format: None,
            auto_format: false,
        };

        let key = CacheKey::from_params(&params, Some(OutputFormat::Jpeg));
        assert!(key.key().starts_with("200xauto/"));
        assert!(key.key().ends_with(".jpeg"));
    }
}
