ALTER TABLE capture_file
	DROP COLUMN IF EXISTS vehicle_instance_id;

ALTER TABLE protocol_database
	DROP CONSTRAINT IF EXISTS protocol_database_scope_target_check;

ALTER TABLE protocol_database
	DROP COLUMN IF EXISTS vehicle_instance_id,
	DROP COLUMN IF EXISTS vehicle_id,
	DROP COLUMN IF EXISTS fleet_id,
	DROP COLUMN IF EXISTS scope_kind,
	DROP COLUMN IF EXISTS file_kind;

DROP TABLE IF EXISTS vehicle_instance;
DROP TABLE IF EXISTS vehicle;
DROP TABLE IF EXISTS fleet;