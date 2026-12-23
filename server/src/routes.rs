use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::auth;
use crate::db::Db;
use crate::integrations::{
    build_swp_filehold_document, check_api_key, check_base_url, check_endpoint,
    check_filehold_folder_template, check_filehold_schema, IntegrationError, Integrations,
    StaffApi, DEFAULT_FILEHOLD_FOLDER, DEFAULT_FILEHOLD_SCHEMA, DEFAULT_STAFF_API_BASE,
    DEFAULT_STAFF_ENDPOINT,
};
use crate::models::*;
use crate::update::{self, UpdateReport};
use crate::video;

const ATTEMPTS_ALLOWED: i32 = 2;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub video_base: Arc<RwLock<PathBuf>>,
    pub integrations: Integrations,
    pub session_secret: String,
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/staff/validate", post(validate_staff))
        .route("/api/modules", get(list_modules))
        .route("/api/modules/{id}/start", post(start_module))
        .route("/api/modules/{id}/answer", post(answer_gate))
        .route("/api/modules/{id}/watched", post(mark_module_watched))
        .route("/api/modules/{id}/review", get(review_module))
        .route("/api/progress", post(save_progress))
        .route("/api/completions", post(complete_module))
        .route("/api/admin/login", post(admin_login))
        .route("/api/admin/logout", post(admin_logout))
        .route("/api/admin/me", get(admin_me))
        .route("/api/admin/me/password", post(admin_change_own_password))
        .route(
            "/api/admin/users",
            get(admin_list_users).post(admin_create_user),
        )
        .route(
            "/api/admin/users/{id}",
            put(admin_update_user).delete(admin_delete_user),
        )
        .route(
            "/api/admin/users/{id}/reset-password",
            post(admin_reset_user_password),
        )
        .route("/api/admin/exceptions", get(list_exceptions))
        .route("/api/admin/exceptions/{id}/retry", post(retry_exception))
        .route("/api/admin/completions", get(admin_completions))
        .route("/api/admin/completions/{id}/pdf", get(admin_completion_pdf))
        .route(
            "/api/admin/completions/{id}/filehold",
            post(admin_reupload_filehold),
        )
        .route("/api/admin/modules", get(admin_modules).post(save_module))
        .route("/api/admin/modules/{id}", get(admin_module))
        .route("/api/admin/modules/{id}/visible", post(set_module_visible))
        .route("/api/admin/staff", get(admin_search_staff))
        .route("/api/admin/staff/lookup", post(admin_lookup_staff))
        .route("/api/admin/swp/doc", post(admin_lookup_swp_doc))
        .route("/api/admin/videos", get(admin_videos))
        .route(
            "/api/admin/work-areas",
            get(admin_work_areas)
                .post(add_work_area)
                .delete(delete_work_area),
        )
        .route("/api/admin/settings", get(get_settings).put(put_settings))
        .route("/api/admin/maintenance", post(set_maintenance))
        .route("/api/admin/update", post(admin_update))
        .route("/videos/{file}", get(stream_video).head(stream_video))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn bad(message: impl Into<String>) -> Self {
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

fn is_unique(err: &anyhow::Error) -> bool {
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

async fn maintenance_on(state: &AppState) -> Result<bool, ApiError> {
    Ok(state.db.get_setting("maintenance_mode").await?.as_deref() == Some("1"))
}

#[derive(Deserialize)]
struct StaffBody {
    staff_id: String,
}

#[derive(Serialize)]
struct ValidateResponse {
    staff_id: String,
    name: String,
    work_area: String,
    completions: Vec<CompletionSummary>,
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

async fn record_exception(state: &AppState, staff_id: &str, kind: &str, message: String) {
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

async fn resolve_employee(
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

async fn validate_staff(
    State(state): State<AppState>,
    Json(body): Json<StaffBody>,
) -> Result<Json<ValidateResponse>, ApiError> {
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = resolve_employee(&state, &staff_id, true).await?;
    let completions = state.db.completions_for_staff(&employee.staff_id).await?;
    Ok(Json(ValidateResponse {
        staff_id: employee.staff_id,
        name: employee.name,
        work_area: employee.work_area,
        completions,
    }))
}

#[derive(Deserialize)]
struct StaffSearchQuery {
    q: Option<String>,
}

async fn admin_search_staff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StaffSearchQuery>,
) -> Result<Json<Vec<Employee>>, ApiError> {
    require_admin(&state, &headers).await?;
    let matches = state
        .db
        .search_employees(query.q.as_deref().unwrap_or(""), 20)
        .await?;
    Ok(Json(matches))
}

async fn admin_lookup_staff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<StaffBody>,
) -> Result<Json<Employee>, ApiError> {
    require_admin(&state, &headers).await?;
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = resolve_employee(&state, &staff_id, false).await?;
    Ok(Json(employee))
}

#[derive(Deserialize)]
struct DocLookupBody {
    doc_id: String,
}

async fn admin_lookup_swp_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DocLookupBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let doc_id = body.doc_id.trim();
    if doc_id.is_empty() {
        return Err(ApiError::bad("Enter a DocID"));
    }
    if doc_id.chars().count() > 120 {
        return Err(ApiError::bad("DocID must be 120 characters or fewer"));
    }
    let api = configured_vision_api(&state).await.map_err(|err| match err {
        IntegrationError::NotConfigured => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Vision API key is not configured",
        ),
        _ => ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "SWP lookup is unavailable"),
    })?;
    match state.integrations.lookup_swp_doc(&api, doc_id).await {
        Ok(Some(info)) => Ok(Json(json!({
            "doc_id": doc_id,
            "name": info.name,
            "lifetime_months": info.lifetime_months,
        }))),
        Ok(None) => Err(ApiError::new(StatusCode::NOT_FOUND, "Unknown DocID in SWP")),
        Err(IntegrationError::NotConfigured) => Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Vision API key is not configured",
        )),
        Err(IntegrationError::Rejected(msg)) => {
            let message = if msg.trim().is_empty() {
                "SWP lookup was rejected".to_string()
            } else {
                msg
            };
            Err(ApiError::new(StatusCode::BAD_GATEWAY, message))
        }
        Err(IntegrationError::Unavailable(_)) => Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "SWP lookup is unavailable",
        )),
    }
}

fn effective_sync_enabled(module_override: Option<bool>, global_enabled: bool) -> bool {
    module_override.unwrap_or(global_enabled)
}

async fn save_completion_to_swp(
    state: &AppState,
    staff_id: &str,
    doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
    module_override: Option<bool>,
) -> Result<(), IntegrationError> {
    let global_enabled = state
        .db
        .get_setting("swp_sync_enabled")
        .await
        .map_err(|err| IntegrationError::Unavailable(err.to_string()))?
        .as_deref()
        == Some("1");
    if !effective_sync_enabled(module_override, global_enabled) {
        return Err(IntegrationError::NotConfigured);
    }
    let Ok(numeric_doc_id) = doc_id.trim().parse::<i64>() else {
        return Err(IntegrationError::NotConfigured);
    };
    let api = configured_vision_api(state).await?;
    let completed_date = completed_at
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d")
        .to_string();
    state
        .integrations
        .save_swp_completion(&api, staff_id, numeric_doc_id, &completed_date, 2)
        .await
}

async fn upload_certificate_to_filehold(
    state: &AppState,
    employee: &Employee,
    module_title: &str,
    doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
    pdf: &[u8],
    module_override: Option<bool>,
) -> Result<String, (IntegrationError, Value)> {
    let global_enabled = state
        .db
        .get_setting("filehold_enabled")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .as_deref()
        != Some("0");
    if !effective_sync_enabled(module_override, global_enabled) {
        return Err((IntegrationError::NotConfigured, Value::Null));
    }
    let api = configured_vision_api(state)
        .await
        .map_err(|err| (err, Value::Null))?;
    let folder_template = state
        .db
        .get_setting("filehold_folder_path")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_FOLDER.to_string());
    let schema = state
        .db
        .get_setting("filehold_schema")
        .await
        .map_err(|err| (IntegrationError::Unavailable(err.to_string()), Value::Null))?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_SCHEMA.to_string());
    let archive_filename = certificate_filename(&employee.staff_id, module_title, doc_id, completed_at);
    let doc = build_swp_filehold_document(
        &folder_template,
        &schema,
        employee,
        module_title,
        doc_id,
        &archive_filename,
        completed_at,
    )
    .map_err(|err| (err, Value::Null))?;
    state
        .integrations
        .upload_filehold_document(&api, &doc, pdf)
        .await
        .map_err(|err| (err, doc.metadata_value))
}

