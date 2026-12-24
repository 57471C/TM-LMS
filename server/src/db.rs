use std::path::PathBuf;
use std::str::FromStr;

use anyhow::Context;
use chrono::{DateTime, Utc};
use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use serde_json::Value;
use tokio_postgres::Row;
use uuid::Uuid;

use crate::models::*;

const MIGRATE_LOCK: i64 = 8_675_309;

#[derive(Debug, Clone)]
pub struct GateAttemptOutcome {
    pub attempt_number: i32,
    pub action: &'static str,
    pub segment_result: Option<&'static str>,
    pub unlocked_segment: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateAttemptError {
    NotStarted,
    NotActive,
    AlreadyDecided,
    NoTriesLeft,
}

#[derive(Clone)]
pub struct Db {
    pool: Pool,
}

impl Db {
    pub async fn connect(database_url: &str) -> anyhow::Result<Self> {
        let pg_config =
            tokio_postgres::Config::from_str(database_url).context("parse DATABASE_URL")?;
        let manager = Manager::from_config(
            pg_config,
            tokio_postgres::NoTls,
            ManagerConfig {
                recycling_method: RecyclingMethod::Fast,
            },
        );
        let pool = Pool::builder(manager).max_size(16).build()?;
        Ok(Self { pool })
    }

    pub async fn migrate(&self) -> anyhow::Result<()> {
        let mut client = self.pool.get().await?;
        client
            .execute("SELECT pg_advisory_lock($1)", &[&MIGRATE_LOCK])
            .await?;
        let result = apply_migrations(&mut client).await;
        let _ = client
            .execute("SELECT pg_advisory_unlock($1)", &[&MIGRATE_LOCK])
            .await;
        result
    }

