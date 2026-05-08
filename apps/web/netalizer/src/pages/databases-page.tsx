import {
  Copy,
  Database,
  Download,
  FileArchive,
  FileCode2,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  UploadCloud,
  Users,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  addTeamMember,
  createTeam,
  createFleet,
  createVehicle,
  createVehicleType,
  fetchCaptureMessages,
  grantFleetTeamAccess,
  grantFleetUserAccess,
  grantVehicleTeamAccess,
  grantVehicleUserAccess,
  listCaptures,
  listFleetTeamAccess,
  listFleetUserAccess,
  listProtocolDatabases,
  listTeams,
  listVehicleTeamAccess,
  listVehicleUserAccess,
  listVehicleContext,
  loadCaptureSession,
  saveCaptureSession,
  uploadCapture,
  uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type {
  AccessPolicy,
  AddTeamMemberInput,
  CaptureRecord,
  CreateTeamInput,
  CreateFleetInput,
  CreateVehicleInput,
  CreateVehicleTypeInput,
  FleetRecord,
  GrantScopedTeamAccessInput,
  GrantScopedUserAccessInput,
  ProtocolDatabaseRecord,
  ProtocolDatabaseUploadOptions,
  ScopedTeamAccessRecord,
  ScopedUserAccessRecord,
  TeamRecord,
  TeamRole,
  VehicleTypeRecord,
} from "@/features/analysis/types/analysis";

// ─── Constants & helpers ─────────────────────────────────────────────────

const ANDF_DRAFT_STORAGE_KEY = "netalizer.andfStudioDraft";
const ANDF_NAME_STORAGE_KEY = "netalizer.andfStudioName";

const DEFAULT_ANDF_DRAFT = `version: 1.0.0
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      name: Example Protocol
      tag: example
      type: group
      fields:
        - name: Payload
          tag: payload
          length: 8
`;

type ScopeKind = "user" | "vehicle_type";
type MainTab = "databases" | "captures" | "fleet" | "access" | "studio";
type FleetSubTab = "fleets" | "vehicles" | "types";
type AccessTarget = "fleet" | "vehicle";

const DEFAULT_ACCESS_POLICY: AccessPolicy = {
  canView: true,
  canCreate: false,
  canEdit: false,
  canDelete: false,
};

const DEFAULT_FLEET_FORM: CreateFleetInput = { name: "", slug: "", description: "" };
const DEFAULT_VEHICLE_FORM: CreateVehicleInput = {
  fleetId: "",
  vehicleTypeId: "",
  name: "",
  slug: "",
  description: "",
};
const DEFAULT_VEHICLE_TYPE_FORM: CreateVehicleTypeInput = {
  name: "",
  slug: "",
  description: "",
};
const DEFAULT_ACCESS_FORM: GrantScopedUserAccessInput = {
  subject: "",
  email: "",
  preferredUsername: "",
  displayName: "",
  permissions: DEFAULT_ACCESS_POLICY,
};
const DEFAULT_TEAM_FORM: CreateTeamInput = { name: "", slug: "", description: "" };
const DEFAULT_TEAM_MEMBER_FORM: AddTeamMemberInput & { teamId: string } = {
  teamId: "",
  subject: "",
  email: "",
  preferredUsername: "",
  displayName: "",
  role: "member",
};
const DEFAULT_TEAM_ACCESS_FORM: GrantScopedTeamAccessInput = {
  teamId: "",
  permissions: DEFAULT_ACCESS_POLICY,
};

function slugify(value: string) {
  return value
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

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

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function scopeLabel(scopeKind: string) {
  return scopeKind === "vehicle_type" ? "Vehicle type" : "User";
}

function fileKindLabel(fileKind: string) {
  if (fileKind === "andf") return "ANDF";
  if (fileKind === "vsdb") return "VSDB";
  return "DBC";
}

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";
const sectionLabelClass =
  "text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground";

const PERMISSION_FIELDS: Array<{ key: keyof AccessPolicy; label: string }> = [
  { key: "canView", label: "View" },
  { key: "canCreate", label: "Create" },
  { key: "canEdit", label: "Edit" },
  { key: "canDelete", label: "Delete" },
];

// ─── Reusable subcomponents ──────────────────────────────────────────────

type TextInputProps = {
  value: string | null | undefined;
  onValue: (next: string) => void;
  placeholder?: string;
  className?: string;
};

function TextInput({ value, onValue, placeholder, className }: TextInputProps) {
  return (
    <input
      value={value ?? ""}
      onChange={(e) => onValue(e.target.value)}
      placeholder={placeholder}
      className={className ?? inputClass}
    />
  );
}

function TextArea({ value, onValue, placeholder }: TextInputProps) {
  return (
    <textarea
      value={value ?? ""}
      onChange={(e) => onValue(e.target.value)}
      placeholder={placeholder}
      className={textareaClass}
    />
  );
}

type SelectOption = { value: string; label: string };

function Select({
  value,
  onValue,
  options,
  placeholder,
  className,
}: {
  value: string;
  onValue: (next: string) => void;
  options: SelectOption[];
  placeholder?: string;
  className?: string;
}) {
  return (
    <select
      value={value}
      onChange={(e) => onValue(e.target.value)}
      className={className ?? inputClass}
    >
      {placeholder ? <option value="">{placeholder}</option> : null}
      {options.map((opt) => (
        <option key={opt.value} value={opt.value}>
          {opt.label}
        </option>
      ))}
    </select>
  );
}

const compactSelect =
  "h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40";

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

function StatusBanner({ error, notice }: { error?: string | null; notice?: string | null }) {
  if (!error && !notice) return null;
  return (
    <>
      {error ? (
        <div className="border border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-red-300">
          {error}
        </div>
      ) : null}
      {notice ? (
        <div className="border border-primary/25 bg-primary/10 px-3 py-2 text-[11px] text-primary">
          {notice}
        </div>
      ) : null}
    </>
  );
}

function SectionHeader({
  label,
  count,
  action,
}: {
  label: string;
  count?: number | string;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex h-9 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4">
      <div className="flex items-center gap-2">
        <span className={sectionLabelClass}>{label}</span>
        {count !== undefined ? (
          <span className="text-[12px] font-semibold tabular-nums text-foreground">{count}</span>
        ) : null}
      </div>
      {action}
    </div>
  );
}

function DatabaseRow({ database }: { database: ProtocolDatabaseRecord }) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-border px-4 py-2 last:border-b-0 hover:bg-accent/20">
      <div className="min-w-0">
        <div className="flex items-center gap-2">
          <FileArchive className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate text-[12px] font-medium text-foreground">
            {database.name}
          </span>
        </div>
        <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
          {fileKindLabel(database.fileKind)} · {scopeLabel(database.scopeKind)} ·{" "}
          {database.vehicleTypeName || "User baseline"} · {formatBytes(database.fileSize)} ·{" "}
          {new Date(database.uploadedAt).toLocaleDateString()}
        </div>
      </div>
    </div>
  );
}

