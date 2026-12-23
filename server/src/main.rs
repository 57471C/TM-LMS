use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use axum::Router;
use tower_http::services::{ServeDir, ServeFile};

use tm_lms::db::Db;
use tm_lms::integrations::Integrations;
use tm_lms::routes::{app, AppState};

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

async fn run() -> anyhow::Result<()> {
    load_dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgresql://tm_lms@127.0.0.1:5433/tm_lms".to_string());
    let db = Db::connect(&database_url).await?;
    db.migrate().await?;

    let mut video_path = std::env::var("VIDEO_BASE_PATH").unwrap_or_default();
    if let Some(saved) = db.get_setting("video_base_path").await? {
        if !saved.trim().is_empty() {
            video_path = saved;
        }
    }
    let video_base = Arc::new(RwLock::new(PathBuf::from(video_path.trim())));
    let env_secret = std::env::var("SESSION_SECRET").ok();
    let session_secret = match env_secret.as_deref().map(str::trim) {
        Some(val) if !val.is_empty() && val != "dev-secret-change-me" => val.to_string(),
        _ => db.ensure_session_secret().await?,
    };
    let bind = std::env::var("BIND").unwrap_or_else(|_| "0.0.0.0:8081".to_string());
    tracing::info!(%bind, video_base = %video_base.read().unwrap_or_else(|err| err.into_inner()).display(), "tm-lms listening");

    let state = AppState {
        db,
        video_base,
        integrations: Integrations::from_env(),
        session_secret,
    };
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    axum::serve(listener, with_ui(app(state))).await?;
    Ok(())
}

fn with_ui(router: Router) -> Router {
    let build_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../build");
    let index = build_dir.join("index.html");
    if !index.is_file() {
        tracing::warn!(path = %index.display(), "UI build missing; only /api and /videos are served");
        return router;
    }
    router.fallback_service(ServeDir::new(&build_dir).not_found_service(ServeFile::new(index)))
}

fn load_dotenv() {
    let beside_manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.env");
    load_env_file(&beside_manifest);
    load_env_file(Path::new(".env"));
}

fn load_env_file(path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"');
        if std::env::var(key).is_err() {
            std::env::set_var(key, value);
        }
    }
}
