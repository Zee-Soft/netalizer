-- Persistent registry of Netalizer Devices. Distinct from the ephemeral
-- live registry built from heartbeats: this is the source of truth for
-- "which physical hardware exists" and which vehicle each one is wired to.
--
-- `agent_id` is the stable identifier the device's agent publishes under
-- (the `--device-id` flag, defaults to its hostname); it appears in every
-- NATS subject like `netalizer.device.<agent_id>.bus.…`. We unique it
-- globally so the central server can look up "the device that just sent
-- a heartbeat" by string id.
--
-- A device can be assigned to at most one vehicle at a time; assignment
-- is optional (a freshly-registered device with no vehicle is fine and
-- represents "in inventory, not deployed").
CREATE TABLE IF NOT EXISTS device (
	id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
	owner_user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE RESTRICT,
	agent_id TEXT NOT NULL,
	name TEXT NOT NULL,
	description TEXT,
	vehicle_id UUID REFERENCES vehicle(id) ON DELETE
	SET
		NULL,
		created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
		updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
		UNIQUE (agent_id)
);

CREATE INDEX IF NOT EXISTS device_owner_user_id_idx ON device(owner_user_id);

CREATE INDEX IF NOT EXISTS device_vehicle_id_idx ON device(vehicle_id);