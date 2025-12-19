use axum::{
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::Json,
    routing::get,
    Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use lambda_http::{run, service_fn, Body, Error, Request, Response};
use serde::Deserialize;
use std::sync::Arc;
use tracing::{error, info};

use imgrx::{
    config::Config,
    fetch::ImageFetcher,
    handlers::{parse_request, OutputFormat},
    processing::process_image,
    storage::{CacheKey, LocalStorage, S3Storage, Storage},
};

/// Shared application state for axum
struct AppState {
    storage: Storage,
    fetcher: ImageFetcher,
}

/// Query parameters for local server
#[derive(Deserialize)]
struct ImageQuery {
    w: Option<u32>,
    h: Option<u32>,
    format: Option<String>,
}

/// Process an image request (shared logic for both local and Lambda)
async fn process_image_request(
    source_url: &str,
    width: Option<u32>,
    height: Option<u32>,
    format: Option<OutputFormat>,
    storage: &Storage,
    fetcher: &ImageFetcher,
) -> Result<serde_json::Value, (StatusCode, String)> {
    let is_svg = source_url.to_lowercase().ends_with(".svg");

    // Create params struct for cache key generation
    let params = imgrx::handlers::ImageParams {
        source_url: source_url.to_string(),
        width,
        height,
        format,
        auto_format: false,
    };

    // Generate cache key
    let preliminary_cache_key = CacheKey::from_params(&params, None);

    // Check if already cached
    match storage.exists(&preliminary_cache_key).await {
        Ok(true) => {
            info!("Cache hit for {}", preliminary_cache_key.key());
            let public_url = storage.public_url(&preliminary_cache_key);
            return Ok(serde_json::json!({ "url": public_url, "cached": true }));
        }
        Ok(false) => {
            info!("Cache miss for {}", preliminary_cache_key.key());
        }
        Err(e) => {
            error!("Storage exists check failed: {}", e);
        }
    }

    // Fetch source image
    let fetch_result = fetcher
        .fetch(source_url)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;

    // Generate final cache key with source format info
    let cache_key = CacheKey::from_params(&params, fetch_result.source_format);
    let output_format = cache_key.format();

    // Check cache again with correct format
    if cache_key.key() != preliminary_cache_key.key() {
        if let Ok(true) = storage.exists(&cache_key).await {
            info!("Cache hit for {} (after format detection)", cache_key.key());
            let public_url = storage.public_url(&cache_key);
            return Ok(serde_json::json!({ "url": public_url, "cached": true }));
        }
    }

    // Process the image
    let processed = process_image(&fetch_result.bytes, is_svg, width, height, output_format)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    info!(
        "Processed image: {} bytes -> {} bytes",
        fetch_result.bytes.len(),
        processed.len()
    );

    // Store in cache
    if let Err(e) = storage.put(&cache_key, processed).await {
        error!("Failed to cache image: {}", e);
    }

    let public_url = storage.public_url(&cache_key);
    Ok(serde_json::json!({ "url": public_url, "cached": false }))
}

// ============ Local Server Mode (Axum) ============

/// Handle image request in local mode
async fn local_handler(
    State(state): State<Arc<AppState>>,
    AxumPath(encoded_url): AxumPath<String>,
    Query(query): Query<ImageQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    // Decode base64url
    let source_url = URL_SAFE_NO_PAD
        .decode(&encoded_url)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Invalid base64: {e}")))?;
    let source_url =
        String::from_utf8(source_url).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    info!(source_url = %source_url, "Processing local request");

    let format = query.format.as_deref().and_then(OutputFormat::parse);

    let result = process_image_request(
        &source_url,
        query.w,
        query.h,
        format,
        &state.storage,
        &state.fetcher,
    )
    .await?;

    Ok(Json(result))
}

/// Run local HTTP server with axum
async fn run_local_server(config: Config) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let local_path = config.local_storage_path.as_ref().unwrap();
    let storage = LocalStorage::new(local_path)?;

    info!("Using local storage at: {}", local_path);

    let state = Arc::new(AppState {
        fetcher: ImageFetcher::new(config.fetch_timeout_secs),
        storage: Storage::Local(storage),
    });

    let app = Router::new()
        .route("/:encoded_url", get(local_handler))
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.local_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    info!("🚀 Local server running at http://localhost:{}", config.local_port);
    info!(
        "Example: curl \"http://localhost:{}/aHR0cHM6Ly93d3cucnVzdC1sYW5nLm9yZy9zdGF0aWMvaW1hZ2VzL3J1c3QtbG9nby1ibGsuc3Zn?w=200&format=png\"",
        config.local_port
    );

    axum::serve(listener, app).await?;
    Ok(())
}

// ============ Lambda Mode ============

/// Handle Lambda request
async fn lambda_handler(
    request: Request,
    storage: &S3Storage,
    fetcher: &ImageFetcher,
) -> Result<Response<Body>, Error> {
    let params = match parse_request(&request) {
        Ok(p) => p,
        Err(e) => {
            error!("Failed to parse request: {}", e);
            return error_response(e.status_code(), &e.to_string());
        }
    };

    info!(
        source_url = %params.source_url,
        width = ?params.width,
        height = ?params.height,
        format = ?params.format,
        "Processing Lambda request"
    );

    let storage = Storage::S3(storage.clone());
    match process_image_request(
        &params.source_url,
        params.width,
        params.height,
        params.format,
        &storage,
        fetcher,
    )
    .await
    {
        Ok(result) => json_response(StatusCode::OK, result),
        Err((status, msg)) => error_response(status, &msg),
    }
}

fn json_response(status: StatusCode, body: serde_json::Value) -> Result<Response<Body>, Error> {
    let json = serde_json::to_string(&body)?;
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(Body::Text(json))?)
}

fn error_response(status: StatusCode, message: &str) -> Result<Response<Body>, Error> {
    json_response(
        status,
        serde_json::json!({ "error": message, "code": status.as_u16() }),
    )
}

async fn run_lambda(config: Config) -> Result<(), Error> {
    let storage = S3Storage::new(config.clone()).await;
    let fetcher = ImageFetcher::new(config.fetch_timeout_secs);

    info!(bucket = %config.s3_bucket, region = %config.s3_region, "Running in Lambda mode");

    run(service_fn(|request: Request| async {
        lambda_handler(request, &storage, &fetcher).await
    }))
    .await
}

// ============ Main ============

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async_main())
}

async fn async_main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    let config = Config::from_env();

    if config.is_local_mode() {
        info!("Starting in LOCAL mode");
        run_local_server(config).await?;
    } else {
        info!("Starting in LAMBDA mode");
        run_lambda(config).await?;
    }
    Ok(())
}
