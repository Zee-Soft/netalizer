-- Reverse 000008.
TRUNCATE TABLE capture_file CASCADE;
TRUNCATE TABLE protocol_database CASCADE;

DROP TABLE IF EXISTS global_protocol;

DROP INDEX IF EXISTS protocol_database_platform_version_idx;
ALTER TABLE protocol_database DROP COLUMN IF EXISTS platform_version_id;
ALTER TABLE protocol_database
    ADD COLUMN IF NOT EXISTS scope_kind TEXT NOT NULL DEFAULT 'user';
ALTER TABLE protocol_database
    ALTER COLUMN platform_id DROP NOT NULL;
ALTER TABLE protocol_database
    ADD CONSTRAINT protocol_database_scope_kind_check CHECK (scope_kind IN ('user', 'vehicle_type'));
ALTER TABLE protocol_database
    ADD CONSTRAINT protocol_database_scope_target_check CHECK (
        (scope_kind = 'user' AND platform_id IS NULL)
        OR (scope_kind = 'vehicle_type' AND platform_id IS NOT NULL)
    );

DROP INDEX IF EXISTS vehicle_platform_version_idx;
ALTER TABLE vehicle DROP COLUMN IF EXISTS platform_version_id;

DROP TABLE IF EXISTS vehicle_platform_version;

ALTER INDEX IF EXISTS protocol_database_platform_id_idx
    RENAME TO protocol_database_vehicle_type_id_idx;
ALTER TABLE protocol_database RENAME COLUMN platform_id TO vehicle_type_id;

ALTER INDEX IF EXISTS vehicle_platform_id_idx
    RENAME TO vehicle_vehicle_type_id_idx;
ALTER TABLE vehicle RENAME COLUMN platform_id TO vehicle_type_id;

ALTER INDEX IF EXISTS vehicle_platform_team_grant_team_id_idx
    RENAME TO vehicle_type_team_grant_team_id_idx;
ALTER INDEX IF EXISTS vehicle_platform_user_grant_user_id_idx
    RENAME TO vehicle_type_user_grant_user_id_idx;
ALTER INDEX IF EXISTS vehicle_platform_owner_user_id_idx
    RENAME TO vehicle_type_owner_user_id_idx;

ALTER TABLE vehicle_platform_team_grant
    RENAME COLUMN vehicle_platform_id TO vehicle_type_id;
ALTER TABLE vehicle_platform_user_grant
    RENAME COLUMN vehicle_platform_id TO vehicle_type_id;

ALTER TABLE vehicle_platform_team_grant RENAME TO vehicle_type_team_grant;
ALTER TABLE vehicle_platform_user_grant RENAME TO vehicle_type_user_grant;
ALTER TABLE vehicle_platform RENAME TO vehicle_type;
