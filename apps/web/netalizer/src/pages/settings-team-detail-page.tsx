import { ArrowLeft, RefreshCw, Shield, UserPlus, Users } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Link, useParams } from "react-router-dom";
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
import { addTeamMember, listTeams } from "@/features/analysis/lib/parser-client";
import type { AddTeamMemberInput, TeamRecord, TeamRole } from "@/features/analysis/types/analysis";

const DEFAULT_TEAM_MEMBER_FORM: AddTeamMemberInput = {
  subject: "",
  email: "",
  preferredUsername: "",
  displayName: "",
  role: "member",
};

export default function SettingsTeamDetailPage() {
  const { teamId = "" } = useParams();
  const [loading, setLoading] = useState(false);
  const [teamMemberSaving, setTeamMemberSaving] = useState(false);
  const [memberDialogOpen, setMemberDialogOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [teamMemberForm, setTeamMemberForm] = useState<AddTeamMemberInput>(DEFAULT_TEAM_MEMBER_FORM);

  const selectedTeam = useMemo(
    () => teams.find((team) => team.id === teamId) ?? null,
    [teamId, teams],
  );

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const nextTeams = await listTeams();
      setTeams(nextTeams);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to load team");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const submitTeamMember = useCallback(async () => {
    if (!teamId) {
      setError("No team selected.");
      return;
    }
    if (!teamMemberForm.subject.trim()) {
      setError("Team member subject is required.");
      return;
    }

    setTeamMemberSaving(true);
    setError(null);
    setNotice(null);
    try {
      await addTeamMember(teamId, {
        subject: teamMemberForm.subject.trim(),
        email: teamMemberForm.email?.trim() || undefined,
        preferredUsername: teamMemberForm.preferredUsername?.trim() || undefined,
        displayName: teamMemberForm.displayName?.trim() || undefined,
        role: teamMemberForm.role,
      });
      setNotice("Team membership updated.");
      setTeamMemberForm(DEFAULT_TEAM_MEMBER_FORM);
      setMemberDialogOpen(false);
      await refresh();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to add team member");
    } finally {
      setTeamMemberSaving(false);
    }
  }, [refresh, teamId, teamMemberForm]);

  return (
    <SettingsLayout
      selectionSummary={selectedTeam ? `Settings · ${selectedTeam.name}` : "Settings · Team"}
      sectionLabel="Team"
      title={selectedTeam ? selectedTeam.name : "Team details"}
      description={selectedTeam?.description || "Review one team at a time and keep mutations inside dialogs."}
      actions={(
        <>
          <Link
            to="/settings/teams"
            className="inline-flex h-8 items-center gap-1.5 border border-border px-2.5 text-[11px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Back
          </Link>
          <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={loading}>
            <RefreshCw className="h-3.5 w-3.5" />
            {loading ? "Refreshing…" : "Refresh"}
          </Button>
          <Button type="button" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => setMemberDialogOpen(true)} disabled={!selectedTeam}>
            <UserPlus className="h-3.5 w-3.5" />
            Add Member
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

      {selectedTeam ? (
        <>
          <div className="flex h-10 shrink-0 items-stretch border-b border-border bg-card/20 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
            <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
              <span>Members</span>
              <span className="tabular-nums text-[12px] font-semibold text-foreground">{selectedTeam.members.length}</span>
            </div>
            <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
              <span>Your role</span>
              <span className="text-[11px] font-semibold capitalize text-foreground">{selectedTeam.membershipRole}</span>
            </div>
            <div className="flex flex-1 items-center gap-2 px-4">
              <span>Slug</span>
              <span className="truncate font-mono text-[11px] text-foreground normal-case tracking-normal">{selectedTeam.slug}</span>
            </div>
          </div>

          <div className="flex h-8 shrink-0 items-center gap-2 border-b border-border px-4">
            <Shield className="h-3 w-3 text-muted-foreground" />
            <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Roster</span>
            <span className="ml-auto text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
              {selectedTeam.members.length} member{selectedTeam.members.length === 1 ? "" : "s"}
            </span>
          </div>

          <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
            {selectedTeam.members.map((member) => (
              <div key={`${selectedTeam.id}-${member.subject}`} className="flex items-center justify-between gap-3 border-b border-border px-4 py-2 last:border-b-0 hover:bg-accent/20">
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[12px] font-medium text-foreground">
                    {member.displayName || member.preferredUsername || member.subject}
                  </div>
                  <div className="mt-0.5 truncate text-[10px] text-muted-foreground">{member.email || member.subject}</div>
                </div>
                <span className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                  {member.role}
                </span>
              </div>
            ))}
          </div>
        </>
      ) : (
        <div className="px-4 py-8 text-center text-[11px] text-muted-foreground">
          {loading ? "Loading team…" : "That team could not be found."}
        </div>
      )}

      <Dialog open={memberDialogOpen} onOpenChange={setMemberDialogOpen}>
          <DialogPopup>
            <form
              onSubmit={(event) => {
                event.preventDefault();
                if (!teamMemberSaving) void submitTeamMember();
              }}
            >
            <DialogHeader>
              <DialogTitle>Add Team Member</DialogTitle>
            </DialogHeader>
            <DialogBody>
              <div className="grid gap-3">
                <input
                  value={teamMemberForm.subject}
                  onChange={(event) => setTeamMemberForm((current) => ({ ...current, subject: event.target.value }))}
                  className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  placeholder="Member subject"
                />
                <select
                  value={teamMemberForm.role}
                  onChange={(event) => setTeamMemberForm((current) => ({ ...current, role: event.target.value as TeamRole }))}
                  className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                >
                  <option value="member">Member</option>
                  <option value="admin">Admin</option>
                  <option value="owner">Owner</option>
                </select>
                <div className="grid gap-3 sm:grid-cols-2">
                  <input
                    value={teamMemberForm.displayName}
                    onChange={(event) => setTeamMemberForm((current) => ({ ...current, displayName: event.target.value }))}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    placeholder="Display name"
                  />
                  <input
                    value={teamMemberForm.email}
                    onChange={(event) => setTeamMemberForm((current) => ({ ...current, email: event.target.value }))}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    placeholder="Email"
                  />
                </div>
                <input
                  value={teamMemberForm.preferredUsername}
                  onChange={(event) => setTeamMemberForm((current) => ({ ...current, preferredUsername: event.target.value }))}
                  className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  placeholder="Username"
                />
              </div>
            </DialogBody>
            <DialogFooter>
              <Button type="button" variant="outline" onClick={() => setMemberDialogOpen(false)}>
                Cancel
              </Button>
              <Button type="submit" className="gap-2" disabled={teamMemberSaving}>
                <Users className="h-4 w-4" />
                {teamMemberSaving ? "Saving…" : "Add Member"}
              </Button>
            </DialogFooter>
            </form>
          </DialogPopup>
        </Dialog>
    </SettingsLayout>
  );
}