#[derive(Deserialize)]
struct ModuleQuery {
    staff_id: String,
    work_area: Option<String>,
}

#[derive(Serialize)]
struct ModuleListResponse {
    staff_id: String,
    name: String,
    work_area: String,
    work_areas: Vec<String>,
    swp_sync_available: bool,
    modules: Vec<ModuleListItem>,
}

async fn list_modules(
    State(state): State<AppState>,
    Query(query): Query<ModuleQuery>,
) -> Result<Json<ModuleListResponse>, ApiError> {
    let staff_id = clean_staff_id(&query.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let filter = query
        .work_area
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "all");
    let mut modules = state
        .db
        .list_modules(&employee.staff_id, &employee.work_area, filter)
        .await?;
    let mut numeric_ids: Vec<i64> = modules
        .iter()
        .filter_map(|m| m.doc_id.trim().parse::<i64>().ok())
        .collect();
    numeric_ids.sort_unstable();
    numeric_ids.dedup();

    let mut swp_sync_available = false;
    if !numeric_ids.is_empty() {
        if let Ok(api) = configured_vision_api(&state).await {
            match state
                .integrations
                .list_employee_swp_status(&api, &employee.staff_id, &numeric_ids)
                .await
            {
                Ok(statuses) => {
                    swp_sync_available = true;
                    for item in &mut modules {
                        if let Ok(doc_num) = item.doc_id.trim().parse::<i64>() {
                            if let Some(found) = statuses.iter().find(|s| s.doc_id == doc_num) {
                                item.swp_status = Some(found.status.clone());
                                item.swp_last_completed = found.last_completed.clone();
                                item.swp_next_due = found.next_due.clone();
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!(
                        ?err,
                        staff_id = %employee.staff_id,
                        "SWP status lookup unavailable"
                    );
                }
            }
        }
    }

    let work_areas = state.db.work_areas_for(&employee.work_area).await?;
    Ok(Json(ModuleListResponse {
        staff_id: employee.staff_id,
        name: employee.name,
        work_area: employee.work_area,
        work_areas,
        swp_sync_available,
        modules,
    }))
}

#[derive(Deserialize)]
struct StartBody {
    staff_id: String,
    #[serde(default)]
    refresher: bool,
}

#[derive(Serialize)]
struct QuestionOut {
    id: Uuid,
    position: i32,
    prompt: String,
    choices: Vec<String>,
    select_count: usize,
}

#[derive(Serialize)]
struct SegmentOut {
    id: Uuid,
    position: i32,
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<QuestionOut>,
}

#[derive(Serialize)]
struct PlayState {
    module_id: Uuid,
    doc_id: String,
    title: String,
    video_url: String,
    can_seek: bool,
    cycle: i32,
    unlocked_segment: i32,
    position_seconds: f64,
    segment_results: Value,
    segments: Vec<SegmentOut>,
    has_completion: bool,
    cycle_completed: bool,
}

fn allowed_seconds(segments: &[SegmentFull], unlocked: i32) -> f64 {
    segments
        .iter()
        .find(|segment| segment.position == unlocked)
        .map(|segment| segment.gate_seconds)
        .unwrap_or(f64::MAX)
}

fn resolved_count(results: &Value) -> usize {
    results.as_object().map(|map| map.len()).unwrap_or(0)
}

fn module_ready_for_signoff(segments: &[SegmentFull], progress: &Progress) -> bool {
    if segments.is_empty() {
        progress.unlocked_segment >= 1
    } else {
        resolved_count(&progress.segment_results) >= segments.len()
    }
}

async fn load_visible_module(
    state: &AppState,
    id: Uuid,
    employee: &Employee,
    admin: bool,
) -> Result<(Module, Vec<SegmentFull>), ApiError> {
    let (module, segments) = state
        .db
        .module_detail(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Module not found"))?;
    if !module.visible && !admin {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "Module not found"));
    }
    let open_to_all = module.work_areas.is_empty() && module.staff_ids.is_empty();
    let matches_area = module
        .work_areas
        .iter()
        .any(|area| area.eq_ignore_ascii_case(&employee.work_area));
    let matches_staff = module
        .staff_ids
        .iter()
        .any(|id| id.eq_ignore_ascii_case(&employee.staff_id));
    if !admin && !open_to_all && !matches_area && !matches_staff {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "This module is not assigned to you",
        ));
    }
    Ok((module, segments))
}

async fn start_module(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<StartBody>,
) -> Result<Json<PlayState>, ApiError> {
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (module, segments) = load_visible_module(&state, id, &employee, admin).await?;
    let progress = if body.refresher {
        let existing = state.db.get_progress(&staff_id, id).await?;
        let finished = existing
            .as_ref()
            .map(|progress| module_ready_for_signoff(&segments, progress))
            .unwrap_or(false);
        let has_completion = state.db.has_completion(&staff_id, id).await?;
        if !finished && !has_completion {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "Finish the module before starting a refresher",
            ));
        }
        state.db.restart_cycle(&staff_id, id).await?
    } else {
        state.db.ensure_progress(&staff_id, id).await?
    };
    let has_completion = state.db.has_completion(&staff_id, id).await?;
    let cycle_completed = state
        .db
        .has_completion_for_cycle(&staff_id, id, progress.cycle)
        .await?;
    Ok(Json(play_state(
        module,
        segments,
        progress,
        has_completion,
        cycle_completed,
        admin,
    )))
}

fn play_state(
    module: Module,
    segments: Vec<SegmentFull>,
    progress: Progress,
    has_completion: bool,
    cycle_completed: bool,
    can_seek: bool,
) -> PlayState {
    let mut position = progress.position_seconds;
    if !can_seek {
        let allowed = allowed_seconds(&segments, progress.unlocked_segment);
        if position > allowed {
            position = allowed;
        }
    }
    let segments_out = segments
        .iter()
        .map(|segment| SegmentOut {
            id: segment.id,
            position: segment.position,
            title: segment.title.clone(),
            start_seconds: segment.start_seconds,
            gate_seconds: segment.gate_seconds,
            questions: segment
                .questions
                .iter()
                .map(|question| QuestionOut {
                    id: question.id,
                    position: question.position,
                    prompt: question.prompt.clone(),
                    choices: question.choices.clone(),
                    select_count: normalize_indices(question.correct_indices.clone())
                        .len()
                        .max(1),
                })
                .collect(),
        })
        .collect();
    PlayState {
        module_id: module.id,
        doc_id: module.doc_id,
        title: module.title,
        video_url: format!("/videos/{}", module.video_filename),
        can_seek,
        cycle: progress.cycle,
        unlocked_segment: progress.unlocked_segment,
        position_seconds: position,
        segment_results: progress.segment_results,
        segments: segments_out,
        has_completion,
        cycle_completed,
    }
}

#[derive(Deserialize)]
struct AnswerBody {
    staff_id: String,
    segment_id: Uuid,
    answers: Vec<ChoiceBody>,
}

#[derive(Deserialize)]
struct ChoiceBody {
    question_id: Uuid,
    #[serde(default)]
    choice_indices: Option<Vec<i32>>,
    #[serde(default)]
    choice_index: Option<i32>,
}

fn normalize_indices(mut raw: Vec<i32>) -> Vec<i32> {
    raw.sort_unstable();
    raw.dedup();
    raw
}

fn submitted_indices(answer: &ChoiceBody) -> Vec<i32> {
    let raw = match (&answer.choice_indices, answer.choice_index) {
        (Some(indices), _) => indices
            .iter()
            .copied()
            .filter(|idx| *idx >= 0)
            .collect(),
        (None, Some(idx)) if idx >= 0 => vec![idx],
        _ => Vec::new(),
    };
    normalize_indices(raw)
}

#[derive(Serialize)]
struct AnswerResponse {
    passed: bool,
    attempt_number: i32,
    attempts_allowed: i32,
    action: &'static str,
    restart_at_seconds: f64,
    segment_result: Option<&'static str>,
    unlocked_segment: i32,
}

