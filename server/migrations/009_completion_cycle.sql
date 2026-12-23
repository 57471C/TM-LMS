ALTER TABLE completions ADD COLUMN IF NOT EXISTS cycle INT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS completions_staff_module_cycle_uidx
    ON completions (staff_id, module_id, cycle)
    WHERE cycle IS NOT NULL;
