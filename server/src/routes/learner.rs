use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::db::GateAttemptError;
use crate::integrations::IntegrationError;
use crate::models::*;

use super::sync::{save_completion_to_swp, upload_certificate_to_filehold};
use super::{
    clean_staff_id, configured_vision_api, is_unique, is_valid_admin, resolve_employee, ApiError,
    AppState, StaffBody,
};

const ATTEMPTS_ALLOWED: i32 = 2;

#[derive(Serialize)]
pub(super) struct ValidateResponse {
    staff_id: String,
    name: String,
    work_area: String,
    completions: Vec<CompletionSummary>,
}

pub(super) async fn validate_staff(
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
pub(super) struct ModuleQuery {
    staff_id: String,
    work_area: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ModuleListResponse {
    staff_id: String,
    name: String,
    work_area: String,
    work_areas: Vec<String>,
    swp_sync_available: bool,
    modules: Vec<ModuleListItem>,
}

pub(super) async fn list_modules(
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
                    let cache_rows: Vec<(String, String, Option<String>, Option<String>)> = statuses
                        .iter()
                        .filter(|s| !s.status.trim().is_empty())
                        .map(|s| {
                            (
                                s.doc_id.to_string(),
                                s.status.clone(),
                                s.last_completed.clone(),
                                s.next_due.clone(),
                            )
                        })
                        .collect();
                    if let Err(err) = state
                        .db
                        .upsert_swp_status_cache_batch(&employee.staff_id, &cache_rows)
                        .await
                    {
                        tracing::warn!(
                            ?err,
                            staff_id = %employee.staff_id,
                            "failed to cache SWP statuses"
                        );
                    }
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
pub(super) struct ThumbnailQuery {
    v: Option<String>,
}

pub(super) async fn module_thumbnail(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<ThumbnailQuery>,
) -> Result<Response, ApiError> {
    let thumb = state
        .db
        .get_module_thumbnail(id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Thumbnail not found"))?;
    let cache_control = if query.v.as_deref().is_some_and(|v| !v.trim().is_empty()) {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=300"
    };
    let content_type = header::HeaderValue::from_str(&thumb.content_type)
        .unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream"));
    let mut response = Response::new(axum::body::Body::from(thumb.bytes));
    *response.status_mut() = StatusCode::OK;
    let res_headers = response.headers_mut();
    res_headers.insert(header::CONTENT_TYPE, content_type);
    res_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    res_headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static(cache_control),
    );
    Ok(response)
}

#[derive(Deserialize)]
pub(super) struct StartBody {
    staff_id: String,
    #[serde(default)]
    refresher: bool,
}

#[derive(Serialize)]
pub(super) struct QuestionOut {
    id: Uuid,
    position: i32,
    prompt: String,
    choices: Vec<String>,
    select_count: usize,
}

#[derive(Serialize)]
pub(super) struct SegmentOut {
    id: Uuid,
    position: i32,
    title: String,
    start_seconds: f64,
    gate_seconds: f64,
    questions: Vec<QuestionOut>,
}

#[derive(Serialize)]
pub(super) struct PlayState {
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

pub(super) async fn start_module(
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
pub(super) struct AnswerBody {
    staff_id: String,
    segment_id: Uuid,
    answers: Vec<ChoiceBody>,
}

#[derive(Deserialize)]
pub(super) struct ChoiceBody {
    question_id: Uuid,
    #[serde(default)]
    choice_indices: Option<Vec<i32>>,
    #[serde(default)]
    choice_index: Option<i32>,
}

pub(super) fn normalize_indices(mut raw: Vec<i32>) -> Vec<i32> {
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
pub(super) struct AnswerResponse {
    passed: bool,
    attempt_number: i32,
    attempts_allowed: i32,
    action: &'static str,
    restart_at_seconds: f64,
    segment_result: Option<&'static str>,
    unlocked_segment: i32,
}

pub(super) async fn answer_gate(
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
    let segment = segments
        .iter()
        .find(|segment| segment.id == body.segment_id)
        .ok_or_else(|| ApiError::bad("Unknown gate"))?;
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
            "prompt": question.prompt,
            "choices": question.choices,
            "correct_indices": expected,
            "chosen_indices": chosen,
        }));
    }
    if segment.questions.is_empty() {
        passed = true;
    }
    let answers = Value::Array(stored);
    let outcome = match state
        .db
        .record_gate_attempt(
            &staff_id,
            id,
            segment.id,
            segment.position,
            segment.start_seconds,
            ATTEMPTS_ALLOWED,
            passed,
            &answers,
        )
        .await
    {
        Ok(Ok(outcome)) => outcome,
        Ok(Err(GateAttemptError::NotStarted)) => {
            return Err(ApiError::bad("Start the module first"));
        }
        Ok(Err(GateAttemptError::NotActive)) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "That gate is not active",
            ));
        }
        Ok(Err(GateAttemptError::AlreadyDecided)) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "That gate is already decided",
            ));
        }
        Ok(Err(GateAttemptError::NoTriesLeft)) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "No tries left for this gate",
            ));
        }
        Err(err) if is_unique(&err) => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "Duplicate attempt submission",
            ));
        }
        Err(err) => return Err(err.into()),
    };

    Ok(Json(AnswerResponse {
        passed,
        attempt_number: outcome.attempt_number,
        attempts_allowed: ATTEMPTS_ALLOWED,
        action: outcome.action,
        restart_at_seconds: segment.start_seconds,
        segment_result: outcome.segment_result,
        unlocked_segment: outcome.unlocked_segment,
    }))
}

