mod admin;
mod insights;
mod learner;
mod sync;

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use tower_http::trace::TraceLayer;

use crate::auth;
use crate::db::Db;
use crate::integrations::{
    IntegrationError, Integrations, StaffApi, DEFAULT_STAFF_API_BASE, DEFAULT_STAFF_ENDPOINT,
};
use crate::models::{AdminUser, Employee, NewException};
use crate::video;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub video_base: Arc<RwLock<PathBuf>>,
    pub integrations: Integrations,
    pub session_secret: String,
}

pub fn app(state: AppState) -> Router {
    let learner_routes = Router::new()
        .route("/api/staff/validate", post(learner::validate_staff))
        .route("/api/modules", get(learner::list_modules))
        .route("/api/modules/{id}/start", post(learner::start_module))
        .route("/api/modules/{id}/answer", post(learner::answer_gate))
        .route(
            "/api/modules/{id}/watched",
            post(learner::mark_module_watched),
        )
        .route("/api/modules/{id}/review", get(learner::review_module))
        .route("/api/modules/{id}/thumbnail", get(learner::module_thumbnail))
        .route("/api/progress", post(learner::save_progress))
        .route("/api/completions", post(learner::complete_module))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            reject_during_maintenance,
        ));

    let video_routes = video::router(video::VideoConfig {
        base_path: state.video_base.clone(),
    });

    Router::new()
        .route("/api/health", get(health))
        .merge(learner_routes)
        .route("/api/admin/login", post(admin::admin_login))
        .route("/api/admin/logout", post(admin::admin_logout))
        .route("/api/admin/me", get(admin::admin_me))
        .route(
            "/api/admin/me/password",
            post(admin::admin_change_own_password),
        )
        .route(
            "/api/admin/users",
            get(admin::admin_list_users).post(admin::admin_create_user),
        )
        .route(
            "/api/admin/users/{id}",
            put(admin::admin_update_user).delete(admin::admin_delete_user),
        )
        .route(
            "/api/admin/users/{id}/reset-password",
            post(admin::admin_reset_user_password),
        )
        .route("/api/admin/exceptions", get(admin::list_exceptions))
        .route(
            "/api/admin/exceptions/{id}/retry",
            post(admin::retry_exception),
        )
        .route("/api/admin/completions", get(admin::admin_completions))
        .route(
            "/api/admin/completions/{id}/pdf",
            get(admin::admin_completion_pdf),
        )
        .route(
            "/api/admin/completions/{id}/filehold",
            post(admin::admin_reupload_filehold),
        )
        .route(
            "/api/admin/modules",
            get(admin::admin_modules).post(admin::save_module),
        )
        .route("/api/admin/modules/{id}", get(admin::admin_module))
        .route(
            "/api/admin/modules/{id}/thumbnail",
            put(admin::put_module_thumbnail).delete(admin::delete_module_thumbnail),
        )
        .route(
            "/api/admin/modules/{id}/visible",
            post(admin::set_module_visible),
        )
        .route("/api/admin/insights/rollout", get(insights::rollout))
        .route(
            "/api/admin/insights/checkpoints",
            get(insights::checkpoints),
        )
        .route("/api/admin/staff", get(admin::admin_search_staff))
        .route("/api/admin/staff/lookup", post(admin::admin_lookup_staff))
        .route("/api/admin/swp/doc", post(admin::admin_lookup_swp_doc))
        .route("/api/admin/videos", get(admin::admin_videos))
        .route(
            "/api/admin/work-areas",
            get(admin::admin_work_areas)
                .post(admin::add_work_area)
                .delete(admin::delete_work_area),
        )
        .route(
            "/api/admin/settings",
            get(admin::get_settings).put(admin::put_settings),
        )
        .route("/api/admin/maintenance", post(admin::set_maintenance))
        .route("/api/admin/update", post(admin::admin_update))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
        .merge(video_routes)
}

pub(super) struct ApiError {
    pub(super) status: StatusCode,
    pub(super) message: String,
}

impl ApiError {
    pub(super) fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub(super) fn bad(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        tracing::error!("{err:#}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
    }
}

pub(super) fn is_unique(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<tokio_postgres::Error>()
            .and_then(|db| db.code().map(|code| code.code() == "23505"))
            .unwrap_or(false)
    })
}

async fn health(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "maintenance": maintenance_on(&state).await?,
    })))
}

pub(super) async fn maintenance_on(state: &AppState) -> Result<bool, ApiError> {
    Ok(state.db.get_setting("maintenance_mode").await?.as_deref() == Some("1"))
}

