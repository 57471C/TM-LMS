use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tm_lms::video::{router, safe_filename, VideoConfig};
use tower::ServiceExt;

const CLIP: &[u8] = b"abcdefghijklmnopqrstuvwxyz";

struct Fixture {
    dir: PathBuf,
    app: axum::Router,
}

impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tm-lms-video-{}-{}",
            std::process::id(),
            uuid_ish()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("clip.mp4"), CLIP).unwrap();
        std::fs::write(dir.join("note.txt"), b"secret").unwrap();
        let app = router(VideoConfig {
            base_path: Arc::new(RwLock::new(dir.clone())),
        });
        Self { dir, app }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn uuid_ish() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    range: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(range) = range {
        builder = builder.header("range", range);
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, body)
}

#[test]
fn rejects_unsafe_names() {
    assert!(safe_filename("clip.mp4"));
    assert!(safe_filename("Sample_01.mp4"));
    assert!(!safe_filename(".."));
    assert!(!safe_filename("../secret.mp4"));
    assert!(!safe_filename("a/b.mp4"));
    assert!(!safe_filename("note.txt"));
    assert!(!safe_filename(".hidden.mp4"));
}

#[tokio::test]
async fn full_get_and_head() {
    let fixture = Fixture::new();
    let (status, headers, body) = send(&fixture.app, "GET", "/videos/clip.mp4", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, CLIP);
    assert_eq!(headers["accept-ranges"], "bytes");
    assert_eq!(headers["content-type"], "video/mp4");
    assert_eq!(headers["content-length"], CLIP.len().to_string());

    let (status, headers, body) = send(&fixture.app, "HEAD", "/videos/clip.mp4", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.is_empty());
    assert_eq!(headers["content-length"], CLIP.len().to_string());
    assert_eq!(headers["content-type"], "video/mp4");
}

#[tokio::test]
async fn partial_ranges() {
    let fixture = Fixture::new();
    let (status, headers, body) =
        send(&fixture.app, "GET", "/videos/clip.mp4", Some("bytes=0-3")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"abcd");
    assert_eq!(
        headers["content-range"],
        format!("bytes 0-3/{}", CLIP.len())
    );
    assert_eq!(headers["content-length"], "4");

    let (status, _, body) = send(&fixture.app, "GET", "/videos/clip.mp4", Some("bytes=4-")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, &CLIP[4..]);

    let (status, headers, body) =
        send(&fixture.app, "GET", "/videos/clip.mp4", Some("bytes=-4")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"wxyz");
    assert_eq!(
        headers["content-range"],
        format!("bytes 22-25/{}", CLIP.len())
    );

    let (status, _, body) = send(&fixture.app, "GET", "/videos/clip.mp4", Some("bytes=0-0")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, b"a");
}

#[tokio::test]
async fn unsatisfiable_missing_and_rejected() {
    let fixture = Fixture::new();
    let (status, headers, _) = send(
        &fixture.app,
        "GET",
        "/videos/clip.mp4",
        Some("bytes=100-200"),
    )
    .await;
    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(headers["content-range"], format!("bytes */{}", CLIP.len()));

    let (status, _, _) = send(&fixture.app, "GET", "/videos/missing.mp4", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = send(&fixture.app, "GET", "/videos/note.txt", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, body) =
        send(&fixture.app, "GET", "/videos/clip.mp4", Some("bytes=-1000")).await;
    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(body, CLIP);
}

#[tokio::test]
async fn rejects_directory_named_mp4() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.dir.join("folder.mp4")).unwrap();
    let (status, _, _) = send(&fixture.app, "GET", "/videos/folder.mp4", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
