CREATE TABLE IF NOT EXISTS fleet_team_grant (
	fleet_id UUID NOT NULL REFERENCES fleet(id) ON DELETE CASCADE,
	team_id UUID NOT NULL REFERENCES capture_group(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	can_view BOOLEAN NOT NULL DEFAULT false,
	can_create BOOLEAN NOT NULL DEFAULT false,
	can_edit BOOLEAN NOT NULL DEFAULT false,
	can_delete BOOLEAN NOT NULL DEFAULT false,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (fleet_id, team_id)
);

CREATE INDEX IF NOT EXISTS fleet_team_grant_team_id_idx ON fleet_team_grant(team_id, fleet_id);

CREATE TABLE IF NOT EXISTS vehicle_team_grant (
	vehicle_id UUID NOT NULL REFERENCES vehicle(id) ON DELETE CASCADE,
	team_id UUID NOT NULL REFERENCES capture_group(id) ON DELETE CASCADE,
	granted_by_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
	can_view BOOLEAN NOT NULL DEFAULT false,
	can_create BOOLEAN NOT NULL DEFAULT false,
	can_edit BOOLEAN NOT NULL DEFAULT false,
	can_delete BOOLEAN NOT NULL DEFAULT false,
	created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
	PRIMARY KEY (vehicle_id, team_id)
);

CREATE INDEX IF NOT EXISTS vehicle_team_grant_team_id_idx ON vehicle_team_grant(team_id, vehicle_id);