    pub async fn get_employee(&self, staff_id: &str) -> anyhow::Result<Option<Employee>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT staff_id, name, work_area FROM employees WHERE staff_id = $1",
                &[&staff_id],
            )
            .await?;
        Ok(row.map(|row| Employee {
            staff_id: row.get("staff_id"),
            name: row.get("name"),
            work_area: row.get("work_area"),
        }))
    }

    pub async fn get_employees_by_ids(
        &self,
        staff_ids: &[String],
    ) -> anyhow::Result<Vec<Employee>> {
        if staff_ids.is_empty() {
            return Ok(Vec::new());
        }
        let lowered: Vec<String> = staff_ids.iter().map(|id| id.to_ascii_lowercase()).collect();
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT staff_id, name, work_area
                 FROM employees
                 WHERE LOWER(staff_id) = ANY($1)
                 ORDER BY staff_id",
                &[&lowered],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| Employee {
                staff_id: row.get("staff_id"),
                name: row.get("name"),
                work_area: row.get("work_area"),
            })
            .collect())
    }

    pub async fn search_employees(
        &self,
        query: &str,
        limit: i64,
    ) -> anyhow::Result<Vec<Employee>> {
        let trimmed = query.trim();
        let client = self.pool.get().await?;
        let rows = if trimmed.is_empty() {
            client
                .query(
                    "SELECT staff_id, name, work_area
                     FROM employees
                     ORDER BY staff_id
                     LIMIT $1",
                    &[&limit],
                )
                .await?
        } else {
            let escaped = trimmed
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let contains = format!("%{escaped}%");
            let prefix = format!("{escaped}%");
            client
                .query(
                    "SELECT staff_id, name, work_area
                     FROM employees
                     WHERE staff_id ILIKE $1 ESCAPE '\\'
                        OR name ILIKE $1 ESCAPE '\\'
                        OR work_area ILIKE $1 ESCAPE '\\'
                     ORDER BY
                         CASE
                             WHEN LOWER(staff_id) = LOWER($2) THEN 0
                             WHEN LOWER(staff_id) LIKE LOWER($3) ESCAPE '\\' THEN 1
                             ELSE 2
                         END,
                         staff_id
                     LIMIT $4",
                    &[&contains, &trimmed, &prefix, &limit],
                )
                .await?
        };
        Ok(rows
            .into_iter()
            .map(|row| Employee {
                staff_id: row.get("staff_id"),
                name: row.get("name"),
                work_area: row.get("work_area"),
            })
            .collect())
    }

    pub async fn upsert_employee(
        &self,
        staff_id: &str,
        name: &str,
        work_area: &str,
    ) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO employees (staff_id, name, work_area, cached_at)
                 VALUES ($1, $2, $3, now())
                 ON CONFLICT (staff_id) DO UPDATE
                 SET name = EXCLUDED.name, work_area = EXCLUDED.work_area, cached_at = now()",
                &[&staff_id, &name, &work_area],
            )
            .await?;
        let trimmed = work_area.trim();
        if !trimmed.is_empty() {
            client
                .execute(
                    "INSERT INTO work_areas (name) VALUES ($1) ON CONFLICT DO NOTHING",
                    &[&trimmed],
                )
                .await?;
        }
        Ok(())
    }

    pub async fn list_work_areas(&self) -> anyhow::Result<Vec<String>> {
        let client = self.pool.get().await?;
        let rows = client
            .query("SELECT name FROM work_areas ORDER BY LOWER(name), name", &[])
            .await?;
        Ok(rows.into_iter().map(|row| row.get("name")).collect())
    }

    pub async fn upsert_work_area(&self, name: &str) -> anyhow::Result<String> {
        let trimmed = name.trim();
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO work_areas (name) VALUES ($1) ON CONFLICT DO NOTHING",
                &[&trimmed],
            )
            .await?;
        let row = client
            .query_one(
                "SELECT name FROM work_areas WHERE LOWER(name) = LOWER($1)",
                &[&trimmed],
            )
            .await?;
        Ok(row.get("name"))
    }

    pub async fn modules_using_work_area(&self, name: &str) -> anyhow::Result<Vec<String>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT doc_id
                 FROM modules
                 WHERE EXISTS (
                     SELECT 1 FROM unnest(work_areas) AS a WHERE LOWER(a) = LOWER($1)
                 )
                 ORDER BY doc_id",
                &[&name],
            )
            .await?;
        Ok(rows.into_iter().map(|row| row.get("doc_id")).collect())
    }

    pub async fn delete_work_area(&self, name: &str) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let deleted = client
            .execute(
                "DELETE FROM work_areas WHERE LOWER(name) = LOWER($1)",
                &[&name],
            )
            .await?;
        Ok(deleted > 0)
    }

    pub async fn completions_for_staff(
        &self,
        staff_id: &str,
    ) -> anyhow::Result<Vec<CompletionSummary>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT c.doc_id, m.title, c.completed_at
                 FROM completions c
                 JOIN modules m ON m.id = c.module_id
                 WHERE c.staff_id = $1
                 ORDER BY c.completed_at DESC",
                &[&staff_id],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| CompletionSummary {
                doc_id: row.get("doc_id"),
                title: row.get("title"),
                completed_at: row.get("completed_at"),
            })
            .collect())
    }

    pub async fn list_modules(
        &self,
        staff_id: &str,
        employee_work_area: &str,
        work_area_filter: Option<&str>,
    ) -> anyhow::Result<Vec<ModuleListItem>> {
        let client = self.pool.get().await?;
        let filter = work_area_filter.map(|value| value.to_string());
        let rows = client
            .query(
                "SELECT m.id, m.doc_id, m.title, m.work_areas, m.lifetime_months,
                        (SELECT MAX(c.completed_at) FROM completions c
                         WHERE c.staff_id = $1 AND c.module_id = m.id) AS last_completed_at,
                        COALESCE(p.unlocked_segment, 0) AS unlocked_segment,
                        COALESCE(p.position_seconds, 0) AS position_seconds,
                        COALESCE(p.segment_results, '{}'::jsonb) AS segment_results,
                        (p.staff_id IS NOT NULL) AS has_progress,
                        (SELECT COUNT(*)::int FROM segments s WHERE s.module_id = m.id) AS segment_count,
                        t.updated_at AS thumbnail_updated_at
                 FROM modules m
                 LEFT JOIN progress p ON p.module_id = m.id AND p.staff_id = $1
                 LEFT JOIN module_thumbnails t ON t.module_id = m.id
                 WHERE m.visible
                   AND (
                       (cardinality(m.work_areas) = 0 AND cardinality(m.staff_ids) = 0)
                       OR EXISTS (
                           SELECT 1 FROM unnest(m.work_areas) AS a
                           WHERE LOWER(a) = LOWER($2)
                       )
                       OR EXISTS (
                           SELECT 1 FROM unnest(m.staff_ids) AS s
                           WHERE LOWER(s) = LOWER($1)
                       )
                   )
                   AND (
                       $3::text IS NULL
                       OR EXISTS (
                           SELECT 1 FROM unnest(m.work_areas) AS a
                           WHERE LOWER(a) = LOWER($3)
                       )
                   )
                 ORDER BY m.title",
                &[&staff_id, &employee_work_area, &filter],
            )
            .await?;
        Ok(rows.into_iter().map(module_list_item).collect())
    }

    pub async fn work_areas_for(&self, employee_work_area: &str) -> anyhow::Result<Vec<String>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT DISTINCT a
                 FROM modules, unnest(modules.work_areas) AS a
                 WHERE visible AND LOWER(a) = LOWER($1)
                 ORDER BY a",
                &[&employee_work_area],
            )
            .await?;
        Ok(rows.into_iter().map(|row| row.get("a")).collect())
    }

    pub async fn module_detail(
        &self,
        id: Uuid,
    ) -> anyhow::Result<Option<(Module, Vec<SegmentFull>)>> {
        let client = self.pool.get().await?;
        let Some(row) = client
            .query_opt(
                "SELECT m.id, m.doc_id, m.title, m.work_areas, m.staff_ids, m.lifetime_months, m.filehold_enabled, m.swp_sync_enabled, m.visible, m.video_filename, t.updated_at AS thumbnail_updated_at
                 FROM modules m
                 LEFT JOIN module_thumbnails t ON t.module_id = m.id
                 WHERE m.id = $1",
                &[&id],
            )
            .await?
        else {
            return Ok(None);
        };
        let module = module_from(&row);
        let segment_rows = client
            .query(
                "SELECT id, position, title, start_seconds, gate_seconds
                 FROM segments WHERE module_id = $1 ORDER BY position",
                &[&id],
            )
            .await?;
        let segment_ids: Vec<Uuid> = segment_rows.iter().map(|row| row.get("id")).collect();
        let question_rows = if segment_ids.is_empty() {
            Vec::new()
        } else {
            client
                .query(
                    "SELECT id, segment_id, position, prompt, choices, correct_indices
                     FROM questions WHERE segment_id = ANY($1)
                     ORDER BY position",
                    &[&segment_ids],
                )
                .await?
        };
        let mut segments: Vec<SegmentFull> = segment_rows
            .iter()
            .map(|row| SegmentFull {
                id: row.get("id"),
                position: row.get("position"),
                title: row.get("title"),
                start_seconds: row.get("start_seconds"),
                gate_seconds: row.get("gate_seconds"),
                questions: Vec::new(),
            })
            .collect();
        for row in question_rows {
            let segment_id: Uuid = row.get("segment_id");
            let choices = string_list(row.get("choices"));
            if let Some(segment) = segments.iter_mut().find(|segment| segment.id == segment_id) {
                segment.questions.push(QuestionFull {
                    id: row.get("id"),
                    position: row.get("position"),
                    prompt: row.get("prompt"),
                    choices,
                    correct_indices: row.get("correct_indices"),
                });
            }
        }
        Ok(Some((module, segments)))
    }

    pub async fn get_progress(
        &self,
        staff_id: &str,
        module_id: Uuid,
    ) -> anyhow::Result<Option<Progress>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT staff_id, module_id, cycle, unlocked_segment, position_seconds, segment_results
                 FROM progress WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id],
            )
            .await?;
        Ok(row.as_ref().map(progress_from))
    }

    pub async fn ensure_progress(
        &self,
        staff_id: &str,
        module_id: Uuid,
    ) -> anyhow::Result<Progress> {
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO progress (staff_id, module_id) VALUES ($1, $2)
                 ON CONFLICT (staff_id, module_id) DO NOTHING",
                &[&staff_id, &module_id],
            )
            .await?;
        let row = client
            .query_one(
                "SELECT staff_id, module_id, cycle, unlocked_segment, position_seconds, segment_results
                 FROM progress WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id],
            )
            .await?;
        Ok(progress_from(&row))
    }

    pub async fn restart_cycle(&self, staff_id: &str, module_id: Uuid) -> anyhow::Result<Progress> {
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO progress (staff_id, module_id) VALUES ($1, $2)
                 ON CONFLICT (staff_id, module_id) DO NOTHING",
                &[&staff_id, &module_id],
            )
            .await?;
        let row = client
            .query_one(
                "UPDATE progress
                 SET cycle = cycle + 1,
                     unlocked_segment = 0,
                     position_seconds = 0,
                     segment_results = '{}'::jsonb,
                     updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2
                 RETURNING staff_id, module_id, cycle, unlocked_segment, position_seconds, segment_results",
                &[&staff_id, &module_id],
            )
            .await?;
        Ok(progress_from(&row))
    }

    pub async fn save_position(
        &self,
        staff_id: &str,
        module_id: Uuid,
        position_seconds: f64,
    ) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "UPDATE progress SET position_seconds = $3, updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id, &position_seconds],
            )
            .await?;
        Ok(())
    }

    pub async fn record_gate_attempt(
        &self,
        staff_id: &str,
        module_id: Uuid,
        segment_id: Uuid,
        segment_position: i32,
        start_seconds: f64,
        attempts_allowed: i32,
        passed: bool,
        answers: &Value,
    ) -> anyhow::Result<Result<GateAttemptOutcome, GateAttemptError>> {
        let mut client = self.pool.get().await?;
        let tx = client.transaction().await?;
        let Some(progress_row) = tx
            .query_opt(
                "SELECT cycle, unlocked_segment, segment_results
                 FROM progress
                 WHERE staff_id = $1 AND module_id = $2
                 FOR UPDATE",
                &[&staff_id, &module_id],
            )
            .await?
        else {
            return Ok(Err(GateAttemptError::NotStarted));
        };
        let cycle: i32 = progress_row.get("cycle");
        let unlocked_segment: i32 = progress_row.get("unlocked_segment");
        let segment_results: Value = progress_row.get("segment_results");

        if segment_position != unlocked_segment {
            return Ok(Err(GateAttemptError::NotActive));
        }
        let key = segment_position.to_string();
        if segment_results.get(&key).is_some() {
            return Ok(Err(GateAttemptError::AlreadyDecided));
        }
        let count_row = tx
            .query_one(
                "SELECT COUNT(*)::int AS n FROM quiz_attempts
                 WHERE staff_id = $1 AND segment_id = $2 AND cycle = $3",
                &[&staff_id, &segment_id, &cycle],
            )
            .await?;
        let used: i32 = count_row.get("n");
        if used >= attempts_allowed {
            return Ok(Err(GateAttemptError::NoTriesLeft));
        }

        let attempt_number = used + 1;
        let attempt_id = Uuid::new_v4();
        tx.execute(
            "INSERT INTO quiz_attempts
                (id, staff_id, segment_id, cycle, attempt_number, passed, answers)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                &attempt_id,
                &staff_id,
                &segment_id,
                &cycle,
                &attempt_number,
                &passed,
                answers,
            ],
        )
        .await?;

        let outcome = if passed {
            let next_unlocked = segment_position + 1;
            tx.execute(
                "UPDATE progress
                 SET segment_results = segment_results || jsonb_build_object($3::text, 'tick'::text),
                     unlocked_segment = $4,
                     updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id, &key, &next_unlocked],
            )
            .await?;
            GateAttemptOutcome {
                attempt_number,
                action: "continue",
                segment_result: Some("tick"),
                unlocked_segment: next_unlocked,
            }
        } else if attempt_number < attempts_allowed {
            tx.execute(
                "UPDATE progress
                 SET position_seconds = $3,
                     updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id, &start_seconds],
            )
            .await?;
            GateAttemptOutcome {
                attempt_number,
                action: "restart",
                segment_result: None,
                unlocked_segment,
            }
        } else {
            let next_unlocked = segment_position + 1;
            tx.execute(
                "UPDATE progress
                 SET segment_results = segment_results || jsonb_build_object($3::text, 'cross'::text),
                     unlocked_segment = $4,
                     updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id, &key, &next_unlocked],
            )
            .await?;
            GateAttemptOutcome {
                attempt_number,
                action: "continue",
                segment_result: Some("cross"),
                unlocked_segment: next_unlocked,
            }
        };

        tx.commit().await?;
        Ok(Ok(outcome))
    }

    pub async fn mark_watched(&self, staff_id: &str, module_id: Uuid) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "UPDATE progress
                 SET unlocked_segment = GREATEST(unlocked_segment, 1),
                     updated_at = now()
                 WHERE staff_id = $1 AND module_id = $2",
                &[&staff_id, &module_id],
            )
            .await?;
        Ok(())
    }

    pub async fn latest_attempts(
        &self,
        staff_id: &str,
        cycle: i32,
        segment_ids: &[Uuid],
    ) -> anyhow::Result<Vec<AttemptRecord>> {
        if segment_ids.is_empty() {
            return Ok(Vec::new());
        }
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT DISTINCT ON (segment_id) segment_id, passed, answers, attempt_number
                 FROM quiz_attempts
                 WHERE staff_id = $1 AND cycle = $2 AND segment_id = ANY($3)
                 ORDER BY segment_id, attempt_number DESC",
                &[&staff_id, &cycle, &segment_ids],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| AttemptRecord {
                segment_id: row.get("segment_id"),
                passed: row.get("passed"),
                answers: row.get("answers"),
                attempt_number: row.get("attempt_number"),
            })
            .collect())
    }

    pub async fn has_completion(&self, staff_id: &str, module_id: Uuid) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let row = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM completions WHERE staff_id = $1 AND module_id = $2) AS yes",
                &[&staff_id, &module_id],
            )
            .await?;
        Ok(row.get("yes"))
    }

    pub async fn has_completion_for_cycle(
        &self,
        staff_id: &str,
        module_id: Uuid,
        cycle: i32,
    ) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let row = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM completions WHERE staff_id = $1 AND module_id = $2 AND cycle = $3) AS yes",
                &[&staff_id, &module_id, &cycle],
            )
            .await?;
        Ok(row.get("yes"))
    }

    pub async fn insert_completion(
        &self,
        draft: &NewCompletion,
    ) -> anyhow::Result<CompletionRecord> {
        let client = self.pool.get().await?;
        let id = Uuid::new_v4();
        let row = client
            .query_one(
                "INSERT INTO completions
                    (id, staff_id, module_id, doc_id, cycle, segment_results, signature_png, pdf)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 RETURNING id, staff_id, module_id, doc_id, completed_at, segment_results,
                           signature_png, pdf, swp_status, filehold_status, filehold_id",
                &[
                    &id,
                    &draft.staff_id,
                    &draft.module_id,
                    &draft.doc_id,
                    &draft.cycle,
                    &draft.segment_results,
                    &draft.signature_png,
                    &draft.pdf,
                ],
            )
            .await?;
        Ok(completion_from(&row))
    }

    pub async fn update_completion_status(
        &self,
        id: Uuid,
        swp_status: &str,
        filehold_status: &str,
        filehold_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        let filehold_id = filehold_id.map(|value| value.to_string());
        client
            .execute(
                "UPDATE completions
                 SET swp_status = $2, filehold_status = $3, filehold_id = $4
                 WHERE id = $1",
                &[&id, &swp_status, &filehold_status, &filehold_id],
            )
            .await?;
        Ok(())
    }

    pub async fn set_swp_status(&self, id: Uuid, status: &str) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "UPDATE completions SET swp_status = $2 WHERE id = $1",
                &[&id, &status],
            )
            .await?;
        Ok(())
    }

    pub async fn set_filehold_status(
        &self,
        id: Uuid,
        status: &str,
        filehold_id: Option<&str>,
    ) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        let filehold_id = filehold_id.map(|value| value.to_string());
        client
            .execute(
                "UPDATE completions SET filehold_status = $2, filehold_id = COALESCE($3, filehold_id) WHERE id = $1",
                &[&id, &status, &filehold_id],
            )
            .await?;
        Ok(())
    }

    pub async fn get_completion(&self, id: Uuid) -> anyhow::Result<Option<CompletionRecord>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id, staff_id, module_id, doc_id, completed_at, segment_results,
                        signature_png, pdf, swp_status, filehold_status, filehold_id
                 FROM completions WHERE id = $1",
                &[&id],
            )
            .await?;
        Ok(row.as_ref().map(completion_from))
    }

    pub async fn admin_list_completions(
        &self,
        q: Option<&str>,
        work_area: Option<&str>,
        module_id: Option<Uuid>,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<Vec<AdminCompletionRow>> {
        let client = self.pool.get().await?;
        let pattern = q
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));
        let area = work_area
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let rows = client
            .query(
                "SELECT c.id,
                        c.staff_id,
                        COALESCE(e.name, '') AS staff_name,
                        COALESCE(e.work_area, '') AS work_area,
                        c.module_id,
                        c.doc_id,
                        COALESCE(m.title, c.doc_id) AS module_title,
                        c.completed_at,
                        c.swp_status,
                        c.filehold_status,
                        c.filehold_id,
                        octet_length(c.pdf)::int AS pdf_size_bytes
                 FROM completions c
                 LEFT JOIN employees e ON LOWER(e.staff_id) = LOWER(c.staff_id)
                 LEFT JOIN modules m ON m.id = c.module_id
                 WHERE ($1::text IS NULL
                        OR c.staff_id ILIKE $1
                        OR COALESCE(e.name, '') ILIKE $1
                        OR c.doc_id ILIKE $1
                        OR COALESCE(m.title, '') ILIKE $1)
                   AND ($2::text IS NULL OR LOWER(COALESCE(e.work_area, '')) = LOWER($2))
                   AND ($3::uuid IS NULL OR c.module_id = $3)
                 ORDER BY c.completed_at DESC
                 LIMIT $4 OFFSET $5",
                &[&pattern, &area, &module_id, &limit, &offset],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| AdminCompletionRow {
                id: row.get("id"),
                staff_id: row.get("staff_id"),
                staff_name: row.get("staff_name"),
                work_area: row.get("work_area"),
                module_id: row.get("module_id"),
                doc_id: row.get("doc_id"),
                module_title: row.get("module_title"),
                completed_at: row.get("completed_at"),
                swp_status: row.get("swp_status"),
                filehold_status: row.get("filehold_status"),
                filehold_id: row.get("filehold_id"),
                pdf_size_bytes: row.get("pdf_size_bytes"),
            })
            .collect())
    }

    pub async fn get_setting(&self, key: &str) -> anyhow::Result<Option<String>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt("SELECT value FROM settings WHERE key = $1", &[&key])
            .await?;
        Ok(row.map(|row| row.get("value")))
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO settings (key, value) VALUES ($1, $2)
                 ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
                &[&key, &value],
            )
            .await?;
        Ok(())
    }

    pub async fn admin_list_modules(&self) -> anyhow::Result<Vec<Module>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT m.id, m.doc_id, m.title, m.work_areas, m.staff_ids, m.lifetime_months, m.filehold_enabled, m.swp_sync_enabled, m.visible, m.video_filename, t.updated_at AS thumbnail_updated_at
                 FROM modules m
                 LEFT JOIN module_thumbnails t ON t.module_id = m.id
                 ORDER BY m.title",
                &[],
            )
            .await?;
        Ok(rows.iter().map(module_from).collect())
    }

    pub async fn module_exists(&self, id: Uuid) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt("SELECT 1 FROM modules WHERE id = $1", &[&id])
            .await?;
        Ok(row.is_some())
    }

    pub async fn get_module_thumbnail(
        &self,
        module_id: Uuid,
    ) -> anyhow::Result<Option<ModuleThumbnail>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT content_type, bytes, updated_at FROM module_thumbnails WHERE module_id = $1",
                &[&module_id],
            )
            .await?;
        Ok(row.map(|row| ModuleThumbnail {
            content_type: row.get("content_type"),
            bytes: row.get("bytes"),
            updated_at: row.get("updated_at"),
        }))
    }

    pub async fn upsert_module_thumbnail(
        &self,
        module_id: Uuid,
        content_type: &str,
        bytes: &[u8],
    ) -> anyhow::Result<DateTime<Utc>> {
        let client = self.pool.get().await?;
        let row = client
            .query_one(
                "INSERT INTO module_thumbnails (module_id, content_type, bytes, updated_at)
                 VALUES ($1, $2, $3, now())
                 ON CONFLICT (module_id) DO UPDATE SET
                    content_type = EXCLUDED.content_type,
                    bytes = EXCLUDED.bytes,
                    updated_at = now()
                 RETURNING updated_at",
                &[&module_id, &content_type, &bytes],
            )
            .await?;
        Ok(row.get("updated_at"))
    }

    pub async fn delete_module_thumbnail(&self, module_id: Uuid) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "DELETE FROM module_thumbnails WHERE module_id = $1",
                &[&module_id],
            )
            .await?;
        Ok(())
    }

    pub async fn upsert_module(&self, draft: &ModuleDraft) -> anyhow::Result<Uuid> {
        let mut client = self.pool.get().await?;
        let tx = client.transaction().await?;
        let id = draft.id.unwrap_or_else(Uuid::new_v4);
        tx.execute(
            "INSERT INTO modules (id, doc_id, title, work_areas, staff_ids, lifetime_months, filehold_enabled, swp_sync_enabled, visible, video_filename)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (id) DO UPDATE SET
                doc_id = EXCLUDED.doc_id,
                title = EXCLUDED.title,
                work_areas = EXCLUDED.work_areas,
                staff_ids = EXCLUDED.staff_ids,
                lifetime_months = EXCLUDED.lifetime_months,
                filehold_enabled = EXCLUDED.filehold_enabled,
                swp_sync_enabled = EXCLUDED.swp_sync_enabled,
                visible = EXCLUDED.visible,
                video_filename = EXCLUDED.video_filename",
            &[
                &id,
                &draft.doc_id,
                &draft.title,
                &draft.work_areas,
                &draft.staff_ids,
                &draft.lifetime_months,
                &draft.filehold_enabled,
                &draft.swp_sync_enabled,
                &draft.visible,
                &draft.video_filename,
            ],
        )
        .await?;
        if !draft.work_areas.is_empty() {
            tx.execute(
                "INSERT INTO work_areas (name)
                 SELECT DISTINCT a FROM unnest($1::text[]) AS a
                 ON CONFLICT DO NOTHING",
                &[&draft.work_areas],
            )
            .await?;
        }
        let existing_seg_rows = tx
            .query(
                "SELECT id, position, title, start_seconds, gate_seconds
                 FROM segments WHERE module_id = $1 ORDER BY position",
                &[&id],
            )
            .await?;
        let existing_seg_ids: Vec<Uuid> =
            existing_seg_rows.iter().map(|row| row.get("id")).collect();
        let existing_q_rows = if existing_seg_ids.is_empty() {
            Vec::new()
        } else {
            tx.query(
                "SELECT id, segment_id, position, prompt, choices, correct_indices
                 FROM questions WHERE segment_id = ANY($1)
                 ORDER BY position",
                &[&existing_seg_ids],
            )
            .await?
        };
        let mut existing_segments: Vec<SegmentFull> = existing_seg_rows
            .iter()
            .map(|row| SegmentFull {
                id: row.get("id"),
                position: row.get("position"),
                title: row.get("title"),
                start_seconds: row.get("start_seconds"),
                gate_seconds: row.get("gate_seconds"),
                questions: Vec::new(),
            })
            .collect();
        for row in existing_q_rows {
            let segment_id: Uuid = row.get("segment_id");
            let choices = string_list(row.get("choices"));
            if let Some(segment) = existing_segments
                .iter_mut()
                .find(|segment| segment.id == segment_id)
            {
                segment.questions.push(QuestionFull {
                    id: row.get("id"),
                    position: row.get("position"),
                    prompt: row.get("prompt"),
                    choices,
                    correct_indices: row.get("correct_indices"),
                });
            }
        }
        if !segments_match(&existing_segments, &draft.segments) {
            let new_len = i32::try_from(draft.segments.len()).unwrap_or(i32::MAX);
            tx.execute(
                "DELETE FROM segments WHERE module_id = $1 AND position >= $2",
                &[&id, &new_len],
            )
            .await?;
            for (position, segment) in draft.segments.iter().enumerate() {
                let pos_i32 = i32::try_from(position).unwrap_or(i32::MAX);
                if let Some(old_seg) = existing_segments.get(position) {
                    tx.execute(
                        "UPDATE segments
                         SET title = $2, start_seconds = $3, gate_seconds = $4
                         WHERE id = $1",
                        &[
                            &old_seg.id,
                            &segment.title,
                            &segment.start_seconds,
                            &segment.gate_seconds,
                        ],
                    )
                    .await?;
                    let q_len = i32::try_from(segment.questions.len()).unwrap_or(i32::MAX);
                    tx.execute(
                        "DELETE FROM questions WHERE segment_id = $1 AND position >= $2",
                        &[&old_seg.id, &q_len],
                    )
                    .await?;
                    for (qpos, question) in segment.questions.iter().enumerate() {
                        let qpos_i32 = i32::try_from(qpos).unwrap_or(i32::MAX);
                        let choices = Value::Array(
                            question
                                .choices
                                .iter()
                                .cloned()
                                .map(Value::String)
                                .collect(),
                        );
                        if let Some(old_q) = old_seg.questions.get(qpos) {
                            tx.execute(
                                "UPDATE questions
                                 SET prompt = $2, choices = $3, correct_indices = $4
                                 WHERE id = $1",
                                &[
                                    &old_q.id,
                                    &question.prompt,
                                    &choices,
                                    &question.correct_indices,
                                ],
                            )
                            .await?;
                        } else {
                            let qid = Uuid::new_v4();
                            tx.execute(
                                "INSERT INTO questions (id, segment_id, position, prompt, choices, correct_indices)
                                 VALUES ($1, $2, $3, $4, $5, $6)",
                                &[
                                    &qid,
                                    &old_seg.id,
                                    &qpos_i32,
                                    &question.prompt,
                                    &choices,
                                    &question.correct_indices,
                                ],
                            )
                            .await?;
                        }
                    }
                } else {
                    let segment_id = Uuid::new_v4();
                    tx.execute(
                        "INSERT INTO segments (id, module_id, position, title, start_seconds, gate_seconds)
                         VALUES ($1, $2, $3, $4, $5, $6)",
                        &[
                            &segment_id,
                            &id,
                            &pos_i32,
                            &segment.title,
                            &segment.start_seconds,
                            &segment.gate_seconds,
                        ],
                    )
                    .await?;
                    for (qpos, question) in segment.questions.iter().enumerate() {
                        let qid = Uuid::new_v4();
                        let qpos_i32 = i32::try_from(qpos).unwrap_or(i32::MAX);
                        let choices = Value::Array(
                            question
                                .choices
                                .iter()
                                .cloned()
                                .map(Value::String)
                                .collect(),
                        );
                        tx.execute(
                            "INSERT INTO questions (id, segment_id, position, prompt, choices, correct_indices)
                             VALUES ($1, $2, $3, $4, $5, $6)",
                            &[
                                &qid,
                                &segment_id,
                                &qpos_i32,
                                &question.prompt,
                                &choices,
                                &question.correct_indices,
                            ],
                        )
                        .await?;
                    }
                }
            }
            if existing_segments.is_empty() && !draft.segments.is_empty() {
                tx.execute(
                    "UPDATE progress
                     SET unlocked_segment = 0,
                         segment_results = '{}'::jsonb,
                         updated_at = now()
                     WHERE module_id = $1",
                    &[&id],
                )
                .await?;
            } else if draft.segments.len() < existing_segments.len() {
                if draft.segments.is_empty() {
                    tx.execute(
                        "UPDATE progress
                         SET unlocked_segment = LEAST(unlocked_segment, 1),
                             segment_results = '{}'::jsonb,
                             updated_at = now()
                         WHERE module_id = $1",
                        &[&id],
                    )
                    .await?;
                } else {
                    tx.execute(
                        "UPDATE progress
                         SET unlocked_segment = LEAST(unlocked_segment, $2),
                             segment_results = COALESCE(
                                 (SELECT jsonb_object_agg(k, v)
                                  FROM jsonb_each(segment_results) AS e(k, v)
                                  WHERE k ~ '^[0-9]+$' AND k::int < $2),
                                 '{}'::jsonb
                             ),
                             updated_at = now()
                         WHERE module_id = $1",
                        &[&id, &new_len],
                    )
                    .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(id)
    }

    pub async fn set_visible(&self, id: Uuid, visible: bool) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let n = client
            .execute(
                "UPDATE modules SET visible = $2 WHERE id = $1",
                &[&id, &visible],
            )
            .await?;
        Ok(n > 0)
    }

    pub async fn insert_exception(&self, row: &NewException) -> anyhow::Result<Uuid> {
        let client = self.pool.get().await?;
        let id = Uuid::new_v4();
        client
            .execute(
                "INSERT INTO exceptions (id, staff_id, module_id, completion_id, kind, message, detail)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
                &[
                    &id,
                    &row.staff_id,
                    &row.module_id,
                    &row.completion_id,
                    &row.kind,
                    &row.message,
                    &row.detail,
                ],
            )
            .await?;
        Ok(id)
    }

    pub async fn list_exceptions(&self) -> anyhow::Result<Vec<ExceptionRow>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id, staff_id, module_id, completion_id, kind, message, detail, created_at, resolved_at
                 FROM exceptions
                 ORDER BY created_at DESC
                 LIMIT 200",
                &[],
            )
            .await?;
        Ok(rows.iter().map(exception_from).collect())
    }

    pub async fn get_exception(&self, id: Uuid) -> anyhow::Result<Option<ExceptionRow>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id, staff_id, module_id, completion_id, kind, message, detail, created_at, resolved_at
                 FROM exceptions WHERE id = $1",
                &[&id],
            )
            .await?;
        Ok(row.as_ref().map(exception_from))
    }

    pub async fn resolve_exception(&self, id: Uuid) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "UPDATE exceptions SET resolved_at = now() WHERE id = $1",
                &[&id],
            )
            .await?;
        Ok(())
    }

    pub async fn resolve_exceptions_for_completion(
        &self,
        completion_id: Uuid,
        kind: &str,
    ) -> anyhow::Result<u64> {
        let client = self.pool.get().await?;
        let updated = client
            .execute(
                "UPDATE exceptions
                 SET resolved_at = now()
                 WHERE completion_id = $1 AND kind = $2 AND resolved_at IS NULL",
                &[&completion_id, &kind],
            )
            .await?;
        Ok(updated)
    }

    pub async fn touch_exception(&self, id: Uuid, message: &str) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute(
                "UPDATE exceptions SET message = $2 WHERE id = $1",
                &[&id, &message],
            )
            .await?;
        Ok(())
    }

    pub async fn clear_learner(&self, staff_id: &str) -> anyhow::Result<()> {
        let client = self.pool.get().await?;
        client
            .execute("DELETE FROM exceptions WHERE staff_id = $1", &[&staff_id])
            .await?;
        client
            .execute(
                "DELETE FROM quiz_attempts WHERE staff_id = $1",
                &[&staff_id],
            )
            .await?;
        client
            .execute("DELETE FROM completions WHERE staff_id = $1", &[&staff_id])
            .await?;
        client
            .execute("DELETE FROM progress WHERE staff_id = $1", &[&staff_id])
            .await?;
        Ok(())
    }

    pub async fn ensure_session_secret(&self) -> anyhow::Result<String> {
        let client = self.pool.get().await?;
        if let Some(row) = client
            .query_opt("SELECT value FROM settings WHERE key = 'session_secret'", &[])
            .await?
        {
            let value: String = row.get("value");
            let trimmed = value.trim();
            if !trimmed.is_empty() && trimmed != "dev-secret-change-me" {
                return Ok(trimmed.to_string());
            }
        }
        let generated = crate::auth::generate_session_secret();
        client
            .execute(
                "INSERT INTO settings (key, value) VALUES ('session_secret', $1)
                 ON CONFLICT (key) DO UPDATE
                 SET value = EXCLUDED.value
                 WHERE settings.value = '' OR settings.value = 'dev-secret-change-me'",
                &[&generated],
            )
            .await?;
        let row = client
            .query_one("SELECT value FROM settings WHERE key = 'session_secret'", &[])
            .await?;
        Ok(row.get("value"))
    }

    pub async fn list_admin_users(&self) -> anyhow::Result<Vec<AdminUser>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id, username, active, created_at, updated_at
                 FROM admin_users
                 ORDER BY LOWER(username), username",
                &[],
            )
            .await?;
        Ok(rows.iter().map(admin_user_from).collect())
    }

    pub async fn get_admin_user_by_id(&self, id: Uuid) -> anyhow::Result<Option<AdminUserAuth>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id, username, password_hash, active, created_at, updated_at
                 FROM admin_users WHERE id = $1",
                &[&id],
            )
            .await?;
        Ok(row.as_ref().map(admin_user_auth_from))
    }

    pub async fn get_admin_user_by_username(
        &self,
        username: &str,
    ) -> anyhow::Result<Option<AdminUserAuth>> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id, username, password_hash, active, created_at, updated_at
                 FROM admin_users WHERE LOWER(username) = LOWER($1)",
                &[&username],
            )
            .await?;
        Ok(row.as_ref().map(admin_user_auth_from))
    }

    pub async fn create_admin_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> anyhow::Result<AdminUser> {
        let client = self.pool.get().await?;
        let id = Uuid::new_v4();
        let row = client
            .query_one(
                "INSERT INTO admin_users (id, username, password_hash, active)
                 VALUES ($1, $2, $3, TRUE)
                 RETURNING id, username, active, created_at, updated_at",
                &[&id, &username, &password_hash],
            )
            .await?;
        Ok(admin_user_from(&row))
    }

    pub async fn update_admin_user(
        &self,
        id: Uuid,
        username: &str,
        active: bool,
        password_hash: Option<&str>,
    ) -> anyhow::Result<Option<AdminUser>> {
        let client = self.pool.get().await?;
        let row = if let Some(hash) = password_hash {
            client
                .query_opt(
                    "UPDATE admin_users
                     SET username = $2, active = $3, password_hash = $4, updated_at = now()
                     WHERE id = $1
                     RETURNING id, username, active, created_at, updated_at",
                    &[&id, &username, &active, &hash],
                )
                .await?
        } else {
            client
                .query_opt(
                    "UPDATE admin_users
                     SET username = $2, active = $3, updated_at = now()
                     WHERE id = $1
                     RETURNING id, username, active, created_at, updated_at",
                    &[&id, &username, &active],
                )
                .await?
        };
        Ok(row.as_ref().map(admin_user_from))
    }

    pub async fn set_admin_password(&self, id: Uuid, password_hash: &str) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let n = client
            .execute(
                "UPDATE admin_users
                 SET password_hash = $2, updated_at = now()
                 WHERE id = $1",
                &[&id, &password_hash],
            )
            .await?;
        Ok(n > 0)
    }

    pub async fn delete_admin_user(&self, id: Uuid) -> anyhow::Result<bool> {
        let client = self.pool.get().await?;
        let n = client
            .execute("DELETE FROM admin_users WHERE id = $1", &[&id])
            .await?;
        Ok(n > 0)
    }

    pub async fn upsert_swp_status_cache_batch(
        &self,
        staff_id: &str,
        rows: &[(String, String, Option<String>, Option<String>)],
    ) -> anyhow::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut client = self.pool.get().await?;
        let tx = client.transaction().await?;
        for (doc_id, status, last_completed, next_due) in rows {
            let doc_trimmed = doc_id.trim();
            let status_trimmed = status.trim();
            if doc_trimmed.is_empty() || status_trimmed.is_empty() {
                continue;
            }
            let last_clean = last_completed
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let next_clean = next_due
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            tx.execute(
                "INSERT INTO swp_status_cache
                    (staff_id, doc_id, status, last_completed, next_due, synced_at)
                 VALUES ($1, $2, $3, $4, $5, now())
                 ON CONFLICT (staff_id, doc_id) DO UPDATE SET
                    status = EXCLUDED.status,
                    last_completed = EXCLUDED.last_completed,
                    next_due = EXCLUDED.next_due,
                    synced_at = now()",
                &[
                    &staff_id,
                    &doc_trimmed,
                    &status_trimmed,
                    &last_clean,
                    &next_clean,
                ],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn list_all_employees(&self) -> anyhow::Result<Vec<Employee>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT staff_id, name, work_area FROM employees ORDER BY staff_id",
                &[],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| Employee {
                staff_id: row.get("staff_id"),
                name: row.get("name"),
                work_area: row.get("work_area"),
            })
            .collect())
    }

    pub async fn list_swp_status_cache(&self) -> anyhow::Result<Vec<SwpStatusCacheRow>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT staff_id, doc_id, status, last_completed, next_due, synced_at
                 FROM swp_status_cache",
                &[],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| SwpStatusCacheRow {
                staff_id: row.get("staff_id"),
                doc_id: row.get("doc_id"),
                status: row.get("status"),
                last_completed: row.get("last_completed"),
                next_due: row.get("next_due"),
                synced_at: row.get("synced_at"),
            })
            .collect())
    }

    pub async fn list_all_progress_for_insights(
        &self,
    ) -> anyhow::Result<Vec<ProgressInsightRow>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT staff_id, module_id, cycle, unlocked_segment, segment_results, updated_at
                 FROM progress",
                &[],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| ProgressInsightRow {
                staff_id: row.get("staff_id"),
                module_id: row.get("module_id"),
                cycle: row.get("cycle"),
                unlocked_segment: row.get("unlocked_segment"),
                segment_results: row.get("segment_results"),
                updated_at: row.get("updated_at"),
            })
            .collect())
    }

    pub async fn list_completions_for_insights(
        &self,
    ) -> anyhow::Result<Vec<CompletionInsightRow>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT staff_id, module_id, doc_id, cycle, completed_at
                 FROM completions
                 ORDER BY completed_at DESC",
                &[],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| CompletionInsightRow {
                staff_id: row.get("staff_id"),
                module_id: row.get("module_id"),
                doc_id: row.get("doc_id"),
                cycle: row.get("cycle"),
                completed_at: row.get("completed_at"),
            })
            .collect())
    }

    pub async fn list_module_segment_counts(&self) -> anyhow::Result<Vec<(Uuid, i32)>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT module_id, COUNT(*)::int AS n FROM segments GROUP BY module_id",
                &[],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get("module_id"), row.get("n")))
            .collect())
    }

    pub async fn count_open_exceptions(
        &self,
        work_area: Option<&str>,
        module_id: Option<Uuid>,
    ) -> anyhow::Result<i64> {
        let client = self.pool.get().await?;
        let area = work_area
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let row = client
            .query_one(
                "SELECT COUNT(*)::bigint AS n
                 FROM exceptions ex
                 LEFT JOIN employees e ON LOWER(e.staff_id) = LOWER(ex.staff_id)
                 WHERE ex.resolved_at IS NULL
                   AND ($1::text IS NULL OR LOWER(COALESCE(e.work_area, '')) = LOWER($1))
                   AND ($2::uuid IS NULL OR ex.module_id = $2)",
                &[&area, &module_id],
            )
            .await?;
        Ok(row.get("n"))
    }

    pub async fn list_attempt_1_pass_flags(
        &self,
        since: Option<DateTime<Utc>>,
        module_id: Option<Uuid>,
    ) -> anyhow::Result<Vec<Attempt1PassRow>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT qa.staff_id, s.module_id, qa.cycle, qa.passed
                 FROM quiz_attempts qa
                 JOIN segments s ON s.id = qa.segment_id
                 WHERE qa.attempt_number = 1
                   AND ($1::timestamptz IS NULL OR qa.created_at >= $1)
                   AND ($2::uuid IS NULL OR s.module_id = $2)",
                &[&since, &module_id],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| Attempt1PassRow {
                staff_id: row.get("staff_id"),
                module_id: row.get("module_id"),
                cycle: row.get("cycle"),
                passed: row.get("passed"),
            })
            .collect())
    }

    pub async fn list_checkpoint_attempts(
        &self,
        since: Option<DateTime<Utc>>,
        work_area: Option<&str>,
        module_id: Option<Uuid>,
    ) -> anyhow::Result<Vec<CheckpointAttemptRow>> {
        let client = self.pool.get().await?;
        let area = work_area
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let rows = client
            .query(
                "SELECT qa.staff_id,
                        COALESCE(e.name, '') AS staff_name,
                        COALESCE(e.work_area, '') AS work_area,
                        s.module_id,
                        m.doc_id,
                        m.title AS module_title,
                        qa.segment_id,
                        s.position AS segment_position,
                        s.title AS segment_title,
                        qa.cycle,
                        qa.attempt_number,
                        qa.passed,
                        qa.answers,
                        qa.created_at
                 FROM quiz_attempts qa
                 JOIN segments s ON s.id = qa.segment_id
                 JOIN modules m ON m.id = s.module_id
                 LEFT JOIN employees e ON LOWER(e.staff_id) = LOWER(qa.staff_id)
                 WHERE ($1::timestamptz IS NULL OR qa.created_at >= $1)
                   AND ($2::text IS NULL OR LOWER(COALESCE(e.work_area, '')) = LOWER($2))
                   AND ($3::uuid IS NULL OR s.module_id = $3)
                 ORDER BY qa.created_at ASC",
                &[&since, &area, &module_id],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| CheckpointAttemptRow {
                staff_id: row.get("staff_id"),
                staff_name: row.get("staff_name"),
                work_area: row.get("work_area"),
                module_id: row.get("module_id"),
                doc_id: row.get("doc_id"),
                module_title: row.get("module_title"),
                segment_id: row.get("segment_id"),
                segment_position: row.get("segment_position"),
                segment_title: row.get("segment_title"),
                cycle: row.get("cycle"),
                attempt_number: row.get("attempt_number"),
                passed: row.get("passed"),
                answers: row.get("answers"),
                created_at: row.get("created_at"),
            })
            .collect())
    }

    pub async fn list_questions_for_insights(
        &self,
        module_id: Option<Uuid>,
    ) -> anyhow::Result<Vec<QuestionInsightMeta>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT q.id AS question_id,
                        s.module_id,
                        m.doc_id,
                        m.title AS module_title,
                        q.segment_id,
                        s.position AS segment_position,
                        s.title AS segment_title,
                        q.position AS question_position,
                        q.prompt,
                        q.choices,
                        q.correct_indices
                 FROM questions q
                 JOIN segments s ON s.id = q.segment_id
                 JOIN modules m ON m.id = s.module_id
                 WHERE ($1::uuid IS NULL OR s.module_id = $1)
                 ORDER BY m.title, s.position, q.position",
                &[&module_id],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| QuestionInsightMeta {
                question_id: row.get("question_id"),
                module_id: row.get("module_id"),
                doc_id: row.get("doc_id"),
                module_title: row.get("module_title"),
                segment_id: row.get("segment_id"),
                segment_position: row.get("segment_position"),
                segment_title: row.get("segment_title"),
                question_position: row.get("question_position"),
                prompt: row.get("prompt"),
                choices: string_list(row.get("choices")),
                correct_indices: row.get("correct_indices"),
            })
            .collect())
    }

    pub async fn list_segments_for_dropoffs(
        &self,
        module_id: Option<Uuid>,
    ) -> anyhow::Result<Vec<SegmentDropoffMeta>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT s.module_id,
                        m.doc_id,
                        m.title AS module_title,
                        s.position AS segment_position,
                        s.title AS segment_title
                 FROM segments s
                 JOIN modules m ON m.id = s.module_id
                 WHERE ($1::uuid IS NULL OR s.module_id = $1)",
                &[&module_id],
            )
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| SegmentDropoffMeta {
                module_id: row.get("module_id"),
                doc_id: row.get("doc_id"),
                module_title: row.get("module_title"),
                segment_position: row.get("segment_position"),
                segment_title: row.get("segment_title"),
            })
            .collect())
    }
}