async fn reject_during_maintenance(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    match maintenance_on(&state).await {
        Ok(true) if !is_valid_admin(&state, req.headers()).await => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "System is under maintenance. Please try again shortly.",
        )
        .into_response(),
        Err(err) => err.into_response(),
        _ => next.run(req).await,
    }
}


#[derive(Deserialize)]
pub(super) struct StaffBody {
    pub(super) staff_id: String,
}


fn clean_staff_id(raw: &str) -> Result<String, ApiError> {
    let id = raw.trim();
    if id.is_empty() {
        return Err(ApiError::bad("Enter a StaffID"));
    }
    if id.len() > 64 {
        return Err(ApiError::bad("StaffID must be 64 characters or fewer"));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(ApiError::bad("StaffID has invalid characters"));
    }
    Ok(id.to_string())
}

pub(super) async fn record_exception(state: &AppState, staff_id: &str, kind: &str, message: String) {
    let row = NewException {
        staff_id: Some(staff_id.to_string()),
        module_id: None,
        completion_id: None,
        kind: kind.to_string(),
        message,
        detail: json!({}),
    };
    if let Err(err) = state.db.insert_exception(&row).await {
        tracing::error!(?err, "could not record exception");
    }
}

pub(super) async fn resolve_employee(
    state: &AppState,
    staff_id: &str,
    log_exceptions: bool,
) -> Result<Employee, ApiError> {
    match lookup_configured_staff(state, staff_id).await {
        Ok(Some(employee)) => {
            state
                .db
                .upsert_employee(&employee.staff_id, &employee.name, &employee.work_area)
                .await?;
            Ok(employee)
        }
        Ok(None) => Err(ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID")),
        Err(IntegrationError::NotConfigured) => state
            .db
            .get_employee(staff_id)
            .await?
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID")),
        Err(err) => {
            if log_exceptions {
                record_exception(state, staff_id, "staff_validation", err.to_string()).await;
            }
            if let Some(cached) = state.db.get_employee(staff_id).await? {
                Ok(cached)
            } else {
                let status = match err {
                    IntegrationError::Rejected(_) => StatusCode::BAD_GATEWAY,
                    _ => StatusCode::SERVICE_UNAVAILABLE,
                };
                Err(ApiError::new(status, "StaffID validation is unavailable"))
            }
        }
    }
}

pub(super) async fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<AdminUser, ApiError> {
    let Some(user_id) = auth::admin_user_id(headers, &state.session_secret) else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Admin login required",
        ));
    };
    let Some(record) = state.db.get_admin_user_by_id(user_id).await? else {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Admin login required",
        ));
    };
    if !record.user.active {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Admin login required",
        ));
    }
    Ok(record.user)
}

pub(super) async fn is_valid_admin(state: &AppState, headers: &HeaderMap) -> bool {
    require_admin(state, headers).await.is_ok()
}

pub(super) async fn configured_vision_api(state: &AppState) -> Result<StaffApi, IntegrationError> {
    let key = match state.db.get_setting("staff_api_key").await {
        Ok(Some(value)) if !value.is_empty() => value,
        Ok(_) => return Err(IntegrationError::NotConfigured),
        Err(err) => return Err(IntegrationError::Unavailable(err.to_string())),
    };
    let base = state
        .db
        .get_setting("staff_api_base")
        .await
        .map_err(|err| IntegrationError::Unavailable(err.to_string()))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_STAFF_API_BASE.to_string());
    let endpoint = state
        .db
        .get_setting("staff_api_endpoint")
        .await
        .map_err(|err| IntegrationError::Unavailable(err.to_string()))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_STAFF_ENDPOINT.to_string());
    Ok(StaffApi {
        base,
        endpoint,
        key,
    })
}

pub(super) async fn lookup_configured_staff(
    state: &AppState,
    staff_id: &str,
) -> Result<Option<crate::models::Employee>, IntegrationError> {
    let api = configured_vision_api(state).await?;
    state.integrations.lookup_staff(&api, staff_id).await
}

#[cfg(test)]
mod tests {
    use super::clean_staff_id;

    #[test]
    fn clean_staff_id_reports_length_limit() {
        let too_long = "A".repeat(65);
        let err = clean_staff_id(&too_long).err().expect("expected error");
        assert_eq!(err.message, "StaffID must be 64 characters or fewer");
        let empty = clean_staff_id("   ").err().expect("expected error");
        assert_eq!(empty.message, "Enter a StaffID");
        assert_eq!(
            clean_staff_id(&"A".repeat(64)).ok().expect("expected ok").len(),
            64
        );
    }
}
