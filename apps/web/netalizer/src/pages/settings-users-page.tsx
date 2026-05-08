import { RefreshCw, Shield, Users } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { SettingsLayout } from "@/features/analysis/components/settings-layout";
import {
  listFleetUserAccess,
  listTeams,
  listVehicleContext,
  listVehicleUserAccess,
} from "@/features/analysis/lib/parser-client";
import type {
  ScopedUserAccessRecord,
  TeamRecord,
} from "@/features/analysis/types/analysis";

type KnownUser = {
  key: string;
  subject: string;
  displayName?: string | null;
  preferredUsername?: string | null;
  email?: string | null;
  teams: Set<string>;
  accessScopes: Set<string>;
  permissions: Set<string>;
};

function accessPolicyLabels(policy: ScopedUserAccessRecord["permissions"]) {
  return [
    policy.canView ? "View" : null,
    policy.canCreate ? "Create" : null,
    policy.canEdit ? "Edit" : null,
    policy.canDelete ? "Delete" : null,
  ].filter((label): label is string => Boolean(label));
}

function userSortValue(user: KnownUser) {
  return (user.displayName || user.preferredUsername || user.email || user.subject).toLowerCase();
}

export default function SettingsUsersPage() {
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [query, setQuery] = useState("");
  const [users, setUsers] = useState<KnownUser[]>([]);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [teamList, vehicleContext] = await Promise.all([listTeams(), listVehicleContext()]);
      const fleets = vehicleContext.fleets;

      const fleetGrantResults = await Promise.allSettled(
        fleets.map(async (fleet) => ({
          fleet,
          grants: await listFleetUserAccess(fleet.id),
        })),
      );

      const vehicles = fleets.flatMap((fleet) => fleet.vehicles.map((vehicle) => ({ fleet, vehicle })));
      const vehicleGrantResults = await Promise.allSettled(
        vehicles.map(async ({ fleet, vehicle }) => ({
          fleet,
          vehicle,
          grants: await listVehicleUserAccess(vehicle.id),
        })),
      );

      const userMap = new Map<string, KnownUser>();
      const ensureUser = (input: {
        subject: string;
        displayName?: string | null;
        preferredUsername?: string | null;
        email?: string | null;
      }) => {
        const key = input.subject || input.email || input.preferredUsername || input.displayName || crypto.randomUUID();
        const existing = userMap.get(key);
        if (existing) {
          existing.displayName = existing.displayName || input.displayName;
          existing.preferredUsername = existing.preferredUsername || input.preferredUsername;
          existing.email = existing.email || input.email;
          return existing;
        }
        const next: KnownUser = {
          key,
          subject: input.subject,
          displayName: input.displayName,
          preferredUsername: input.preferredUsername,
          email: input.email,
          teams: new Set<string>(),
          accessScopes: new Set<string>(),
          permissions: new Set<string>(),
        };
        userMap.set(key, next);
        return next;
      };

      teamList.forEach((team) => {
        team.members.forEach((member) => {
          const user = ensureUser(member);
          user.teams.add(`${team.name} (${member.role})`);
        });
      });

      fleetGrantResults.forEach((result) => {
        if (result.status !== "fulfilled") return;
        result.value.grants.forEach((grant) => {
          const user = ensureUser(grant);
          user.accessScopes.add(`Fleet: ${result.value.fleet.name}`);
          accessPolicyLabels(grant.permissions).forEach((label) => user.permissions.add(label));
        });
      });

      vehicleGrantResults.forEach((result) => {
        if (result.status !== "fulfilled") return;
        result.value.grants.forEach((grant) => {
          const user = ensureUser(grant);
          user.accessScopes.add(`Vehicle: ${result.value.vehicle.name}`);
          accessPolicyLabels(grant.permissions).forEach((label) => user.permissions.add(label));
        });
      });

      const nextUsers = Array.from(userMap.values()).sort((left, right) => userSortValue(left).localeCompare(userSortValue(right)));
      setTeams(teamList);
      setUsers(nextUsers);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to load users directory");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const filteredUsers = useMemo(() => {
    const normalized = query.trim().toLowerCase();
    if (!normalized) return users;
    return users.filter((user) => {
      const haystack = [
        user.displayName,
        user.preferredUsername,
        user.email,
        user.subject,
        ...user.teams,
        ...user.accessScopes,
      ].filter(Boolean).join(" ").toLowerCase();
      return haystack.includes(normalized);
    });
  }, [query, users]);

  return (
    <SettingsLayout
      selectionSummary="Settings · Users"
      sectionLabel="Users"
      title="Directory of known workspace users"
      description="No standalone users endpoint exists yet — this aggregates people from team membership and direct fleet/vehicle grants."
      actions={(
        <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" />
          {loading ? "Refreshing…" : "Refresh"}
        </Button>
      )}
    >
      <div className="flex h-10 shrink-0 items-stretch border-b border-border bg-card/20 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
        <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
          <span>Users</span>
          <span className="tabular-nums text-[12px] font-semibold text-foreground">{users.length}</span>
        </div>
        <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
          <span>Teams</span>
          <span className="tabular-nums text-[12px] font-semibold text-foreground">{teams.length}</span>
        </div>
        <div className="flex flex-1 items-center gap-2 px-4">
          <span>Visible</span>
          <span className="tabular-nums text-[12px] font-semibold text-foreground">{filteredUsers.length}</span>
        </div>
      </div>

      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-4">
        <span className="shrink-0 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Search</span>
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          className="h-7 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
          placeholder="Name, email, team, or scope"
        />
      </div>

      {error ? (
        <div className="border-b border-destructive/30 bg-destructive/8 px-4 py-2 text-[11px] text-red-300">
          {error}
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {filteredUsers.length > 0 ? filteredUsers.map((user) => (
          <div key={user.key} className="border-b border-border px-4 py-2.5 last:border-b-0 hover:bg-accent/20">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="truncate text-[12px] font-medium text-foreground">
                  {user.displayName || user.preferredUsername || user.email || user.subject}
                </div>
                <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                  {user.email || user.subject}
                  {user.preferredUsername && user.preferredUsername !== user.displayName ? ` · @${user.preferredUsername}` : ""}
                </div>
              </div>
              <div className="flex shrink-0 flex-wrap justify-end gap-1">
                {[...user.permissions].map((permission) => (
                  <span key={permission} className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                    {permission}
                  </span>
                ))}
              </div>
            </div>

            <div className="mt-1.5 grid gap-x-4 gap-y-1 lg:grid-cols-[72px_1fr_72px_1fr] text-[10px]">
              <span className="flex items-center gap-1 text-muted-foreground"><Shield className="h-3 w-3" />Teams</span>
              <span className="text-foreground/80">
                {user.teams.size > 0 ? [...user.teams].join(" · ") : <span className="text-muted-foreground">—</span>}
              </span>
              <span className="flex items-center gap-1 text-muted-foreground"><Users className="h-3 w-3" />Scopes</span>
              <span className="text-foreground/80">
                {user.accessScopes.size > 0 ? [...user.accessScopes].join(" · ") : <span className="text-muted-foreground">—</span>}
              </span>
            </div>
          </div>
        )) : (
          <div className="px-4 py-8 text-center text-[11px] text-muted-foreground">
            {loading ? "Loading users…" : "No users matched the current filters."}
          </div>
        )}
      </div>
    </SettingsLayout>
  );
}