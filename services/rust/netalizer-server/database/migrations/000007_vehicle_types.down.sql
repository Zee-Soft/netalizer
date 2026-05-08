-- Reverse 000007_vehicle_types: data is dropped on the way back too.
TRUNCATE TABLE capture_file CASCADE;

TRUNCATE TABLE protocol_database CASCADE;

TRUNCATE TABLE vehicle CASCADE;

ALTER TABLE
	capture_file DROP COLUMN IF EXISTS vehicle_id;

DROP INDEX IF EXISTS capture_file_vehicle_id_idx;

ALTER TABLE
	protocol_database DROP CONSTRAINT IF EXISTS protocol_database_scope_target_check,
	DROP CONSTRAINT IF EXISTS protocol_database_scope_kind_check,
	DROP COLUMN IF EXISTS vehicle_type_id;

DROP INDEX IF EXISTS protocol_database_vehicle_type_id_idx;

ALTER TABLE
	protocol_database
ADD
	COLUMN fleet_id UUID,
ADD
	COLUMN vehicle_id UUID,
ADD
	COLUMN vehicle_instance_id UUID;

ALTER TABLE
	protocol_database
ADD
	CONSTRAINT protocol_database_scope_kind_check CHECK (
		scope_kind IN ('user', 'fleet', 'vehicle', 'vehicle_instance')
	);

ALTER TABLE
	vehicle DROP COLUMN IF EXISTS vehicle_type_id;

DROP TABLE IF EXISTS vehicle_type_team_grant;

DROP TABLE IF EXISTS vehicle_type_user_grant;

DROP TABLE IF EXISTS vehicle_type;

CREATE TABLE IF NOT EXISTS vehicle_instance (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	vehicle_id UUID NOT NULL REFERENCES vehicle(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	instance_key TEXT NOT NULL,
	description TEXT,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	UNIQUE (vehicle_id, instance_key)
);