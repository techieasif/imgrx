mod cache;
mod local;
mod s3;

pub use cache::CacheKey;
pub use local::{LocalStorage, LocalStorageError};
pub use s3::{S3Error, S3Storage};

use std::{error::Error as StdError, fmt};

/// Unified storage error type
#[derive(Debug)]
pub enum StorageError {
    S3(S3Error),
    Local(LocalStorageError),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::S3(e) => write!(f, "{e}"),
            Self::Local(e) => write!(f, "{e}"),
        }
    }
}

impl StdError for StorageError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::S3(e) => Some(e),
            Self::Local(e) => Some(e),
        }
    }
}

impl From<S3Error> for StorageError {
    fn from(err: S3Error) -> Self {
        Self::S3(err)
    }
}

impl From<LocalStorageError> for StorageError {
    fn from(err: LocalStorageError) -> Self {
        Self::Local(err)
    }
}

/// Unified storage backend (S3 or Local filesystem)
#[derive(Clone)]
pub enum Storage {
    S3(S3Storage),
    Local(LocalStorage),
}

impl Storage {
    /// Check if a cached image exists
    pub async fn exists(&self, cache_key: &CacheKey) -> Result<bool, StorageError> {
        match self {
            Self::S3(s) => s.exists(cache_key).await.map_err(Into::into),
            Self::Local(s) => s.exists(cache_key).await.map_err(Into::into),
        }
    }

    /// Store a processed image
    pub async fn put(&self, cache_key: &CacheKey, data: Vec<u8>) -> Result<(), StorageError> {
        match self {
            Self::S3(s) => s.put(cache_key, data).await.map_err(Into::into),
            Self::Local(s) => s.put(cache_key, data).await.map_err(Into::into),
        }
    }

    /// Get the public URL for a cached image
    pub fn public_url(&self, cache_key: &CacheKey) -> String {
        match self {
            Self::S3(s) => s.public_url(cache_key),
            Self::Local(s) => s.public_url(cache_key),
        }
    }
}
