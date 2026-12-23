CREATE TABLE IF NOT EXISTS swp_status_cache (
    staff_id TEXT NOT NULL,
    doc_id TEXT NOT NULL,
    status TEXT NOT NULL,
    last_completed TEXT NULL,
    next_due TEXT NULL,
    synced_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (staff_id, doc_id)
);

CREATE INDEX IF NOT EXISTS swp_status_cache_doc_status_idx
    ON swp_status_cache (doc_id, status);

CREATE INDEX IF NOT EXISTS quiz_attempts_segment_created_idx
    ON quiz_attempts (segment_id, created_at DESC);

CREATE INDEX IF NOT EXISTS completions_module_completed_idx
    ON completions (module_id, completed_at DESC);