async fn answer_gate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<AnswerBody>,
) -> Result<Json<AnswerResponse>, ApiError> {
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (_module, segments) = load_visible_module(&state, id, &employee, admin).await?;
    let progress = state
        .db
        .get_progress(&staff_id, id)
        .await?
        .ok_or_else(|| ApiError::bad("Start the module first"))?;
    let segment = segments
        .iter()
        .find(|segment| segment.id == body.segment_id)
        .ok_or_else(|| ApiError::bad("Unknown gate"))?;
    if segment.position != progress.unlocked_segment {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "That gate is not active",
        ));
    }
    if progress
        .segment_results
        .get(segment.position.to_string())
        .is_some()
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "That gate is already decided",
        ));
    }
    let used = state
        .db
        .attempt_count(&staff_id, segment.id, progress.cycle)
        .await?;
    if used >= ATTEMPTS_ALLOWED {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "No tries left for this gate",
        ));
    }
    let mut passed = true;
    let mut stored = Vec::new();
    for question in &segment.questions {
        let chosen = body
            .answers
            .iter()
            .find(|answer| answer.question_id == question.id)
            .map(submitted_indices)
            .unwrap_or_default();
        let expected = normalize_indices(question.correct_indices.clone());
        if chosen != expected {
            passed = false;
        }
        stored.push(json!({
            "question_id": question.id,
            "chosen_indices": chosen,
        }));
    }
    if segment.questions.is_empty() {
        passed = true;
    }
    let attempt_number = used + 1;
    let answers = Value::Array(stored);
    state
        .db
        .insert_attempt(
            &staff_id,
            segment.id,
            progress.cycle,
            attempt_number,
            passed,
            &answers,
        )
        .await?;

    if passed {
        let unlocked = segment.position + 1;
        state
            .db
            .mark_segment(&staff_id, id, segment.position, "tick", unlocked)
            .await?;
        return Ok(Json(AnswerResponse {
            passed: true,
            attempt_number,
            attempts_allowed: ATTEMPTS_ALLOWED,
            action: "continue",
            restart_at_seconds: segment.start_seconds,
            segment_result: Some("tick"),
            unlocked_segment: unlocked,
        }));
    }
    if attempt_number < ATTEMPTS_ALLOWED {
        return Ok(Json(AnswerResponse {
            passed: false,
            attempt_number,
            attempts_allowed: ATTEMPTS_ALLOWED,
            action: "restart",
            restart_at_seconds: segment.start_seconds,
            segment_result: None,
            unlocked_segment: progress.unlocked_segment,
        }));
    }
    let unlocked = segment.position + 1;
    state
        .db
        .mark_segment(&staff_id, id, segment.position, "cross", unlocked)
        .await?;
    Ok(Json(AnswerResponse {
        passed: false,
        attempt_number,
        attempts_allowed: ATTEMPTS_ALLOWED,
        action: "continue",
        restart_at_seconds: segment.start_seconds,
        segment_result: Some("cross"),
        unlocked_segment: unlocked,
    }))
}

#[derive(Deserialize)]
struct WatchedBody {
    staff_id: String,
}

async fn mark_module_watched(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<WatchedBody>,
) -> Result<Json<Value>, ApiError> {
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (_module, segments) = load_visible_module(&state, id, &employee, admin).await?;
    if !segments.is_empty() {
        return Err(ApiError::bad("This module uses quiz checkpoints"));
    }
    state.db.ensure_progress(&staff_id, id).await?;
    state.db.mark_watched(&staff_id, id).await?;
    Ok(Json(json!({ "unlocked_segment": 1 })))
}

#[derive(Deserialize)]
struct StaffQuery {
    staff_id: String,
}

#[derive(Serialize)]
struct ReviewQuestion {
    prompt: String,
    choices: Vec<String>,
    chosen_indices: Vec<i32>,
    correct_indices: Vec<i32>,
}

#[derive(Serialize)]
struct ReviewSegment {
    title: String,
    result: String,
    questions: Vec<ReviewQuestion>,
}

#[derive(Serialize)]
struct ReviewResponse {
    module_id: Uuid,
    doc_id: String,
    title: String,
    staff_id: String,
    staff_name: String,
    work_area: String,
    segments: Vec<ReviewSegment>,
}

fn chosen_indices_from(answers: &Value, question_id: Uuid) -> Vec<i32> {
    let Some(items) = answers.as_array() else {
        return Vec::new();
    };
    let needle = question_id.to_string();
    for item in items {
        if item.get("question_id").and_then(Value::as_str) == Some(needle.as_str()) {
            if let Some(arr) = item.get("chosen_indices").and_then(Value::as_array) {
                let raw = arr
                    .iter()
                    .filter_map(Value::as_i64)
                    .filter(|idx| *idx >= 0)
                    .filter_map(|idx| i32::try_from(idx).ok())
                    .collect();
                return normalize_indices(raw);
            }
            if let Some(idx) = item.get("chosen_index").and_then(Value::as_i64) {
                if idx >= 0 {
                    if let Ok(idx) = i32::try_from(idx) {
                        return vec![idx];
                    }
                }
            }
            return Vec::new();
        }
    }
    Vec::new()
}

