CREATE TABLE IF NOT EXISTS protocol_database (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	content_type TEXT,
	file_size BIGINT NOT NULL CHECK (file_size >= 0),
	s3_bucket TEXT NOT NULL,
	s3_key TEXT NOT NULL UNIQUE,
	checksum_sha256 TEXT NOT NULL,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS protocol_database_owner_user_id_idx ON protocol_database(owner_user_id, created_at DESC);