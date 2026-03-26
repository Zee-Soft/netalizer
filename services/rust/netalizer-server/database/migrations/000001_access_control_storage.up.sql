CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE IF NOT EXISTS app_user (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	external_subject TEXT NOT NULL UNIQUE,
	email TEXT,
	preferred_username TEXT,
	display_name TEXT,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS capture_group (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	name TEXT NOT NULL,
	slug TEXT NOT NULL,
	description TEXT,
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS capture_group_owner_user_id_idx ON capture_group(owner_user_id);

CREATE INDEX IF NOT EXISTS capture_group_slug_idx ON capture_group(slug);

CREATE TABLE IF NOT EXISTS capture_group_member (
	group_id UUID NOT NULL REFERENCES capture_group(id) ON DELETE CASCADE,
	user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'member')),
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (group_id, user_id)
);

CREATE INDEX IF NOT EXISTS capture_group_member_user_id_idx ON capture_group_member(user_id);

CREATE TABLE IF NOT EXISTS capture_file (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	file_name TEXT NOT NULL,
	content_type TEXT,
	file_size BIGINT NOT NULL CHECK (file_size >= 0),
	s3_bucket TEXT NOT NULL,
	s3_key TEXT NOT NULL UNIQUE,
	checksum_sha256 TEXT NOT NULL,
	total_message_count BIGINT NOT NULL DEFAULT 0 CHECK (total_message_count >= 0),
	decoded_sector_count INTEGER NOT NULL DEFAULT 0 CHECK (decoded_sector_count >= 0),
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS capture_file_owner_user_id_idx ON capture_file(owner_user_id);

CREATE INDEX IF NOT EXISTS capture_file_created_at_idx ON capture_file(created_at DESC);

CREATE TABLE IF NOT EXISTS capture_decode_sector (
	capture_id UUID NOT NULL REFERENCES capture_file(id) ON DELETE CASCADE,
	sector_index INTEGER NOT NULL CHECK (sector_index >= 0),
	message_start_index BIGINT NOT NULL CHECK (message_start_index >= 0),
	message_count INTEGER NOT NULL CHECK (message_count >= 0),
	s3_key TEXT NOT NULL UNIQUE,
	protocol_names TEXT [] NOT NULL DEFAULT '{}',
	protocol_counts_json TEXT NOT NULL,
	search_text TEXT NOT NULL,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (capture_id, sector_index)
);

CREATE INDEX IF NOT EXISTS capture_decode_sector_capture_id_idx ON capture_decode_sector(capture_id, sector_index);

CREATE INDEX IF NOT EXISTS capture_decode_sector_protocol_names_idx ON capture_decode_sector USING GIN(protocol_names);

CREATE INDEX IF NOT EXISTS capture_decode_sector_search_text_trgm_idx ON capture_decode_sector USING GIN(search_text gin_trgm_ops);

CREATE TABLE IF NOT EXISTS capture_group_grant (
	capture_id UUID NOT NULL REFERENCES capture_file(id) ON DELETE CASCADE,
	group_id UUID NOT NULL REFERENCES capture_group(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	permission TEXT NOT NULL CHECK (permission IN ('read', 'write', 'admin')),
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (capture_id, group_id)
);

CREATE INDEX IF NOT EXISTS capture_group_grant_group_id_idx ON capture_group_grant(group_id);