async fn review_module(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Query(query): Query<StaffQuery>,
) -> Result<Json<ReviewResponse>, ApiError> {
    let staff_id = clean_staff_id(&query.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (module, segments) = load_visible_module(&state, id, &employee, admin).await?;
    let progress = state
        .db
        .get_progress(&staff_id, id)
        .await?
        .ok_or_else(|| ApiError::bad("Start the module first"))?;
    if !module_ready_for_signoff(&segments, &progress) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            if segments.is_empty() {
                "Watch the video to the end before sign-off"
            } else {
                "Finish every gate before sign-off"
            },
        ));
    }
    if state
        .db
        .has_completion_for_cycle(&staff_id, id, progress.cycle)
        .await?
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "This attempt has already been signed off. Start a refresher to complete it again.",
        ));
    }
    let ids: Vec<Uuid> = segments.iter().map(|segment| segment.id).collect();
    let attempts = state
        .db
        .latest_attempts(&staff_id, progress.cycle, &ids)
        .await?;
    let segments_out = segments
        .iter()
        .map(|segment| {
            let result = progress
                .segment_results
                .get(segment.position.to_string())
                .and_then(Value::as_str)
                .unwrap_or("cross")
                .to_string();
            let answers = attempts
                .iter()
                .find(|attempt| attempt.segment_id == segment.id)
                .map(|attempt| attempt.answers.clone())
                .unwrap_or(Value::Array(Vec::new()));
            ReviewSegment {
                title: segment.title.clone(),
                result,
                questions: segment
                    .questions
                    .iter()
                    .map(|question| ReviewQuestion {
                        prompt: question.prompt.clone(),
                        choices: question.choices.clone(),
                        chosen_indices: chosen_indices_from(&answers, question.id),
                        correct_indices: normalize_indices(question.correct_indices.clone()),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(Json(ReviewResponse {
        module_id: module.id,
        doc_id: module.doc_id,
        title: module.title,
        staff_id: employee.staff_id,
        staff_name: employee.name,
        work_area: employee.work_area,
        segments: segments_out,
    }))
}

#[derive(Deserialize)]
struct ProgressBody {
    staff_id: String,
    module_id: Uuid,
    position_seconds: f64,
}

#[derive(Serialize)]
struct ProgressResponse {
    position_seconds: f64,
}

async fn save_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ProgressBody>,
) -> Result<Json<ProgressResponse>, ApiError> {
    let staff_id = clean_staff_id(&body.staff_id)?;
    if !body.position_seconds.is_finite() || body.position_seconds < 0.0 {
        return Err(ApiError::bad("Invalid position"));
    }
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let progress = state
        .db
        .get_progress(&staff_id, body.module_id)
        .await?
        .ok_or_else(|| ApiError::bad("Start the module first"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (_module, segments) = load_visible_module(&state, body.module_id, &employee, admin).await?;
    let mut position = body.position_seconds;
    if !admin {
        let allowed = allowed_seconds(&segments, progress.unlocked_segment);
        if position > allowed {
            position = allowed;
        }
    }
    state
        .db
        .save_position(&staff_id, body.module_id, position)
        .await?;
    Ok(Json(ProgressResponse {
        position_seconds: position,
    }))
}

#[derive(Deserialize)]
struct CompletionBody {
    staff_id: String,
    module_id: Uuid,
    confirmed: bool,
    signature_png_base64: String,
    pdf_base64: String,
}

#[derive(Serialize)]
struct ExceptionBrief {
    id: Uuid,
    kind: String,
    message: String,
}

#[derive(Serialize)]
struct CompletionResponse {
    completion_id: Uuid,
    completed_at: chrono::DateTime<chrono::Utc>,
    swp_status: String,
    filehold_status: String,
    exceptions: Vec<ExceptionBrief>,
}

fn decode_payload(input: &str) -> Result<Vec<u8>, ApiError> {
    let data = input.split_once(',').map(|(_, rest)| rest).unwrap_or(input);
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .or_else(|_| {
            base64::engine::general_purpose::STANDARD.decode(data.trim().replace('\n', ""))
        })
        .map_err(|_| ApiError::bad("Could not read the attached file"))
}

fn certificate_filename(
    staff_id: &str,
    title: &str,
    fallback_doc_id: &str,
    completed_at: chrono::DateTime<chrono::Utc>,
) -> String {
    let safe_title = sanitize_certificate_title(title, fallback_doc_id);
    let yyyymmdd = completed_at.with_timezone(&chrono::Local).format("%Y%m%d");
    format!("{staff_id}-{safe_title}-{yyyymmdd}.pdf")
}

fn sanitize_certificate_title(title: &str, fallback_doc_id: &str) -> String {
    let mut replaced = String::with_capacity(title.len());
    for ch in title.chars() {
        if ch.is_control() {
            continue;
        }
        if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            replaced.push('-');
        } else {
            replaced.push(ch);
        }
    }
    let mut collapsed = String::with_capacity(replaced.len());
    let mut in_space = false;
    for ch in replaced.chars() {
        if ch.is_whitespace() {
            if !in_space {
                collapsed.push(' ');
                in_space = true;
            }
        } else {
            collapsed.push(ch);
            in_space = false;
        }
    }
    let mut safe = collapsed.trim().to_string();
    loop {
        let next = safe.trim_end_matches('.').trim().to_string();
        if next.len() == safe.len() {
            break;
        }
        safe = next;
    }
    if !safe.is_empty() {
        return safe;
    }
    let fallback = fallback_doc_id.trim();
    if fallback.is_empty() {
        "module".to_string()
    } else {
        fallback.to_string()
    }
}

async fn complete_module(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CompletionBody>,
) -> Result<Json<CompletionResponse>, ApiError> {
    if !body.confirmed {
        return Err(ApiError::bad("Confirm the record before submitting"));
    }
    let staff_id = clean_staff_id(&body.staff_id)?;
    let employee = state
        .db
        .get_employee(&staff_id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Unknown StaffID"))?;
    let admin = is_valid_admin(&state, &headers).await;
    let (module, segments) = load_visible_module(&state, body.module_id, &employee, admin).await?;
    let progress = state
        .db
        .get_progress(&staff_id, module.id)
        .await?
        .ok_or_else(|| ApiError::bad("Start the module first"))?;
    if !module_ready_for_signoff(&segments, &progress) {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            if segments.is_empty() {
                "Watch the video to the end before sign-off"
            } else {
                "Finish every gate before sign-off"
            },
        ));
    }
    if state
        .db
        .has_completion_for_cycle(&staff_id, module.id, progress.cycle)
        .await?
    {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "This attempt has already been signed off. Start a refresher to complete it again.",
        ));
    }
    let signature = decode_payload(&body.signature_png_base64)?;
    let pdf = decode_payload(&body.pdf_base64)?;
    if signature.len() < 32 || !signature.starts_with(b"\x89PNG") {
        return Err(ApiError::bad("Draw a signature"));
    }
    if signature.len() > 1_500_000 {
        return Err(ApiError::bad("Signature is too large"));
    }
    if pdf.len() < 32 || !pdf.starts_with(b"%PDF") {
        return Err(ApiError::bad("Certificate PDF was not valid"));
    }
    if pdf.len() > 12_000_000 {
        return Err(ApiError::bad("Certificate PDF is too large"));
    }
    let record = match state
        .db
        .insert_completion(&NewCompletion {
            staff_id: staff_id.clone(),
            module_id: module.id,
            doc_id: module.doc_id.clone(),
            cycle: progress.cycle,
            segment_results: progress.segment_results.clone(),
            signature_png: signature,
            pdf: pdf.clone(),
        })
        .await
    {
        Ok(record) => record,
        Err(err) if is_unique(&err) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "This attempt has already been signed off. Start a refresher to complete it again.",
            ));
        }
        Err(err) => return Err(err.into()),
    };

    let mut swp_status = "skipped".to_string();
    let mut filehold_status = "skipped".to_string();
    let mut filehold_id = None;
    let mut exceptions = Vec::new();

    match save_completion_to_swp(
        &state,
        &staff_id,
        &module.doc_id,
        record.completed_at,
        module.swp_sync_enabled,
    )
    .await
    {
        Ok(()) => swp_status = "ok".to_string(),
        Err(IntegrationError::NotConfigured) => {}
        Err(err) => {
            swp_status = "failed".to_string();
            let message = err.to_string();
            let id = state
                .db
                .insert_exception(&NewException {
                    staff_id: Some(staff_id.clone()),
                    module_id: Some(module.id),
                    completion_id: Some(record.id),
                    kind: "swp_update".into(),
                    message: message.clone(),
                    detail: json!({ "doc_id": module.doc_id, "status": 2 }),
                })
                .await?;
            exceptions.push(ExceptionBrief {
                id,
                kind: "swp_update".into(),
                message,
            });
        }
    }

    match upload_certificate_to_filehold(
        &state,
        &employee,
        &module.title,
        &module.doc_id,
        record.completed_at,
        &pdf,
        module.filehold_enabled,
    )
    .await
    {
        Ok(id) => {
            filehold_status = "ok".to_string();
            filehold_id = Some(id);
        }
        Err((IntegrationError::NotConfigured, _)) => {}
        Err((err, metadata)) => {
            filehold_status = "failed".to_string();
            let message = err.to_string();
            let id = state
                .db
                .insert_exception(&NewException {
                    staff_id: Some(staff_id.clone()),
                    module_id: Some(module.id),
                    completion_id: Some(record.id),
                    kind: "filehold_upload".into(),
                    message: message.clone(),
                    detail: metadata,
                })
                .await?;
            exceptions.push(ExceptionBrief {
                id,
                kind: "filehold_upload".into(),
                message,
            });
        }
    }
    state
        .db
        .update_completion_status(
            record.id,
            &swp_status,
            &filehold_status,
            filehold_id.as_deref(),
        )
        .await?;
    Ok(Json(CompletionResponse {
        completion_id: record.id,
        completed_at: record.completed_at,
        swp_status,
        filehold_status,
        exceptions,
    }))
}

#[derive(Deserialize)]
struct LoginBody {
    username: String,
    password: String,
}

async fn admin_login(State(state): State<AppState>, Json(body): Json<LoginBody>) -> Response {
    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return ApiError::new(StatusCode::UNAUTHORIZED, "Wrong admin login").into_response();
    }
    let record = match state.db.get_admin_user_by_username(username).await {
        Ok(Some(record)) => record,
        Ok(None) => {
            return ApiError::new(StatusCode::UNAUTHORIZED, "Wrong admin login").into_response();
        }
        Err(err) => return ApiError::from(err).into_response(),
    };
    if !record.user.active || !auth::verify_password(&body.password, &record.password_hash) {
        return ApiError::new(StatusCode::UNAUTHORIZED, "Wrong admin login").into_response();
    }
    let token = auth::issue_token(&state.session_secret, record.user.id, 60 * 60 * 12);
    let cookie = auth::set_cookie_header(&token, 60 * 60 * 12);
    (
        [(header::SET_COOKIE, cookie)],
        Json(json!({
            "ok": true,
            "user": {
                "id": record.user.id,
                "username": record.user.username,
            }
        })),
    )
        .into_response()
}

async fn admin_logout() -> Response {
    (
        [(header::SET_COOKIE, auth::set_cookie_header("", 0))],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

async fn require_admin(state: &AppState, headers: &HeaderMap) -> Result<AdminUser, ApiError> {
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

async fn is_valid_admin(state: &AppState, headers: &HeaderMap) -> bool {
    require_admin(state, headers).await.is_ok()
}

async fn admin_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let user = require_admin(&state, &headers).await?;
    Ok(Json(json!({
        "ok": true,
        "id": user.id,
        "username": user.username,
    })))
}

fn clean_admin_username(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ApiError::bad("Enter a username"));
    }
    if name.chars().count() > 64 {
        return Err(ApiError::bad("Username must be 64 characters or fewer"));
    }
    if name.chars().any(|ch| ch.is_control()) {
        return Err(ApiError::bad("Username has invalid characters"));
    }
    Ok(name.to_string())
}

fn clean_admin_password(raw: &str) -> Result<&str, ApiError> {
    if raw.chars().count() < 6 {
        return Err(ApiError::bad("Password must be at least 6 characters"));
    }
    if raw.chars().count() > 200 {
        return Err(ApiError::bad("Password must be 200 characters or fewer"));
    }
    if raw.chars().any(|ch| ch.is_control()) {
        return Err(ApiError::bad("Password has invalid characters"));
    }
    Ok(raw)
}

async fn admin_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AdminUser>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_admin_users().await?))
}

