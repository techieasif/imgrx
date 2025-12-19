# imgrx

A fast, serverless image processing service built with Rust. Resize images, convert SVGs to raster formats, and cache results—all through a simple URL-based API.

Inspired by [imgix](https://imgix.com), designed for AWS Lambda.

## Features

- **Image Resizing** — Scale images by width, height, or both
- **Format Conversion** — PNG, JPEG, WebP output formats
- **SVG Rasterization** — Convert SVG to PNG/JPEG/WebP with custom dimensions
- **Smart Caching** — S3-backed cache with deterministic keys (no duplicate processing)
- **Local Development** — Built-in HTTP server for testing without AWS

## API

```
GET /{base64url_encoded_source_url}?w=200&h=150&format=webp
```

### Parameters

| Parameter | Description | Example |
|-----------|-------------|---------|
| `w` | Target width in pixels | `w=200` |
| `h` | Target height in pixels | `h=150` |
| `format` | Output format: `png`, `jpeg`, `webp` | `format=webp` |

### URL Encoding

Source URLs must be Base64url encoded (RFC 4648) **without padding**:

```bash
# Encode a URL
echo -n "https://example.com/image.svg" | base64 | tr '+/' '-_' | tr -d '='

# Result: aHR0cHM6Ly9leGFtcGxlLmNvbS9pbWFnZS5zdmc
```

### Response

```json
{
  "url": "https://your-bucket.s3.us-east-1.amazonaws.com/200xauto/abc123.png",
  "cached": false
}
```

## Quick Start

### Local Development

```bash
# Clone and build
git clone https://github.com/yourusername/imgrx.git
cd imgrx
cargo build

# Run locally
./run.sh

# Or manually:
IMGRX_LOCAL_STORAGE=./output cargo run
```

### Test Request

```bash
# Rust logo SVG → 200px wide PNG
curl "http://localhost:3000/aHR0cHM6Ly93d3cucnVzdC1sYW5nLm9yZy9zdGF0aWMvaW1hZ2VzL3J1c3QtbG9nby1ibGsuc3Zn?w=200&format=png"

# Response:
# {"url":"file:///path/to/output/200xauto/8e9f59c3.png","cached":false}

# Second request returns cached:
# {"url":"file:///path/to/output/200xauto/8e9f59c3.png","cached":true}
```

## AWS Lambda Deployment

### Prerequisites

- AWS CLI configured
- SAM CLI installed
- S3 bucket for caching (public read access)

### Deploy

```bash
# Build for Lambda (requires cargo-lambda)
cargo lambda build --release

# Deploy with SAM
sam deploy --guided
```

### Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `IMGRX_S3_BUCKET` | `imgrx-cache` | S3 bucket for cached images |
| `IMGRX_S3_REGION` | `us-east-1` | AWS region |
| `IMGRX_FETCH_TIMEOUT` | `10` | Source image fetch timeout (seconds) |
| `IMGRX_LOCAL_STORAGE` | — | Local directory path (enables local mode) |
| `IMGRX_PORT` | `3000` | HTTP port for local server |

## Architecture

```
┌─────────────┐     ┌─────────────┐     ┌─────────────┐
│   Client    │────▶│   Lambda    │────▶│     S3      │
│             │◀────│   /Axum     │◀────│   Cache     │
└─────────────┘     └─────────────┘     └─────────────┘
                           │
                           ▼
                    ┌─────────────┐
                    │   Source    │
                    │   Image     │
                    └─────────────┘
```

### Request Flow

1. Client sends request with base64url-encoded source URL
2. Generate cache key from URL + dimensions + format
3. Check if cached image exists in S3/local storage
4. If miss: fetch source → process → store → return URL
5. If hit: return cached URL immediately

### Cache Key Structure

```
{width}x{height}/{sha256_hash}.{format}
```

Example: `200xauto/8e9f59c3a565dab0.png`

## Project Structure

```
src/
├── main.rs          # Entry point, Lambda + local server
├── config.rs        # Environment configuration
├── fetch.rs         # HTTP client for source images
├── handlers/
│   └── mod.rs       # Request parsing, OutputFormat
├── processing/
│   └── mod.rs       # Image resize, format conversion
└── storage/
    ├── mod.rs       # Storage trait abstraction
    ├── cache.rs     # Cache key generation
    ├── s3.rs        # S3 storage backend
    └── local.rs     # Local filesystem backend
```

## Dependencies

- **[axum](https://github.com/tokio-rs/axum)** — Local HTTP server
- **[lambda_http](https://github.com/awslabs/aws-lambda-rust-runtime)** — AWS Lambda runtime
- **[image](https://github.com/image-rs/image)** — Image processing
- **[resvg](https://github.com/RazrFalcon/resvg)** — SVG rendering
- **[webp](https://github.com/nicksrandall/webp)** — WebP encoding

## License

MIT
