-- Rename `vehicle_type*` to `vehicle_platform*`. Introduce platform versioning
-- (snapshot history) and a separate `global_protocol` table for cross-platform
-- protocol databases (e.g. Ethernet/CAN baselines).
--
-- Per product direction, the existing protocol_database / capture_file rows are
-- dropped because their semantics change (scope_kind goes away; protocols are
-- always platform-scoped, with a required platform version).
TRUNCATE TABLE capture_file CASCADE;
TRUNCATE TABLE protocol_database CASCADE;

-- ────────────────────────────────────────────────────────────────────────────
-- Rename vehicle_type → vehicle_platform
-- ────────────────────────────────────────────────────────────────────────────
ALTER TABLE vehicle_type RENAME TO vehicle_platform;
ALTER TABLE vehicle_type_user_grant RENAME TO vehicle_platform_user_grant;
ALTER TABLE vehicle_type_team_grant RENAME TO vehicle_platform_team_grant;

ALTER TABLE vehicle_platform_user_grant
    RENAME COLUMN vehicle_type_id TO vehicle_platform_id;
ALTER TABLE vehicle_platform_team_grant
    RENAME COLUMN vehicle_type_id TO vehicle_platform_id;

ALTER INDEX IF EXISTS vehicle_type_owner_user_id_idx
    RENAME TO vehicle_platform_owner_user_id_idx;
ALTER INDEX IF EXISTS vehicle_type_user_grant_user_id_idx
    RENAME TO vehicle_platform_user_grant_user_id_idx;
ALTER INDEX IF EXISTS vehicle_type_team_grant_team_id_idx
    RENAME TO vehicle_platform_team_grant_team_id_idx;

-- vehicle.vehicle_type_id → vehicle.platform_id
ALTER TABLE vehicle RENAME COLUMN vehicle_type_id TO platform_id;
ALTER INDEX IF EXISTS vehicle_vehicle_type_id_idx
    RENAME TO vehicle_platform_id_idx;

-- protocol_database.vehicle_type_id → protocol_database.platform_id
ALTER TABLE protocol_database RENAME COLUMN vehicle_type_id TO platform_id;
ALTER INDEX IF EXISTS protocol_database_vehicle_type_id_idx
    RENAME TO protocol_database_platform_id_idx;

-- ────────────────────────────────────────────────────────────────────────────
-- Platform versions (snapshot history). A new version is created whenever the
-- platform's protocol set changes. The latest row is the default for vehicles
-- that don't pin a specific version.
-- ────────────────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS vehicle_platform_version (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    vehicle_platform_id UUID NOT NULL REFERENCES vehicle_platform(id) ON DELETE CASCADE,
    version_number INTEGER NOT NULL,
    label TEXT,
    notes TEXT,
    created_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (vehicle_platform_id, version_number)
);

CREATE INDEX IF NOT EXISTS vehicle_platform_version_platform_idx
    ON vehicle_platform_version(vehicle_platform_id, version_number DESC);

-- Seed v1 for every existing platform so existing FKs can be NOT NULL.
INSERT INTO vehicle_platform_version (vehicle_platform_id, version_number, label, created_by_user_id)
SELECT id, 1, 'Initial', owner_user_id FROM vehicle_platform
ON CONFLICT DO NOTHING;

-- vehicle pins a specific version. Nullable: NULL means "track latest".
ALTER TABLE vehicle
    ADD COLUMN IF NOT EXISTS platform_version_id UUID
        REFERENCES vehicle_platform_version(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS vehicle_platform_version_idx
    ON vehicle(platform_version_id);

-- ────────────────────────────────────────────────────────────────────────────
-- protocol_database is now always platform-scoped. Tie it to a specific
-- platform version (every save creates a new version pointing at a new row).
-- ────────────────────────────────────────────────────────────────────────────
ALTER TABLE protocol_database
    DROP CONSTRAINT IF EXISTS protocol_database_scope_target_check;
ALTER TABLE protocol_database
    DROP CONSTRAINT IF EXISTS protocol_database_scope_kind_check;

ALTER TABLE protocol_database DROP COLUMN IF EXISTS scope_kind;

-- Make platform_id required and add platform_version_id.
ALTER TABLE protocol_database
    ALTER COLUMN platform_id SET NOT NULL;

ALTER TABLE protocol_database
    ADD COLUMN IF NOT EXISTS platform_version_id UUID
        REFERENCES vehicle_platform_version(id) ON DELETE CASCADE;

CREATE INDEX IF NOT EXISTS protocol_database_platform_version_idx
    ON protocol_database(platform_version_id);

-- ────────────────────────────────────────────────────────────────────────────
-- Global protocols (cross-platform baselines like Ethernet/CAN). Owned by no
-- platform; visible to everyone. Compiled-in built-ins are still served via
-- code, but user-uploaded globals can live here.
-- ────────────────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS global_protocol (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    file_kind TEXT NOT NULL,
    file_size BIGINT NOT NULL,
    content_type TEXT,
    checksum_sha256 TEXT NOT NULL,
    storage_key TEXT NOT NULL,
    created_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS global_protocol_created_at_idx
    ON global_protocol(created_at DESC);
