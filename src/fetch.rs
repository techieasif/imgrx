use std::time::Duration;

use reqwest::Client;
use std::{error::Error as StdError, fmt};

use crate::handlers::OutputFormat;

/// Errors that can occur during image fetching
#[derive(Debug)]
pub enum FetchError {
    RequestFailed(reqwest::Error),
    NotFound,
    ServerError(u16),
    UnsupportedContentType(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RequestFailed(e) => write!(f, "Failed to fetch image: {e}"),
            Self::NotFound => write!(f, "Image not found (404)"),
            Self::ServerError(code) => write!(f, "Server error: {code}"),
            Self::UnsupportedContentType(ct) => write!(f, "Unsupported content type: {ct}"),
        }
    }
}

impl StdError for FetchError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::RequestFailed(e) => Some(e),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for FetchError {
    fn from(err: reqwest::Error) -> Self {
        Self::RequestFailed(err)
    }
}

/// Result of fetching an image
#[derive(Debug)]
pub struct FetchResult {
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub source_format: Option<OutputFormat>,
}

/// HTTP client for fetching source images
pub struct ImageFetcher {
    client: Client,
}

impl ImageFetcher {
    /// Create a new image fetcher with the specified timeout
    pub fn new(timeout_secs: u64) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .user_agent("imgrx/0.1.0")
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    /// Fetch an image from a URL
    pub async fn fetch(&self, url: &str) -> Result<FetchResult, FetchError> {
        let response = self.client.get(url).send().await?;

        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(FetchError::NotFound);
        }
        if status.is_server_error() {
            return Err(FetchError::ServerError(status.as_u16()));
        }
        if !status.is_success() {
            return Err(FetchError::ServerError(status.as_u16()));
        }

        // Extract content-type header
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        // Validate content type is an image
        if let Some(ref ct) = content_type {
            if !ct.starts_with("image/") && !ct.contains("svg") {
                return Err(FetchError::UnsupportedContentType(ct.clone()));
            }
        }

        // Detect source format from content-type and URL
        let source_format = OutputFormat::from_source_hint(url, content_type.as_deref());

        let bytes = response.bytes().await?.to_vec();

        Ok(FetchResult {
            bytes,
            content_type,
            source_format,
        })
    }
}

impl Default for ImageFetcher {
    fn default() -> Self {
        Self::new(10)
    }
}
