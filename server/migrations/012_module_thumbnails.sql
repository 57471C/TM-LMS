CREATE TABLE IF NOT EXISTS module_thumbnails (
    module_id UUID PRIMARY KEY REFERENCES modules(id) ON DELETE CASCADE,
    content_type TEXT NOT NULL,
    bytes BYTEA NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
