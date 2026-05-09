-- Captures now distinguish between message-frame-based files (pcap, blf, asc,
-- frame-mode mf4) and signal-based files (csv, parquet, signal-mode mf4) so
-- the parsing pipeline and viewer can dispatch on the right kind.
ALTER TABLE
    capture_file
ADD
    COLUMN IF NOT EXISTS capture_kind TEXT NOT NULL DEFAULT 'message';

ALTER TABLE
    capture_file DROP CONSTRAINT IF EXISTS capture_file_capture_kind_check;

ALTER TABLE
    capture_file
ADD
    CONSTRAINT capture_file_capture_kind_check CHECK (capture_kind IN ('message', 'signal'));

CREATE INDEX IF NOT EXISTS capture_file_capture_kind_idx ON capture_file(capture_kind);