#[derive(Deserialize)]
struct CreateAdminUserBody {
    username: String,
    password: Option<String>,
}

async fn admin_create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateAdminUserBody>,
) -> Result<Json<AdminUser>, ApiError> {
    require_admin(&state, &headers).await?;
    let username = clean_admin_username(&body.username)?;
    let password = match body.password.as_deref() {
        Some(raw) if !raw.is_empty() => clean_admin_password(raw)?,
        _ => auth::DEFAULT_ADMIN_PASSWORD,
    };
    let hash = auth::hash_password(password);
    match state.db.create_admin_user(&username, &hash).await {
        Ok(user) => Ok(Json(user)),
        Err(err) if is_unique(&err) => Err(ApiError::new(
            StatusCode::CONFLICT,
            "An operator with that username already exists",
        )),
        Err(err) => Err(err.into()),
    }
}

#[derive(Deserialize)]
struct UpdateAdminUserBody {
    username: Option<String>,
    active: Option<bool>,
    password: Option<String>,
}

async fn admin_update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateAdminUserBody>,
) -> Result<Json<AdminUser>, ApiError> {
    let current = require_admin(&state, &headers).await?;
    let existing = state
        .db
        .get_admin_user_by_id(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Admin user not found"))?;
    let username = match body.username.as_deref() {
        Some(raw) => clean_admin_username(raw)?,
        None => existing.user.username.clone(),
    };
    let active = body.active.unwrap_or(existing.user.active);
    if current.id == id && !active {
        return Err(ApiError::bad("You cannot disable your own account"));
    }
    let password_hash = match body.password.as_deref() {
        Some(raw) if !raw.is_empty() => Some(auth::hash_password(clean_admin_password(raw)?)),
        _ => None,
    };
    match state
        .db
        .update_admin_user(id, &username, active, password_hash.as_deref())
        .await
    {
        Ok(Some(user)) => Ok(Json(user)),
        Ok(None) => Err(ApiError::new(StatusCode::NOT_FOUND, "Admin user not found")),
        Err(err) if is_unique(&err) => Err(ApiError::new(
            StatusCode::CONFLICT,
            "An operator with that username already exists",
        )),
        Err(err) => Err(err.into()),
    }
}

async fn admin_reset_user_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let hash = auth::hash_password(auth::DEFAULT_ADMIN_PASSWORD);
    if !state.db.set_admin_password(id, &hash).await? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "Admin user not found"));
    }
    Ok(Json(json!({
        "ok": true,
        "default_password": auth::DEFAULT_ADMIN_PASSWORD,
    })))
}

async fn admin_delete_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let current = require_admin(&state, &headers).await?;
    if current.id == id {
        return Err(ApiError::bad("You cannot delete your own account"));
    }
    if !state.db.delete_admin_user(id).await? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "Admin user not found"));
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct ChangeOwnPasswordBody {
    current_password: String,
    new_password: String,
}

async fn admin_change_own_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ChangeOwnPasswordBody>,
) -> Result<Json<Value>, ApiError> {
    let current = require_admin(&state, &headers).await?;
    let record = state
        .db
        .get_admin_user_by_id(current.id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Admin user not found"))?;
    if !auth::verify_password(&body.current_password, &record.password_hash) {
        return Err(ApiError::bad("Current password is incorrect"));
    }
    let new_password = clean_admin_password(&body.new_password)?;
    let hash = auth::hash_password(new_password);
    state.db.set_admin_password(current.id, &hash).await?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_exceptions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExceptionRow>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_exceptions().await?))
}

#[derive(Deserialize)]
struct AdminCompletionsQuery {
    q: Option<String>,
    work_area: Option<String>,
    module_id: Option<Uuid>,
}

async fn admin_completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminCompletionsQuery>,
) -> Result<Json<Vec<AdminCompletionRow>>, ApiError> {
    require_admin(&state, &headers).await?;
    let rows = state
        .db
        .admin_list_completions(
            query.q.as_deref(),
            query.work_area.as_deref(),
            query.module_id,
            200,
        )
        .await?;
    Ok(Json(rows))
}

fn content_disposition_filename(filename: &str) -> String {
    let cleaned: String = filename
        .chars()
        .filter(|ch| !ch.is_control() && *ch != '"' && *ch != '\\')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "certificate.pdf".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn admin_completion_pdf(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    require_admin(&state, &headers).await?;
    let completion = state
        .db
        .get_completion(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Completion record not found"))?;
    let module_title = state
        .db
        .module_detail(completion.module_id)
        .await?
        .map(|(module, _)| module.title)
        .unwrap_or_else(|| completion.doc_id.clone());
    let raw_name = certificate_filename(
        &completion.staff_id,
        &module_title,
        &completion.doc_id,
        completion.completed_at,
    );
    let safe_name = content_disposition_filename(&raw_name);
    let disposition = format!("attachment; filename=\"{safe_name}\"");
    let mut response = Response::new(axum::body::Body::from(completion.pdf));
    *response.status_mut() = StatusCode::OK;
    let res_headers = response.headers_mut();
    res_headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/pdf"),
    );
    res_headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    if let Ok(value) = header::HeaderValue::from_str(&disposition) {
        res_headers.insert(header::CONTENT_DISPOSITION, value);
    } else {
        res_headers.insert(
            header::CONTENT_DISPOSITION,
            header::HeaderValue::from_static("attachment; filename=\"certificate.pdf\""),
        );
    }
    Ok(response)
}

async fn admin_reupload_filehold(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let completion = state
        .db
        .get_completion(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Completion record not found"))?;
    let (module_title, filehold_override) = match state.db.module_detail(completion.module_id).await?
    {
        Some((module, _)) => (module.title, module.filehold_enabled),
        None => (completion.doc_id.clone(), None),
    };
    let employee = state
        .db
        .get_employee(&completion.staff_id)
        .await?
        .unwrap_or_else(|| Employee {
            staff_id: completion.staff_id.clone(),
            name: String::new(),
            work_area: String::new(),
        });
    match upload_certificate_to_filehold(
        &state,
        &employee,
        &module_title,
        &completion.doc_id,
        completion.completed_at,
        &completion.pdf,
        filehold_override,
    )
    .await
    {
        Ok(filehold_id) => {
            state
                .db
                .set_filehold_status(completion.id, "ok", Some(&filehold_id))
                .await?;
            Ok(Json(json!({ "ok": true, "filehold_id": filehold_id })))
        }
        Err((IntegrationError::NotConfigured, _)) => {
            if filehold_override == Some(false) {
                Err(ApiError::bad("FileHold upload is disabled for this module"))
            } else {
                Err(ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "FileHold upload is paused or Vision API key is not configured",
                ))
            }
        }
        Err((err, _)) => Err(ApiError::new(StatusCode::BAD_GATEWAY, err.to_string())),
    }
}

async fn retry_exception(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let exception = state
        .db
        .get_exception(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Exception not found"))?;
    if exception.resolved_at.is_some() {
        return Ok(Json(json!({ "ok": true, "resolved": true })));
    }
    let completion_id = exception
        .completion_id
        .ok_or_else(|| ApiError::bad("This exception has no completion to retry"))?;
    let completion = state
        .db
        .get_completion(completion_id)
        .await?
        .ok_or_else(|| ApiError::bad("Completion record is missing"))?;
    let module_detail = state.db.module_detail(completion.module_id).await?;
    let swp_override = module_detail
        .as_ref()
        .and_then(|(module, _)| module.swp_sync_enabled);
    let filehold_override = module_detail
        .as_ref()
        .and_then(|(module, _)| module.filehold_enabled);
    let result = match exception.kind.as_str() {
        "swp_update" => save_completion_to_swp(
            &state,
            &completion.staff_id,
            &completion.doc_id,
            completion.completed_at,
            swp_override,
        )
        .await
        .map(|_| None),
        "filehold_upload" => {
            let module_title = match &module_detail {
                Some((module, _)) => module.title.clone(),
                None => exception
                    .detail
                    .get("Document Description")
                    .or_else(|| exception.detail.get("ModuleTitle"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|title| !title.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| completion.doc_id.clone()),
            };
            let employee = state
                .db
                .get_employee(&completion.staff_id)
                .await?
                .unwrap_or_else(|| Employee {
                    staff_id: completion.staff_id.clone(),
                    name: String::new(),
                    work_area: String::new(),
                });
            upload_certificate_to_filehold(
                &state,
                &employee,
                &module_title,
                &completion.doc_id,
                completion.completed_at,
                &completion.pdf,
                filehold_override,
            )
            .await
            .map(Some)
            .map_err(|(err, _)| err)
        }
        _ => return Err(ApiError::bad("This exception cannot be retried")),
    };
    match result {
        Ok(filehold_id) => {
            if exception.kind == "swp_update" {
                state.db.set_swp_status(completion.id, "ok").await?;
            } else {
                state
                    .db
                    .set_filehold_status(completion.id, "ok", filehold_id.as_deref())
                    .await?;
            }
            state.db.resolve_exception(id).await?;
            Ok(Json(json!({ "ok": true, "resolved": true })))
        }
        Err(IntegrationError::NotConfigured) => match exception.kind.as_str() {
            "swp_update" if swp_override == Some(false) => {
                Err(ApiError::bad("SWP write-back is disabled for this module"))
            }
            "filehold_upload" if filehold_override == Some(false) => {
                Err(ApiError::bad("FileHold upload is disabled for this module"))
            }
            "swp_update" if completion.doc_id.trim().parse::<i64>().is_err() => {
                Err(ApiError::bad("SWP write-back requires a numeric DocID"))
            }
            "swp_update" => Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "SWP write-back is paused or Vision API key is not configured",
            )),
            "filehold_upload" => Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FileHold upload is paused or Vision API key is not configured",
            )),
            _ => Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "That system is not configured",
            )),
        },
        Err(err) => {
            state.db.touch_exception(id, &err.to_string()).await?;
            Err(ApiError::new(StatusCode::BAD_GATEWAY, err.to_string()))
        }
    }
}

