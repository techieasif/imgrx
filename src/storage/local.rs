use std::path::PathBuf;
use std::{error::Error as StdError, fmt, fs, io};

use super::CacheKey;

/// Errors that can occur during local storage operations
#[derive(Debug)]
pub enum LocalStorageError {
    Io(io::Error),
}

impl fmt::Display for LocalStorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Local storage I/O error: {e}"),
        }
    }
}

impl StdError for LocalStorageError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Io(e) => Some(e),
        }
    }
}

impl From<io::Error> for LocalStorageError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Local filesystem storage for caching processed images (for testing)
#[derive(Clone)]
pub struct LocalStorage {
    base_path: PathBuf,
}

impl LocalStorage {
    /// Create a new local storage at the specified path
    pub fn new(path: &str) -> io::Result<Self> {
        let base_path = PathBuf::from(path);
        // Create directory if it doesn't exist
        fs::create_dir_all(&base_path)?;
        Ok(Self { base_path })
    }

    /// Get the full file path for a cache key
    fn file_path(&self, cache_key: &CacheKey) -> PathBuf {
        self.base_path.join(cache_key.key())
    }

    /// Check if a cached image exists
    pub async fn exists(&self, cache_key: &CacheKey) -> Result<bool, LocalStorageError> {
        Ok(self.file_path(cache_key).exists())
    }

    /// Store a processed image locally
    pub async fn put(&self, cache_key: &CacheKey, data: Vec<u8>) -> Result<(), LocalStorageError> {
        let path = self.file_path(cache_key);
        // Create parent directories if needed
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, data)?;
        Ok(())
    }

    /// Get the file:// URL for a cached image
    pub fn public_url(&self, cache_key: &CacheKey) -> String {
        let path = self.file_path(cache_key);
        let abs_path = path.canonicalize().unwrap_or(path);
        format!("file://{}", abs_path.display())
    }
}
