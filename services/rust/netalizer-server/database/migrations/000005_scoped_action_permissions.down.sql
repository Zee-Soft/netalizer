ALTER TABLE
	fleet_user_grant
ADD
	COLUMN permission TEXT;

UPDATE
	fleet_user_grant
SET
	permission = CASE
		WHEN can_delete THEN 'admin'
		WHEN can_edit
		OR can_create THEN 'write'
		ELSE 'read'
	END;

ALTER TABLE
	fleet_user_grant
ALTER COLUMN
	permission
SET
	NOT NULL,
ADD
	CONSTRAINT fleet_user_grant_permission_check CHECK (permission IN ('read', 'write', 'admin'));

ALTER TABLE
	fleet_user_grant DROP COLUMN can_view,
	DROP COLUMN can_create,
	DROP COLUMN can_edit,
	DROP COLUMN can_delete;

ALTER TABLE
	vehicle_user_grant
ADD
	COLUMN permission TEXT;

UPDATE
	vehicle_user_grant
SET
	permission = CASE
		WHEN can_delete THEN 'admin'
		WHEN can_edit
		OR can_create THEN 'write'
		ELSE 'read'
	END;

ALTER TABLE
	vehicle_user_grant
ALTER COLUMN
	permission
SET
	NOT NULL,
ADD
	CONSTRAINT vehicle_user_grant_permission_check CHECK (permission IN ('read', 'write', 'admin'));

ALTER TABLE
	vehicle_user_grant DROP COLUMN can_view,
	DROP COLUMN can_create,
	DROP COLUMN can_edit,
	DROP COLUMN can_delete;