use std::env;

/// Application configuration with hardcoded defaults and environment variable overrides
#[derive(Debug, Clone)]
pub struct Config {
    pub s3_bucket: String,
    pub s3_region: String,
    pub fetch_timeout_secs: u64,
    /// If set, use local filesystem storage instead of S3
    pub local_storage_path: Option<String>,
    /// Port for local HTTP server (only used in local mode)
    pub local_port: u16,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            s3_bucket: env::var("IMGRX_S3_BUCKET").unwrap_or_else(|_| "imgrx-cache".to_string()),
            s3_region: env::var("IMGRX_S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
            fetch_timeout_secs: env::var("IMGRX_FETCH_TIMEOUT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
            local_storage_path: env::var("IMGRX_LOCAL_STORAGE").ok(),
            local_port: env::var("IMGRX_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3000),
        }
    }

    /// Check if running in local mode (not Lambda)
    pub fn is_local_mode(&self) -> bool {
        self.local_storage_path.is_some()
    }

    /// Generate the public S3 URL for a given cache key
    pub fn public_url(&self, cache_key: &str) -> String {
        format!(
            "https://{}.s3.{}.amazonaws.com/{}",
            self.s3_bucket, self.s3_region, cache_key
        )
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env()
    }
}
