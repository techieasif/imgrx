use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use lambda_http::{http::StatusCode, Request, RequestExt};
use sha2::{Digest, Sha256};
use std::{error::Error as StdError, fmt};

/// Supported output image formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Png,
    Jpeg,
    WebP,
}

impl OutputFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpeg" | "jpg" => Some(Self::Jpeg),
            "webp" => Some(Self::WebP),
            _ => None,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::WebP => "webp",
        }
    }

    pub fn content_type(&self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
        }
    }

    /// Detect format from file extension or content-type
    pub fn from_source_hint(url: &str, content_type: Option<&str>) -> Option<Self> {
        // Try content-type first
        if let Some(ct) = content_type {
            if ct.contains("png") {
                return Some(Self::Png);
            }
            if ct.contains("jpeg") || ct.contains("jpg") {
                return Some(Self::Jpeg);
            }
            if ct.contains("webp") {
                return Some(Self::WebP);
            }
        }

        // Fall back to URL extension
        let lower = url.to_lowercase();
        if lower.ends_with(".png") {
            Some(Self::Png)
        } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
            Some(Self::Jpeg)
        } else if lower.ends_with(".webp") {
            Some(Self::WebP)
        } else {
            None
        }
    }
}

/// Parsed image processing parameters
#[derive(Debug, Clone)]
pub struct ImageParams {
    pub source_url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub format: Option<OutputFormat>,
    pub auto_format: bool,
}

impl ImageParams {
    /// Check if this is an SVG source that needs conversion
    pub fn is_svg_source(&self) -> bool {
        self.source_url.to_lowercase().ends_with(".svg")
    }

    /// Check if resizing is needed
    pub fn needs_resize(&self) -> bool {
        self.width.is_some() || self.height.is_some()
    }

    /// Determine the final output format
    pub fn output_format(&self, source_format: Option<OutputFormat>) -> OutputFormat {
        if let Some(fmt) = self.format {
            return fmt;
        }
        if self.is_svg_source() {
            return OutputFormat::Png;
        }
        source_format.unwrap_or(OutputFormat::Png)
    }

    /// Generate a deterministic cache key for these params
    pub fn cache_key(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.source_url.as_bytes());

        let dims = format!(
            "{}x{}",
            self.width.map(|w| w.to_string()).unwrap_or_default(),
            self.height.map(|h| h.to_string()).unwrap_or_default()
        );

        let format_str = self
            .format
            .map(|f| f.extension())
            .unwrap_or("auto");

        hasher.update(dims.as_bytes());
        hasher.update(format_str.as_bytes());

        let hash = hasher.finalize();
        let hash_hex = hex::encode(&hash[..8]); // Use first 8 bytes for shorter key

        let ext = self.format.unwrap_or(OutputFormat::Png).extension();

        format!("{}/{}.{}", dims, hash_hex, ext)
    }
}

/// Errors that can occur during request parsing
#[derive(Debug)]
pub enum ParseError {
    MissingUrl,
    InvalidBase64(base64::DecodeError),
    InvalidUtf8(std::string::FromUtf8Error),
    InvalidDimension(String),
    InvalidFormat(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingUrl => write!(f, "Missing image URL in path"),
            Self::InvalidBase64(e) => write!(f, "Invalid base64url encoding: {e}"),
            Self::InvalidUtf8(e) => write!(f, "Invalid UTF-8 in decoded URL: {e}"),
            Self::InvalidDimension(v) => write!(f, "Invalid dimension value: {v}"),
            Self::InvalidFormat(v) => write!(f, "Invalid format: {v}"),
        }
    }
}

impl StdError for ParseError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InvalidBase64(e) => Some(e),
            Self::InvalidUtf8(e) => Some(e),
            _ => None,
        }
    }
}

impl From<base64::DecodeError> for ParseError {
    fn from(err: base64::DecodeError) -> Self {
        Self::InvalidBase64(err)
    }
}

impl From<std::string::FromUtf8Error> for ParseError {
    fn from(err: std::string::FromUtf8Error) -> Self {
        Self::InvalidUtf8(err)
    }
}

impl ParseError {
    pub fn status_code(&self) -> StatusCode {
        StatusCode::BAD_REQUEST
    }
}

/// Parse the Lambda HTTP request into ImageParams
pub fn parse_request(request: &Request) -> Result<ImageParams, ParseError> {
    // Extract the encoded URL from the path (everything after the first /)
    let path = request.uri().path();
    let encoded_url = path.trim_start_matches('/');

    if encoded_url.is_empty() {
        return Err(ParseError::MissingUrl);
    }

    // Decode the base64url-encoded source URL
    let decoded_bytes = URL_SAFE_NO_PAD.decode(encoded_url)?;
    let source_url = String::from_utf8(decoded_bytes)?;

    // Parse query parameters
    let query_params = request.query_string_parameters();

    let width = query_params
        .first("w")
        .map(|v| {
            v.parse::<u32>()
                .map_err(|_| ParseError::InvalidDimension(v.to_string()))
        })
        .transpose()?;

    let height = query_params
        .first("h")
        .map(|v| {
            v.parse::<u32>()
                .map_err(|_| ParseError::InvalidDimension(v.to_string()))
        })
        .transpose()?;

    let format = query_params
        .first("format")
        .map(|v| {
            OutputFormat::parse(v).ok_or_else(|| ParseError::InvalidFormat(v.to_string()))
        })
        .transpose()?;

    let auto_format = query_params
        .first("auto")
        .map(|v| v == "format")
        .unwrap_or(false);

    Ok(ImageParams {
        source_url,
        width,
        height,
        format,
        auto_format,
    })
}

// Inline hex encoding to avoid adding another dependency
mod hex {
    pub fn encode(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }
}