async fn apply_migrations(client: &mut deadpool_postgres::Client) -> anyhow::Result<()> {
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                name TEXT PRIMARY KEY,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
            )",
        )
        .await?;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("sql"))
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("migration file name")?
            .to_string();
        let existing = client
            .query_opt("SELECT 1 FROM schema_migrations WHERE name = $1", &[&name])
            .await?;
        if existing.is_some() {
            continue;
        }
        let sql =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let tx = client.transaction().await?;
        tx.batch_execute(&sql)
            .await
            .with_context(|| format!("apply {name}"))?;
        tx.execute("INSERT INTO schema_migrations (name) VALUES ($1)", &[&name])
            .await?;
        tx.commit().await?;
        tracing::info!("applied {name}");
    }
    seed_default_admins(client).await?;
    Ok(())
}

async fn seed_default_admins(client: &mut deadpool_postgres::Client) -> anyhow::Result<()> {
    let row = client
        .query_one("SELECT COUNT(*)::bigint AS n FROM admin_users", &[])
        .await?;
    let count: i64 = row.get("n");
    if count > 0 {
        return Ok(());
    }
    for username in ["Ryan", "Terry"] {
        let id = Uuid::new_v4();
        let hash = crate::auth::hash_password(crate::auth::DEFAULT_ADMIN_PASSWORD);
        client
            .execute(
                "INSERT INTO admin_users (id, username, password_hash, active)
                 VALUES ($1, $2, $3, TRUE)
                 ON CONFLICT DO NOTHING",
                &[&id, &username, &hash],
            )
            .await?;
    }
    tracing::info!("seeded default admin users: Ryan, Terry");
    Ok(())
}

