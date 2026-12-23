//! MP4 byte-range streaming.
//!
//! `GET` and `HEAD /videos/{file}` serve one file from the configured base
//! folder. `{file}` is a single path segment whose name is restricted to a
//! safe `*.mp4`. Range requests answer `206` with `Content-Range`.
//! An unsatisfiable range answers `416`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::extract::{Path as AxumPath, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

#[derive(Debug, Clone, Serialize)]
pub struct VideoEntry {
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VideoListing {
    pub base_path: String,
    pub available: bool,
    pub error: Option<String>,
    pub videos: Vec<VideoEntry>,
    pub skipped_mp4s: Vec<String>,
}

pub async fn list_videos(base: &Path) -> VideoListing {
    let base_display = base.display().to_string();
    let Ok(mut dir) = tokio::fs::read_dir(base).await else {
        return VideoListing {
            base_path: base_display,
            available: false,
            error: Some("Video folder is not available".to_string()),
            videos: Vec::new(),
            skipped_mp4s: Vec::new(),
        };
    };

    let mut videos = Vec::new();
    let mut skipped_mp4s = Vec::new();
    while let Ok(Some(entry)) = dir.next_entry().await {
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            continue;
        };
        let Ok(meta) = tokio::fs::metadata(entry.path()).await else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if safe_filename(name) {
            videos.push(VideoEntry {
                filename: name.to_string(),
                size_bytes: meta.len(),
            });
        } else if name.to_ascii_lowercase().ends_with(".mp4") {
            skipped_mp4s.push(name.to_string());
        }
    }

    videos.sort_by(|a, b| {
        a.filename
            .to_ascii_lowercase()
            .cmp(&b.filename.to_ascii_lowercase())
            .then_with(|| a.filename.cmp(&b.filename))
    });
    skipped_mp4s.sort_by(|a, b| {
        a.to_ascii_lowercase()
            .cmp(&b.to_ascii_lowercase())
            .then_with(|| a.cmp(b))
    });

    VideoListing {
        base_path: base_display,
        available: true,
        error: None,
        videos,
        skipped_mp4s,
    }
}

#[derive(Clone)]
pub struct VideoConfig {
    pub base_path: Arc<RwLock<PathBuf>>,
}

pub fn router(config: VideoConfig) -> Router {
    Router::new()
        .route("/videos/{file}", get(handle).head(handle))
        .with_state(config)
}

pub fn safe_filename(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() < 5 || bytes.len() > 200 {
        return false;
    }
    if !name.to_ascii_lowercase().ends_with(".mp4") {
        return false;
    }
    if name.starts_with('.') {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'.' | b'_' | b'-'))
}

pub async fn stream_response(
    base: &Path,
    filename: &str,
    method: &Method,
    range_header: Option<&str>,
) -> Response {
    if !safe_filename(filename) {
        return (StatusCode::BAD_REQUEST, "Invalid video name").into_response();
    }
    let Ok(base_canon) = tokio::fs::canonicalize(base).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Video folder is not available",
        )
            .into_response();
    };
    let Ok(base_meta) = tokio::fs::metadata(&base_canon).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Video folder is not available",
        )
            .into_response();
    };
    if !base_meta.is_dir() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Video folder is not available",
        )
            .into_response();
    }
    let joined = base_canon.join(filename);
    let Ok(file_path) = tokio::fs::canonicalize(&joined).await else {
        return (StatusCode::NOT_FOUND, "Video not found").into_response();
    };
    if !file_path.starts_with(&base_canon) {
        return (StatusCode::BAD_REQUEST, "Invalid video name").into_response();
    }

    let Ok(meta) = tokio::fs::metadata(&file_path).await else {
        return (StatusCode::NOT_FOUND, "Video not found").into_response();
    };
    if !meta.is_file() {
        return (StatusCode::NOT_FOUND, "Video not found").into_response();
    }
    let total = meta.len();
    let is_head = method == Method::HEAD;

    let (status, start, end) = if let Some(range_header) = range_header {
        match parse_range(range_header, total) {
            Ok((start, end)) => (StatusCode::PARTIAL_CONTENT, start, end),
            Err(()) => return unsatisfiable(total),
        }
    } else if total == 0 {
        (StatusCode::OK, 0, 0)
    } else {
        (StatusCode::OK, 0, total - 1)
    };

    let length = if total == 0 && status == StatusCode::OK {
        0
    } else {
        end - start + 1
    };

    let body = if is_head || length == 0 {
        Body::empty()
    } else {
        match ranged_body(&file_path, start, length).await {
            Ok(body) => body,
            Err(err) => {
                tracing::error!(?err, "read video");
                return (StatusCode::INTERNAL_SERVER_ERROR, "Could not read video").into_response();
            }
        }
    };

    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::ACCEPT_RANGES,
        header::HeaderValue::from_static("bytes"),
    );
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("video/mp4"),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        header::HeaderValue::from_str(&length.to_string()).unwrap(),
    );
    if status == StatusCode::PARTIAL_CONTENT {
        headers.insert(
            header::CONTENT_RANGE,
            header::HeaderValue::from_str(&format!("bytes {start}-{end}/{total}")).unwrap(),
        );
    }
    response
}

