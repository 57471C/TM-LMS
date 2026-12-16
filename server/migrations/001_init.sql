CREATE TABLE employees (
    staff_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    work_area TEXT NOT NULL DEFAULT '',
    cached_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE modules (
    id UUID PRIMARY KEY,
    doc_id TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    work_area TEXT,
    visible BOOLEAN NOT NULL DEFAULT TRUE,
    video_filename TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE segments (
    id UUID PRIMARY KEY,
    module_id UUID NOT NULL REFERENCES modules (id) ON DELETE CASCADE,
    position INT NOT NULL CHECK (position >= 0),
    title TEXT NOT NULL,
    start_seconds DOUBLE PRECISION NOT NULL CHECK (start_seconds >= 0),
    gate_seconds DOUBLE PRECISION NOT NULL CHECK (gate_seconds >= start_seconds),
    UNIQUE (module_id, position)
);

CREATE TABLE questions (
    id UUID PRIMARY KEY,
    segment_id UUID NOT NULL REFERENCES segments (id) ON DELETE CASCADE,
    position INT NOT NULL CHECK (position >= 0),
    prompt TEXT NOT NULL,
    choices JSONB NOT NULL CHECK (jsonb_typeof(choices) = 'array'),
    correct_index INT NOT NULL CHECK (correct_index >= 0),
    UNIQUE (segment_id, position)
);

CREATE TABLE progress (
    staff_id TEXT NOT NULL REFERENCES employees (staff_id),
    module_id UUID NOT NULL REFERENCES modules (id) ON DELETE CASCADE,
    cycle INT NOT NULL DEFAULT 1 CHECK (cycle >= 1),
    unlocked_segment INT NOT NULL DEFAULT 0 CHECK (unlocked_segment >= 0),
    position_seconds DOUBLE PRECISION NOT NULL DEFAULT 0,
    segment_results JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (staff_id, module_id)
);

CREATE TABLE quiz_attempts (
    id UUID PRIMARY KEY,
    staff_id TEXT NOT NULL,
    segment_id UUID NOT NULL REFERENCES segments (id) ON DELETE CASCADE,
    cycle INT NOT NULL CHECK (cycle >= 1),
    attempt_number INT NOT NULL CHECK (attempt_number >= 1 AND attempt_number <= 2),
    passed BOOLEAN NOT NULL,
    answers JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (staff_id, segment_id, cycle, attempt_number)
);

CREATE INDEX quiz_attempts_lookup_idx
    ON quiz_attempts (staff_id, segment_id, cycle, attempt_number DESC);

CREATE TABLE completions (
    id UUID PRIMARY KEY,
    staff_id TEXT NOT NULL,
    module_id UUID NOT NULL REFERENCES modules (id),
    doc_id TEXT NOT NULL,
    completed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    segment_results JSONB NOT NULL,
    signature_png BYTEA NOT NULL,
    pdf BYTEA NOT NULL,
    swp_status TEXT NOT NULL DEFAULT 'pending',
    filehold_status TEXT NOT NULL DEFAULT 'pending',
    filehold_id TEXT
);

CREATE INDEX completions_staff_completed_idx
    ON completions (staff_id, completed_at DESC);

CREATE TABLE exceptions (
    id UUID PRIMARY KEY,
    staff_id TEXT,
    module_id UUID,
    completion_id UUID REFERENCES completions (id),
    kind TEXT NOT NULL,
    message TEXT NOT NULL,
    detail JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ
);

CREATE INDEX exceptions_open_idx
    ON exceptions (created_at DESC)
    WHERE resolved_at IS NULL;
