ALTER TABLE questions
    ADD COLUMN correct_indices INT[] NOT NULL DEFAULT '{}';

UPDATE questions
SET correct_indices = ARRAY[correct_index];

ALTER TABLE questions
    ADD CONSTRAINT questions_correct_indices_nonempty
    CHECK (cardinality(correct_indices) >= 1);

ALTER TABLE questions
    DROP COLUMN correct_index;
