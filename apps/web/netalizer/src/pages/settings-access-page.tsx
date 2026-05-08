import { RefreshCw, ShieldCheck, Users } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { SettingsLayout } from "@/features/analysis/components/settings-layout";
import {
  grantFleetTeamAccess,
  grantFleetUserAccess,
  grantVehicleTeamAccess,
  grantVehicleUserAccess,
  listFleetTeamAccess,
  listFleetUserAccess,
  listTeams,
  listVehicleContext,
  listVehicleTeamAccess,
  listVehicleUserAccess,
} from "@/features/analysis/lib/parser-client";
import type {
  AccessPolicy,
  FleetRecord,
  GrantScopedTeamAccessInput,
  GrantScopedUserAccessInput,
  ScopedTeamAccessRecord,
  ScopedUserAccessRecord,
  TeamRecord,
  VehicleRecord,
} from "@/features/analysis/types/analysis";

type AccessTarget = "fleet" | "vehicle";

const DEFAULT_ACCESS_POLICY: AccessPolicy = {
  canView: true,
  canCreate: false,
  canEdit: false,
  canDelete: false,
};

const DEFAULT_ACCESS_FORM: GrantScopedUserAccessInput = {
  subject: "",
  email: "",
  preferredUsername: "",
  displayName: "",
  permissions: DEFAULT_ACCESS_POLICY,
};

const DEFAULT_TEAM_ACCESS_FORM: GrantScopedTeamAccessInput = {
  teamId: "",
  permissions: DEFAULT_ACCESS_POLICY,
};

const PERMISSION_FIELDS: Array<{ key: keyof AccessPolicy; label: string }> = [
  { key: "canView", label: "View" },
  { key: "canCreate", label: "Create" },
  { key: "canEdit", label: "Edit" },
  { key: "canDelete", label: "Delete" },
];

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const sectionLabelClass =
  "text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground";

function normalizeAccessPolicy(policy: AccessPolicy): AccessPolicy {
  return {
    ...policy,
    canView: policy.canView || policy.canCreate || policy.canEdit || policy.canDelete,
  };
}

function accessPolicyLabels(policy: AccessPolicy) {
  const n = normalizeAccessPolicy(policy);
  return [
    n.canView ? "View" : null,
    n.canCreate ? "Create" : null,
    n.canEdit ? "Edit" : null,
    n.canDelete ? "Delete" : null,
  ].filter((label): label is string => Boolean(label));
}

function PermissionsGrid({
  permissions,
  onChange,
}: {
  permissions: AccessPolicy;
  onChange: (next: AccessPolicy) => void;
}) {
  return (
    <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
      {PERMISSION_FIELDS.map(({ key, label }) => (
        <label
          key={key}
          className="flex items-center gap-2 border border-border bg-background/55 px-2 py-1.5 text-[11px] text-foreground"
        >
          <input
            type="checkbox"
            checked={permissions[key]}
            onChange={(e) =>
              onChange(normalizeAccessPolicy({ ...permissions, [key]: e.target.checked }))
            }
            className="h-3.5 w-3.5 border-border bg-background"
          />
          {label}
        </label>
      ))}
    </div>
  );
}

function SectionHeader({
  label,
  count,
}: {
  label: string;
  count?: number;
}) {
  return (
    <div className="flex h-9 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4">
      <div className="flex items-center gap-2">
        <span className={sectionLabelClass}>{label}</span>
        {count !== undefined ? (
          <span className="text-[12px] font-semibold tabular-nums text-foreground">{count}</span>
        ) : null}
      </div>
    </div>
  );
}

