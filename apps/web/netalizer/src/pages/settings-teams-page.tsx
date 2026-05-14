import { ArrowRight, RefreshCw, Shield } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { SettingsLayout } from "@/features/analysis/components/settings-layout";
import { createTeam, listTeams } from "@/features/analysis/lib/parser-client";
import type { CreateTeamInput, TeamRecord } from "@/features/analysis/types/analysis";
import { cn } from "@/lib/utils";

const DEFAULT_TEAM_FORM: CreateTeamInput = {
  name: "",
  slug: "",
  description: "",
};

export default function SettingsTeamsPage() {
  const navigate = useNavigate();
  const [loading, setLoading] = useState(false);
  const [teamSaving, setTeamSaving] = useState(false);
  const [teamDialogOpen, setTeamDialogOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [teamForm, setTeamForm] = useState<CreateTeamInput>(DEFAULT_TEAM_FORM);

  const refresh = useCallback(async (preferredTeamId?: string) => {
    setLoading(true);
    setError(null);
    try {
      const nextTeams = await listTeams();
      setTeams(nextTeams);
      if (preferredTeamId && nextTeams.some((team) => team.id === preferredTeamId)) {
        navigate(`/settings/teams/${preferredTeamId}`);
      }
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to load teams");
    } finally {
      setLoading(false);
    }
  }, [navigate]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const submitTeam = useCallback(async () => {
    if (!teamForm.name.trim()) {
      setError("Team name is required.");
      return;
    }

    setTeamSaving(true);
    setError(null);
    setNotice(null);
    try {
      const created = await createTeam({
        name: teamForm.name.trim(),
        slug: teamForm.slug?.trim() || undefined,
        description: teamForm.description?.trim() || undefined,
      });
      setTeamForm(DEFAULT_TEAM_FORM);
      setTeamDialogOpen(false);
      setNotice("Team created.");
      await refresh(created.id);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to create team");
    } finally {
      setTeamSaving(false);
    }
  }, [refresh, teamForm]);

  return (
    <SettingsLayout
      selectionSummary="Settings · Teams"
      sectionLabel="Teams"
      title="Create teams and manage memberships"
      description="Team membership is global to the workspace. Resource-specific team access still belongs on fleets and vehicles."
      actions={(
        <>
          <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={loading}>
            <RefreshCw className="h-3.5 w-3.5" />
            {loading ? "Refreshing…" : "Refresh"}
          </Button>
          <Button type="button" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => setTeamDialogOpen(true)}>
            <Shield className="h-3.5 w-3.5" />
            New Team
          </Button>
        </>
      )}
    >
      {error ? (
        <div className="border-b border-destructive/30 bg-destructive/8 px-4 py-2 text-[11px] text-red-300">{error}</div>
      ) : null}
      {notice ? (
        <div className="border-b border-primary/25 bg-primary/8 px-4 py-2 text-[11px] text-primary">{notice}</div>
      ) : null}

      <div className="flex h-10 shrink-0 items-stretch border-b border-border bg-card/20 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
        <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
          <span>Teams</span>
          <span className="tabular-nums text-[12px] font-semibold text-foreground">{teams.length}</span>
        </div>
        <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
          <span>Members</span>
          <span className="tabular-nums text-[12px] font-semibold text-foreground">{teams.reduce((sum, team) => sum + team.members.length, 0)}</span>
        </div>
        <div className="flex flex-1 items-center px-4 text-[10px] normal-case tracking-normal">
          Open a team to manage its roster.
        </div>
      </div>

      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {teams.length > 0 ? teams.map((team) => (
          <Link
            key={team.id}
            to={`/settings/teams/${team.id}`}
            className={cn(
              "flex items-center justify-between gap-3 border-b border-border px-4 py-2.5 transition-colors hover:bg-accent/20",
            )}
          >
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline gap-2">
                <span className="truncate text-[12px] font-medium text-foreground">{team.name}</span>
                <span className="text-[10px] text-muted-foreground">{team.slug}</span>
              </div>
              {team.description ? <div className="mt-0.5 truncate text-[10px] text-muted-foreground">{team.description}</div> : null}
            </div>
            <div className="flex shrink-0 items-center gap-3 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
              <span className="tabular-nums">{team.members.length} member{team.members.length === 1 ? "" : "s"}</span>
              <span className="border border-border px-1.5 py-px">{team.membershipRole}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </div>
          </Link>
        )) : (
          <div className="px-4 py-8 text-center text-[11px] text-muted-foreground">
            {loading ? "Loading teams…" : "No teams yet."}
          </div>
        )}
      </div>

      <Dialog open={teamDialogOpen} onOpenChange={setTeamDialogOpen}>
        <DialogPopup>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (!teamSaving) void submitTeam();
            }}
          >
          <DialogHeader>
            <DialogTitle>Create Team</DialogTitle>
          </DialogHeader>
          <DialogBody>
            <div className="grid gap-3">
              <input
                value={teamForm.name}
                onChange={(event) => setTeamForm((current) => ({ ...current, name: event.target.value }))}
                className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                placeholder="Team name"
              />
              <input
                value={teamForm.slug}
                onChange={(event) => setTeamForm((current) => ({ ...current, slug: event.target.value }))}
                className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                placeholder="team-slug"
              />
              <textarea
                value={teamForm.description}
                onChange={(event) => setTeamForm((current) => ({ ...current, description: event.target.value }))}
                className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40"
                placeholder="Description"
              />
            </div>
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setTeamDialogOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" className="gap-2" disabled={teamSaving}>
              <Shield className="h-4 w-4" />
              {teamSaving ? "Creating…" : "Create Team"}
            </Button>
          </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>
    </SettingsLayout>
  );
}