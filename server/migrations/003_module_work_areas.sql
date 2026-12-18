ALTER TABLE modules
    ADD COLUMN work_areas TEXT[] NOT NULL DEFAULT '{}';

UPDATE modules
SET work_areas = ARRAY[BTRIM(work_area)]
WHERE work_area IS NOT NULL AND BTRIM(work_area) <> '';

ALTER TABLE modules
    DROP COLUMN work_area;

CREATE TABLE work_areas (
    name TEXT PRIMARY KEY,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX work_areas_lower_idx ON work_areas (LOWER(name));

INSERT INTO work_areas (name) VALUES
    ('Accessory Processing (ASP)'),
    ('Accounts (ACC)'),
    ('Alum Assembly (ASE)'),
    ('Alum Processing (ALU)'),
    ('Design (DES)'),
    ('Engineering (ENG)'),
    ('Fit On Site (FOS)'),
    ('HR & Training (HRT)'),
    ('Info Tech (IT)'),
    ('Operations (OPS)'),
    ('Packaging (PAK)'),
    ('Paint (PAI)'),
    ('Production (PROD)'),
    ('QHS'),
    ('Sales (SAL)'),
    ('Sheet Proc (SHE)'),
    ('Steel Assembly (STE)'),
    ('Steel Proc (PRO)'),
    ('Stock Control (STO)'),
    ('TM Plating (TMP)'),
    ('TM1 Cafe (CAF)'),
    ('TMSAP'),
    ('TMSDS'),
    ('TMSQLD'),
    ('TMSSA'),
    ('TMSTG'),
    ('TMSTV'),
    ('TMSWA'),
    ('TMSWP'),
    ('Truck Assembly (TRK)'),
    ('Welding (WEL)')
ON CONFLICT DO NOTHING;

INSERT INTO work_areas (name)
SELECT DISTINCT BTRIM(work_area)
FROM employees
WHERE BTRIM(work_area) <> ''
  AND NOT EXISTS (
      SELECT 1 FROM work_areas w WHERE LOWER(w.name) = LOWER(BTRIM(employees.work_area))
  )
ON CONFLICT DO NOTHING;

INSERT INTO work_areas (name)
SELECT DISTINCT BTRIM(area)
FROM modules, unnest(modules.work_areas) AS area
WHERE BTRIM(area) <> ''
  AND NOT EXISTS (
      SELECT 1 FROM work_areas w WHERE LOWER(w.name) = LOWER(BTRIM(area))
  )
ON CONFLICT DO NOTHING;