function CaptureRow({
  capture,
  loadingId,
  onOpen,
}: {
  capture: CaptureRecord;
  loadingId: string | null;
  onOpen: (capture: CaptureRecord) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-border px-4 py-2 last:border-b-0 hover:bg-accent/20">
      <div className="min-w-0">
        <div className="truncate text-[12px] font-medium text-foreground">
          {capture.fileName}
        </div>
        <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
          {capture.vehicleName ?? capture.fleetName ?? "—"} · {formatBytes(capture.fileSize)} ·{" "}
          {new Date(capture.uploadedAt).toLocaleString()}
        </div>
      </div>
      <Button
        type="button"
        size="sm"
        variant="outline"
        className="h-7 px-3 text-[11px]"
        disabled={loadingId === capture.id}
        onClick={() => onOpen(capture)}
      >
        {loadingId === capture.id ? "Opening…" : "Open"}
      </Button>
    </div>
  );
}

// ─── Page ────────────────────────────────────────────────────────────────

export default function DatabasesPage() {
  const navigate = useNavigate();
  const session = loadCaptureSession();
  const hasVehicleDataSelection = Boolean(session?.capture.vehicleId);

  const databaseInputRef = useRef<HTMLInputElement>(null);
  const captureInputRef = useRef<HTMLInputElement>(null);
  const andfInputRef = useRef<HTMLInputElement>(null);
  const andfEditorRef = useRef<HTMLTextAreaElement>(null);

  // Data state
  const [captures, setCaptures] = useState<CaptureRecord[]>([]);
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [vehicleTypes, setVehicleTypes] = useState<VehicleTypeRecord[]>([]);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [fleetAccess, setFleetAccess] = useState<ScopedUserAccessRecord[]>([]);
  const [vehicleAccess, setVehicleAccess] = useState<ScopedUserAccessRecord[]>([]);
  const [fleetTeamAccess, setFleetTeamAccess] = useState<ScopedTeamAccessRecord[]>([]);
  const [vehicleTeamAccess, setVehicleTeamAccess] = useState<ScopedTeamAccessRecord[]>([]);

  // Loading / error state
  const [databasesPending, setDatabasesPending] = useState(false);
  const [capturesPending, setCapturesPending] = useState(false);
  const [contextPending, setContextPending] = useState(false);
  const [teamsPending, setTeamsPending] = useState(false);
  const [databaseLoading, setDatabaseLoading] = useState(false);
  const [captureLoading, setCaptureLoading] = useState(false);
  const [andfSaving, setAndfSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [captureLoadingId, setCaptureLoadingId] = useState<string | null>(null);

  // UI state
  const [mainTab, setMainTab] = useState<MainTab>("databases");
  const [fleetSubTab, setFleetSubTab] = useState<FleetSubTab>("fleets");
  const [accessTarget, setAccessTarget] = useState<AccessTarget>("fleet");
  const [searchQuery, setSearchQuery] = useState("");

  // Centralized selection
  const [selection, setSelection] = useState({
    fleetId: "",
    vehicleId: "",
    vehicleTypeId: "",
  });

  // Filters for databases panel
  const [scopeKind, setScopeKind] = useState<ScopeKind>("user");

  // Capture upload target
  const [captureUploadVehicleId, setCaptureUploadVehicleId] = useState("");

  // Dialogs
  const [fleetDialogOpen, setFleetDialogOpen] = useState(false);
  const [vehicleDialogOpen, setVehicleDialogOpen] = useState(false);
  const [vehicleTypeDialogOpen, setVehicleTypeDialogOpen] = useState(false);

  // Forms
  const [fleetForm, setFleetForm] = useState<CreateFleetInput>(DEFAULT_FLEET_FORM);
  const [vehicleForm, setVehicleForm] = useState<CreateVehicleInput>(DEFAULT_VEHICLE_FORM);
  const [vehicleTypeForm, setVehicleTypeForm] =
    useState<CreateVehicleTypeInput>(DEFAULT_VEHICLE_TYPE_FORM);
  const [accessForm, setAccessForm] = useState<GrantScopedUserAccessInput>(DEFAULT_ACCESS_FORM);
  const [teamForm, setTeamForm] = useState<CreateTeamInput>(DEFAULT_TEAM_FORM);
  const [teamMemberForm, setTeamMemberForm] = useState<
    AddTeamMemberInput & { teamId: string }
  >(DEFAULT_TEAM_MEMBER_FORM);
  const [teamAccessForm, setTeamAccessForm] =
    useState<GrantScopedTeamAccessInput>(DEFAULT_TEAM_ACCESS_FORM);

  const [fleetSaving, setFleetSaving] = useState(false);
  const [vehicleSaving, setVehicleSaving] = useState(false);
  const [vehicleTypeSaving, setVehicleTypeSaving] = useState(false);
  const [userGrantSaving, setUserGrantSaving] = useState(false);
  const [teamGrantSaving, setTeamGrantSaving] = useState(false);
  const [teamSaving, setTeamSaving] = useState(false);
  const [teamMemberSaving, setTeamMemberSaving] = useState(false);

  // ANDF studio
  const [andfName, setAndfName] = useState("custom-protocol.yml");
  const [andfDraft, setAndfDraft] = useState(DEFAULT_ANDF_DRAFT);

  // ─── Derived ────────────────────────────────────────────────────────

  const allVehicles = useMemo(
    () => fleets.flatMap((f) => f.vehicles.map((v) => ({ fleet: f, vehicle: v }))),
    [fleets],
  );

  const selectedFleet = useMemo(
    () => fleets.find((f) => f.id === selection.fleetId) ?? null,
    [fleets, selection.fleetId],
  );

  const selectedVehicle = useMemo(
    () => allVehicles.find((entry) => entry.vehicle.id === selection.vehicleId)?.vehicle ?? null,
    [allVehicles, selection.vehicleId],
  );

  const selectedVehicleType = useMemo(
    () => vehicleTypes.find((vt) => vt.id === selection.vehicleTypeId) ?? null,
    [vehicleTypes, selection.vehicleTypeId],
  );

  const filteredDatabases = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return databases
      .filter((db) => {
        if (selection.vehicleTypeId) {
          if (db.scopeKind === "vehicle_type" && db.vehicleTypeId !== selection.vehicleTypeId) {
            return false;
          }
        }
        if (q && !db.name.toLowerCase().includes(q)) return false;
        return true;
      })
      .slice()
      .sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
  }, [databases, searchQuery, selection.vehicleTypeId]);

  const filteredCaptures = useMemo(() => {
    return captures
      .filter((c) => {
        if (selection.vehicleId) return c.vehicleId === selection.vehicleId;
        if (selection.fleetId) return c.fleetId === selection.fleetId;
        return true;
      })
      .slice()
      .sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
  }, [captures, selection.fleetId, selection.vehicleId]);

  const selectionSummary = useMemo(() => {
    if (selectedVehicle) {
      return `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle.name}`;
    }
    if (selectedFleet) return selectedFleet.name;
    if (selectedVehicleType) return selectedVehicleType.name;
    return "Databases & Captures";
  }, [selectedFleet, selectedVehicle, selectedVehicleType]);

  const selectedManagedTeam = useMemo(
    () => teams.find((t) => t.id === teamMemberForm.teamId) ?? null,
    [teams, teamMemberForm.teamId],
  );

  // ─── Refresh callbacks ──────────────────────────────────────────────

  const refreshDatabases = useCallback(async () => {
    setDatabasesPending(true);
    setError(null);
    try {
      setDatabases(await listProtocolDatabases());
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load databases");
    } finally {
      setDatabasesPending(false);
    }
  }, []);

  const refreshCaptures = useCallback(async () => {
    setCapturesPending(true);
    setError(null);
    try {
      setCaptures(await listCaptures());
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load captures");
    } finally {
      setCapturesPending(false);
    }
  }, []);

  const refreshHierarchy = useCallback(async () => {
    setContextPending(true);
    setError(null);
    try {
      const ctx = await listVehicleContext();
      setFleets(ctx.fleets);
      setVehicleTypes(ctx.vehicleTypes);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load fleet hierarchy");
    } finally {
      setContextPending(false);
    }
  }, []);

  const refreshTeams = useCallback(async (preferredTeamId?: string) => {
    setTeamsPending(true);
    try {
      const next = await listTeams();
      setTeams(next);
      const fallback =
        preferredTeamId && next.some((t) => t.id === preferredTeamId)
          ? preferredTeamId
          : next[0]?.id ?? "";
      setTeamMemberForm((c) => ({
        ...c,
        teamId: c.teamId && next.some((t) => t.id === c.teamId) ? c.teamId : fallback,
      }));
      setTeamAccessForm((c) => ({
        ...c,
        teamId: c.teamId && next.some((t) => t.id === c.teamId) ? c.teamId : fallback,
      }));
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load teams");
      setTeams([]);
    } finally {
      setTeamsPending(false);
    }
  }, []);

  const refreshFleetAccess = useCallback(async (fleetId: string) => {
    if (!fleetId) {
      setFleetAccess([]);
      setFleetTeamAccess([]);
      return;
    }
    try {
      const [users, teamGrants] = await Promise.all([
        listFleetUserAccess(fleetId),
        listFleetTeamAccess(fleetId),
      ]);
      setFleetAccess(users);
      setFleetTeamAccess(teamGrants);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load fleet access");
    }
  }, []);

  const refreshVehicleAccess = useCallback(async (vehicleId: string) => {
    if (!vehicleId) {
      setVehicleAccess([]);
      setVehicleTeamAccess([]);
      return;
    }
    try {
      const [users, teamGrants] = await Promise.all([
        listVehicleUserAccess(vehicleId),
        listVehicleTeamAccess(vehicleId),
      ]);
      setVehicleAccess(users);
      setVehicleTeamAccess(teamGrants);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load vehicle access");
    }
  }, []);

  const refreshAll = useCallback(() => {
    void refreshDatabases();
    void refreshCaptures();
    void refreshHierarchy();
    void refreshTeams();
  }, [refreshCaptures, refreshDatabases, refreshHierarchy, refreshTeams]);

  // ─── Effects ────────────────────────────────────────────────────────

  useEffect(() => {
    refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    void refreshFleetAccess(selection.fleetId);
  }, [refreshFleetAccess, selection.fleetId]);

  useEffect(() => {
    void refreshVehicleAccess(selection.vehicleId);
  }, [refreshVehicleAccess, selection.vehicleId]);

  // Clear vehicle when not in selected fleet
  useEffect(() => {
    if (!selection.vehicleId) return;
    if (allVehicles.some((v) => v.vehicle.id === selection.vehicleId)) return;
    setSelection((s) => ({ ...s, vehicleId: "" }));
  }, [allVehicles, selection.vehicleId]);

  // Default capture upload vehicle
  useEffect(() => {
    if (captureUploadVehicleId) return;
    const first = allVehicles[0]?.vehicle.id;
    if (first) setCaptureUploadVehicleId(first);
  }, [allVehicles, captureUploadVehicleId]);

  // ANDF studio persistence
  useEffect(() => {
    const d = window.localStorage.getItem(ANDF_DRAFT_STORAGE_KEY);
    const n = window.localStorage.getItem(ANDF_NAME_STORAGE_KEY);
    if (d) setAndfDraft(d);
    if (n) setAndfName(n);
  }, []);

  useEffect(() => {
    window.localStorage.setItem(ANDF_DRAFT_STORAGE_KEY, andfDraft);
  }, [andfDraft]);

  useEffect(() => {
    window.localStorage.setItem(ANDF_NAME_STORAGE_KEY, andfName);
  }, [andfName]);

  // ─── Handlers ───────────────────────────────────────────────────────

  const buildScopeOptions = useCallback((): ProtocolDatabaseUploadOptions => {
    if (scopeKind === "vehicle_type") {
      return { scopeKind, vehicleTypeId: selection.vehicleTypeId || undefined };
    }
    return { scopeKind: "user" };
  }, [scopeKind, selection.vehicleTypeId]);

  const processDatabaseFile = useCallback(
    async (file: File) => {
      setDatabaseLoading(true);
      setError(null);
      try {
        const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
        setDatabases((cur) => [uploaded, ...cur.filter((x) => x.id !== uploaded.id)]);
        setNotice(`Uploaded ${uploaded.name}`);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to upload database");
      } finally {
        setDatabaseLoading(false);
      }
    },
    [buildScopeOptions],
  );

  const processCaptureFile = useCallback(
    async (file: File) => {
      setCaptureLoading(true);
      setError(null);
      try {
        await uploadCapture(file, {
          vehicleId: captureUploadVehicleId || null,
        });
        await refreshCaptures();
        setNotice(`Uploaded ${file.name}`);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to upload capture");
      } finally {
        setCaptureLoading(false);
      }
    },
    [captureUploadVehicleId, refreshCaptures],
  );

  const processAndfFile = useCallback(async (file: File) => {
    setError(null);
    try {
      const text = await file.text();
      setAndfDraft(text);
      setAndfName(file.name || "custom-protocol.yml");
      setNotice("Loaded ANDF file into the editor.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to read ANDF file");
    }
  }, []);

  const copyDraft = useCallback(async () => {
    setError(null);
    try {
      await navigator.clipboard.writeText(andfDraft);
      setNotice("Copied ANDF draft to clipboard.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to copy ANDF draft");
    }
  }, [andfDraft]);

  const downloadDraft = useCallback(() => {
    const blob = new Blob([andfDraft], { type: "text/yaml;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = andfName || "custom-protocol.yml";
    anchor.click();
    URL.revokeObjectURL(url);
    setNotice("Downloaded ANDF draft.");
  }, [andfDraft, andfName]);

  const resetDraft = useCallback(() => {
    setAndfDraft(DEFAULT_ANDF_DRAFT);
    setAndfName("custom-protocol.yml");
    setError(null);
    setNotice("Started a fresh ANDF draft.");
  }, []);

  const saveAndfDraft = useCallback(async () => {
    setAndfSaving(true);
    setError(null);
    try {
      const file = new File([andfDraft], andfName || "custom-protocol.yml", {
        type: "text/yaml",
      });
      const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
      setDatabases((cur) => [uploaded, ...cur.filter((x) => x.id !== uploaded.id)]);
      setNotice("Persisted ANDF protocol.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to persist ANDF draft");
    } finally {
      setAndfSaving(false);
    }
  }, [andfDraft, andfName, buildScopeOptions]);

  const submitFleet = useCallback(async () => {
    if (!fleetForm.name.trim()) {
      setError("Fleet name is required.");
      return;
    }
    setFleetSaving(true);
    setError(null);
    try {
      await createFleet({
        ...fleetForm,
        name: fleetForm.name.trim(),
        slug: (fleetForm.slug?.trim() || slugify(fleetForm.name)) as string,
      });
      setFleetForm(DEFAULT_FLEET_FORM);
      setFleetDialogOpen(false);
      await refreshHierarchy();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create fleet");
    } finally {
      setFleetSaving(false);
    }
  }, [fleetForm, refreshHierarchy]);

  const submitVehicle = useCallback(async () => {
    if (!vehicleForm.fleetId || !vehicleForm.vehicleTypeId || !vehicleForm.name.trim()) {
      setError("Fleet, vehicle type, and vehicle name are required.");
      return;
    }
    setVehicleSaving(true);
    setError(null);
    try {
      await createVehicle({
        ...vehicleForm,
        name: vehicleForm.name.trim(),
        slug: (vehicleForm.slug?.trim() || slugify(vehicleForm.name)) as string,
      });
      setVehicleForm((c) => ({
        ...DEFAULT_VEHICLE_FORM,
        fleetId: c.fleetId,
        vehicleTypeId: c.vehicleTypeId,
      }));
      setVehicleDialogOpen(false);
      await refreshHierarchy();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create vehicle");
    } finally {
      setVehicleSaving(false);
    }
  }, [refreshHierarchy, vehicleForm]);

  const submitVehicleType = useCallback(async () => {
    if (!vehicleTypeForm.name.trim()) {
      setError("Vehicle type name is required.");
      return;
    }
    setVehicleTypeSaving(true);
    setError(null);
    try {
      await createVehicleType({
        ...vehicleTypeForm,
        name: vehicleTypeForm.name.trim(),
        slug: (vehicleTypeForm.slug?.trim() || slugify(vehicleTypeForm.name)) as string,
      });
      setVehicleTypeForm(DEFAULT_VEHICLE_TYPE_FORM);
      setVehicleTypeDialogOpen(false);
      await refreshHierarchy();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create vehicle type");
    } finally {
      setVehicleTypeSaving(false);
    }
  }, [refreshHierarchy, vehicleTypeForm]);

  const submitUserAccess = useCallback(async () => {
    const targetId = accessTarget === "vehicle" ? selection.vehicleId : selection.fleetId;
    if (!targetId) {
      setError(`Select a ${accessTarget} before assigning users.`);
      return;
    }
    if (!accessForm.subject.trim()) {
      setError("User subject is required.");
      return;
    }
    setUserGrantSaving(true);
    setError(null);
    try {
      const payload = {
        ...accessForm,
        subject: accessForm.subject.trim(),
        email: accessForm.email?.trim() || undefined,
        preferredUsername: accessForm.preferredUsername?.trim() || undefined,
        displayName: accessForm.displayName?.trim() || undefined,
        permissions: normalizeAccessPolicy(accessForm.permissions),
      };
      if (accessTarget === "vehicle") {
        await grantVehicleUserAccess(targetId, payload);
        await refreshVehicleAccess(targetId);
      } else {
        await grantFleetUserAccess(targetId, payload);
        await refreshFleetAccess(targetId);
      }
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
  }, [accessForm, accessTarget, refreshFleetAccess, refreshVehicleAccess, selection]);

  const submitTeamAccess = useCallback(async () => {
    const targetId = accessTarget === "vehicle" ? selection.vehicleId : selection.fleetId;
    if (!targetId) {
      setError(`Select a ${accessTarget} before assigning teams.`);
      return;
    }
    if (!teamAccessForm.teamId) {
      setError("Select a team.");
      return;
    }
    setTeamGrantSaving(true);
    setError(null);
    try {
      const payload = {
        teamId: teamAccessForm.teamId,
        permissions: normalizeAccessPolicy(teamAccessForm.permissions),
      };
      if (accessTarget === "vehicle") {
        await grantVehicleTeamAccess(targetId, payload);
        await refreshVehicleAccess(targetId);
      } else {
        await grantFleetTeamAccess(targetId, payload);
        await refreshFleetAccess(targetId);
      }
      setNotice("Team access updated.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to update team access");
    } finally {
      setTeamGrantSaving(false);
    }
  }, [accessTarget, refreshFleetAccess, refreshVehicleAccess, selection, teamAccessForm]);

  const submitTeam = useCallback(async () => {
    if (!teamForm.name.trim()) {
      setError("Team name is required.");
      return;
    }
    setTeamSaving(true);
    setError(null);
    try {
      const created = await createTeam({
        name: teamForm.name.trim(),
        slug: teamForm.slug?.trim() || undefined,
        description: teamForm.description?.trim() || undefined,
      });
      setTeamForm(DEFAULT_TEAM_FORM);
      await refreshTeams(created.id);
      setNotice("Team created.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create team");
    } finally {
      setTeamSaving(false);
    }
  }, [refreshTeams, teamForm]);

  const submitTeamMember = useCallback(async () => {
    if (!teamMemberForm.teamId || !teamMemberForm.subject.trim()) {
      setError("Select a team and provide a member subject.");
      return;
    }
    setTeamMemberSaving(true);
    setError(null);
    try {
      await addTeamMember(teamMemberForm.teamId, {
        subject: teamMemberForm.subject.trim(),
        email: teamMemberForm.email?.trim() || undefined,
        preferredUsername: teamMemberForm.preferredUsername?.trim() || undefined,
        displayName: teamMemberForm.displayName?.trim() || undefined,
        role: teamMemberForm.role,
      });
      await refreshTeams(teamMemberForm.teamId);
      setTeamMemberForm((c) => ({
        ...c,
        subject: "",
        email: "",
        preferredUsername: "",
        displayName: "",
      }));
      setNotice("Team membership updated.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to update team membership");
    } finally {
      setTeamMemberSaving(false);
    }
  }, [refreshTeams, teamMemberForm]);

  const openCapture = useCallback(
    async (capture: CaptureRecord) => {
      setCaptureLoadingId(capture.id);
      setError(null);
      try {
        const page = await fetchCaptureMessages(capture.id, { offset: 0, limit: 100 });
        saveCaptureSession({ capture, page });
        navigate("/messages");
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to open capture");
      } finally {
        setCaptureLoadingId(null);
      }
    },
    [navigate],
  );

  // ─── Render helpers ─────────────────────────────────────────────────

  const accessGrants = accessTarget === "vehicle" ? vehicleAccess : fleetAccess;
  const accessTeamGrants = accessTarget === "vehicle" ? vehicleTeamAccess : fleetTeamAccess;
  const accessTargetId = accessTarget === "vehicle" ? selection.vehicleId : selection.fleetId;
  const accessTargetName =
    accessTarget === "vehicle" ? selectedVehicle?.name : selectedFleet?.name;

  const refreshing = capturesPending || databasesPending || contextPending || teamsPending;

  // ─── Render ─────────────────────────────────────────────────────────

  return (
    <AnalysisShell
      active="vehicles"
      hasVehicleDataSelection={hasVehicleDataSelection}
      capture={
        session
          ? {
              fileName: session.capture.fileName,
              fileSize: session.capture.fileSize,
              totalMessages:
                session.page.totalMatchingMessages ?? session.capture.totalMessageCount,
            }
          : null
      }
      selectionSummary={selectionSummary}
      onOpenDataSelect={() => navigate("/vehicles")}
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
          <div className="min-w-0">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Fleet Workspace
            </div>
            <div className="truncate text-[12px] font-medium text-foreground">
              Databases &amp; Captures
              <span className="ml-2 font-normal text-muted-foreground">{selectionSummary}</span>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => databaseInputRef.current?.click()}
              disabled={databaseLoading}
            >
              <Database className="h-3.5 w-3.5" />
              {databaseLoading ? "Uploading…" : "Upload database"}
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => captureInputRef.current?.click()}
              disabled={captureLoading || !captureUploadVehicleId}
            >
              <UploadCloud className="h-3.5 w-3.5" />
              {captureLoading ? "Uploading…" : "Upload capture"}
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={refreshAll}
              disabled={refreshing}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              {refreshing ? "Refreshing…" : "Refresh"}
            </Button>
          </div>
        </div>

        <input
          ref={databaseInputRef}
          type="file"
          accept=".dbc,.vsdb,.yml,.yaml,.andf"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) void processDatabaseFile(file);
            e.target.value = "";
          }}
        />
        <input
          ref={captureInputRef}
          type="file"
          accept=".pcap,.pcapng,.mf4,.blf,.asc"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file) void processCaptureFile(file);
            e.target.value = "";
          }}
        />

        <Tabs
          value={mainTab}
          onValueChange={(value) => setMainTab(value as MainTab)}
          className="flex h-full min-h-0 flex-col"
        >
          <div className="flex h-10 shrink-0 items-center border-b border-border bg-card/20 px-2">
            <TabsList className="h-8 bg-transparent p-0">
              <TabsTrigger value="databases" className="px-3 text-[11px]">
                Databases
              </TabsTrigger>
              <TabsTrigger value="captures" className="px-3 text-[11px]">
                Captures
              </TabsTrigger>
              <TabsTrigger value="fleet" className="px-3 text-[11px]">
                Fleets &amp; Vehicles
              </TabsTrigger>
              <TabsTrigger value="access" className="px-3 text-[11px]">
                Access
              </TabsTrigger>
              <TabsTrigger value="studio" className="px-3 text-[11px]">
                ANDF Studio
              </TabsTrigger>
            </TabsList>
          </div>

          <StatusBanner error={error} notice={notice} />

          {/* ─── Databases tab ─────────────────────────────────── */}
          <TabsContent value="databases" className="m-0 flex min-h-0 flex-1 flex-col">
            <div className="flex h-10 shrink-0 items-center gap-3 border-b border-border px-4">
              <span className={sectionLabelClass}>Scope</span>
              <Select
                value={scopeKind}
                onValue={(v) => {
                  setScopeKind(v as ScopeKind);
                  if (v === "user") setSelection((s) => ({ ...s, vehicleTypeId: "" }));
                }}
                className={compactSelect}
                options={[
                  { value: "user", label: "User baseline" },
                  { value: "vehicle_type", label: "Vehicle type" },
                ]}
              />
              {scopeKind === "vehicle_type" ? (
                <Select
                  value={selection.vehicleTypeId}
                  onValue={(v) => setSelection((s) => ({ ...s, vehicleTypeId: v }))}
                  placeholder="All vehicle types"
                  className={compactSelect}
                  options={vehicleTypes.map((vt) => ({ value: vt.id, label: vt.name }))}
                />
              ) : null}
              <span className={sectionLabelClass}>Search</span>
              <TextInput
                value={searchQuery}
                onValue={setSearchQuery}
                placeholder="Filter by name"
                className="h-7 w-64 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
              />
              <span className="ml-auto text-[11px] text-muted-foreground">
                {filteredDatabases.length} match{filteredDatabases.length === 1 ? "" : "es"}
              </span>
            </div>

            <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
              {databasesPending ? (
                <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
              ) : filteredDatabases.length === 0 ? (
                <div className="px-4 py-10 text-center text-[11px] text-muted-foreground">
                  No protocol databases match this selection.
                </div>
              ) : (
                filteredDatabases.map((db) => <DatabaseRow key={db.id} database={db} />)
              )}
            </div>
          </TabsContent>

          {/* ─── Captures tab ──────────────────────────────────── */}
          <TabsContent value="captures" className="m-0 flex min-h-0 flex-1 flex-col">
            <div className="flex h-10 shrink-0 items-center gap-3 border-b border-border px-4">
              <span className={sectionLabelClass}>Fleet</span>
              <Select
                value={selection.fleetId}
                onValue={(v) => setSelection((s) => ({ ...s, fleetId: v, vehicleId: "" }))}
                placeholder="All fleets"
                className={compactSelect}
                options={fleets.map((f) => ({ value: f.id, label: f.name }))}
              />
              <span className={sectionLabelClass}>Vehicle</span>
              <Select
                value={selection.vehicleId}
                onValue={(v) => setSelection((s) => ({ ...s, vehicleId: v }))}
                placeholder="All vehicles"
                className={compactSelect}
                options={(selectedFleet ? selectedFleet.vehicles : allVehicles.map((v) => v.vehicle)).map((v) => ({ value: v.id, label: v.name }))}
              />
              <span className="ml-auto text-[11px] text-muted-foreground">
                Upload to:
                <Select
                  value={captureUploadVehicleId}
                  onValue={setCaptureUploadVehicleId}
                  placeholder="— pick vehicle —"
                  className={`${compactSelect} ml-2`}
                  options={allVehicles.map(({ fleet, vehicle }) => ({
                    value: vehicle.id,
                    label: `${fleet.name} / ${vehicle.name}`,
                  }))}
                />
              </span>
            </div>

            <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
              {capturesPending ? (
                <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
              ) : filteredCaptures.length === 0 ? (
                <div className="px-4 py-10 text-center text-[11px] text-muted-foreground">
                  No captures match this selection.
                </div>
              ) : (
                filteredCaptures.map((c) => (
                  <CaptureRow
                    key={c.id}
                    capture={c}
                    loadingId={captureLoadingId}
                    onOpen={(cap) => void openCapture(cap)}
                  />
                ))
              )}
            </div>
          </TabsContent>

          {/* ─── Fleets & Vehicles tab ─────────────────────────── */}
          <TabsContent value="fleet" className="m-0 flex min-h-0 flex-1 flex-col">
            <div className="flex h-10 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4">
              <Tabs
                value={fleetSubTab}
                onValueChange={(v) => setFleetSubTab(v as FleetSubTab)}
              >
                <TabsList className="h-7 bg-transparent p-0">
                  <TabsTrigger value="fleets" className="px-3 text-[11px]">
                    Fleets
                  </TabsTrigger>
                  <TabsTrigger value="vehicles" className="px-3 text-[11px]">
                    Vehicles
                  </TabsTrigger>
                  <TabsTrigger value="types" className="px-3 text-[11px]">
                    Vehicle Types
                  </TabsTrigger>
                </TabsList>
              </Tabs>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-7 gap-1.5 px-3 text-[11px]"
                onClick={() => {
                  if (fleetSubTab === "fleets") setFleetDialogOpen(true);
                  else if (fleetSubTab === "vehicles") {
                    setVehicleForm((c) => ({
                      ...c,
                      fleetId: c.fleetId || fleets[0]?.id || "",
                      vehicleTypeId: c.vehicleTypeId || vehicleTypes[0]?.id || "",
                    }));
                    setVehicleDialogOpen(true);
                  } else setVehicleTypeDialogOpen(true);
                }}
              >
                <Plus className="h-3.5 w-3.5" />
                {fleetSubTab === "fleets"
                  ? "New fleet"
                  : fleetSubTab === "vehicles"
                    ? "New vehicle"
                    : "New vehicle type"}
              </Button>
            </div>

            {fleetSubTab === "fleets" ? (
              <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
                {contextPending ? (
                  <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
                ) : fleets.length === 0 ? (
                  <div className="px-4 py-10 text-center text-[11px] text-muted-foreground">
                    No fleets yet.
                  </div>
                ) : (
                  fleets.map((fleet) => (
                    <button
                      key={fleet.id}
                      type="button"
                      onClick={() =>
                        setSelection((s) => ({
                          ...s,
                          fleetId: s.fleetId === fleet.id ? "" : fleet.id,
                          vehicleId: "",
                        }))
                      }
                      className={`flex items-center justify-between gap-4 border-b border-border px-4 py-2 text-left last:border-b-0 transition-colors hover:bg-accent/20 ${
                        selection.fleetId === fleet.id ? "bg-primary/10" : ""
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="truncate text-[12px] font-medium text-foreground">
                          {fleet.name}
                        </div>
                        <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                          {fleet.slug} · {fleet.vehicles.length} vehicle
                          {fleet.vehicles.length === 1 ? "" : "s"}
                          {fleet.description ? ` · ${fleet.description}` : ""}
                        </div>
                      </div>
                    </button>
                  ))
                )}
              </div>
            ) : null}

            {fleetSubTab === "vehicles" ? (
              <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
                {contextPending ? (
                  <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
                ) : allVehicles.length === 0 ? (
                  <div className="px-4 py-10 text-center text-[11px] text-muted-foreground">
                    No vehicles yet.
                  </div>
                ) : (
                  allVehicles.map(({ fleet, vehicle }) => {
                    const typeName =
                      vehicleTypes.find((vt) => vt.id === vehicle.vehicleTypeId)?.name ?? "—";
                    return (
                      <button
                        key={vehicle.id}
                        type="button"
                        onClick={() =>
                          setSelection((s) => ({
                            ...s,
                            fleetId: fleet.id,
                            vehicleId: s.vehicleId === vehicle.id ? "" : vehicle.id,
                          }))
                        }
                        className={`flex items-center justify-between gap-4 border-b border-border px-4 py-2 text-left last:border-b-0 transition-colors hover:bg-accent/20 ${
                          selection.vehicleId === vehicle.id ? "bg-primary/10" : ""
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="truncate text-[12px] font-medium text-foreground">
                            {vehicle.name}
                          </div>
                          <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                            {fleet.name} · {typeName}
                            {vehicle.description ? ` · ${vehicle.description}` : ""}
                          </div>
                        </div>
                      </button>
                    );
                  })
                )}
              </div>
            ) : null}

            {fleetSubTab === "types" ? (
              <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
                {contextPending ? (
                  <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
                ) : vehicleTypes.length === 0 ? (
                  <div className="px-4 py-10 text-center text-[11px] text-muted-foreground">
                    No vehicle types yet.
                  </div>
                ) : (
                  vehicleTypes.map((vt) => (
                    <button
                      key={vt.id}
                      type="button"
                      onClick={() =>
                        setSelection((s) => ({
                          ...s,
                          vehicleTypeId: s.vehicleTypeId === vt.id ? "" : vt.id,
                        }))
                      }
                      className={`flex items-center justify-between gap-4 border-b border-border px-4 py-2 text-left last:border-b-0 transition-colors hover:bg-accent/20 ${
                        selection.vehicleTypeId === vt.id ? "bg-primary/10" : ""
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="truncate text-[12px] font-medium text-foreground">
                          {vt.name}
                        </div>
                        <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                          {vt.slug}
                          {vt.description ? ` · ${vt.description}` : ""}
                        </div>
                      </div>
                    </button>
                  ))
                )}
              </div>
            ) : null}
          </TabsContent>

          {/* ─── Access tab ────────────────────────────────────── */}
          <TabsContent value="access" className="m-0 flex min-h-0 flex-1 flex-col overflow-y-auto">
            <div className="flex h-10 shrink-0 items-center gap-3 border-b border-border px-4">
              <span className={sectionLabelClass}>Target</span>
              <select
                value={accessTarget}
                onChange={(e) => setAccessTarget(e.target.value as AccessTarget)}
                className="h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
              >
                <option value="fleet">Fleet</option>
                <option value="vehicle">Vehicle</option>
              </select>
              {accessTarget === "fleet" ? (
                <select
                  value={selection.fleetId}
                  onChange={(e) =>
                    setSelection((s) => ({ ...s, fleetId: e.target.value, vehicleId: "" }))
                  }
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
                  value={selection.vehicleId}
                  onChange={(e) => setSelection((s) => ({ ...s, vehicleId: e.target.value }))}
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
              {accessTargetName ? (
                <span className="ml-auto text-[11px] text-muted-foreground">
                  Managing {accessTarget}: {accessTargetName}
                </span>
              ) : null}
            </div>

            {!accessTargetId ? (
              <div className="flex flex-col items-center justify-center gap-2 px-4 py-12 text-center">
                <ShieldCheck className="h-5 w-5 text-muted-foreground" />
                <div className="text-[12px] text-muted-foreground">
                  Choose a {accessTarget} to manage user and team access.
                </div>
              </div>
            ) : (
              <div className="grid gap-4 p-4 xl:grid-cols-2">
                <div className="border border-border">
                  <SectionHeader label="Grant user access" />
                  <div className="grid gap-2 p-3">
                    <input
                      value={accessForm.subject}
                      onChange={(e) =>
                        setAccessForm((c) => ({ ...c, subject: e.target.value }))
                      }
                      className={inputClass}
                      placeholder="User subject"
                    />
                    <div className="grid gap-2 sm:grid-cols-2">
                      <input
                        value={accessForm.displayName}
                        onChange={(e) =>
                          setAccessForm((c) => ({ ...c, displayName: e.target.value }))
                        }
                        className={inputClass}
                        placeholder="Display name"
                      />
                      <input
                        value={accessForm.email}
                        onChange={(e) =>
                          setAccessForm((c) => ({ ...c, email: e.target.value }))
                        }
                        className={inputClass}
                        placeholder="Email"
                      />
                    </div>
                    <input
                      value={accessForm.preferredUsername}
                      onChange={(e) =>
                        setAccessForm((c) => ({
                          ...c,
                          preferredUsername: e.target.value,
                        }))
                      }
                      className={inputClass}
                      placeholder="Username"
                    />
                    <PermissionsGrid
                      permissions={accessForm.permissions}
                      onChange={(next) =>
                        setAccessForm((c) => ({ ...c, permissions: next }))
                      }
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
                  <SectionHeader label="Users with access" count={accessGrants.length} />
                  {accessGrants.length === 0 ? (
                    <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">
                      No explicit user grants yet.
                    </div>
                  ) : (
                    accessGrants.map((g) => (
                      <div
                        key={`${accessTarget}-${g.subject}`}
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
                  <SectionHeader label="Teams with access" count={accessTeamGrants.length} />
                  {accessTeamGrants.length === 0 ? (
                    <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">
                      No explicit team grants yet.
                    </div>
                  ) : (
                    accessTeamGrants.map((g) => (
                      <div
                        key={`${accessTarget}-team-${g.id}`}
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

                <div className="border border-border xl:col-span-2">
                  <SectionHeader label="Manage teams" count={teams.length} />
                  <div className="grid gap-3 p-3 lg:grid-cols-[1fr_1fr]">
                    <div className="grid gap-2">
                      <input
                        value={teamForm.name}
                        onChange={(e) =>
                          setTeamForm((c) => ({ ...c, name: e.target.value }))
                        }
                        className={inputClass}
                        placeholder="Team name"
                      />
                      <input
                        value={teamForm.slug}
                        onChange={(e) =>
                          setTeamForm((c) => ({ ...c, slug: e.target.value }))
                        }
                        className={inputClass}
                        placeholder="Slug (optional)"
                      />
                      <textarea
                        value={teamForm.description}
                        onChange={(e) =>
                          setTeamForm((c) => ({ ...c, description: e.target.value }))
                        }
                        className={textareaClass}
                        placeholder="Description"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="gap-2 self-start"
                        disabled={teamSaving}
                        onClick={() => void submitTeam()}
                      >
                        <Plus className="h-3.5 w-3.5" />
                        {teamSaving ? "Creating…" : "Create team"}
                      </Button>
                    </div>

                    <div className="flex flex-col gap-1.5">
                      {teamsPending ? (
                        <div className="text-[11px] text-muted-foreground">Loading teams…</div>
                      ) : teams.length === 0 ? (
                        <div className="border border-dashed border-border px-3 py-4 text-center text-[11px] text-muted-foreground">
                          Create the first team to share access.
                        </div>
                      ) : (
                        teams.map((team) => {
                          const isActive =
                            teamMemberForm.teamId === team.id ||
                            teamAccessForm.teamId === team.id;
                          return (
                            <button
                              key={team.id}
                              type="button"
                              onClick={() => {
                                setTeamMemberForm((c) => ({ ...c, teamId: team.id }));
                                setTeamAccessForm((c) => ({ ...c, teamId: team.id }));
                              }}
                              className={`border px-3 py-1.5 text-left transition-colors ${
                                isActive
                                  ? "border-primary/30 bg-primary/10"
                                  : "border-border bg-background/55 hover:bg-accent/30"
                              }`}
                            >
                              <div className="flex items-center justify-between gap-3">
                                <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                                  {team.name}
                                </div>
                                <span className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                                  {team.membershipRole}
                                </span>
                              </div>
                              {team.description ? (
                                <div className="mt-0.5 text-[10px] text-muted-foreground">
                                  {team.description}
                                </div>
                              ) : null}
                            </button>
                          );
                        })
                      )}
                    </div>
                  </div>

                  {selectedManagedTeam ? (
                    <div className="border-t border-border p-3">
                      <div className={sectionLabelClass}>
                        Members of {selectedManagedTeam.name}
                      </div>
                      <div className="mt-2 grid gap-2 lg:grid-cols-[1fr_1fr]">
                        <div className="grid gap-2">
                          <input
                            value={teamMemberForm.subject}
                            onChange={(e) =>
                              setTeamMemberForm((c) => ({ ...c, subject: e.target.value }))
                            }
                            className={inputClass}
                            placeholder="Member subject"
                          />
                          <div className="grid gap-2 sm:grid-cols-2">
                            <input
                              value={teamMemberForm.displayName}
                              onChange={(e) =>
                                setTeamMemberForm((c) => ({
                                  ...c,
                                  displayName: e.target.value,
                                }))
                              }
                              className={inputClass}
                              placeholder="Display name"
                            />
                            <input
                              value={teamMemberForm.email}
                              onChange={(e) =>
                                setTeamMemberForm((c) => ({ ...c, email: e.target.value }))
                              }
                              className={inputClass}
                              placeholder="Email"
                            />
                          </div>
                          <select
                            value={teamMemberForm.role}
                            onChange={(e) =>
                              setTeamMemberForm((c) => ({
                                ...c,
                                role: e.target.value as TeamRole,
                              }))
                            }
                            className={inputClass}
                          >
                            <option value="member">Member</option>
                            <option value="admin">Admin</option>
                            <option value="owner">Owner</option>
                          </select>
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="gap-2 self-start"
                            disabled={teamMemberSaving}
                            onClick={() => void submitTeamMember()}
                          >
                            <Users className="h-3.5 w-3.5" />
                            {teamMemberSaving ? "Saving…" : "Add member"}
                          </Button>
                        </div>

                        <div className="flex flex-col gap-1.5">
                          {selectedManagedTeam.members.length === 0 ? (
                            <div className="border border-dashed border-border px-3 py-4 text-center text-[11px] text-muted-foreground">
                              No members yet.
                            </div>
                          ) : (
                            selectedManagedTeam.members.map((member) => (
                              <div
                                key={`${selectedManagedTeam.id}-${member.subject}`}
                                className="border border-border bg-background/55 px-3 py-1.5"
                              >
                                <div className="flex items-center justify-between gap-3">
                                  <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                                    {member.displayName ||
                                      member.preferredUsername ||
                                      member.subject}
                                  </div>
                                  <span className="border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                                    {member.role}
                                  </span>
                                </div>
                                <div className="mt-0.5 text-[10px] text-muted-foreground">
                                  {member.email || member.subject}
                                </div>
                              </div>
                            ))
                          )}
                        </div>
                      </div>
                    </div>
                  ) : null}
                </div>
              </div>
            )}
          </TabsContent>

          {/* ─── ANDF Studio tab ───────────────────────────────── */}
          <TabsContent value="studio" className="m-0 flex min-h-0 flex-1 flex-col overflow-y-auto">
            <div className="flex h-10 shrink-0 items-center gap-2 border-b border-border px-4">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 gap-1.5 px-2.5 text-[11px]"
                onClick={() => andfInputRef.current?.click()}
              >
                <FileCode2 className="h-3.5 w-3.5" />
                Load ANDF
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 gap-1.5 px-2.5 text-[11px]"
                onClick={resetDraft}
              >
                <Sparkles className="h-3.5 w-3.5" />
                New
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 gap-1.5 px-2.5 text-[11px]"
                onClick={() => void copyDraft()}
              >
                <Copy className="h-3.5 w-3.5" />
                Copy
              </Button>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-7 gap-1.5 px-2.5 text-[11px]"
                onClick={downloadDraft}
              >
                <Download className="h-3.5 w-3.5" />
                Download
              </Button>
              <Button
                type="button"
                size="sm"
                className="ml-auto h-7 gap-1.5 px-2.5 text-[11px]"
                disabled={andfSaving}
                onClick={() => void saveAndfDraft()}
              >
                <UploadCloud className="h-3.5 w-3.5" />
                {andfSaving ? "Persisting…" : "Persist to scope"}
              </Button>
            </div>

            <input
              ref={andfInputRef}
              type="file"
              accept=".yml,.yaml,.andf"
              className="hidden"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (file) void processAndfFile(file);
                e.target.value = "";
              }}
            />

            <div className="flex flex-col gap-3 p-4">
              <label className="flex items-center gap-2">
                <span className={sectionLabelClass}>File</span>
                <TextInput
                  value={andfName}
                  onValue={setAndfName}
                  placeholder="custom-protocol.yml"
                  className="h-7 w-full max-w-md border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40"
                />
                <span className={sectionLabelClass}>Scope</span>
                <Select
                  value={scopeKind}
                  onValue={(v) => {
                    setScopeKind(v as ScopeKind);
                    if (v === "user") setSelection((s) => ({ ...s, vehicleTypeId: "" }));
                  }}
                  className={compactSelect}
                  options={[
                    { value: "user", label: "User baseline" },
                    { value: "vehicle_type", label: "Vehicle type" },
                  ]}
                />
                {scopeKind === "vehicle_type" ? (
                  <Select
                    value={selection.vehicleTypeId}
                    onValue={(v) => setSelection((s) => ({ ...s, vehicleTypeId: v }))}
                    placeholder="Select type"
                    className={compactSelect}
                    options={vehicleTypes.map((vt) => ({ value: vt.id, label: vt.name }))}
                  />
                ) : null}
              </label>

              <textarea
                ref={andfEditorRef}
                value={andfDraft}
                onChange={(e) => setAndfDraft(e.target.value)}
                className="min-h-[480px] w-full border border-border bg-background/75 px-3 py-3 font-mono text-[12px] leading-5 text-foreground outline-none transition-colors focus:border-primary/40"
                spellCheck={false}
              />
            </div>
          </TabsContent>
        </Tabs>
      </section>

      {/* ─── Dialogs ─────────────────────────────────────────── */}
      <Dialog open={fleetDialogOpen} onOpenChange={setFleetDialogOpen}>
        <DialogPopup>
          <DialogHeader>
            <DialogTitle>New fleet</DialogTitle>
            <DialogDescription>Group vehicles for shared captures and permissions.</DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <TextInput
              value={fleetForm.name}
              onValue={(name) =>
                setFleetForm((c) => ({
                  ...c,
                  name,
                  slug: !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
                }))
              }
              placeholder="Fleet name"
            />
            <TextInput value={fleetForm.slug} onValue={(v) => setFleetForm((c) => ({ ...c, slug: v }))} placeholder="fleet-slug" />
            <TextArea value={fleetForm.description} onValue={(v) => setFleetForm((c) => ({ ...c, description: v }))} placeholder="Description (optional)" />
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setFleetDialogOpen(false)}>Cancel</Button>
            <Button type="button" className="gap-2" disabled={fleetSaving} onClick={() => void submitFleet()}>
              <Plus className="h-4 w-4" />
              {fleetSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>

      <Dialog open={vehicleDialogOpen} onOpenChange={setVehicleDialogOpen}>
        <DialogPopup>
          <DialogHeader>
            <DialogTitle>New vehicle</DialogTitle>
            <DialogDescription>Add a vehicle to a fleet.</DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <Select
              value={vehicleForm.fleetId}
              onValue={(v) => setVehicleForm((c) => ({ ...c, fleetId: v }))}
              placeholder="Select fleet"
              options={fleets.map((f) => ({ value: f.id, label: f.name }))}
            />
            <Select
              value={vehicleForm.vehicleTypeId}
              onValue={(v) => setVehicleForm((c) => ({ ...c, vehicleTypeId: v }))}
              placeholder="Select vehicle type"
              options={vehicleTypes.map((vt) => ({ value: vt.id, label: vt.name }))}
            />
            <TextInput
              value={vehicleForm.name}
              onValue={(name) =>
                setVehicleForm((c) => ({
                  ...c,
                  name,
                  slug: !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
                }))
              }
              placeholder="Vehicle name"
            />
            <TextInput value={vehicleForm.slug} onValue={(v) => setVehicleForm((c) => ({ ...c, slug: v }))} placeholder="vehicle-slug" />
            <TextArea value={vehicleForm.description} onValue={(v) => setVehicleForm((c) => ({ ...c, description: v }))} placeholder="Description (optional)" />
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setVehicleDialogOpen(false)}>Cancel</Button>
            <Button type="button" className="gap-2" disabled={vehicleSaving} onClick={() => void submitVehicle()}>
              <Plus className="h-4 w-4" />
              {vehicleSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>

      <Dialog open={vehicleTypeDialogOpen} onOpenChange={setVehicleTypeDialogOpen}>
        <DialogPopup>
          <DialogHeader>
            <DialogTitle>New vehicle type</DialogTitle>
            <DialogDescription>A reusable type that vehicles can reference.</DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <TextInput
              value={vehicleTypeForm.name}
              onValue={(name) =>
                setVehicleTypeForm((c) => ({
                  ...c,
                  name,
                  slug: !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
                }))
              }
              placeholder="Vehicle type name"
            />
            <TextInput value={vehicleTypeForm.slug} onValue={(v) => setVehicleTypeForm((c) => ({ ...c, slug: v }))} placeholder="vehicle-type-slug" />
            <TextArea value={vehicleTypeForm.description} onValue={(v) => setVehicleTypeForm((c) => ({ ...c, description: v }))} placeholder="Description (optional)" />
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setVehicleTypeDialogOpen(false)}>Cancel</Button>
            <Button type="button" className="gap-2" disabled={vehicleTypeSaving} onClick={() => void submitVehicleType()}>
              <Plus className="h-4 w-4" />
              {vehicleTypeSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>
    </AnalysisShell>
  );
}