async fn admin_modules(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Module>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.admin_list_modules().await?))
}

#[derive(Serialize)]
struct AdminQuestion {
    prompt: String,
    choices: Vec<String>,
    correct_indices: Vec<i32>,
}

#[derive(Serialize)]
struct AdminSegment {
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<AdminQuestion>,
}

#[derive(Serialize)]
struct AdminModuleDetail {
    id: Uuid,
    doc_id: String,
    title: String,
    work_areas: Vec<String>,
    staff_ids: Vec<String>,
    staff_members: Vec<Employee>,
    lifetime_months: Option<i32>,
    filehold_enabled: Option<bool>,
    swp_sync_enabled: Option<bool>,
    visible: bool,
    video_filename: String,
    segments: Vec<AdminSegment>,
}

async fn admin_module(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<AdminModuleDetail>, ApiError> {
    require_admin(&state, &headers).await?;
    let (module, segments) = state
        .db
        .module_detail(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Module not found"))?;
    let cached = state.db.get_employees_by_ids(&module.staff_ids).await?;
    let staff_members: Vec<Employee> = module
        .staff_ids
        .iter()
        .map(|id| {
            cached
                .iter()
                .find(|emp| emp.staff_id.eq_ignore_ascii_case(id))
                .cloned()
                .unwrap_or_else(|| Employee {
                    staff_id: id.clone(),
                    name: String::new(),
                    work_area: String::new(),
                })
        })
        .collect();
    Ok(Json(AdminModuleDetail {
        id: module.id,
        doc_id: module.doc_id,
        title: module.title,
        work_areas: module.work_areas,
        staff_ids: module.staff_ids,
        staff_members,
        lifetime_months: module.lifetime_months,
        filehold_enabled: module.filehold_enabled,
        swp_sync_enabled: module.swp_sync_enabled,
        visible: module.visible,
        video_filename: module.video_filename,
        segments: segments
            .into_iter()
            .map(|segment| AdminSegment {
                title: segment.title,
                start_seconds: segment.start_seconds,
                gate_seconds: segment.gate_seconds,
                questions: segment
                    .questions
                    .into_iter()
                    .map(|question| AdminQuestion {
                        prompt: question.prompt,
                        choices: question.choices,
                        correct_indices: question.correct_indices,
                    })
                    .collect(),
            })
            .collect(),
    }))
}

#[derive(Deserialize)]
struct ModuleBody {
    id: Option<Uuid>,
    doc_id: String,
    title: String,
    #[serde(default)]
    work_areas: Vec<String>,
    #[serde(default)]
    staff_ids: Vec<String>,
    #[serde(default)]
    lifetime_months: Option<i32>,
    #[serde(default)]
    filehold_enabled: Option<bool>,
    #[serde(default)]
    swp_sync_enabled: Option<bool>,
    visible: bool,
    video_filename: String,
    segments: Vec<SegmentBody>,
}

#[derive(Deserialize)]
struct SegmentBody {
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<QuestionBody>,
}

#[derive(Deserialize)]
struct QuestionBody {
    prompt: String,
    choices: Vec<String>,
    #[serde(default)]
    correct_indices: Vec<i32>,
}

fn draft_from(body: ModuleBody) -> Result<ModuleDraft, ApiError> {
    let doc_id = body.doc_id.trim().to_string();
    let title = body.title.trim().to_string();
    if doc_id.is_empty() || title.is_empty() {
        return Err(ApiError::bad("DocID and title are required"));
    }
    if doc_id.chars().count() > 120 {
        return Err(ApiError::bad("DocID must be 120 characters or fewer"));
    }
    if title.chars().count() > 240 {
        return Err(ApiError::bad(
            "Module title must be 240 characters or fewer",
        ));
    }
    if !video::safe_filename(body.video_filename.trim()) {
        return Err(ApiError::bad("Video file must be a single .mp4 name"));
    }
    let mut segments = Vec::new();
    for segment in body.segments {
        if !segment.start_seconds.is_finite()
            || !segment.gate_seconds.is_finite()
            || segment.start_seconds < 0.0
            || segment.gate_seconds < segment.start_seconds
        {
            return Err(ApiError::bad("Segment times are not valid"));
        }
        let title = segment.title.trim().to_string();
        if title.is_empty() {
            return Err(ApiError::bad("Each segment needs a title"));
        }
        if title.chars().count() > 200 {
            return Err(ApiError::bad(
                "Segment title must be 200 characters or fewer",
            ));
        }
        if segment.questions.is_empty() {
            return Err(ApiError::bad("Each gate needs a question"));
        }
        let mut questions = Vec::new();
        for question in segment.questions {
            let prompt = question.prompt.trim().to_string();
            let choices: Vec<String> = question
                .choices
                .into_iter()
                .map(|choice| choice.trim().to_string())
                .filter(|choice| !choice.is_empty())
                .collect();
            if prompt.is_empty() || choices.len() < 2 {
                return Err(ApiError::bad(
                    "Each question needs a prompt and at least two choices",
                ));
            }
            if prompt.chars().count() > 1000 {
                return Err(ApiError::bad(
                    "Question prompt must be 1,000 characters or fewer",
                ));
            }
            if choices.iter().any(|choice| choice.chars().count() > 500) {
                return Err(ApiError::bad(
                    "Choice text must be 500 characters or fewer",
                ));
            }
            let correct_indices = normalize_indices(question.correct_indices);
            if correct_indices.is_empty() {
                return Err(ApiError::bad(
                    "Select at least one correct choice for each question",
                ));
            }
            if correct_indices
                .iter()
                .any(|idx| *idx < 0 || (*idx as usize) >= choices.len())
            {
                return Err(ApiError::bad("Correct choice is out of range"));
            }
            questions.push(NewQuestion {
                prompt,
                choices,
                correct_indices,
            });
        }
        segments.push(NewSegment {
            title,
            start_seconds: segment.start_seconds,
            gate_seconds: segment.gate_seconds,
            questions,
        });
    }
    segments.sort_by(|a, b| {
        a.start_seconds
            .partial_cmp(&b.start_seconds)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let work_areas = normalize_work_areas(body.work_areas);
    if work_areas.iter().any(|area| area.chars().count() > 120) {
        return Err(ApiError::bad(
            "Work area name must be 120 characters or fewer",
        ));
    }
    let staff_ids = normalize_staff_ids(body.staff_ids)?;
    let lifetime_months = body.lifetime_months.filter(|&months| months > 0);
    Ok(ModuleDraft {
        id: body.id,
        doc_id,
        title,
        work_areas,
        staff_ids,
        lifetime_months,
        filehold_enabled: body.filehold_enabled,
        swp_sync_enabled: body.swp_sync_enabled,
        visible: body.visible,
        video_filename: body.video_filename.trim().to_string(),
        segments,
    })
}

fn normalize_staff_ids(raw: Vec<String>) -> Result<Vec<String>, ApiError> {
    let mut out: Vec<String> = Vec::new();
    for item in raw {
        if item.trim().is_empty() {
            continue;
        }
        let cleaned = clean_staff_id(&item)?;
        if !out
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&cleaned))
        {
            out.push(cleaned);
        }
    }
    out.sort_by_key(|a| a.to_ascii_lowercase());
    Ok(out)
}

fn normalize_work_areas(raw: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in raw {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(trimmed))
        {
            out.push(trimmed.to_string());
        }
    }
    out.sort_by_key(|a| a.to_ascii_lowercase());
    out
}

async fn admin_work_areas(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<String>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_work_areas().await?))
}

