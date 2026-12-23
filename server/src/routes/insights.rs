use std::collections::{BTreeMap, HashMap, HashSet};

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::Json;
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::integrations::business_offset;
use crate::models::{
    Attempt1PassRow, CheckpointAttemptRow, CompletionInsightRow, Employee, Module,
    ProgressInsightRow, QuestionInsightMeta, SegmentDropoffMeta, SwpStatusCacheRow,
};

use super::learner::normalize_indices;
use super::{require_admin, ApiError, AppState};

const STALLED_DAYS: i64 = 7;
const DUE_SOON_DAYS: i64 = 30;
const FINAL_CROSS_STAFF_LIMIT: usize = 25;
const DROPOFF_LIMIT: usize = 20;

#[derive(Deserialize)]
pub(super) struct RolloutQuery {
    range: Option<String>,
    work_area: Option<String>,
    module_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub(super) struct CheckpointsQuery {
    range: Option<String>,
    work_area: Option<String>,
    module_id: Option<Uuid>,
    min_attempts: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RolloutStatus {
    Overdue,
    DueSoon,
    InProgress,
    Current,
    ToBeDone,
}

#[derive(Serialize)]
pub(super) struct RolloutMeta {
    known_staff_count: usize,
    swp_cached_staff_count: usize,
    last_swp_sync_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub(super) struct RolloutSummary {
    completions_in_range: usize,
    current: usize,
    in_progress: usize,
    stalled_7d: usize,
    to_be_done: usize,
    due_soon: usize,
    overdue: usize,
    open_exceptions: i64,
    first_pass_rate: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct ModuleRolloutRow {
    module_id: Uuid,
    doc_id: String,
    title: String,
    allocation_label: String,
    assigned_staff: usize,
    current: usize,
    in_progress: usize,
    stalled_7d: usize,
    to_be_done: usize,
    due_soon: usize,
    overdue: usize,
    completions_in_range: usize,
    first_pass_rate: Option<f64>,
    last_activity_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub(super) struct WorkAreaRolloutRow {
    work_area: String,
    staff_count: usize,
    assigned_total: usize,
    current: usize,
    in_progress: usize,
    stalled_7d: usize,
    to_be_done: usize,
    due_soon: usize,
    overdue: usize,
    compliance_rate: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct WeeklyCompletionPoint {
    week_start: String,
    count: usize,
}

#[derive(Serialize)]
pub(super) struct RolloutResponse {
    meta: RolloutMeta,
    summary: RolloutSummary,
    by_module: Vec<ModuleRolloutRow>,
    by_work_area: Vec<WorkAreaRolloutRow>,
    weekly_completions: Vec<WeeklyCompletionPoint>,
}

#[derive(Debug, Serialize)]
pub(super) struct CheckpointSummary {
    attempt_1_total: usize,
    attempt_1_miss_count: usize,
    attempt_1_miss_rate: Option<f64>,
    rewatch_attempts: usize,
    rewatch_passed: usize,
    rewatch_recovery_rate: Option<f64>,
    final_cross_count: usize,
    stalled_at_checkpoint_count: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct ChoiceStat {
    index: i32,
    text: String,
    is_correct: bool,
    attempt_1_count: usize,
    attempt_1_rate: Option<f64>,
    attempt_2_count: usize,
    attempt_2_rate: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(super) struct WorkAreaMissStat {
    work_area: String,
    attempts: usize,
    miss_count: usize,
    miss_rate: Option<f64>,
}

#[derive(Debug, Serialize)]
pub(super) struct FinalCrossStaffRow {
    staff_id: String,
    staff_name: String,
    work_area: String,
    attempted_at: DateTime<Utc>,
    chosen_text: String,
}

#[derive(Debug, Serialize)]
pub(super) struct QuestionInsightRow {
    question_id: Uuid,
    module_id: Uuid,
    doc_id: String,
    module_title: String,
    segment_id: Uuid,
    segment_position: i32,
    segment_title: String,
    prompt: String,
    is_multi_select: bool,
    attempt_1_total: usize,
    attempt_1_miss_count: usize,
    attempt_1_miss_rate: Option<f64>,
    attempt_2_total: usize,
    rewatch_attempts: usize,
    rewatch_passed: usize,
    rewatch_recovery_rate: Option<f64>,
    final_cross_count: usize,
    final_cross_rate: Option<f64>,
    choices: Vec<ChoiceStat>,
    by_work_area: Vec<WorkAreaMissStat>,
    final_cross_staff: Vec<FinalCrossStaffRow>,
    final_cross_staff_total: usize,
    has_legacy_attempts: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct DropoffRow {
    module_id: Uuid,
    doc_id: String,
    module_title: String,
    segment_position: i32,
    segment_title: String,
    stalled_count: usize,
    active_count: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct CheckpointsResponse {
    summary: CheckpointSummary,
    questions: Vec<QuestionInsightRow>,
    dropoffs: Vec<DropoffRow>,
}

fn parse_range_since(range: Option<&str>, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    match range.map(str::trim).unwrap_or("90d") {
        "30d" => Some(now - Duration::days(30)),
        "365d" | "12m" => Some(now - Duration::days(365)),
        "all" => None,
        _ => Some(now - Duration::days(90)),
    }
}

fn clean_filter(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn rate(numerator: usize, denominator: usize) -> Option<f64> {
    if denominator == 0 {
        None
    } else {
        Some((numerator as f64 / denominator as f64) * 100.0)
    }
}

fn work_area_label(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "Unassigned".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_allocation(module: &Module) -> String {
    let areas = &module.work_areas;
    let staff = &module.staff_ids;
    if areas.is_empty() && staff.is_empty() {
        return "All staff".to_string();
    }
    if staff.is_empty() {
        return areas.join(", ");
    }
    let staff_label = if staff.len() <= 3 {
        format!("{} staff ({})", staff.len(), staff.join(", "))
    } else {
        format!(
            "{} staff ({} +{})",
            staff.len(),
            staff[..3].join(", "),
            staff.len() - 3
        )
    };
    if areas.is_empty() {
        staff_label
    } else {
        format!("{} + {} staff", areas.join(", "), staff.len())
    }
}

pub(super) fn is_allocated(employee: &Employee, module: &Module) -> bool {
    if module.work_areas.is_empty() && module.staff_ids.is_empty() {
        return true;
    }
    module
        .work_areas
        .iter()
        .any(|area| area.eq_ignore_ascii_case(&employee.work_area))
        || module
            .staff_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&employee.staff_id))
}

pub(super) fn is_progress_active(
    progress: &ProgressInsightRow,
    segment_count: i32,
    completions_for_pair: &[&CompletionInsightRow],
    now: DateTime<Utc>,
) -> (bool, bool) {
    let resolved = progress
        .segment_results
        .as_object()
        .map(|map| map.len() as i32)
        .unwrap_or(0);
    let ready_for_signoff = if segment_count > 0 {
        resolved >= segment_count
    } else {
        progress.unlocked_segment >= 1
    };
    let cycle_completed = completions_for_pair.iter().any(|c| match c.cycle {
        Some(cycle) => cycle == progress.cycle,
        None => progress.cycle == 1 && ready_for_signoff,
    });
    let active = !cycle_completed;
    let stalled = active && progress.updated_at < now - Duration::days(STALLED_DAYS);
    (active, stalled)
}

pub(super) fn classify_rollout_status(
    swp_cache: Option<&SwpStatusCacheRow>,
    latest_completed_at: Option<DateTime<Utc>>,
    lifetime_months: Option<i32>,
    has_active_progress: bool,
    today: NaiveDate,
) -> RolloutStatus {
    if let Some(cached) = swp_cache {
        let cache_is_fresh = latest_completed_at.map_or(true, |c| cached.synced_at >= c);
        if cache_is_fresh {
            match cached.status.trim().to_ascii_lowercase().as_str() {
                "over due" | "overdue" => return RolloutStatus::Overdue,
                "due soon" => return RolloutStatus::DueSoon,
                "current" => {
                    return if has_active_progress {
                        RolloutStatus::InProgress
                    } else {
                        RolloutStatus::Current
                    };
                }
                _ => {}
            }
        }
    }

    if let Some(completed_at) = latest_completed_at {
        if let Some(months) = lifetime_months.filter(|m| *m > 0) {
            let completed_date = completed_at.with_timezone(&business_offset()).date_naive();
            if let Some(next_due) = completed_date.checked_add_months(Months::new(months as u32)) {
                if next_due < today {
                    return RolloutStatus::Overdue;
                }
                if next_due <= today + Duration::days(DUE_SOON_DAYS) {
                    return RolloutStatus::DueSoon;
                }
            }
        }
        return if has_active_progress {
            RolloutStatus::InProgress
        } else {
            RolloutStatus::Current
        };
    }

    if has_active_progress {
        RolloutStatus::InProgress
    } else {
        RolloutStatus::ToBeDone
    }
}

fn week_start_monday(date: NaiveDate) -> NaiveDate {
    let offset = i64::from(date.weekday().num_days_from_monday());
    date - Duration::days(offset)
}

fn build_weekly_completions(
    completions: &[&CompletionInsightRow],
    today: NaiveDate,
) -> Vec<WeeklyCompletionPoint> {
    let current_monday = week_start_monday(today);
    let mut counts: BTreeMap<NaiveDate, usize> = BTreeMap::new();
    for i in (0..12).rev() {
        let week = current_monday - Duration::days(i * 7);
        counts.insert(week, 0);
    }
    for comp in completions {
        let comp_date = comp
            .completed_at
            .with_timezone(&business_offset())
            .date_naive();
        let week = week_start_monday(comp_date);
        if let Some(entry) = counts.get_mut(&week) {
            *entry += 1;
        }
    }
    counts
        .into_iter()
        .map(|(week, count)| WeeklyCompletionPoint {
            week_start: week.format("%Y-%m-%d").to_string(),
            count,
        })
        .collect()
}

pub(super) async fn rollout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RolloutQuery>,
) -> Result<Json<RolloutResponse>, ApiError> {
    require_admin(&state, &headers).await?;
    let now = Utc::now();
    let offset = business_offset();
    let today = now.with_timezone(&offset).date_naive();
    let since = parse_range_since(query.range.as_deref(), now);
    let work_area_filter = clean_filter(query.work_area.as_deref());

    let (
        all_modules,
        all_employees,
        swp_cache_rows,
        all_progress,
        all_completions,
        segment_counts_vec,
        open_exceptions,
        attempt_1_flags,
    ) = tokio::try_join!(
        state.db.admin_list_modules(),
        state.db.list_all_employees(),
        state.db.list_swp_status_cache(),
        state.db.list_all_progress_for_insights(),
        state.db.list_completions_for_insights(),
        state.db.list_module_segment_counts(),
        state
            .db
            .count_open_exceptions(work_area_filter.as_deref(), query.module_id),
        state.db.list_attempt_1_pass_flags(since, query.module_id),
    )?;

    let visible_modules: Vec<&Module> = all_modules
        .iter()
        .filter(|m| m.visible && query.module_id.map_or(true, |id| m.id == id))
        .collect();

    let employees: Vec<&Employee> = all_employees
        .iter()
        .filter(|e| {
            work_area_filter
                .as_deref()
                .map_or(true, |wa| e.work_area.eq_ignore_ascii_case(wa))
        })
        .collect();
    let employee_by_id: HashMap<String, &Employee> = employees
        .iter()
        .map(|e| (e.staff_id.to_ascii_lowercase(), *e))
        .collect();

    let segment_counts: HashMap<Uuid, i32> = segment_counts_vec.into_iter().collect();

    let mut swp_by_key: HashMap<(String, String), &SwpStatusCacheRow> = HashMap::new();
    let mut cached_staff: HashSet<String> = HashSet::new();
    let mut last_swp_sync_at: Option<DateTime<Utc>> = None;
    for row in &swp_cache_rows {
        let sid_lower = row.staff_id.to_ascii_lowercase();
        if employee_by_id.contains_key(&sid_lower) {
            cached_staff.insert(sid_lower.clone());
            if last_swp_sync_at.map_or(true, |prev| row.synced_at > prev) {
                last_swp_sync_at = Some(row.synced_at);
            }
        }
        swp_by_key.insert((sid_lower, row.doc_id.trim().to_ascii_lowercase()), row);
    }

    let mut progress_by_key: HashMap<(String, Uuid), &ProgressInsightRow> = HashMap::new();
    for p in &all_progress {
        progress_by_key.insert((p.staff_id.to_ascii_lowercase(), p.module_id), p);
    }

    let mut completions_by_key: HashMap<(String, Uuid), Vec<&CompletionInsightRow>> =
        HashMap::new();
    let mut filtered_completions_for_cadence: Vec<&CompletionInsightRow> = Vec::new();
    for c in &all_completions {
        let sid_lower = c.staff_id.to_ascii_lowercase();
        completions_by_key
            .entry((sid_lower.clone(), c.module_id))
            .or_default()
            .push(c);
        if employee_by_id.contains_key(&sid_lower)
            && query.module_id.map_or(true, |id| c.module_id == id)
        {
            filtered_completions_for_cadence.push(c);
        }
    }

    let mut attempt_1_all_passed: HashMap<(String, Uuid, i32), bool> = HashMap::new();
    for flag in &attempt_1_flags {
        let key = (
            flag.staff_id.to_ascii_lowercase(),
            flag.module_id,
            flag.cycle,
        );
        let entry = attempt_1_all_passed.entry(key).or_insert(true);
        if !flag.passed {
            *entry = false;
        }
    }

    let mut total_current = 0usize;
    let mut total_in_progress = 0usize;
    let mut total_stalled = 0usize;
    let mut total_to_be_done = 0usize;
    let mut total_due_soon = 0usize;
    let mut total_overdue = 0usize;
    let mut total_completions_in_range = 0usize;
    let mut global_fp_num = 0usize;
    let mut global_fp_den = 0usize;

    #[derive(Default)]
    struct AreaAcc {
        staff_count: usize,
        assigned_total: usize,
        current: usize,
        in_progress: usize,
        stalled_7d: usize,
        to_be_done: usize,
        due_soon: usize,
        overdue: usize,
    }
    let mut area_map: BTreeMap<String, AreaAcc> = BTreeMap::new();
    for emp in &employees {
        area_map.entry(work_area_label(&emp.work_area)).or_default().staff_count += 1;
    }

    let mut by_module: Vec<ModuleRolloutRow> = Vec::with_capacity(visible_modules.len());

    for module in &visible_modules {
        let doc_key = module.doc_id.trim().to_ascii_lowercase();
        let seg_count = *segment_counts.get(&module.id).unwrap_or(&0);
        let mut m_assigned = 0usize;
        let mut m_current = 0usize;
        let mut m_in_progress = 0usize;
        let mut m_stalled = 0usize;
        let mut m_to_be_done = 0usize;
        let mut m_due_soon = 0usize;
        let mut m_overdue = 0usize;
        let mut m_completions_in_range = 0usize;
        let mut m_fp_num = 0usize;
        let mut m_fp_den = 0usize;
        let mut m_last_activity: Option<DateTime<Utc>> = None;

        for emp in &employees {
            if !is_allocated(emp, module) {
                continue;
            }
            m_assigned += 1;
            let sid_lower = emp.staff_id.to_ascii_lowercase();
            let pair_key = (sid_lower.clone(), module.id);
            let pair_completions = completions_by_key
                .get(&pair_key)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let latest_completed_at = pair_completions.iter().map(|c| c.completed_at).max();
            let progress = progress_by_key.get(&pair_key).copied();
            let (has_active_progress, is_stalled) = progress
                .map(|p| is_progress_active(p, seg_count, pair_completions, now))
                .unwrap_or((false, false));

            if let Some(comp_at) = latest_completed_at {
                if m_last_activity.map_or(true, |prev| comp_at > prev) {
                    m_last_activity = Some(comp_at);
                }
            }
            if let Some(p) = progress {
                if m_last_activity.map_or(true, |prev| p.updated_at > prev) {
                    m_last_activity = Some(p.updated_at);
                }
            }

            let swp_cache = swp_by_key.get(&(sid_lower.clone(), doc_key.clone())).copied();
            let status = classify_rollout_status(
                swp_cache,
                latest_completed_at,
                module.lifetime_months,
                has_active_progress,
                today,
            );

            let area_entry = area_map.entry(work_area_label(&emp.work_area)).or_default();
            area_entry.assigned_total += 1;
            match status {
                RolloutStatus::Current => {
                    m_current += 1;
                    total_current += 1;
                    area_entry.current += 1;
                }
                RolloutStatus::InProgress => {
                    m_in_progress += 1;
                    total_in_progress += 1;
                    area_entry.in_progress += 1;
                    if is_stalled {
                        m_stalled += 1;
                        total_stalled += 1;
                        area_entry.stalled_7d += 1;
                    }
                }
                RolloutStatus::ToBeDone => {
                    m_to_be_done += 1;
                    total_to_be_done += 1;
                    area_entry.to_be_done += 1;
                }
                RolloutStatus::DueSoon => {
                    m_due_soon += 1;
                    total_due_soon += 1;
                    area_entry.due_soon += 1;
                }
                RolloutStatus::Overdue => {
                    m_overdue += 1;
                    total_overdue += 1;
                    area_entry.overdue += 1;
                }
            }
        }

        for comp in &filtered_completions_for_cadence {
            if comp.module_id != module.id {
                continue;
            }
            if since.map_or(true, |cutoff| comp.completed_at >= cutoff) {
                m_completions_in_range += 1;
                total_completions_in_range += 1;
                if seg_count > 0 {
                    let key = (
                        comp.staff_id.to_ascii_lowercase(),
                        comp.module_id,
                        comp.cycle.unwrap_or(1),
                    );
                    if let Some(&all_passed) = attempt_1_all_passed.get(&key) {
                        m_fp_den += 1;
                        global_fp_den += 1;
                        if all_passed {
                            m_fp_num += 1;
                            global_fp_num += 1;
                        }
                    }
                }
            }
        }

        by_module.push(ModuleRolloutRow {
            module_id: module.id,
            doc_id: module.doc_id.clone(),
            title: module.title.clone(),
            allocation_label: format_allocation(module),
            assigned_staff: m_assigned,
            current: m_current,
            in_progress: m_in_progress,
            stalled_7d: m_stalled,
            to_be_done: m_to_be_done,
            due_soon: m_due_soon,
            overdue: m_overdue,
            completions_in_range: m_completions_in_range,
            first_pass_rate: rate(m_fp_num, m_fp_den),
            last_activity_at: m_last_activity,
        });
    }

    by_module.sort_by(|a, b| {
        b.overdue
            .cmp(&a.overdue)
            .then_with(|| b.due_soon.cmp(&a.due_soon))
            .then_with(|| b.to_be_done.cmp(&a.to_be_done))
            .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
    });

    let mut by_work_area: Vec<WorkAreaRolloutRow> = area_map
        .into_iter()
        .map(|(work_area, acc)| WorkAreaRolloutRow {
            work_area,
            staff_count: acc.staff_count,
            assigned_total: acc.assigned_total,
            current: acc.current,
            in_progress: acc.in_progress,
            stalled_7d: acc.stalled_7d,
            to_be_done: acc.to_be_done,
            due_soon: acc.due_soon,
            overdue: acc.overdue,
            compliance_rate: rate(acc.current, acc.assigned_total),
        })
        .collect();
    by_work_area.sort_by(|a, b| {
        b.overdue
            .cmp(&a.overdue)
            .then_with(|| {
                let ra = a.compliance_rate.unwrap_or(101.0);
                let rb = b.compliance_rate.unwrap_or(101.0);
                ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.work_area.cmp(&b.work_area))
    });

    let weekly_completions = build_weekly_completions(&filtered_completions_for_cadence, today);

    Ok(Json(RolloutResponse {
        meta: RolloutMeta {
            known_staff_count: employees.len(),
            swp_cached_staff_count: cached_staff.len(),
            last_swp_sync_at,
        },
        summary: RolloutSummary {
            completions_in_range: total_completions_in_range,
            current: total_current,
            in_progress: total_in_progress,
            stalled_7d: total_stalled,
            to_be_done: total_to_be_done,
            due_soon: total_due_soon,
            overdue: total_overdue,
            open_exceptions,
            first_pass_rate: rate(global_fp_num, global_fp_den),
        },
        by_module,
        by_work_area,
        weekly_completions,
    }))
}

fn parse_chosen_indices(entry: &Value) -> Vec<i32> {
    if let Some(arr) = entry.get("chosen_indices").and_then(Value::as_array) {
        let raw = arr
            .iter()
            .filter_map(Value::as_i64)
            .filter(|i| *i >= 0)
            .filter_map(|i| i32::try_from(i).ok())
            .collect();
        return normalize_indices(raw);
    }
    if let Some(idx) = entry.get("chosen_index").and_then(Value::as_i64) {
        if idx >= 0 {
            if let Ok(idx) = i32::try_from(idx) {
                return vec![idx];
            }
        }
    }
    Vec::new()
}

fn parse_i32_array(entry: &Value, key: &str) -> Option<Vec<i32>> {
    let arr = entry.get(key)?.as_array()?;
    let raw: Vec<i32> = arr
        .iter()
        .filter_map(Value::as_i64)
        .filter(|i| *i >= 0)
        .filter_map(|i| i32::try_from(i).ok())
        .collect();
    Some(normalize_indices(raw))
}

fn parse_string_array(entry: &Value, key: &str) -> Option<Vec<String>> {
    let arr = entry.get(key)?.as_array()?;
    let items: Vec<String> = arr
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

fn format_chosen_text(choices: &[String], chosen: &[i32]) -> String {
    let labels: Vec<String> = chosen
        .iter()
        .filter_map(|idx| {
            usize::try_from(*idx)
                .ok()
                .and_then(|i| choices.get(i))
                .cloned()
        })
        .filter(|s| !s.is_empty())
        .collect();
    if labels.is_empty() {
        "(no answer)".to_string()
    } else {
        labels.join("; ")
    }
}

struct ChoiceBucket {
    index: i32,
    text: String,
    is_correct: bool,
    attempt_1_count: usize,
    attempt_2_count: usize,
}

struct QuestionAcc {
    question_id: Uuid,
    module_id: Uuid,
    doc_id: String,
    module_title: String,
    segment_id: Uuid,
    segment_position: i32,
    segment_title: String,
    prompt: String,
    correct_indices: Vec<i32>,
    canonical_choices: Vec<String>,
    choices: Vec<ChoiceBucket>,
    legacy_choice_map: HashMap<String, usize>,
    attempt_1_total: usize,
    attempt_1_miss_count: usize,
    attempt_2_total: usize,
    rewatch_attempts: usize,
    rewatch_passed: usize,
    final_cross_count: usize,
    by_work_area: BTreeMap<String, (usize, usize)>,
    final_cross_staff: Vec<FinalCrossStaffRow>,
    has_legacy_attempts: bool,
}

impl QuestionAcc {
    fn new(
        question_id: Uuid,
        module_id: Uuid,
        doc_id: String,
        module_title: String,
        segment_id: Uuid,
        segment_position: i32,
        segment_title: String,
        prompt: String,
        canonical_choices: Vec<String>,
        correct_indices: Vec<i32>,
    ) -> Self {
        let correct_set: HashSet<i32> = correct_indices.iter().copied().collect();
        let choices = canonical_choices
            .iter()
            .enumerate()
            .map(|(idx, text)| ChoiceBucket {
                index: idx as i32,
                text: text.clone(),
                is_correct: correct_set.contains(&(idx as i32)),
                attempt_1_count: 0,
                attempt_2_count: 0,
            })
            .collect();
        Self {
            question_id,
            module_id,
            doc_id,
            module_title,
            segment_id,
            segment_position,
            segment_title,
            prompt,
            correct_indices,
            canonical_choices,
            choices,
            legacy_choice_map: HashMap::new(),
            attempt_1_total: 0,
            attempt_1_miss_count: 0,
            attempt_2_total: 0,
            rewatch_attempts: 0,
            rewatch_passed: 0,
            final_cross_count: 0,
            by_work_area: BTreeMap::new(),
            final_cross_staff: Vec::new(),
            has_legacy_attempts: false,
        }
    }

    fn record_choice(&mut self, attempt_number: i32, idx: i32, snapshot_choices: Option<&[String]>) {
        let bucket_pos = if let Some(snap) = snapshot_choices {
            if let Some(snap_text) = usize::try_from(idx).ok().and_then(|i| snap.get(i)) {
                let needle = snap_text.trim().to_ascii_lowercase();
                if let Some(pos) = self
                    .canonical_choices
                    .iter()
                    .position(|c| c.trim().to_ascii_lowercase() == needle)
                {
                    pos
                } else {
                    let key = needle;
                    if let Some(&pos) = self.legacy_choice_map.get(&key) {
                        pos
                    } else {
                        let pos = self.choices.len();
                        self.choices.push(ChoiceBucket {
                            index: -1,
                            text: format!("{} (older wording)", snap_text.trim()),
                            is_correct: false,
                            attempt_1_count: 0,
                            attempt_2_count: 0,
                        });
                        self.legacy_choice_map.insert(key, pos);
                        pos
                    }
                }
            } else {
                return;
            }
        } else if let Ok(pos) = usize::try_from(idx) {
            if pos < self.canonical_choices.len() {
                pos
            } else {
                return;
            }
        } else {
            return;
        };

        if let Some(bucket) = self.choices.get_mut(bucket_pos) {
            if attempt_number == 1 {
                bucket.attempt_1_count += 1;
            } else if attempt_number == 2 {
                bucket.attempt_2_count += 1;
            }
        }
    }
}

pub(super) fn aggregate_checkpoints(
    attempts: &[CheckpointAttemptRow],
    question_metas: &[QuestionInsightMeta],
    min_attempts: usize,
) -> (CheckpointSummary, Vec<QuestionInsightRow>) {
    let meta_by_id: HashMap<Uuid, &QuestionInsightMeta> = question_metas
        .iter()
        .map(|m| (m.question_id, m))
        .collect();

    let mut acc_by_q: HashMap<Uuid, QuestionAcc> = HashMap::new();
    // Tracks (staff_id_lower, segment_id, cycle, question_id) -> missed on attempt 1
    let mut attempt_1_missed: HashMap<(String, Uuid, i32, Uuid), bool> = HashMap::new();

    for attempt in attempts {
        let Some(entries) = attempt.answers.as_array() else {
            continue;
        };
        let sid_lower = attempt.staff_id.to_ascii_lowercase();
        let area = work_area_label(&attempt.work_area);

        for entry in entries {
            let Some(qid_str) = entry.get("question_id").and_then(Value::as_str) else {
                continue;
            };
            let Ok(question_id) = Uuid::parse_str(qid_str) else {
                continue;
            };
            let chosen = parse_chosen_indices(entry);
            let snap_prompt = entry
                .get("prompt")
                .and_then(Value::as_str)
                .map(str::to_string);
            let snap_choices = parse_string_array(entry, "choices");
            let snap_correct = parse_i32_array(entry, "correct_indices");
            let has_snapshot =
                snap_prompt.is_some() && snap_choices.is_some() && snap_correct.is_some();

            let meta = meta_by_id.get(&question_id).copied();
            if !has_snapshot && meta.is_none() {
                continue;
            }

            let acc = acc_by_q.entry(question_id).or_insert_with(|| {
                if let Some(m) = meta {
                    QuestionAcc::new(
                        question_id,
                        m.module_id,
                        m.doc_id.clone(),
                        m.module_title.clone(),
                        m.segment_id,
                        m.segment_position,
                        m.segment_title.clone(),
                        m.prompt.clone(),
                        m.choices.clone(),
                        normalize_indices(m.correct_indices.clone()),
                    )
                } else {
                    QuestionAcc::new(
                        question_id,
                        attempt.module_id,
                        attempt.doc_id.clone(),
                        attempt.module_title.clone(),
                        attempt.segment_id,
                        attempt.segment_position,
                        attempt.segment_title.clone(),
                        snap_prompt.clone().unwrap_or_default(),
                        snap_choices.clone().unwrap_or_default(),
                        snap_correct.clone().unwrap_or_default(),
                    )
                }
            });

            if !has_snapshot {
                acc.has_legacy_attempts = true;
            }

            let eval_correct = snap_correct
                .as_deref()
                .unwrap_or(&acc.correct_indices);
            let is_correct = !chosen.is_empty() && chosen.as_slice() == eval_correct;

            let display_choices = snap_choices
                .as_deref()
                .unwrap_or(&acc.canonical_choices);

            if attempt.attempt_number == 1 {
                acc.attempt_1_total += 1;
                let area_entry = acc.by_work_area.entry(area.clone()).or_insert((0, 0));
                area_entry.0 += 1;
                if !is_correct {
                    acc.attempt_1_miss_count += 1;
                    area_entry.1 += 1;
                }
                attempt_1_missed.insert(
                    (sid_lower.clone(), attempt.segment_id, attempt.cycle, question_id),
                    !is_correct,
                );
                for &idx in &chosen {
                    acc.record_choice(1, idx, snap_choices.as_deref());
                }
            } else if attempt.attempt_number == 2 {
                acc.attempt_2_total += 1;
                let missed_first = attempt_1_missed
                    .get(&(sid_lower.clone(), attempt.segment_id, attempt.cycle, question_id))
                    .copied()
                    .unwrap_or(false);
                if missed_first {
                    acc.rewatch_attempts += 1;
                    if is_correct {
                        acc.rewatch_passed += 1;
                    }
                }
                if !is_correct {
                    acc.final_cross_count += 1;
                    let chosen_text = format_chosen_text(display_choices, &chosen);
                    acc.final_cross_staff.push(FinalCrossStaffRow {
                        staff_id: attempt.staff_id.clone(),
                        staff_name: attempt.staff_name.clone(),
                        work_area: area.clone(),
                        attempted_at: attempt.created_at,
                        chosen_text,
                    });
                }
                for &idx in &chosen {
                    acc.record_choice(2, idx, snap_choices.as_deref());
                }
            }
        }
    }

    let mut sum_a1_total = 0usize;
    let mut sum_a1_miss = 0usize;
    let mut sum_rewatch = 0usize;
    let mut sum_rewatch_pass = 0usize;
    let mut sum_final_cross = 0usize;

    let mut questions: Vec<QuestionInsightRow> = Vec::new();
    for mut acc in acc_by_q.into_values() {
        sum_a1_total += acc.attempt_1_total;
        sum_a1_miss += acc.attempt_1_miss_count;
        sum_rewatch += acc.rewatch_attempts;
        sum_rewatch_pass += acc.rewatch_passed;
        sum_final_cross += acc.final_cross_count;

        if acc.attempt_1_total < min_attempts {
            continue;
        }

        acc.final_cross_staff
            .sort_by(|a, b| b.attempted_at.cmp(&a.attempted_at));
        let final_cross_staff_total = acc.final_cross_staff.len();
        acc.final_cross_staff.truncate(FINAL_CROSS_STAFF_LIMIT);

        let a1_total = acc.attempt_1_total;
        let a2_total = acc.attempt_2_total;
        let choices = acc
            .choices
            .into_iter()
            .map(|c| ChoiceStat {
                index: c.index,
                text: c.text,
                is_correct: c.is_correct,
                attempt_1_count: c.attempt_1_count,
                attempt_1_rate: rate(c.attempt_1_count, a1_total),
                attempt_2_count: c.attempt_2_count,
                attempt_2_rate: rate(c.attempt_2_count, a2_total),
            })
            .collect();

        let mut by_work_area: Vec<WorkAreaMissStat> = acc
            .by_work_area
            .into_iter()
            .map(|(work_area, (attempts, miss_count))| WorkAreaMissStat {
                work_area,
                attempts,
                miss_count,
                miss_rate: rate(miss_count, attempts),
            })
            .collect();
        by_work_area.sort_by(|a, b| {
            let ra = a.miss_rate.unwrap_or(0.0);
            let rb = b.miss_rate.unwrap_or(0.0);
            rb.partial_cmp(&ra)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.miss_count.cmp(&a.miss_count))
                .then_with(|| a.work_area.cmp(&b.work_area))
        });

        questions.push(QuestionInsightRow {
            question_id: acc.question_id,
            module_id: acc.module_id,
            doc_id: acc.doc_id,
            module_title: acc.module_title,
            segment_id: acc.segment_id,
            segment_position: acc.segment_position,
            segment_title: acc.segment_title,
            prompt: acc.prompt,
            is_multi_select: acc.correct_indices.len() > 1,
            attempt_1_total: acc.attempt_1_total,
            attempt_1_miss_count: acc.attempt_1_miss_count,
            attempt_1_miss_rate: rate(acc.attempt_1_miss_count, acc.attempt_1_total),
            attempt_2_total: acc.attempt_2_total,
            rewatch_attempts: acc.rewatch_attempts,
            rewatch_passed: acc.rewatch_passed,
            rewatch_recovery_rate: rate(acc.rewatch_passed, acc.rewatch_attempts),
            final_cross_count: acc.final_cross_count,
            final_cross_rate: rate(acc.final_cross_count, acc.attempt_1_total),
            choices,
            by_work_area,
            final_cross_staff: acc.final_cross_staff,
            final_cross_staff_total,
            has_legacy_attempts: acc.has_legacy_attempts,
        });
    }

    questions.sort_by(|a, b| {
        let ra = a.attempt_1_miss_rate.unwrap_or(0.0);
        let rb = b.attempt_1_miss_rate.unwrap_or(0.0);
        rb.partial_cmp(&ra)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.attempt_1_miss_count.cmp(&a.attempt_1_miss_count))
            .then_with(|| b.final_cross_count.cmp(&a.final_cross_count))
    });

    let summary = CheckpointSummary {
        attempt_1_total: sum_a1_total,
        attempt_1_miss_count: sum_a1_miss,
        attempt_1_miss_rate: rate(sum_a1_miss, sum_a1_total),
        rewatch_attempts: sum_rewatch,
        rewatch_passed: sum_rewatch_pass,
        rewatch_recovery_rate: rate(sum_rewatch_pass, sum_rewatch),
        final_cross_count: sum_final_cross,
        stalled_at_checkpoint_count: 0,
    };

    (summary, questions)
}

pub(super) async fn checkpoints(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<CheckpointsQuery>,
) -> Result<Json<CheckpointsResponse>, ApiError> {
    require_admin(&state, &headers).await?;
    let now = Utc::now();
    let since = parse_range_since(query.range.as_deref(), now);
    let work_area_filter = clean_filter(query.work_area.as_deref());
    let min_attempts = query.min_attempts.unwrap_or(5).clamp(1, 1000);

    let (
        attempts,
        question_metas,
        all_progress,
        segments_meta,
        all_employees,
        all_completions,
        segment_counts_vec,
    ) = tokio::try_join!(
        state
            .db
            .list_checkpoint_attempts(since, work_area_filter.as_deref(), query.module_id),
        state.db.list_questions_for_insights(query.module_id),
        state.db.list_all_progress_for_insights(),
        state.db.list_segments_for_dropoffs(query.module_id),
        state.db.list_all_employees(),
        state.db.list_completions_for_insights(),
        state.db.list_module_segment_counts(),
    )?;

    let (mut summary, questions) = aggregate_checkpoints(&attempts, &question_metas, min_attempts);

    let employee_by_id: HashMap<String, &Employee> = all_employees
        .iter()
        .map(|e| (e.staff_id.to_ascii_lowercase(), e))
        .collect();
    let segment_counts: HashMap<Uuid, i32> = segment_counts_vec.into_iter().collect();
    let seg_meta_by_key: HashMap<(Uuid, i32), &SegmentDropoffMeta> = segments_meta
        .iter()
        .map(|s| ((s.module_id, s.segment_position), s))
        .collect();

    let mut completions_by_key: HashMap<(String, Uuid), Vec<&CompletionInsightRow>> =
        HashMap::new();
    for c in &all_completions {
        completions_by_key
            .entry((c.staff_id.to_ascii_lowercase(), c.module_id))
            .or_default()
            .push(c);
    }

    let mut dropoff_counts: HashMap<(Uuid, i32), (usize, usize)> = HashMap::new();
    let mut stalled_total = 0usize;
    for p in &all_progress {
        if query.module_id.map_or(false, |id| p.module_id != id) {
            continue;
        }
        let sid_lower = p.staff_id.to_ascii_lowercase();
        if let Some(wa) = work_area_filter.as_deref() {
            let matches = employee_by_id
                .get(&sid_lower)
                .map(|e| e.work_area.eq_ignore_ascii_case(wa))
                .unwrap_or(false);
            if !matches {
                continue;
            }
        }
        let seg_count = *segment_counts.get(&p.module_id).unwrap_or(&0);
        let pair_completions = completions_by_key
            .get(&(sid_lower, p.module_id))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (active, stalled) = is_progress_active(p, seg_count, pair_completions, now);
        if !active {
            continue;
        }
        if !seg_meta_by_key.contains_key(&(p.module_id, p.unlocked_segment)) {
            continue;
        }
        let entry = dropoff_counts
            .entry((p.module_id, p.unlocked_segment))
            .or_insert((0, 0));
        if stalled {
            entry.0 += 1;
            stalled_total += 1;
        } else {
            entry.1 += 1;
        }
    }

    summary.stalled_at_checkpoint_count = stalled_total;

    let mut dropoffs: Vec<DropoffRow> = dropoff_counts
        .into_iter()
        .filter(|(_, (stalled, _))| *stalled > 0)
        .filter_map(|((module_id, seg_pos), (stalled_count, active_count))| {
            let meta = seg_meta_by_key.get(&(module_id, seg_pos))?;
            Some(DropoffRow {
                module_id,
                doc_id: meta.doc_id.clone(),
                module_title: meta.module_title.clone(),
                segment_position: seg_pos,
                segment_title: meta.segment_title.clone(),
                stalled_count,
                active_count,
            })
        })
        .collect();
    dropoffs.sort_by(|a, b| {
        b.stalled_count
            .cmp(&a.stalled_count)
            .then_with(|| b.active_count.cmp(&a.active_count))
            .then_with(|| a.doc_id.cmp(&b.doc_id))
    });
    dropoffs.truncate(DROPOFF_LIMIT);

    Ok(Json(CheckpointsResponse {
        summary,
        questions,
        dropoffs,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn utc_from_ymd(year: i32, month: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, 12, 0, 0).unwrap()
    }

    #[test]
    fn classify_rollout_status_swp_precedence_and_lms_fallback() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let older_comp = utc_from_ymd(2025, 5, 1);
        let newer_comp = utc_from_ymd(2026, 6, 10);

        let overdue_cache = SwpStatusCacheRow {
            staff_id: "1001".into(),
            doc_id: "10".into(),
            status: "Over Due".into(),
            last_completed: None,
            next_due: None,
            synced_at: utc_from_ymd(2026, 6, 1),
        };
        assert_eq!(
            classify_rollout_status(Some(&overdue_cache), Some(older_comp), Some(12), false, today),
            RolloutStatus::Overdue
        );
        // Newer LMS completion overrides stale SWP cache.
        assert_eq!(
            classify_rollout_status(Some(&overdue_cache), Some(newer_comp), Some(12), false, today),
            RolloutStatus::Current
        );

        let due_soon_cache = SwpStatusCacheRow {
            status: "Due Soon".into(),
            synced_at: utc_from_ymd(2026, 6, 12),
            ..overdue_cache.clone()
        };
        assert_eq!(
            classify_rollout_status(Some(&due_soon_cache), Some(older_comp), Some(12), false, today),
            RolloutStatus::DueSoon
        );

        let current_cache = SwpStatusCacheRow {
            status: "Current".into(),
            synced_at: utc_from_ymd(2026, 6, 12),
            ..overdue_cache
        };
        assert_eq!(
            classify_rollout_status(Some(&current_cache), Some(older_comp), Some(12), false, today),
            RolloutStatus::Current
        );
        assert_eq!(
            classify_rollout_status(Some(&current_cache), Some(older_comp), Some(12), true, today),
            RolloutStatus::InProgress
        );

        // LMS-native fallback with lifetime_months boundaries.
        let due_yesterday = utc_from_ymd(2025, 6, 14);
        let due_in_30d = utc_from_ymd(2025, 7, 15);
        let due_in_31d = utc_from_ymd(2025, 7, 16);
        assert_eq!(
            classify_rollout_status(None, Some(due_yesterday), Some(12), false, today),
            RolloutStatus::Overdue
        );
        assert_eq!(
            classify_rollout_status(None, Some(due_in_30d), Some(12), false, today),
            RolloutStatus::DueSoon
        );
        assert_eq!(
            classify_rollout_status(None, Some(due_in_31d), Some(12), false, today),
            RolloutStatus::Current
        );
        assert_eq!(
            classify_rollout_status(None, None, Some(12), true, today),
            RolloutStatus::InProgress
        );
        assert_eq!(
            classify_rollout_status(None, None, Some(12), false, today),
            RolloutStatus::ToBeDone
        );
    }

    #[test]
    fn is_progress_active_handles_cycles_and_legacy_completions() {
        let now = utc_from_ymd(2026, 6, 15);
        let module_id = Uuid::new_v4();
        let completed_cycle_1 = CompletionInsightRow {
            staff_id: "1001".into(),
            module_id,
            doc_id: "10".into(),
            cycle: Some(1),
            completed_at: now - Duration::days(2),
        };
        let p_done = ProgressInsightRow {
            staff_id: "1001".into(),
            module_id,
            cycle: 1,
            unlocked_segment: 1,
            segment_results: json!({ "0": "tick" }),
            updated_at: now - Duration::days(2),
        };
        assert_eq!(
            is_progress_active(&p_done, 1, &[&completed_cycle_1], now),
            (false, false)
        );

        let p_refresher_stalled = ProgressInsightRow {
            cycle: 2,
            unlocked_segment: 0,
            segment_results: json!({}),
            updated_at: now - Duration::days(9),
            ..p_done.clone()
        };
        assert_eq!(
            is_progress_active(&p_refresher_stalled, 1, &[&completed_cycle_1], now),
            (true, true)
        );

        let legacy_completion = CompletionInsightRow {
            cycle: None,
            ..completed_cycle_1
        };
        assert_eq!(
            is_progress_active(&p_done, 1, &[&legacy_completion], now),
            (false, false)
        );
    }

    #[test]
    fn aggregate_checkpoints_single_multi_snapshot_legacy_and_recovery() {
        let mod_id = Uuid::new_v4();
        let seg_id = Uuid::new_v4();
        let q1_id = Uuid::new_v4();
        let q2_id = Uuid::new_v4();

        let metas = vec![
            QuestionInsightMeta {
                question_id: q1_id,
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                question_position: 0,
                prompt: "Current Q1 prompt".into(),
                choices: vec!["Stop".into(), "Go".into()],
                correct_indices: vec![0],
            },
            QuestionInsightMeta {
                question_id: q2_id,
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                question_position: 1,
                prompt: "Select all PPE".into(),
                choices: vec!["Gloves".into(), "Helmet".into(), "None".into()],
                correct_indices: vec![0, 1],
            },
        ];

        let t1 = utc_from_ymd(2026, 6, 1);
        let t2 = utc_from_ymd(2026, 6, 2);
        let t3 = utc_from_ymd(2026, 6, 3);
        let t4 = utc_from_ymd(2026, 6, 4);

        let attempts = vec![
            // Staff A: Attempt 1 misses Q1 (legacy row without snapshot), passes Q2
            CheckpointAttemptRow {
                staff_id: "1001".into(),
                staff_name: "Alice".into(),
                work_area: "Workshop".into(),
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                cycle: 1,
                attempt_number: 1,
                passed: false,
                answers: json!([
                    { "question_id": q1_id, "chosen_indices": [1] },
                    { "question_id": q2_id, "chosen_indices": [0, 1] }
                ]),
                created_at: t1,
            },
            // Staff A: Attempt 2 passes BOTH (only Q1 counts as rewatch recovery!)
            CheckpointAttemptRow {
                staff_id: "1001".into(),
                staff_name: "Alice".into(),
                work_area: "Workshop".into(),
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                cycle: 1,
                attempt_number: 2,
                passed: true,
                answers: json!([
                    {
                        "question_id": q1_id,
                        "prompt": "Old Q1",
                        "choices": ["Old Stop", "Old Go"],
                        "correct_indices": [0],
                        "chosen_indices": [0]
                    },
                    {
                        "question_id": q2_id,
                        "prompt": "Select all PPE",
                        "choices": ["Gloves", "Helmet", "None"],
                        "correct_indices": [0, 1],
                        "chosen_indices": [0, 1]
                    }
                ]),
                created_at: t2,
            },
            // Staff B: Attempt 1 misses Q2 (only picked Gloves), passes Q1
            CheckpointAttemptRow {
                staff_id: "1002".into(),
                staff_name: "Bob".into(),
                work_area: "Warehouse".into(),
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                cycle: 1,
                attempt_number: 1,
                passed: false,
                answers: json!([
                    {
                        "question_id": q1_id,
                        "prompt": "Current Q1 prompt",
                        "choices": ["Stop", "Go"],
                        "correct_indices": [0],
                        "chosen_indices": [0]
                    },
                    {
                        "question_id": q2_id,
                        "prompt": "Select all PPE",
                        "choices": ["Gloves", "Helmet", "None"],
                        "correct_indices": [0, 1],
                        "chosen_indices": [0]
                    }
                ]),
                created_at: t3,
            },
            // Staff B: Attempt 2 still misses Q2 (final cross)
            CheckpointAttemptRow {
                staff_id: "1002".into(),
                staff_name: "Bob".into(),
                work_area: "Warehouse".into(),
                module_id: mod_id,
                doc_id: "101".into(),
                module_title: "LMC Safety".into(),
                segment_id: seg_id,
                segment_position: 0,
                segment_title: "Intro".into(),
                cycle: 1,
                attempt_number: 2,
                passed: false,
                answers: json!([
                    {
                        "question_id": q1_id,
                        "prompt": "Current Q1 prompt",
                        "choices": ["Stop", "Go"],
                        "correct_indices": [0],
                        "chosen_indices": [0]
                    },
                    {
                        "question_id": q2_id,
                        "prompt": "Select all PPE",
                        "choices": ["Gloves", "Helmet", "None"],
                        "correct_indices": [0, 1],
                        "chosen_indices": [2]
                    }
                ]),
                created_at: t4,
            },
        ];

        let (summary, questions) = aggregate_checkpoints(&attempts, &metas, 1);
        assert_eq!(summary.attempt_1_total, 4);
        assert_eq!(summary.attempt_1_miss_count, 2);
        assert_eq!(summary.rewatch_attempts, 2);
        assert_eq!(summary.rewatch_passed, 1);
        assert_eq!(summary.final_cross_count, 1);

        let q1 = questions.iter().find(|q| q.question_id == q1_id).unwrap();
        assert!(q1.has_legacy_attempts);
        assert_eq!(q1.attempt_1_miss_count, 1);
        assert_eq!(q1.rewatch_attempts, 1);
        assert_eq!(q1.rewatch_passed, 1);
        assert!(q1
            .choices
            .iter()
            .any(|c| c.index == -1 && c.text == "Old Stop (older wording)" && c.attempt_2_count == 1));
        assert_eq!(q1.by_work_area[0].work_area, "Workshop");
        assert_eq!(q1.by_work_area[0].miss_count, 1);

        let q2 = questions.iter().find(|q| q.question_id == q2_id).unwrap();
        assert!(q2.is_multi_select);
        assert!(q2.has_legacy_attempts);
        assert_eq!(q2.final_cross_count, 1);
        assert_eq!(q2.final_cross_staff.len(), 1);
        assert_eq!(q2.final_cross_staff[0].staff_id, "1002");
        assert_eq!(q2.final_cross_staff[0].chosen_text, "None");
    }
}
