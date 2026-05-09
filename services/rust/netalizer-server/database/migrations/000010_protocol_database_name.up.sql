-- Protocol databases now distinguish a user-facing display name (`name`)
-- from the original uploaded filename (`file_name`). Existing rows have only
-- the filename stored as `name`; backfill `file_name` from it and then make
-- the column NOT NULL.
ALTER TABLE
    protocol_database
ADD
    COLUMN IF NOT EXISTS file_name TEXT;

UPDATE
    protocol_database
SET
    file_name = name
WHERE
    file_name IS NULL;

ALTER TABLE
    protocol_database
ALTER COLUMN
    file_name
SET
    NOT NULL;