#[derive(Deserialize)]
struct WorkAreaBody {
    name: String,
}

async fn add_work_area(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<WorkAreaBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let name = body.name.trim();
    if name.is_empty() {
        return Err(ApiError::bad("Work area name is required"));
    }
    if name.chars().count() > 120 {
        return Err(ApiError::bad(
            "Work area name must be 120 characters or fewer",
        ));
    }
    let canonical = state.db.upsert_work_area(name).await?;
    let work_areas = state.db.list_work_areas().await?;
    Ok(Json(json!({ "name": canonical, "work_areas": work_areas })))
}

#[derive(Deserialize)]
struct WorkAreaQuery {
    name: String,
}

async fn delete_work_area(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WorkAreaQuery>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let name = query.name.trim();
    if name.is_empty() {
        return Err(ApiError::bad("Work area name is required"));
    }
    let in_use = state.db.modules_using_work_area(name).await?;
    if !in_use.is_empty() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!(
                "Cannot remove \"{name}\" because it is assigned to: {}. Remove it from those modules first.",
                in_use.join(", ")
            ),
        ));
    }
    state.db.delete_work_area(name).await?;
    let work_areas = state.db.list_work_areas().await?;
    Ok(Json(json!({ "work_areas": work_areas })))
}

async fn save_module(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ModuleBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let mut draft = draft_from(body)?;
    if !draft.staff_ids.is_empty() {
        let mut canonical = Vec::with_capacity(draft.staff_ids.len());
        for id in &draft.staff_ids {
            let emp = if let Some(cached) = state.db.get_employee(id).await? {
                cached
            } else {
                match resolve_employee(&state, id, false).await {
                    Ok(emp) => emp,
                    Err(err) if err.status == StatusCode::NOT_FOUND => {
                        return Err(ApiError::bad(format!("Unknown StaffID: {id}")));
                    }
                    Err(err) => return Err(err),
                }
            };
            canonical.push(emp.staff_id);
        }
        draft.staff_ids = normalize_staff_ids(canonical)?;
    }
    match state.db.upsert_module(&draft).await {
        Ok(id) => Ok(Json(json!({ "id": id }))),
        Err(err) if is_unique(&err) => Err(ApiError::new(
            StatusCode::CONFLICT,
            "A module with that DocID already exists",
        )),
        Err(err) => Err(err.into()),
    }
}

#[derive(Deserialize)]
struct VisibleBody {
    visible: bool,
}

async fn set_module_visible(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<VisibleBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    if !state.db.set_visible(id, body.visible).await? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "Module not found"));
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct MaintenanceBody {
    enabled: bool,
}

async fn set_maintenance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<MaintenanceBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    state
        .db
        .set_setting("maintenance_mode", if body.enabled { "1" } else { "0" })
        .await?;
    Ok(Json(
        json!({ "success": true, "maintenance": body.enabled }),
    ))
}

#[derive(Deserialize)]
struct UpdateBody {
    force: Option<bool>,
}

async fn admin_update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpdateBody>,
) -> Result<Json<UpdateReport>, ApiError> {
    require_admin(&state, &headers).await?;
    if !maintenance_on(&state).await? {
        return Err(ApiError::bad(
            "Maintenance mode must be active before running an update.",
        ));
    }
    let report = update::run_update(body.force.unwrap_or(false)).await;
    if report.restarting {
        tokio::spawn(update::signal_restart());
    }
    Ok(Json(report))
}

async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(public_settings(&state).await?))
}

#[derive(Deserialize)]
struct SettingsBody {
    video_base_path: Option<String>,
    staff_api_base: Option<String>,
    staff_api_endpoint: Option<String>,
    staff_api_key: Option<String>,
    filehold_enabled: Option<bool>,
    filehold_folder_path: Option<String>,
    filehold_schema: Option<String>,
    swp_sync_enabled: Option<bool>,
}

async fn put_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SettingsBody>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    let touches_staff = body.staff_api_base.is_some()
        || body.staff_api_endpoint.is_some()
        || body.staff_api_key.is_some();
    let touches_filehold = body.filehold_enabled.is_some()
        || body.filehold_folder_path.is_some()
        || body.filehold_schema.is_some();
    if body.video_base_path.is_none()
        && !touches_staff
        && !touches_filehold
        && body.swp_sync_enabled.is_none()
    {
        return Err(ApiError::bad("Nothing to save"));
    }
    if let Some(path) = body.video_base_path.as_deref() {
        let path = path.trim();
        if path.is_empty() {
            return Err(ApiError::bad("Enter a video folder path"));
        }
        state.db.set_setting("video_base_path", path).await?;
        *state
            .video_base
            .write()
            .unwrap_or_else(|err| err.into_inner()) = PathBuf::from(path);
    }
    if touches_staff {
        save_staff_api(&state, &body).await?;
    }
    if let Some(enabled) = body.filehold_enabled {
        state
            .db
            .set_setting("filehold_enabled", if enabled { "1" } else { "0" })
            .await?;
    }
    if let Some(folder) = body.filehold_folder_path.as_deref() {
        let checked = check_filehold_folder_template(folder)
            .map_err(|err| ApiError::bad(err.to_string()))?;
        state.db.set_setting("filehold_folder_path", &checked).await?;
    }
    if let Some(schema) = body.filehold_schema.as_deref() {
        let checked =
            check_filehold_schema(schema).map_err(|err| ApiError::bad(err.to_string()))?;
        state.db.set_setting("filehold_schema", &checked).await?;
    }
    if let Some(enabled) = body.swp_sync_enabled {
        state
            .db
            .set_setting("swp_sync_enabled", if enabled { "1" } else { "0" })
            .await?;
    }
    Ok(Json(public_settings(&state).await?))
}

async fn public_settings(state: &AppState) -> Result<Value, ApiError> {
    let path = state
        .video_base
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .display()
        .to_string();
    let base = state
        .db
        .get_setting("staff_api_base")
        .await?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_STAFF_API_BASE.to_string());
    let endpoint = state
        .db
        .get_setting("staff_api_endpoint")
        .await?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_STAFF_ENDPOINT.to_string());
    let key_set = state
        .db
        .get_setting("staff_api_key")
        .await?
        .is_some_and(|value| !value.is_empty());
    let filehold_enabled = state.db.get_setting("filehold_enabled").await?.as_deref() != Some("0");
    let filehold_folder_path = state
        .db
        .get_setting("filehold_folder_path")
        .await?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_FOLDER.to_string());
    let filehold_schema = state
        .db
        .get_setting("filehold_schema")
        .await?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_FILEHOLD_SCHEMA.to_string());
    let swp_sync_enabled = state.db.get_setting("swp_sync_enabled").await?.as_deref() == Some("1");
    let maintenance = maintenance_on(state).await?;
    Ok(json!({
        "video_base_path": path,
        "staff_api_base": base,
        "staff_api_endpoint": endpoint,
        "staff_api_key_set": key_set,
        "filehold_enabled": filehold_enabled,
        "filehold_folder_path": filehold_folder_path,
        "filehold_schema": filehold_schema,
        "swp_sync_enabled": swp_sync_enabled,
        "maintenance": maintenance,
    }))
}

async fn save_staff_api(state: &AppState, body: &SettingsBody) -> Result<(), ApiError> {
    let current_base = state.db.get_setting("staff_api_base").await?;
    let current_endpoint = state.db.get_setting("staff_api_endpoint").await?;
    let current_key = state.db.get_setting("staff_api_key").await?;
    let base = match body.staff_api_base.as_deref() {
        Some(value) => check_base_url(value).map_err(|err| ApiError::bad(err.to_string()))?,
        None => current_base
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_STAFF_API_BASE.to_string()),
    };
    let endpoint = match body.staff_api_endpoint.as_deref() {
        Some(value) => check_endpoint(value).map_err(|err| ApiError::bad(err.to_string()))?,
        None => current_endpoint
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_STAFF_ENDPOINT.to_string()),
    };
    let mut key = current_key.unwrap_or_default();
    if let Some(incoming) = body.staff_api_key.as_deref() {
        if !incoming.is_empty() {
            key = check_api_key(incoming).map_err(|err| ApiError::bad(err.to_string()))?;
        }
    }
    if !key.is_empty() && (base.contains(&key) || endpoint.contains(&key)) {
        return Err(ApiError::bad("Keep the API key in the key field"));
    }
    state.db.set_setting("staff_api_base", &base).await?;
    state
        .db
        .set_setting("staff_api_endpoint", &endpoint)
        .await?;
    if !key.is_empty() {
        state.db.set_setting("staff_api_key", &key).await?;
    }
    Ok(())
}

