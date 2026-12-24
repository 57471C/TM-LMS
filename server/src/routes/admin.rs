use std::path::PathBuf;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth;
use crate::integrations::{
    check_api_key, check_base_url, check_endpoint, check_filehold_folder_template,
    check_filehold_schema, IntegrationError, DEFAULT_FILEHOLD_FOLDER, DEFAULT_FILEHOLD_SCHEMA,
    DEFAULT_STAFF_API_BASE, DEFAULT_STAFF_ENDPOINT,
};
use crate::models::*;
use crate::update::{self, UpdateReport};
use crate::video;

use super::learner::normalize_indices;
use super::sync::{
    certificate_filename, content_disposition_filename, save_completion_to_swp,
    upload_certificate_to_filehold,
};
use super::{
    clean_staff_id, configured_vision_api, is_unique, maintenance_on, require_admin,
    resolve_employee, ApiError, AppState, StaffBody,
};

#[derive(Deserialize)]
pub(super) struct StaffSearchQuery {
    q: Option<String>,
}

pub(super) async fn admin_search_staff(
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

pub(super) async fn admin_lookup_staff(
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
pub(super) struct DocLookupBody {
    doc_id: String,
}

pub(super) async fn admin_lookup_swp_doc(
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

#[derive(Deserialize)]
pub(super) struct LoginBody {
    username: String,
    password: String,
}

pub(super) async fn admin_login(State(state): State<AppState>, Json(body): Json<LoginBody>) -> Response {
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

pub(super) async fn admin_logout() -> Response {
    (
        [(header::SET_COOKIE, auth::set_cookie_header("", 0))],
        Json(json!({ "ok": true })),
    )
        .into_response()
}

pub(super) async fn admin_me(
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

pub(super) async fn admin_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AdminUser>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_admin_users().await?))
}

#[derive(Deserialize)]
pub(super) struct CreateAdminUserBody {
    username: String,
    password: Option<String>,
}

pub(super) async fn admin_create_user(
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
pub(super) struct UpdateAdminUserBody {
    username: Option<String>,
    active: Option<bool>,
    password: Option<String>,
}

pub(super) async fn admin_update_user(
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

pub(super) async fn admin_reset_user_password(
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

pub(super) async fn admin_delete_user(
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
pub(super) struct ChangeOwnPasswordBody {
    current_password: String,
    new_password: String,
}

pub(super) async fn admin_change_own_password(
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

pub(super) async fn list_exceptions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExceptionRow>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_exceptions().await?))
}

#[derive(Deserialize)]
pub(super) struct AdminCompletionsQuery {
    q: Option<String>,
    work_area: Option<String>,
    module_id: Option<Uuid>,
    limit: Option<i64>,
    offset: Option<i64>,
}

pub(super) async fn admin_completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminCompletionsQuery>,
) -> Result<Json<Vec<AdminCompletionRow>>, ApiError> {
    require_admin(&state, &headers).await?;
    let limit = query.limit.unwrap_or(200).clamp(1, 201);
    let offset = query.offset.unwrap_or(0).max(0);
    let rows = state
        .db
        .admin_list_completions(
            query.q.as_deref(),
            query.work_area.as_deref(),
            query.module_id,
            limit,
            offset,
        )
        .await?;
    Ok(Json(rows))
}

pub(super) async fn admin_completion_pdf(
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

pub(super) async fn admin_reupload_filehold(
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
            state
                .db
                .resolve_exceptions_for_completion(completion.id, "filehold_upload")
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

pub(super) async fn retry_exception(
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

pub(super) async fn admin_modules(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Module>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.admin_list_modules().await?))
}

#[derive(Serialize)]
pub(super) struct AdminQuestion {
    prompt: String,
    choices: Vec<String>,
    correct_indices: Vec<i32>,
}

#[derive(Serialize)]
pub(super) struct AdminSegment {
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<AdminQuestion>,
}

#[derive(Serialize)]
pub(super) struct AdminModuleDetail {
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
    thumbnail_url: Option<String>,
    segments: Vec<AdminSegment>,
}

pub(super) async fn admin_module(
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
        thumbnail_url: module.thumbnail_url,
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
pub(super) struct ModuleBody {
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
pub(super) struct SegmentBody {
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<QuestionBody>,
}

#[derive(Deserialize)]
pub(super) struct QuestionBody {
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

pub(super) async fn admin_work_areas(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<String>>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(state.db.list_work_areas().await?))
}

#[derive(Deserialize)]
pub(super) struct WorkAreaBody {
    name: String,
}

pub(super) async fn add_work_area(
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
pub(super) struct WorkAreaQuery {
    name: String,
}

pub(super) async fn delete_work_area(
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

pub(super) async fn save_module(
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

const MAX_THUMBNAIL_BYTES: usize = 2 * 1024 * 1024;

fn detect_thumbnail_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    None
}

pub(super) async fn put_module_thumbnail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: axum::body::Bytes,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    if !state.db.module_exists(id).await? {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "Module not found"));
    }
    if body.is_empty() {
        return Err(ApiError::bad("Choose an image file to upload"));
    }
    if body.len() > MAX_THUMBNAIL_BYTES {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Thumbnail must be 2 MB or smaller",
        ));
    }
    let mime = detect_thumbnail_mime(&body)
        .ok_or_else(|| ApiError::bad("Upload a JPG, PNG, or WebP image"))?;
    let updated_at = state.db.upsert_module_thumbnail(id, mime, &body).await?;
    Ok(Json(json!({
        "thumbnail_url": crate::db::thumbnail_url_for(id, Some(updated_at)),
    })))
}

pub(super) async fn delete_module_thumbnail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    state.db.delete_module_thumbnail(id).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub(super) struct VisibleBody {
    visible: bool,
}

pub(super) async fn set_module_visible(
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
pub(super) struct MaintenanceBody {
    enabled: bool,
}

pub(super) async fn set_maintenance(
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
pub(super) struct UpdateBody {
    force: Option<bool>,
}

pub(super) async fn admin_update(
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
    let Some(guard) = update::try_acquire() else {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "An update is already running.",
        ));
    };
    let report = update::run_update(body.force.unwrap_or(false)).await;
    if report.restarting {
        std::mem::forget(guard);
        tokio::spawn(update::signal_restart());
    }
    Ok(Json(report))
}

pub(super) async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    require_admin(&state, &headers).await?;
    Ok(Json(public_settings(&state).await?))
}

#[derive(Deserialize)]
pub(super) struct SettingsBody {
    video_base_path: Option<String>,
    staff_api_base: Option<String>,
    staff_api_endpoint: Option<String>,
    staff_api_key: Option<String>,
    filehold_enabled: Option<bool>,
    filehold_folder_path: Option<String>,
    filehold_schema: Option<String>,
    swp_sync_enabled: Option<bool>,
}

pub(super) async fn put_settings(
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

pub(super) async fn admin_videos(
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        detect_thumbnail_mime, draft_from, normalize_staff_ids, normalize_work_areas, ModuleBody,
    };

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

    #[test]
    fn detect_thumbnail_mime_validates_magic_bytes() {
        assert_eq!(
            detect_thumbnail_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(
            detect_thumbnail_mime(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
            Some("image/png")
        );
        assert_eq!(
            detect_thumbnail_mime(b"RIFF\x00\x00\x00\x00WEBP"),
            Some("image/webp")
        );
        assert_eq!(detect_thumbnail_mime(&[]), None);
        assert_eq!(detect_thumbnail_mime(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>"), None);
        assert_eq!(detect_thumbnail_mime(b"<!DOCTYPE html>"), None);
        assert_eq!(detect_thumbnail_mime(b"RIFF\x00\x00"), None);
    }
}
