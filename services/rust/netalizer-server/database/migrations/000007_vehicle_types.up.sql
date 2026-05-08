-- Replace the legacy `vehicle_instance` (vehicle "version") concept with a
-- shared `vehicle_type`. Multiple vehicles can share a single type. Protocols
-- attach to a vehicle_type (not to a fleet/vehicle/instance). Captures attach
-- directly to a vehicle (the type is implied via vehicle.vehicle_type_id).
--
-- Per product direction, all existing data in these tables is dropped.
TRUNCATE TABLE capture_file CASCADE;

TRUNCATE TABLE protocol_database CASCADE;

TRUNCATE TABLE vehicle_instance CASCADE;

TRUNCATE TABLE vehicle CASCADE;

DROP TABLE IF EXISTS vehicle_instance CASCADE;

CREATE TABLE IF NOT EXISTS vehicle_type (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	slug TEXT NOT NULL,
	description TEXT,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	UNIQUE (owner_user_id, slug)
);

CREATE INDEX IF NOT EXISTS vehicle_type_owner_user_id_idx ON vehicle_type(owner_user_id, created_at DESC);

CREATE TABLE IF NOT EXISTS vehicle_type_user_grant (
	vehicle_type_id UUID NOT NULL REFERENCES vehicle_type(id) ON DELETE CASCADE,
	user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	can_view BOOLEAN NOT NULL DEFAULT false,
	can_create BOOLEAN NOT NULL DEFAULT false,
	can_edit BOOLEAN NOT NULL DEFAULT false,
	can_delete BOOLEAN NOT NULL DEFAULT false,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (vehicle_type_id, user_id)
);

CREATE INDEX IF NOT EXISTS vehicle_type_user_grant_user_id_idx ON vehicle_type_user_grant(user_id, vehicle_type_id);

CREATE TABLE IF NOT EXISTS vehicle_type_team_grant (
	vehicle_type_id UUID NOT NULL REFERENCES vehicle_type(id) ON DELETE CASCADE,
	team_id UUID NOT NULL REFERENCES capture_group(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	can_view BOOLEAN NOT NULL DEFAULT false,
	can_create BOOLEAN NOT NULL DEFAULT false,
	can_edit BOOLEAN NOT NULL DEFAULT false,
	can_delete BOOLEAN NOT NULL DEFAULT false,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (vehicle_type_id, team_id)
);

CREATE INDEX IF NOT EXISTS vehicle_type_team_grant_team_id_idx ON vehicle_type_team_grant(team_id, vehicle_type_id);

-- Each vehicle is an instance of a vehicle_type. Required.
ALTER TABLE
	vehicle
ADD
	COLUMN IF NOT EXISTS vehicle_type_id UUID NOT NULL REFERENCES vehicle_type(id) ON DELETE RESTRICT;

CREATE INDEX IF NOT EXISTS vehicle_vehicle_type_id_idx ON vehicle(vehicle_type_id, created_at DESC);

-- protocol_database scope is now `user` or `vehicle_type`.
ALTER TABLE
	protocol_database DROP CONSTRAINT IF EXISTS protocol_database_scope_target_check;

ALTER TABLE
	protocol_database DROP COLUMN IF EXISTS fleet_id,
	DROP COLUMN IF EXISTS vehicle_id,
	DROP COLUMN IF EXISTS vehicle_instance_id;

ALTER TABLE
	protocol_database
ADD
	COLUMN IF NOT EXISTS vehicle_type_id UUID REFERENCES vehicle_type(id) ON DELETE CASCADE;

DROP INDEX IF EXISTS protocol_database_fleet_id_idx;

DROP INDEX IF EXISTS protocol_database_vehicle_id_idx;

DROP INDEX IF EXISTS protocol_database_vehicle_instance_id_idx;

CREATE INDEX IF NOT EXISTS protocol_database_vehicle_type_id_idx ON protocol_database(vehicle_type_id, created_at DESC);

-- Replace the scope_kind CHECK with the new allowed set.
DO $ $ DECLARE conname_to_drop TEXT;

BEGIN FOR conname_to_drop IN
SELECT
	conname
FROM
	pg_constraint
WHERE
	conrelid = 'protocol_database' :: regclass
	AND contype = 'c'
	AND pg_get_constraintdef(oid) LIKE '%scope_kind%' LOOP EXECUTE format(
		'ALTER TABLE protocol_database DROP CONSTRAINT %I',
		conname_to_drop
	);

END LOOP;

END $ $;

ALTER TABLE
	protocol_database
ADD
	CONSTRAINT protocol_database_scope_kind_check CHECK (scope_kind IN ('user', 'vehicle_type'));

ALTER TABLE
	protocol_database
ADD
	CONSTRAINT protocol_database_scope_target_check CHECK (
		(
			scope_kind = 'user'
			AND vehicle_type_id IS NULL
		)
		OR (
			scope_kind = 'vehicle_type'
			AND vehicle_type_id IS NOT NULL
		)
	);

-- Captures attach to a vehicle directly. Type is reachable via vehicle.vehicle_type_id.
ALTER TABLE
	capture_file DROP COLUMN IF EXISTS vehicle_instance_id;

DROP INDEX IF EXISTS capture_file_vehicle_instance_id_idx;

ALTER TABLE
	capture_file
ADD
	COLUMN IF NOT EXISTS vehicle_id UUID REFERENCES vehicle(id) ON DELETE
SET
	NULL;

CREATE INDEX IF NOT EXISTS capture_file_vehicle_id_idx ON capture_file(vehicle_id, created_at DESC);