CREATE TABLE IF NOT EXISTS fleet (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	slug TEXT NOT NULL,
	description TEXT,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	UNIQUE (owner_user_id, slug)
);

CREATE INDEX IF NOT EXISTS fleet_owner_user_id_idx ON fleet(owner_user_id, created_at DESC);

CREATE TABLE IF NOT EXISTS vehicle (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	fleet_id UUID NOT NULL REFERENCES fleet(id) ON DELETE CASCADE,
	name TEXT NOT NULL,
	slug TEXT NOT NULL,
	description TEXT,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	UNIQUE (fleet_id, slug)
);

CREATE INDEX IF NOT EXISTS vehicle_owner_user_id_idx ON vehicle(owner_user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS vehicle_fleet_id_idx ON vehicle(fleet_id, created_at DESC);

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

CREATE INDEX IF NOT EXISTS vehicle_instance_owner_user_id_idx ON vehicle_instance(owner_user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS vehicle_instance_vehicle_id_idx ON vehicle_instance(vehicle_id, created_at DESC);

ALTER TABLE protocol_database
	ADD COLUMN IF NOT EXISTS file_kind TEXT NOT NULL DEFAULT 'dbc' CHECK (file_kind IN ('dbc', 'andf', 'vsdb')),
	ADD COLUMN IF NOT EXISTS scope_kind TEXT NOT NULL DEFAULT 'user' CHECK (scope_kind IN ('user', 'fleet', 'vehicle', 'vehicle_instance')),
	ADD COLUMN IF NOT EXISTS fleet_id UUID REFERENCES fleet(id) ON DELETE CASCADE,
	ADD COLUMN IF NOT EXISTS vehicle_id UUID REFERENCES vehicle(id) ON DELETE CASCADE,
	ADD COLUMN IF NOT EXISTS vehicle_instance_id UUID REFERENCES vehicle_instance(id) ON DELETE CASCADE;

CREATE INDEX IF NOT EXISTS protocol_database_scope_kind_idx ON protocol_database(scope_kind, created_at DESC);
CREATE INDEX IF NOT EXISTS protocol_database_fleet_id_idx ON protocol_database(fleet_id, created_at DESC);
CREATE INDEX IF NOT EXISTS protocol_database_vehicle_id_idx ON protocol_database(vehicle_id, created_at DESC);
CREATE INDEX IF NOT EXISTS protocol_database_vehicle_instance_id_idx ON protocol_database(vehicle_instance_id, created_at DESC);

DO $$
BEGIN
	IF NOT EXISTS (
		SELECT 1
		FROM pg_constraint
		WHERE conname = 'protocol_database_scope_target_check'
	) THEN
		ALTER TABLE protocol_database
			ADD CONSTRAINT protocol_database_scope_target_check
			CHECK (
				(scope_kind = 'user' AND fleet_id IS NULL AND vehicle_id IS NULL AND vehicle_instance_id IS NULL)
				OR (scope_kind = 'fleet' AND fleet_id IS NOT NULL AND vehicle_id IS NULL AND vehicle_instance_id IS NULL)
				OR (scope_kind = 'vehicle' AND fleet_id IS NULL AND vehicle_id IS NOT NULL AND vehicle_instance_id IS NULL)
				OR (scope_kind = 'vehicle_instance' AND fleet_id IS NULL AND vehicle_id IS NULL AND vehicle_instance_id IS NOT NULL)
			);
	END IF;
END $$;

ALTER TABLE capture_file
	ADD COLUMN IF NOT EXISTS vehicle_instance_id UUID REFERENCES vehicle_instance(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS capture_file_vehicle_instance_id_idx ON capture_file(vehicle_instance_id, created_at DESC);