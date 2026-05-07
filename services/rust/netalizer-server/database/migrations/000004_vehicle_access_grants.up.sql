CREATE TABLE IF NOT EXISTS fleet_user_grant (
	fleet_id UUID NOT NULL REFERENCES fleet(id) ON DELETE CASCADE,
	user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	permission TEXT NOT NULL CHECK (permission IN ('read', 'write', 'admin')),
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (fleet_id, user_id)
);

CREATE INDEX IF NOT EXISTS fleet_user_grant_user_id_idx ON fleet_user_grant(user_id, fleet_id);

CREATE TABLE IF NOT EXISTS vehicle_user_grant (
	vehicle_id UUID NOT NULL REFERENCES vehicle(id) ON DELETE CASCADE,
	user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	permission TEXT NOT NULL CHECK (permission IN ('read', 'write', 'admin')),
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (vehicle_id, user_id)
);

CREATE INDEX IF NOT EXISTS vehicle_user_grant_user_id_idx ON vehicle_user_grant(user_id, vehicle_id);