fn segments_match(existing: &[SegmentFull], draft: &[NewSegment]) -> bool {
    if existing.len() != draft.len() {
        return false;
    }
    for (old_seg, new_seg) in existing.iter().zip(draft.iter()) {
        if old_seg.title != new_seg.title
            || (old_seg.start_seconds - new_seg.start_seconds).abs() >= 1e-9
            || (old_seg.gate_seconds - new_seg.gate_seconds).abs() >= 1e-9
            || old_seg.questions.len() != new_seg.questions.len()
        {
            return false;
        }
        for (old_q, new_q) in old_seg.questions.iter().zip(new_seg.questions.iter()) {
            if old_q.prompt != new_q.prompt
                || old_q.choices != new_q.choices
                || old_q.correct_indices != new_q.correct_indices
            {
                return false;
            }
        }
    }
    true
}

pub fn thumbnail_url_for(module_id: Uuid, updated_at: Option<DateTime<Utc>>) -> Option<String> {
    updated_at.map(|ts| format!("/api/modules/{module_id}/thumbnail?v={}", ts.timestamp()))
}

fn module_list_item(row: Row) -> ModuleListItem {
    let id: Uuid = row.get("id");
    let thumbnail_updated_at: Option<DateTime<Utc>> = row.get("thumbnail_updated_at");
    let segment_results: Value = row.get("segment_results");
    let segment_count: i32 = row.get("segment_count");
    let unlocked_segment: i32 = row.get("unlocked_segment");
    let has_progress: bool = row.get("has_progress");
    let resolved = segment_results
        .as_object()
        .map(|map| map.len())
        .unwrap_or(0) as i32;
    let in_progress = if segment_count > 0 {
        has_progress && resolved < segment_count
    } else {
        has_progress && unlocked_segment < 1
    };
    ModuleListItem {
        id,
        doc_id: row.get("doc_id"),
        title: row.get("title"),
        work_areas: row.get("work_areas"),
        lifetime_months: row.get("lifetime_months"),
        swp_status: None,
        swp_last_completed: None,
        swp_next_due: None,
        last_completed_at: row.get("last_completed_at"),
        in_progress,
        position_seconds: row.get("position_seconds"),
        completed_segments: resolved.min(segment_count),
        segment_count,
        thumbnail_url: thumbnail_url_for(id, thumbnail_updated_at),
    }
}

