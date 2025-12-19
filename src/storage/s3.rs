use aws_sdk_s3::{
    error::SdkError,
    operation::{get_object::GetObjectError, head_object::HeadObjectError, put_object::PutObjectError},
    primitives::ByteStream,
    Client,
};
use std::{error::Error as StdError, fmt};

use crate::config::Config;

use super::CacheKey;

/// Errors that can occur during S3 operations
#[derive(Debug)]
pub enum S3Error {
    Head(String),
    Get(String),
    Put(String),
}

impl fmt::Display for S3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Head(msg) => write!(f, "Failed to check object existence: {msg}"),
            Self::Get(msg) => write!(f, "Failed to get object: {msg}"),
            Self::Put(msg) => write!(f, "Failed to put object: {msg}"),
        }
    }
}

impl StdError for S3Error {}

impl From<SdkError<HeadObjectError>> for S3Error {
    fn from(err: SdkError<HeadObjectError>) -> Self {
        S3Error::Head(err.to_string())
    }
}

impl From<SdkError<GetObjectError>> for S3Error {
    fn from(err: SdkError<GetObjectError>) -> Self {
        S3Error::Get(err.to_string())
    }
}

impl From<SdkError<PutObjectError>> for S3Error {
    fn from(err: SdkError<PutObjectError>) -> Self {
        S3Error::Put(err.to_string())
    }
}

/// S3 storage client for caching processed images
#[derive(Clone)]
pub struct S3Storage {
    client: Client,
    bucket: String,
    config: Config,
}

impl S3Storage {
    /// Create a new S3 storage client
    pub async fn new(config: Config) -> Self {
        let aws_config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_s3::config::Region::new(config.s3_region.clone()))
            .load()
            .await;

        let client = Client::new(&aws_config);

        Self {
            client,
            bucket: config.s3_bucket.clone(),
            config,
        }
    }

    /// Check if a cached image exists in S3
    pub async fn exists(&self, cache_key: &CacheKey) -> Result<bool, S3Error> {
        match self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(cache_key.key())
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(SdkError::ServiceError(err)) if err.err().is_not_found() => Ok(false),
            Err(err) => Err(err.into()),
        }
    }

    /// Get a cached image from S3 (returns bytes if exists)
    pub async fn get(&self, cache_key: &CacheKey) -> Result<Option<Vec<u8>>, S3Error> {
        match self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(cache_key.key())
            .send()
            .await
        {
            Ok(output) => {
                let bytes = output
                    .body
                    .collect()
                    .await
                    .map_err(|e| S3Error::Get(e.to_string()))?
                    .into_bytes()
                    .to_vec();
                Ok(Some(bytes))
            }
            Err(SdkError::ServiceError(err)) if err.err().is_no_such_key() => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Store a processed image in S3
    pub async fn put(&self, cache_key: &CacheKey, data: Vec<u8>) -> Result<(), S3Error> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(cache_key.key())
            .content_type(cache_key.content_type())
            .body(ByteStream::from(data))
            .send()
            .await?;

        Ok(())
    }

    /// Get the public URL for a cached image
    pub fn public_url(&self, cache_key: &CacheKey) -> String {
        self.config.public_url(cache_key.key())
    }
}