fn unsatisfiable(total: u64) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
    let headers = response.headers_mut();
    headers.insert(
        header::ACCEPT_RANGES,
        header::HeaderValue::from_static("bytes"),
    );
    headers.insert(
        header::CONTENT_RANGE,
        header::HeaderValue::from_str(&format!("bytes */{total}")).unwrap(),
    );
    response
}

async fn ranged_body(path: &Path, start: u64, length: u64) -> std::io::Result<Body> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let reader = file.take(length);
    Ok(Body::from_stream(ReaderStream::new(reader)))
}

/// `bytes=start-end`, `bytes=start-`, or `bytes=-suffix`. Inclusive end.
/// Extra ranges after a comma are ignored. Empty file or inverted ranges fail.
fn parse_range(header: &str, total: u64) -> Result<(u64, u64), ()> {
    let spec = header.trim().strip_prefix("bytes=").ok_or(())?;
    let spec = spec.split(',').next().unwrap_or(spec).trim();
    if spec.is_empty() {
        return Err(());
    }
    if let Some(suffix) = spec.strip_prefix('-') {
        if total == 0 {
            return Err(());
        }
        let n: u64 = suffix.parse().map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        let n = n.min(total);
        return Ok((total - n, total - 1));
    }
    let (start_s, end_s) = spec.split_once('-').ok_or(())?;
    let start: u64 = start_s.parse().map_err(|_| ())?;
    if total == 0 || start >= total {
        return Err(());
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        let end: u64 = end_s.parse().map_err(|_| ())?;
        if end < start {
            return Err(());
        }
        end.min(total - 1)
    };
    Ok((start, end))
}

async fn handle(
    State(config): State<VideoConfig>,
    AxumPath(file): AxumPath<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let base = config
        .base_path
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    stream_response(&base, &file, &method, range.as_deref()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn list_videos_filters_and_sorts_mp4_files() {
        let dir = std::env::temp_dir().join(format!("tm-lms-video-test-{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&dir).await.unwrap();

        tokio::fs::write(dir.join("zebra.mp4"), b"12345")
            .await
            .unwrap();
        tokio::fs::write(dir.join("Alpha.MP4"), b"123").await.unwrap();
        tokio::fs::write(dir.join("has space.mp4"), b"12")
            .await
            .unwrap();
        tokio::fs::write(dir.join(".hidden.mp4"), b"1")
            .await
            .unwrap();
        tokio::fs::write(dir.join("notes.txt"), b"ignore")
            .await
            .unwrap();

        let listing = list_videos(&dir).await;
        let _ = tokio::fs::remove_dir_all(&dir).await;

        assert!(listing.available);
        assert!(listing.error.is_none());
        let names: Vec<&str> = listing.videos.iter().map(|v| v.filename.as_str()).collect();
        assert_eq!(names, vec!["Alpha.MP4", "zebra.mp4"]);
        assert_eq!(listing.videos[0].size_bytes, 3);
        assert_eq!(listing.videos[1].size_bytes, 5);
        assert_eq!(listing.skipped_mp4s, vec![".hidden.mp4", "has space.mp4"]);
    }
}