fn module_from(row: &Row) -> Module {
    let id: Uuid = row.get("id");
    let thumbnail_updated_at: Option<DateTime<Utc>> = row.get("thumbnail_updated_at");
    Module {
        id,
        doc_id: row.get("doc_id"),
        title: row.get("title"),
        work_areas: row.get("work_areas"),
        staff_ids: row.get("staff_ids"),
        lifetime_months: row.get("lifetime_months"),
        filehold_enabled: row.get("filehold_enabled"),
        swp_sync_enabled: row.get("swp_sync_enabled"),
        visible: row.get("visible"),
        video_filename: row.get("video_filename"),
        thumbnail_url: thumbnail_url_for(id, thumbnail_updated_at),
    }
}

fn progress_from(row: &Row) -> Progress {
    Progress {
        staff_id: row.get("staff_id"),
        module_id: row.get("module_id"),
        cycle: row.get("cycle"),
        unlocked_segment: row.get("unlocked_segment"),
        position_seconds: row.get("position_seconds"),
        segment_results: row.get("segment_results"),
    }
}

fn completion_from(row: &Row) -> CompletionRecord {
    CompletionRecord {
        id: row.get("id"),
        staff_id: row.get("staff_id"),
        module_id: row.get("module_id"),
        doc_id: row.get("doc_id"),
        completed_at: row.get("completed_at"),
        segment_results: row.get("segment_results"),
        signature_png: row.get("signature_png"),
        pdf: row.get("pdf"),
        swp_status: row.get("swp_status"),
        filehold_status: row.get("filehold_status"),
        filehold_id: row.get("filehold_id"),
    }
}