#[derive(Deserialize)]
pub(super) struct WatchedBody {
    staff_id: String,
}

pub(super) async fn mark_module_watched(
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
pub(super) struct StaffQuery {
    staff_id: String,
}

#[derive(Serialize)]
pub(super) struct ReviewQuestion {
    prompt: String,
    choices: Vec<String>,
    chosen_indices: Vec<i32>,
    correct_indices: Vec<i32>,
}

#[derive(Serialize)]
pub(super) struct ReviewSegment {
    title: String,
    result: String,
    questions: Vec<ReviewQuestion>,
}

#[derive(Serialize)]
pub(super) struct ReviewResponse {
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

pub(super) async fn review_module(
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
pub(super) struct ProgressBody {
    staff_id: String,
    module_id: Uuid,
    position_seconds: f64,
}

#[derive(Serialize)]
pub(super) struct ProgressResponse {
    position_seconds: f64,
}

pub(super) async fn save_progress(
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
pub(super) struct CompletionBody {
    staff_id: String,
    module_id: Uuid,
    confirmed: bool,
    signature_png_base64: String,
    pdf_base64: String,
}

#[derive(Serialize)]
pub(super) struct ExceptionBrief {
    id: Uuid,
    kind: String,
    message: String,
}

#[derive(Serialize)]
pub(super) struct CompletionResponse {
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

pub(super) async fn complete_module(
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

    let today = record
        .completed_at
        .with_timezone(&crate::integrations::business_offset())
        .date_naive();
    let last_completed = Some(today.format("%Y-%m-%d").to_string());
    let next_due = module
        .lifetime_months
        .filter(|months| *months > 0)
        .and_then(|months| today.checked_add_months(chrono::Months::new(months as u32)))
        .map(|date| date.format("%Y-%m-%d").to_string());
    if let Err(err) = state
        .db
        .upsert_swp_status_cache_batch(
            &staff_id,
            &[(
                module.doc_id.trim().to_string(),
                "Current".to_string(),
                last_completed,
                next_due,
            )],
        )
        .await
    {
        tracing::warn!(
            ?err,
            staff_id = %staff_id,
            doc_id = %module.doc_id,
            "failed to update SWP status cache after completion"
        );
    }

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


#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use crate::models::{Progress, SegmentFull};

    use super::{chosen_indices_from, module_ready_for_signoff, normalize_indices};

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
}
