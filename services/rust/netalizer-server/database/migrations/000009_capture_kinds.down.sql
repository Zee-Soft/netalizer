DROP INDEX IF EXISTS capture_file_capture_kind_idx;

ALTER TABLE
    capture_file DROP CONSTRAINT IF EXISTS capture_file_capture_kind_check;

ALTER TABLE
    capture_file DROP COLUMN IF EXISTS capture_kind;