async fn configured_vision_api(state: &AppState) -> Result<StaffApi, IntegrationError> {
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

async fn lookup_configured_staff(
    state: &AppState,
    staff_id: &str,
) -> Result<Option<crate::models::Employee>, IntegrationError> {
    let api = configured_vision_api(state).await?;
    state.integrations.lookup_staff(&api, staff_id).await
}

async fn admin_videos(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<video::VideoListing>, ApiError> {
    require_admin(&state, &headers).await?;
    let base = state
        .video_base
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    Ok(Json(video::list_videos(&base).await))
}

async fn stream_video(
    State(state): State<AppState>,
    Path(file): Path<String>,
    method: Method,
    headers: HeaderMap,
) -> Response {
    let base = state
        .video_base
        .read()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    video::stream_response(&base, &file, &method, range.as_deref()).await
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::json;
    use uuid::Uuid;

    use super::{
        certificate_filename, chosen_indices_from, clean_staff_id, content_disposition_filename,
        draft_from, effective_sync_enabled, module_ready_for_signoff, normalize_indices,
        normalize_staff_ids, normalize_work_areas, ModuleBody, Progress, SegmentFull,
    };

    fn local_noon(year: i32, month: u32, day: u32) -> chrono::DateTime<Utc> {
        chrono::Local
            .with_ymd_and_hms(year, month, day, 12, 0, 0)
            .single()
            .expect("local noon exists")
            .with_timezone(&Utc)
    }

    #[test]
    fn certificate_filename_uses_staff_title_and_local_date() {
        let completed_at = local_noon(2026, 12, 17);
        assert_eq!(
            certificate_filename("2662", "Manual Handling Refresher", "SWP-1", completed_at,),
            "2662-Manual Handling Refresher-20261217.pdf",
        );
    }

    #[test]
    fn certificate_filename_sanitizes_illegal_characters() {
        let completed_at = local_noon(2026, 12, 17);
        assert_eq!(
            certificate_filename("2662", "  Quiz: A/B*?\n\"<ok>|  ..", "SWP-9", completed_at,),
            "2662-Quiz- A-B----ok---20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", "Hello   World...", "DOC", completed_at),
            "2662-Hello World-20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", " \n\t... ", "SWP-9", completed_at),
            "2662-SWP-9-20261217.pdf",
        );
        assert_eq!(
            certificate_filename("2662", "...", "   ", completed_at),
            "2662-module-20261217.pdf",
        );
        assert_eq!(
            certificate_filename(
                "2662",
                "Refer to the SWP, SOP, SDS or department training",
                "DOC",
                completed_at,
            ),
            "2662-Refer to the SWP, SOP, SDS or department training-20261217.pdf",
        );
    }

    #[test]
    fn normalize_work_areas_trims_dedupes_and_sorts() {
        assert_eq!(
            normalize_work_areas(vec![
                "  QHS ".into(),
                "".into(),
                "  ".into(),
                "Accounts (ACC)".into(),
                "qhs".into(),
                "Production (PROD)".into(),
            ]),
            vec![
                "Accounts (ACC)".to_string(),
                "Production (PROD)".to_string(),
                "QHS".to_string(),
            ]
        );
    }

    #[test]
    fn normalize_indices_sorts_dedupes_and_matches_sets() {
        assert_eq!(normalize_indices(vec![2, 0, 2, 1]), vec![0, 1, 2]);
        assert_eq!(normalize_indices(vec![2, 0]), normalize_indices(vec![0, 2]));
        assert_ne!(normalize_indices(vec![0]), normalize_indices(vec![0, 2]));
    }

    #[test]
    fn chosen_indices_from_reads_array_and_legacy_scalar() {
        let q1 = Uuid::new_v4();
        let q2 = Uuid::new_v4();
        let answers = json!([
            { "question_id": q1, "chosen_indices": [2, 0, 2] },
            { "question_id": q2, "chosen_index": 1 },
        ]);
        assert_eq!(chosen_indices_from(&answers, q1), vec![0, 2]);
        assert_eq!(chosen_indices_from(&answers, q2), vec![1]);
        assert!(chosen_indices_from(&answers, Uuid::new_v4()).is_empty());
    }

    #[test]
    fn normalize_staff_ids_trims_dedupes_sorts_and_validates() {
        assert_eq!(
            normalize_staff_ids(vec![
                " 2610 ".into(),
                "".into(),
                "  ".into(),
                "ab-1".into(),
                "AB-1".into(),
                "1002".into(),
            ])
            .ok()
            .expect("valid staff ids"),
            vec!["1002".to_string(), "2610".to_string(), "ab-1".to_string()]
        );
        let err = normalize_staff_ids(vec!["bad id!".into()])
            .err()
            .expect("invalid char should fail");
        assert_eq!(err.message, "StaffID has invalid characters");
    }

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

    #[test]
    fn content_disposition_filename_sanitizes_quotes_and_controls() {
        assert_eq!(
            content_disposition_filename("2662-Manual Handling-20261222.pdf"),
            "2662-Manual Handling-20261222.pdf"
        );
        assert_eq!(
            content_disposition_filename("bad\"name\\here\r\n.pdf"),
            "badnamehere.pdf"
        );
        assert_eq!(content_disposition_filename("  \"\r\n "), "certificate.pdf");
    }

    #[test]
    fn module_ready_for_signoff_handles_watch_only_and_gated_modules() {
        let mut progress = Progress {
            staff_id: "2662".into(),
            module_id: Uuid::new_v4(),
            cycle: 1,
            unlocked_segment: 0,
            position_seconds: 0.0,
            segment_results: json!({}),
        };
        assert!(!module_ready_for_signoff(&[], &progress));
        progress.unlocked_segment = 1;
        assert!(module_ready_for_signoff(&[], &progress));

        let seg = SegmentFull {
            id: Uuid::new_v4(),
            position: 0,
            title: "Seg 1".into(),
            start_seconds: 0.0,
            gate_seconds: 10.0,
            questions: Vec::new(),
        };
        progress.segment_results = json!({});
        assert!(!module_ready_for_signoff(&[seg.clone()], &progress));
        progress.segment_results = json!({ "0": "tick" });
        assert!(module_ready_for_signoff(&[seg], &progress));
    }

    #[test]
    fn effective_sync_precedence_respects_module_override() {
        assert!(!effective_sync_enabled(None, false));
        assert!(effective_sync_enabled(None, true));
        assert!(!effective_sync_enabled(Some(false), false));
        assert!(!effective_sync_enabled(Some(false), true));
        assert!(effective_sync_enabled(Some(true), false));
        assert!(effective_sync_enabled(Some(true), true));
    }

    #[test]
    fn draft_from_preserves_sync_overrides_and_defaults_to_none() {
        let omitted: ModuleBody = serde_json::from_value(json!({
            "doc_id": "SWP-100",
            "title": "Test Module",
            "visible": true,
            "video_filename": "sample.mp4",
            "segments": []
        }))
        .expect("deserialize omitted sync fields");
        let draft = draft_from(omitted).ok().expect("valid draft");
        assert_eq!(draft.filehold_enabled, None);
        assert_eq!(draft.swp_sync_enabled, None);

        let forced: ModuleBody = serde_json::from_value(json!({
            "doc_id": "SWP-101",
            "title": "Forced Module",
            "filehold_enabled": false,
            "swp_sync_enabled": true,
            "visible": true,
            "video_filename": "sample.mp4",
            "segments": []
        }))
        .expect("deserialize explicit sync fields");
        let draft = draft_from(forced).ok().expect("valid draft");
        assert_eq!(draft.filehold_enabled, Some(false));
        assert_eq!(draft.swp_sync_enabled, Some(true));

        let nulls: ModuleBody = serde_json::from_value(json!({
            "doc_id": "SWP-102",
            "title": "Follow Global Module",
            "filehold_enabled": null,
            "swp_sync_enabled": null,
            "visible": false,
            "video_filename": "sample.mp4",
            "segments": []
        }))
        .expect("deserialize null sync fields");
        let draft = draft_from(nulls).ok().expect("valid draft");
        assert_eq!(draft.filehold_enabled, None);
        assert_eq!(draft.swp_sync_enabled, None);
    }
}
