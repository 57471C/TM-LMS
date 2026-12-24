use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct Employee {
    pub staff_id: String,
    pub name: String,
    pub work_area: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompletionSummary {
    pub doc_id: String,
    pub title: String,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleListItem {
    pub id: Uuid,
    pub doc_id: String,
    pub title: String,
    pub work_areas: Vec<String>,
    pub lifetime_months: Option<i32>,
    pub swp_status: Option<String>,
    pub swp_last_completed: Option<String>,
    pub swp_next_due: Option<String>,
    pub last_completed_at: Option<DateTime<Utc>>,
    pub in_progress: bool,
    pub position_seconds: f64,
    pub completed_segments: i32,
    pub segment_count: i32,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Module {
    pub id: Uuid,
    pub doc_id: String,
    pub title: String,
    pub work_areas: Vec<String>,
    pub staff_ids: Vec<String>,
    pub lifetime_months: Option<i32>,
    pub filehold_enabled: Option<bool>,
    pub swp_sync_enabled: Option<bool>,
    pub visible: bool,
    pub video_filename: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModuleThumbnail {
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct QuestionFull {
    pub id: Uuid,
    pub position: i32,
    pub prompt: String,
    pub choices: Vec<String>,
    pub correct_indices: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct SegmentFull {
    pub id: Uuid,
    pub position: i32,
    pub title: String,
    pub start_seconds: f64,
    pub gate_seconds: f64,
    pub questions: Vec<QuestionFull>,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub staff_id: String,
    pub module_id: Uuid,
    pub cycle: i32,
    pub unlocked_segment: i32,
    pub position_seconds: f64,
    pub segment_results: Value,
}

#[derive(Debug, Clone)]
pub struct AttemptRecord {
    pub segment_id: Uuid,
    pub passed: bool,
    pub answers: Value,
    pub attempt_number: i32,
}

#[derive(Debug, Clone)]
pub struct CompletionRecord {
    pub id: Uuid,
    pub staff_id: String,
    pub module_id: Uuid,
    pub doc_id: String,
    pub completed_at: DateTime<Utc>,
    pub segment_results: Value,
    pub signature_png: Vec<u8>,
    pub pdf: Vec<u8>,
    pub swp_status: String,
    pub filehold_status: String,
    pub filehold_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminCompletionRow {
    pub id: Uuid,
    pub staff_id: String,
    pub staff_name: String,
    pub work_area: String,
    pub module_id: Uuid,
    pub doc_id: String,
    pub module_title: String,
    pub completed_at: DateTime<Utc>,
    pub swp_status: String,
    pub filehold_status: String,
    pub filehold_id: Option<String>,
    pub pdf_size_bytes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExceptionRow {
    pub id: Uuid,
    pub staff_id: Option<String>,
    pub module_id: Option<Uuid>,
    pub completion_id: Option<Uuid>,
    pub kind: String,
    pub message: String,
    pub detail: Value,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct NewQuestion {
    pub prompt: String,
    pub choices: Vec<String>,
    pub correct_indices: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct NewSegment {
    pub title: String,
    pub start_seconds: f64,
    pub gate_seconds: f64,
    pub questions: Vec<NewQuestion>,
}

#[derive(Debug, Clone)]
pub struct ModuleDraft {
    pub id: Option<Uuid>,
    pub doc_id: String,
    pub title: String,
    pub work_areas: Vec<String>,
    pub staff_ids: Vec<String>,
    pub lifetime_months: Option<i32>,
    pub filehold_enabled: Option<bool>,
    pub swp_sync_enabled: Option<bool>,
    pub visible: bool,
    pub video_filename: String,
    pub segments: Vec<NewSegment>,
}

#[derive(Debug, Clone)]
pub struct NewCompletion {
    pub staff_id: String,
    pub module_id: Uuid,
    pub doc_id: String,
    pub cycle: i32,
    pub segment_results: Value,
    pub signature_png: Vec<u8>,
    pub pdf: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminUser {
    pub id: Uuid,
    pub username: String,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct AdminUserAuth {
    pub user: AdminUser,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct NewException {
    pub staff_id: Option<String>,
    pub module_id: Option<Uuid>,
    pub completion_id: Option<Uuid>,
    pub kind: String,
    pub message: String,
    pub detail: Value,
}

#[derive(Debug, Clone)]
pub struct SwpStatusCacheRow {
    pub staff_id: String,
    pub doc_id: String,
    pub status: String,
    pub last_completed: Option<String>,
    pub next_due: Option<String>,
    pub synced_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct ProgressInsightRow {
    pub staff_id: String,
    pub module_id: Uuid,
    pub cycle: i32,
    pub unlocked_segment: i32,
    pub segment_results: Value,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct CompletionInsightRow {
    pub staff_id: String,
    pub module_id: Uuid,
    pub doc_id: String,
    pub cycle: Option<i32>,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Attempt1PassRow {
    pub staff_id: String,
    pub module_id: Uuid,
    pub cycle: i32,
    pub passed: bool,
}

#[derive(Debug, Clone)]
pub struct CheckpointAttemptRow {
    pub staff_id: String,
    pub staff_name: String,
    pub work_area: String,
    pub module_id: Uuid,
    pub doc_id: String,
    pub module_title: String,
    pub segment_id: Uuid,
    pub segment_position: i32,
    pub segment_title: String,
    pub cycle: i32,
    pub attempt_number: i32,
    pub passed: bool,
    pub answers: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct QuestionInsightMeta {
    pub question_id: Uuid,
    pub module_id: Uuid,
    pub doc_id: String,
    pub module_title: String,
    pub segment_id: Uuid,
    pub segment_position: i32,
    pub segment_title: String,
    pub question_position: i32,
    pub prompt: String,
    pub choices: Vec<String>,
    pub correct_indices: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct SegmentDropoffMeta {
    pub module_id: Uuid,
    pub doc_id: String,
    pub module_title: String,
    pub segment_position: i32,
    pub segment_title: String,
}
