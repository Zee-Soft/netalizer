ALTER TABLE
	fleet_user_grant
ADD
	COLUMN can_view BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_create BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_edit BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_delete BOOLEAN NOT NULL DEFAULT false;

UPDATE
	fleet_user_grant
SET
	can_view = permission IN ('read', 'write', 'admin'),
	can_create = permission IN ('write', 'admin'),
	can_edit = permission IN ('write', 'admin'),
	can_delete = permission = 'admin';

ALTER TABLE
	fleet_user_grant DROP COLUMN permission;

ALTER TABLE
	vehicle_user_grant
ADD
	COLUMN can_view BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_create BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_edit BOOLEAN NOT NULL DEFAULT false,
ADD
	COLUMN can_delete BOOLEAN NOT NULL DEFAULT false;

UPDATE
	vehicle_user_grant
SET
	can_view = permission IN ('read', 'write', 'admin'),
	can_create = permission IN ('write', 'admin'),
	can_edit = permission IN ('write', 'admin'),
	can_delete = permission = 'admin';

ALTER TABLE
	vehicle_user_grant DROP COLUMN permission;