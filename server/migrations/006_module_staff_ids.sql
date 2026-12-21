ALTER TABLE modules
    ADD COLUMN staff_ids TEXT[] NOT NULL DEFAULT '{}';