export default function SettingsAccessPage() {
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [contextPending, setContextPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [target, setTarget] = useState<AccessTarget>("fleet");
  const [fleetId, setFleetId] = useState("");
  const [vehicleId, setVehicleId] = useState("");

  const [userGrants, setUserGrants] = useState<ScopedUserAccessRecord[]>([]);
  const [teamGrants, setTeamGrants] = useState<ScopedTeamAccessRecord[]>([]);

  const [accessForm, setAccessForm] =
    useState<GrantScopedUserAccessInput>(DEFAULT_ACCESS_FORM);
  const [teamAccessForm, setTeamAccessForm] =
    useState<GrantScopedTeamAccessInput>(DEFAULT_TEAM_ACCESS_FORM);

  const [userGrantSaving, setUserGrantSaving] = useState(false);
  const [teamGrantSaving, setTeamGrantSaving] = useState(false);

  const allVehicles = useMemo<Array<{ fleet: FleetRecord; vehicle: VehicleRecord }>>(
    () => fleets.flatMap((f) => f.vehicles.map((v) => ({ fleet: f, vehicle: v }))),
    [fleets],
  );

  const targetId = target === "vehicle" ? vehicleId : fleetId;
  const targetName =
    target === "vehicle"
      ? allVehicles.find((entry) => entry.vehicle.id === vehicleId)?.vehicle.name
      : fleets.find((f) => f.id === fleetId)?.name;

  const refreshContext = useCallback(async () => {
    setContextPending(true);
    setError(null);
    try {
      const [ctx, teamList] = await Promise.all([listVehicleContext(), listTeams()]);
      setFleets(ctx.fleets);
      setTeams(teamList);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load access context");
    } finally {
      setContextPending(false);
    }
  }, []);

  const refreshGrants = useCallback(async () => {
    if (!targetId) {
      setUserGrants([]);
      setTeamGrants([]);
      return;
    }
    try {
      if (target === "vehicle") {
        const [users, teamRows] = await Promise.all([
          listVehicleUserAccess(targetId),
          listVehicleTeamAccess(targetId),
        ]);
        setUserGrants(users);
        setTeamGrants(teamRows);
      } else {
        const [users, teamRows] = await Promise.all([
          listFleetUserAccess(targetId),
          listFleetTeamAccess(targetId),
        ]);
        setUserGrants(users);
        setTeamGrants(teamRows);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load access grants");
    }
  }, [target, targetId]);

  useEffect(() => {
    void refreshContext();
  }, [refreshContext]);

  useEffect(() => {
    void refreshGrants();
  }, [refreshGrants]);

  const submitUserAccess = useCallback(async () => {
    if (!targetId) {
      setError(`Select a ${target} before assigning users.`);
      return;
    }
    if (!accessForm.subject.trim()) {
      setError("User subject is required.");
      return;
    }
    setUserGrantSaving(true);
    setError(null);
    try {
      const payload: GrantScopedUserAccessInput = {
        ...accessForm,
        subject: accessForm.subject.trim(),
        email: accessForm.email?.trim() || undefined,
        preferredUsername: accessForm.preferredUsername?.trim() || undefined,
        displayName: accessForm.displayName?.trim() || undefined,
        permissions: normalizeAccessPolicy(accessForm.permissions),
      };
      if (target === "vehicle") {
        await grantVehicleUserAccess(targetId, payload);
      } else {
        await grantFleetUserAccess(targetId, payload);
      }
      await refreshGrants();
      setAccessForm((c) => ({
        ...c,
        subject: "",
        email: "",
        preferredUsername: "",
        displayName: "",
      }));
      setNotice("User access updated.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to update access");
    } finally {
      setUserGrantSaving(false);
    }
  }, [accessForm, refreshGrants, target, targetId]);

  const submitTeamAccess = useCallback(async () => {
    if (!targetId) {
      setError(`Select a ${target} before assigning teams.`);
      return;
    }
    if (!teamAccessForm.teamId) {
      setError("Select a team.");
      return;
    }
    setTeamGrantSaving(true);
    setError(null);
    try {
      const payload: GrantScopedTeamAccessInput = {
        teamId: teamAccessForm.teamId,
        permissions: normalizeAccessPolicy(teamAccessForm.permissions),
      };
      if (target === "vehicle") {
        await grantVehicleTeamAccess(targetId, payload);
      } else {
        await grantFleetTeamAccess(targetId, payload);
      }
      await refreshGrants();
      setNotice("Team access updated.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to update team access");
    } finally {
      setTeamGrantSaving(false);
    }
  }, [refreshGrants, target, targetId, teamAccessForm]);

  return (
    <SettingsLayout
      selectionSummary="Settings · Access"
      sectionLabel="Access"
      title="Manage user and team access for fleets and vehicles"
      description="Pick a fleet or vehicle to inspect and grant per-resource permissions."
      actions={
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 gap-1.5 px-3 text-[11px]"
          onClick={() => void refreshContext()}
          disabled={contextPending}
        >
          <RefreshCw className="h-3.5 w-3.5" />
          {contextPending ? "Refreshing…" : "Refresh"}
        </Button>
      }
    >
      <div className="flex h-10 shrink-0 items-center gap-3 border-b border-border px-4">
        <span className={sectionLabelClass}>Target</span>
        <select
          value={target}
          onChange={(e) => setTarget(e.target.value as AccessTarget)}
          className="h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
        >
          <option value="fleet">Fleet</option>
          <option value="vehicle">Vehicle</option>
        </select>
        {target === "fleet" ? (
          <select
            value={fleetId}
            onChange={(e) => setFleetId(e.target.value)}
            className="h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
          >
            <option value="">Select fleet</option>
            {fleets.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </select>
        ) : (
          <select
            value={vehicleId}
            onChange={(e) => setVehicleId(e.target.value)}
            className="h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
          >
            <option value="">Select vehicle</option>
            {allVehicles.map(({ fleet, vehicle }) => (
              <option key={vehicle.id} value={vehicle.id}>
                {fleet.name} / {vehicle.name}
              </option>
            ))}
          </select>
        )}
        {targetName ? (
          <span className="ml-auto text-[11px] text-muted-foreground">
            Managing {target}: {targetName}
          </span>
        ) : null}
      </div>

      {error ? (
        <div className="border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-red-300">
          {error}
        </div>
      ) : null}
      {notice ? (
        <div className="border-b border-primary/25 bg-primary/10 px-3 py-2 text-[11px] text-primary">
          {notice}
        </div>
      ) : null}

      {!targetId ? (
        <div className="flex flex-col items-center justify-center gap-2 px-4 py-12 text-center">
          <ShieldCheck className="h-5 w-5 text-muted-foreground" />
          <div className="text-[12px] text-muted-foreground">
            Choose a {target} to manage user and team access.
          </div>
        </div>
      ) : (
        <div className="grid gap-4 p-4 xl:grid-cols-2">
          <div className="border border-border">
            <SectionHeader label="Grant user access" />
            <div className="grid gap-2 p-3">
              <input
                value={accessForm.subject}
                onChange={(e) => setAccessForm((c) => ({ ...c, subject: e.target.value }))}
                className={inputClass}
                placeholder="User subject"
              />
              <div className="grid gap-2 sm:grid-cols-2">
                <input
                  value={accessForm.displayName ?? ""}
                  onChange={(e) =>
                    setAccessForm((c) => ({ ...c, displayName: e.target.value }))
                  }
                  className={inputClass}
                  placeholder="Display name"
                />
                <input
                  value={accessForm.email ?? ""}
                  onChange={(e) => setAccessForm((c) => ({ ...c, email: e.target.value }))}
                  className={inputClass}
                  placeholder="Email"
                />
              </div>
              <input
                value={accessForm.preferredUsername ?? ""}
                onChange={(e) =>
                  setAccessForm((c) => ({ ...c, preferredUsername: e.target.value }))
                }
                className={inputClass}
                placeholder="Username"
              />
              <PermissionsGrid
                permissions={accessForm.permissions}
                onChange={(next) => setAccessForm((c) => ({ ...c, permissions: next }))}
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="gap-2 self-start"
                disabled={userGrantSaving}
                onClick={() => void submitUserAccess()}
              >
                <Users className="h-3.5 w-3.5" />
                {userGrantSaving ? "Saving…" : "Grant access"}
              </Button>
            </div>
          </div>

          <div className="border border-border">
            <SectionHeader label="Users with access" count={userGrants.length} />
            {userGrants.length === 0 ? (
              <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">
                No explicit user grants yet.
              </div>
            ) : (
              userGrants.map((g) => (
                <div
                  key={`${target}-${g.subject}`}
                  className="border-b border-border px-4 py-2 last:border-b-0"
                >
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                      {g.displayName || g.preferredUsername || g.subject}
                    </div>
                    <div className="flex flex-wrap justify-end gap-1">
                      {accessPolicyLabels(g.permissions).map((label) => (
                        <span
                          key={label}
                          className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground"
                        >
                          {label}
                        </span>
                      ))}
                    </div>
                  </div>
                  <div className="mt-0.5 text-[10px] text-muted-foreground">
                    {g.email || g.subject}
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="border border-border">
            <SectionHeader label="Grant team access" />
            <div className="grid gap-2 p-3">
              <select
                value={teamAccessForm.teamId}
                onChange={(e) =>
                  setTeamAccessForm((c) => ({ ...c, teamId: e.target.value }))
                }
                className={inputClass}
              >
                <option value="">Select team</option>
                {teams.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </select>
              <PermissionsGrid
                permissions={teamAccessForm.permissions}
                onChange={(next) =>
                  setTeamAccessForm((c) => ({ ...c, permissions: next }))
                }
              />
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="gap-2 self-start"
                disabled={!teamAccessForm.teamId || teamGrantSaving}
                onClick={() => void submitTeamAccess()}
              >
                <Users className="h-3.5 w-3.5" />
                {teamGrantSaving ? "Saving…" : "Grant team access"}
              </Button>
            </div>
          </div>

          <div className="border border-border">
            <SectionHeader label="Teams with access" count={teamGrants.length} />
            {teamGrants.length === 0 ? (
              <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">
                No explicit team grants yet.
              </div>
            ) : (
              teamGrants.map((g) => (
                <div
                  key={`${target}-team-${g.id}`}
                  className="border-b border-border px-4 py-2 last:border-b-0"
                >
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                      {g.name}
                    </div>
                    <div className="flex flex-wrap justify-end gap-1">
                      {accessPolicyLabels(g.permissions).map((label) => (
                        <span
                          key={label}
                          className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground"
                        >
                          {label}
                        </span>
                      ))}
                    </div>
                  </div>
                  <div className="mt-0.5 text-[10px] text-muted-foreground">{g.slug}</div>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </SettingsLayout>
  );
}