fn exception_from(row: &Row) -> ExceptionRow {
    ExceptionRow {
        id: row.get("id"),
        staff_id: row.get("staff_id"),
        module_id: row.get("module_id"),
        completion_id: row.get("completion_id"),
        kind: row.get("kind"),
        message: row.get("message"),
        detail: row.get("detail"),
        created_at: row.get("created_at"),
        resolved_at: row.get("resolved_at"),
    }
}

fn admin_user_from(row: &Row) -> AdminUser {
    AdminUser {
        id: row.get("id"),
        username: row.get("username"),
        active: row.get("active"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn admin_user_auth_from(row: &Row) -> AdminUserAuth {
    AdminUserAuth {
        user: admin_user_from(row),
        password_hash: row.get("password_hash"),
    }
}

fn string_list(value: Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|text| text.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_existing() -> Vec<SegmentFull> {
        vec![SegmentFull {
            id: Uuid::new_v4(),
            position: 0,
            title: "Seg 1".into(),
            start_seconds: 0.0,
            gate_seconds: 10.0,
            questions: vec![QuestionFull {
                id: Uuid::new_v4(),
                position: 0,
                prompt: "Ready?".into(),
                choices: vec!["Yes".into(), "No".into()],
                correct_indices: vec![0],
            }],
        }]
    }

    fn sample_draft() -> Vec<NewSegment> {
        vec![NewSegment {
            title: "Seg 1".into(),
            start_seconds: 0.0,
            gate_seconds: 10.0,
            questions: vec![NewQuestion {
                prompt: "Ready?".into(),
                choices: vec!["Yes".into(), "No".into()],
                correct_indices: vec![0],
            }],
        }]
    }

    #[test]
    fn segments_match_detects_identical_and_changed_segments() {
        let existing = sample_existing();
        let draft = sample_draft();
        assert!(segments_match(&existing, &draft));

        let mut changed_time = sample_draft();
        changed_time[0].gate_seconds = 12.0;
        assert!(!segments_match(&existing, &changed_time));

        let mut changed_choice = sample_draft();
        changed_choice[0].questions[0].choices[1] = "Maybe".into();
        assert!(!segments_match(&existing, &changed_choice));

        let mut changed_key = sample_draft();
        changed_key[0].questions[0].correct_indices = vec![1];
        assert!(!segments_match(&existing, &changed_key));

        assert!(!segments_match(&existing, &[]));
    }
}
