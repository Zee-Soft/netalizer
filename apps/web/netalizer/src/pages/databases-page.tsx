import { Copy, Database, Download, FileArchive, FileCode2, Plus, ShieldCheck, Sparkles, UploadCloud, Users } from "lucide-react";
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
  createVehicleInstance,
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
  uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type {
  AccessPolicy,
  AddTeamMemberInput,
  CaptureRecord,
  CreateTeamInput,
  CreateFleetInput,
  CreateVehicleInput,
  CreateVehicleInstanceInput,
  FleetRecord,
  GrantScopedTeamAccessInput,
  GrantScopedUserAccessInput,
  ProtocolDatabaseRecord,
  ProtocolDatabaseUploadOptions,
  ScopedTeamAccessRecord,
  ScopedUserAccessRecord,
  TeamRecord,
  TeamRole,
  VehicleRecord,
} from "@/features/analysis/types/analysis";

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

type HookDraft = {
  expression: string;
  location: string;
  decodingName: string;
  decodingTag: string;
  fieldsYaml: string;
};

type ScopeKind = "user" | "fleet" | "vehicle" | "vehicle_instance";
type WorkspaceMode = "fleet" | "vehicle";
type WorkspaceTab = "catalog" | "access" | "protocols" | "captures" | "studio";

const DEFAULT_HOOK_DRAFT: HookDraft = {
  expression: '"1"',
  location: "parser.main",
  decodingName: "New Hook",
  decodingTag: "new_hook",
  fieldsYaml: `- name: Value\n  tag: value\n  length: 8`,
};

const DEFAULT_FLEET_FORM: CreateFleetInput = {
  name: "",
  slug: "",
  description: "",
};

const DEFAULT_VEHICLE_FORM: CreateVehicleInput = {
  fleetId: "",
  name: "",
  slug: "",
  description: "",
};

const DEFAULT_INSTANCE_FORM: CreateVehicleInstanceInput = {
  vehicleId: "",
  name: "",
  instanceKey: "",
  description: "",
};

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

const DEFAULT_TEAM_FORM: CreateTeamInput = {
  name: "",
  slug: "",
  description: "",
};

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

function normalizeAccessPolicy(policy: AccessPolicy): AccessPolicy {
  return {
    ...policy,
    canView: policy.canView || policy.canCreate || policy.canEdit || policy.canDelete,
  };
}

function accessPolicyLabels(policy: AccessPolicy) {
  const normalized = normalizeAccessPolicy(policy);
  return [
    normalized.canView ? "View" : null,
    normalized.canCreate ? "Create" : null,
    normalized.canEdit ? "Edit" : null,
    normalized.canDelete ? "Delete" : null,
  ].filter((label): label is string => Boolean(label));
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function scopeLabel(scopeKind: string) {
  switch (scopeKind) {
    case "fleet":
      return "Fleet";
    case "vehicle":
      return "Vehicle";
    case "vehicle_instance":
      return "Version";
    default:
      return "User";
  }
}

function fileKindLabel(fileKind: string) {
  switch (fileKind) {
    case "andf":
      return "ANDF";
    case "vsdb":
      return "VSDB";
    default:
      return "DBC";
  }
}

function matchesCaptureSelection(
  capture: Pick<CaptureRecord, "fleetId" | "vehicleId" | "vehicleInstanceId">,
  selection: {
    fleetId: string;
    vehicleId: string;
    vehicleInstanceId: string;
  },
) {
  if (selection.vehicleInstanceId) {
    return capture.vehicleInstanceId === selection.vehicleInstanceId;
  }
  if (selection.vehicleId) {
    return capture.vehicleId === selection.vehicleId;
  }
  if (selection.fleetId) {
    return capture.fleetId === selection.fleetId;
  }
  return true;
}

function matchesProtocolSelection(
  database: Pick<ProtocolDatabaseRecord, "scopeKind" | "fleetId" | "vehicleId" | "vehicleInstanceId">,
  selection: {
    fleetId: string;
    vehicleId: string;
    vehicleInstanceId: string;
  },
) {
  if (!selection.fleetId && !selection.vehicleId && !selection.vehicleInstanceId) {
    return true;
  }

  if (database.scopeKind === "user") {
    return true;
  }

  if (selection.vehicleInstanceId) {
    if (database.scopeKind === "vehicle") return database.vehicleId === selection.vehicleId;
    if (database.scopeKind === "vehicle_instance") return database.vehicleInstanceId === selection.vehicleInstanceId;
    return false;
  }

  if (selection.vehicleId) {
    if (database.scopeKind === "vehicle") return database.vehicleId === selection.vehicleId;
    if (database.scopeKind === "vehicle_instance") return database.vehicleId === selection.vehicleId;
    return false;
  }

  if (selection.fleetId) {
    if (database.scopeKind === "vehicle") return database.fleetId === selection.fleetId;
    if (database.scopeKind === "vehicle_instance") return database.fleetId === selection.fleetId;
  }

  return false;
}

export default function DatabasesPage(_props: { mode?: WorkspaceMode } = {}) {
  const navigate = useNavigate();
  const session = loadCaptureSession();
  const isFleetMode = false;
  const hasVehicleDataSelection = Boolean(
    session?.capture.vehicleId || session?.capture.vehicleInstanceId,
  );
  const databaseInputRef = useRef<HTMLInputElement>(null);
  const andfInputRef = useRef<HTMLInputElement>(null);
  const andfEditorRef = useRef<HTMLTextAreaElement>(null);
  const [databaseLoading, setDatabaseLoading] = useState(false);
  const [andfSaving, setAndfSaving] = useState(false);
  const [databasesPending, setDatabasesPending] = useState(false);
  const [contextPending, setContextPending] = useState(false);
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [contextError, setContextError] = useState<string | null>(null);
  const [capturesPending, setCapturesPending] = useState(false);
  const [capturesError, setCapturesError] = useState<string | null>(null);
  const [captureLoadingId, setCaptureLoadingId] = useState<string | null>(null);
  const [captures, setCaptures] = useState<CaptureRecord[]>([]);
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [workspaceTab, setWorkspaceTab] = useState<WorkspaceTab>("catalog");
  const [studioTab, setStudioTab] = useState("andf");
  const [fleetDialogOpen, setFleetDialogOpen] = useState(false);
  const [vehicleDialogOpen, setVehicleDialogOpen] = useState(false);
  const [versionDialogOpen, setVersionDialogOpen] = useState(false);
  const [scopeKind, setScopeKind] = useState<ScopeKind>("user");
  const [selectedFleetId, setSelectedFleetId] = useState("");
  const [selectedVehicleId, setSelectedVehicleId] = useState("");
  const [selectedVehicleInstanceId, setSelectedVehicleInstanceId] = useState("");
  const [andfName, setAndfName] = useState("custom-protocol.yml");
  const [andfDraft, setAndfDraft] = useState(DEFAULT_ANDF_DRAFT);
  const [andfError, setAndfError] = useState<string | null>(null);
  const [andfNotice, setAndfNotice] = useState<string | null>(null);
  const [hookDraft, setHookDraft] = useState<HookDraft>(DEFAULT_HOOK_DRAFT);
  const [fleetForm, setFleetForm] = useState<CreateFleetInput>(DEFAULT_FLEET_FORM);
  const [vehicleForm, setVehicleForm] = useState<CreateVehicleInput>(DEFAULT_VEHICLE_FORM);
  const [instanceForm, setInstanceForm] = useState<CreateVehicleInstanceInput>(DEFAULT_INSTANCE_FORM);
  const [fleetSaving, setFleetSaving] = useState(false);
  const [vehicleSaving, setVehicleSaving] = useState(false);
  const [instanceSaving, setInstanceSaving] = useState(false);
  const [fleetAccessPending, setFleetAccessPending] = useState(false);
  const [vehicleAccessPending, setVehicleAccessPending] = useState(false);
  const [teamsPending, setTeamsPending] = useState(false);
  const [fleetTeamAccessPending, setFleetTeamAccessPending] = useState(false);
  const [vehicleTeamAccessPending, setVehicleTeamAccessPending] = useState(false);
  const [fleetGrantSaving, setFleetGrantSaving] = useState(false);
  const [vehicleGrantSaving, setVehicleGrantSaving] = useState(false);
  const [fleetTeamGrantSaving, setFleetTeamGrantSaving] = useState(false);
  const [vehicleTeamGrantSaving, setVehicleTeamGrantSaving] = useState(false);
  const [teamSaving, setTeamSaving] = useState(false);
  const [teamMemberSaving, setTeamMemberSaving] = useState(false);
  const [accessError, setAccessError] = useState<string | null>(null);
  const [accessNotice, setAccessNotice] = useState<string | null>(null);
  const [accessForm, setAccessForm] = useState<GrantScopedUserAccessInput>(DEFAULT_ACCESS_FORM);
  const [teamForm, setTeamForm] = useState<CreateTeamInput>(DEFAULT_TEAM_FORM);
  const [teamMemberForm, setTeamMemberForm] = useState<AddTeamMemberInput & { teamId: string }>(DEFAULT_TEAM_MEMBER_FORM);
  const [teamAccessForm, setTeamAccessForm] = useState<GrantScopedTeamAccessInput>(DEFAULT_TEAM_ACCESS_FORM);
  const [fleetAccess, setFleetAccess] = useState<ScopedUserAccessRecord[]>([]);
  const [vehicleAccess, setVehicleAccess] = useState<ScopedUserAccessRecord[]>([]);
  const [teams, setTeams] = useState<TeamRecord[]>([]);
  const [fleetTeamAccess, setFleetTeamAccess] = useState<ScopedTeamAccessRecord[]>([]);
  const [vehicleTeamAccess, setVehicleTeamAccess] = useState<ScopedTeamAccessRecord[]>([]);

  const selectedFleet = useMemo(
    () => fleets.find((fleet) => fleet.id === selectedFleetId) ?? null,
    [fleets, selectedFleetId],
  );

  const vehicleOptions = useMemo(() => {
    if (selectedFleet) return selectedFleet.vehicles;
    return fleets.flatMap((fleet) => fleet.vehicles);
  }, [fleets, selectedFleet]);

  const selectedVehicle = useMemo(
    () => vehicleOptions.find((vehicle) => vehicle.id === selectedVehicleId) ?? null,
    [selectedVehicleId, vehicleOptions],
  );

  const selectedManagedTeam = useMemo(
    () => teams.find((team) => team.id === teamMemberForm.teamId) ?? null,
    [teamMemberForm.teamId, teams],
  );

  const instanceOptions = useMemo(() => {
    if (selectedVehicle) return selectedVehicle.instances;
    return vehicleOptions.flatMap((vehicle) => vehicle.instances);
  }, [selectedVehicle, vehicleOptions]);

  const selectedVehicleVersion = useMemo(
    () => instanceOptions.find((instance) => instance.id === selectedVehicleInstanceId) ?? null,
    [instanceOptions, selectedVehicleInstanceId],
  );

  const visibleVehicleOptions = useMemo(() => {
    if (selectedFleet) return selectedFleet.vehicles;
    return fleets.flatMap((fleet) => fleet.vehicles);
  }, [fleets, selectedFleet]);

  const currentSelection = useMemo(
    () => ({
      fleetId: selectedFleetId,
      vehicleId: isFleetMode ? "" : selectedVehicleId,
      vehicleInstanceId: isFleetMode ? "" : selectedVehicleInstanceId,
    }),
    [isFleetMode, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId],
  );

  const filteredCaptures = useMemo(
    () => captures
      .filter((capture) => matchesCaptureSelection(capture, currentSelection))
      .slice()
      .sort((left, right) => right.uploadedAt.localeCompare(left.uploadedAt)),
    [captures, currentSelection],
  );

  const filteredDatabases = useMemo(
    () => databases
      .filter((database) => matchesProtocolSelection(database, currentSelection))
      .slice()
      .sort((left, right) => right.uploadedAt.localeCompare(left.uploadedAt)),
    [currentSelection, databases],
  );

  const selectionSummary = useMemo(() => {
    if (isFleetMode) {
      return selectedFleet?.name ?? null;
    }

    if (selectedVehicleVersion) {
      return `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle?.name ?? "Vehicle"} / ${selectedVehicleVersion.name}`;
    }
    if (selectedVehicle) {
      return `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle.name}`;
    }
    if (selectedFleet) {
      return selectedFleet.name;
    }
    return null;
  }, [isFleetMode, selectedFleet, selectedVehicle, selectedVehicleVersion]);

  const vehicleWorkspaceTitle = selectedVehicleVersion?.name
    ?? selectedVehicle?.name
    ?? selectedFleet?.name
    ?? "Entire fleet catalog";
  const workspaceTitle = isFleetMode ? "Fleet Workspace" : "Vehicle Workspace";
  const tertiaryStatLabel = isFleetMode ? "Vehicles" : "Versions";
  const tertiaryStatValue = isFleetMode
    ? (selectedFleet?.vehicles.length ?? fleets.reduce((count, fleet) => count + fleet.vehicles.length, 0))
    : instanceOptions.length;

  const refreshDatabases = useCallback(async () => {
    setDatabasesPending(true);
    setDatabaseError(null);
    try {
      setDatabases(await listProtocolDatabases());
    } catch (caught) {
      setDatabaseError(
        caught instanceof Error ? caught.message : "Unable to load databases",
      );
    } finally {
      setDatabasesPending(false);
    }
  }, []);

  const refreshCaptures = useCallback(async () => {
    setCapturesPending(true);
    setCapturesError(null);
    try {
      setCaptures(await listCaptures());
    } catch (caught) {
      setCapturesError(
        caught instanceof Error ? caught.message : "Unable to load captures",
      );
    } finally {
      setCapturesPending(false);
    }
  }, []);

  const refreshVehicleHierarchy = useCallback(async () => {
    setContextPending(true);
    setContextError(null);
    try {
      const hierarchy = await listVehicleContext();
      setFleets(hierarchy);
      setSelectedFleetId((current) => {
        if (current && hierarchy.some((fleet) => fleet.id === current)) {
          return current;
        }
        return hierarchy[0]?.id ?? "";
      });
      setSelectedVehicleId((current) => {
        if (isFleetMode) {
          return "";
        }
        const vehicles = hierarchy.flatMap((fleet) => fleet.vehicles);
        if (current && vehicles.some((vehicle) => vehicle.id === current)) {
          return current;
        }
        return hierarchy[0]?.vehicles[0]?.id ?? "";
      });
      setSelectedVehicleInstanceId((current) => {
        if (isFleetMode) {
          return "";
        }
        const instances = hierarchy.flatMap((fleet) => fleet.vehicles.flatMap((vehicle) => vehicle.instances));
        if (current && instances.some((instance) => instance.id === current)) {
          return current;
        }
        return "";
      });
      setVehicleForm((current) => ({
        ...current,
        fleetId: current.fleetId || hierarchy[0]?.id || "",
      }));
      setInstanceForm((current) => ({
        ...current,
        vehicleId: current.vehicleId || hierarchy[0]?.vehicles[0]?.id || "",
      }));
    } catch (caught) {
      setContextError(
        caught instanceof Error ? caught.message : "Unable to load fleet hierarchy",
      );
    } finally {
      setContextPending(false);
    }
  }, [isFleetMode]);

  const refreshFleetAccess = useCallback(async (fleetId: string) => {
    if (!fleetId) {
      setFleetAccess([]);
      return;
    }

    setFleetAccessPending(true);
    setAccessError(null);
    try {
      setFleetAccess(await listFleetUserAccess(fleetId));
    } catch (caught) {
      setAccessError(
        caught instanceof Error ? caught.message : "Unable to load fleet access",
      );
      setFleetAccess([]);
    } finally {
      setFleetAccessPending(false);
    }
  }, []);

  const refreshVehicleAccess = useCallback(async (vehicleId: string) => {
    if (!vehicleId) {
      setVehicleAccess([]);
      return;
    }

    setVehicleAccessPending(true);
    setAccessError(null);
    try {
      setVehicleAccess(await listVehicleUserAccess(vehicleId));
    } catch (caught) {
      setAccessError(
        caught instanceof Error ? caught.message : "Unable to load vehicle access",
      );
      setVehicleAccess([]);
    } finally {
      setVehicleAccessPending(false);
    }
  }, []);

  const refreshTeams = useCallback(async (preferredTeamId?: string) => {
    setTeamsPending(true);
    setAccessError(null);
    try {
      const nextTeams = await listTeams();
      setTeams(nextTeams);

      const fallbackTeamId = preferredTeamId && nextTeams.some((team) => team.id === preferredTeamId)
        ? preferredTeamId
        : nextTeams[0]?.id ?? "";

      setTeamMemberForm((current) => ({
        ...current,
        teamId: current.teamId && nextTeams.some((team) => team.id === current.teamId)
          ? current.teamId
          : fallbackTeamId,
      }));
      setTeamAccessForm((current) => ({
        ...current,
        teamId: current.teamId && nextTeams.some((team) => team.id === current.teamId)
          ? current.teamId
          : fallbackTeamId,
      }));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to load teams");
      setTeams([]);
    } finally {
      setTeamsPending(false);
    }
  }, []);

  const refreshFleetTeamAccess = useCallback(async (fleetId: string) => {
    if (!fleetId) {
      setFleetTeamAccess([]);
      return;
    }

    setFleetTeamAccessPending(true);
    setAccessError(null);
    try {
      setFleetTeamAccess(await listFleetTeamAccess(fleetId));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to load fleet team access");
      setFleetTeamAccess([]);
    } finally {
      setFleetTeamAccessPending(false);
    }
  }, []);

  const refreshVehicleTeamAccess = useCallback(async (vehicleId: string) => {
    if (!vehicleId) {
      setVehicleTeamAccess([]);
      return;
    }

    setVehicleTeamAccessPending(true);
    setAccessError(null);
    try {
      setVehicleTeamAccess(await listVehicleTeamAccess(vehicleId));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to load vehicle team access");
      setVehicleTeamAccess([]);
    } finally {
      setVehicleTeamAccessPending(false);
    }
  }, []);

  useEffect(() => {
    void refreshDatabases();
    void refreshCaptures();
    void refreshVehicleHierarchy();
    void refreshTeams();
  }, [refreshCaptures, refreshDatabases, refreshTeams, refreshVehicleHierarchy]);

  useEffect(() => {
    void refreshFleetAccess(selectedFleetId);
  }, [refreshFleetAccess, selectedFleetId]);

  useEffect(() => {
    void refreshVehicleAccess(selectedVehicleId);
  }, [refreshVehicleAccess, selectedVehicleId]);

  useEffect(() => {
    void refreshFleetTeamAccess(selectedFleetId);
  }, [refreshFleetTeamAccess, selectedFleetId]);

  useEffect(() => {
    void refreshVehicleTeamAccess(selectedVehicleId);
  }, [refreshVehicleTeamAccess, selectedVehicleId]);

  useEffect(() => {
    if (!selectedFleetId) return;
    if (selectedFleet) return;
    setSelectedFleetId("");
  }, [selectedFleet, selectedFleetId]);

  useEffect(() => {
    if (!isFleetMode) return;
    if (!selectedVehicleId && !selectedVehicleInstanceId) return;
    setSelectedVehicleId("");
    setSelectedVehicleInstanceId("");
  }, [isFleetMode, selectedVehicleId, selectedVehicleInstanceId]);

  useEffect(() => {
    if (!selectedFleetId) return;
    if (isFleetMode) {
      if (selectedVehicleId) setSelectedVehicleId("");
      if (selectedVehicleInstanceId) setSelectedVehicleInstanceId("");
      return;
    }
    if (selectedVehicleId && vehicleOptions.some((vehicle) => vehicle.id === selectedVehicleId)) {
      return;
    }
    setSelectedVehicleId(vehicleOptions[0]?.id ?? "");
    setSelectedVehicleInstanceId("");
  }, [isFleetMode, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId, vehicleOptions]);

  useEffect(() => {
    if (!selectedVehicleInstanceId) return;
    if (instanceOptions.some((instance) => instance.id === selectedVehicleInstanceId)) {
      return;
    }
    setSelectedVehicleInstanceId("");
  }, [instanceOptions, selectedVehicleInstanceId]);

  useEffect(() => {
    const savedDraft = window.localStorage.getItem(ANDF_DRAFT_STORAGE_KEY);
    const savedName = window.localStorage.getItem(ANDF_NAME_STORAGE_KEY);

    if (savedDraft) {
      setAndfDraft(savedDraft);
    }

    if (savedName) {
      setAndfName(savedName);
    }
  }, []);

  useEffect(() => {
    window.localStorage.setItem(ANDF_DRAFT_STORAGE_KEY, andfDraft);
  }, [andfDraft]);

  useEffect(() => {
    window.localStorage.setItem(ANDF_NAME_STORAGE_KEY, andfName);
  }, [andfName]);

  const buildScopeOptions = useCallback((): ProtocolDatabaseUploadOptions => {
    if (scopeKind === "fleet") {
      return { scopeKind, fleetId: selectedFleetId || undefined };
    }
    if (scopeKind === "vehicle") {
      return { scopeKind, vehicleId: selectedVehicleId || undefined };
    }
    if (scopeKind === "vehicle_instance") {
      return { scopeKind, vehicleInstanceId: selectedVehicleInstanceId || undefined };
    }
    return { scopeKind: "user" };
  }, [scopeKind, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId]);

  const processDatabaseFile = useCallback(async (file: File) => {
    setDatabaseLoading(true);
    setDatabaseError(null);
    try {
      const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
      setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
    } catch (caught) {
      setDatabaseError(
        caught instanceof Error ? caught.message : "Unable to upload database",
      );
    } finally {
      setDatabaseLoading(false);
    }
  }, [buildScopeOptions]);

  const processAndfFile = useCallback(async (file: File) => {
    setAndfError(null);
    setAndfNotice(null);
    try {
      const text = await file.text();
      setAndfDraft(text);
      setAndfName(file.name || "custom-protocol.yml");
      setAndfNotice("Loaded ANDF file into the studio editor.");
    } catch (caught) {
      setAndfError(caught instanceof Error ? caught.message : "Unable to read ANDF file");
    }
  }, []);

  const insertHookAtCursor = useCallback(() => {
    const fields = hookDraft.fieldsYaml
      .split("\n")
      .map((line, index) => `${index === 0 ? "        " : "          "}${line}`)
      .join("\n");

    const snippet = `  - expression: ${hookDraft.expression}\n    location: ${hookDraft.location}\n    decoding:\n      name: ${hookDraft.decodingName}\n      tag: ${hookDraft.decodingTag}\n      type: group\n      fields:\n${fields}\n`;

    const editor = andfEditorRef.current;
    if (!editor) {
      setAndfDraft((current) => `${current.trimEnd()}\n${snippet}`);
      setAndfNotice("Inserted hook scaffold at the end of the draft.");
      return;
    }

    const start = editor.selectionStart ?? andfDraft.length;
    const end = editor.selectionEnd ?? andfDraft.length;
    const nextDraft = `${andfDraft.slice(0, start)}${snippet}${andfDraft.slice(end)}`;
    setAndfDraft(nextDraft);
    setAndfNotice("Inserted hook scaffold at the editor cursor.");
  }, [andfDraft, hookDraft]);

  const copyDraft = useCallback(async () => {
    setAndfError(null);
    try {
      await navigator.clipboard.writeText(andfDraft);
      setAndfNotice("Copied ANDF draft to clipboard.");
    } catch (caught) {
      setAndfError(caught instanceof Error ? caught.message : "Unable to copy ANDF draft");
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
    setAndfNotice("Downloaded ANDF draft.");
  }, [andfDraft, andfName]);

  const resetDraft = useCallback(() => {
    setAndfDraft(DEFAULT_ANDF_DRAFT);
    setAndfName("custom-protocol.yml");
    setHookDraft(DEFAULT_HOOK_DRAFT);
    setAndfError(null);
    setAndfNotice("Started a fresh ANDF draft.");
  }, []);

  const saveAndfDraft = useCallback(async () => {
    setAndfSaving(true);
    setAndfError(null);
    setAndfNotice(null);
    try {
      const file = new File([andfDraft], andfName || "custom-protocol.yml", {
        type: "text/yaml",
      });
      const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
      setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
      setAndfNotice("Persisted ANDF protocol successfully.");
    } catch (caught) {
      setAndfError(caught instanceof Error ? caught.message : "Unable to persist ANDF draft");
    } finally {
      setAndfSaving(false);
    }
  }, [andfDraft, andfName, buildScopeOptions]);

  const submitFleet = useCallback(async () => {
    setFleetSaving(true);
    setContextError(null);
    try {
      await createFleet(fleetForm);
      setFleetForm(DEFAULT_FLEET_FORM);
      setFleetDialogOpen(false);
      await refreshVehicleHierarchy();
    } catch (caught) {
      setContextError(caught instanceof Error ? caught.message : "Unable to create fleet");
    } finally {
      setFleetSaving(false);
    }
  }, [fleetForm, refreshVehicleHierarchy]);

  const submitVehicle = useCallback(async () => {
    setVehicleSaving(true);
    setContextError(null);
    try {
      await createVehicle(vehicleForm);
      setVehicleForm((current) => ({ ...DEFAULT_VEHICLE_FORM, fleetId: current.fleetId }));
      setVehicleDialogOpen(false);
      await refreshVehicleHierarchy();
    } catch (caught) {
      setContextError(caught instanceof Error ? caught.message : "Unable to create vehicle");
    } finally {
      setVehicleSaving(false);
    }
  }, [refreshVehicleHierarchy, vehicleForm]);

  const submitInstance = useCallback(async () => {
    setInstanceSaving(true);
    setContextError(null);
    try {
      await createVehicleInstance(instanceForm);
      setInstanceForm((current) => ({ ...DEFAULT_INSTANCE_FORM, vehicleId: current.vehicleId }));
      setVersionDialogOpen(false);
      await refreshVehicleHierarchy();
    } catch (caught) {
      setContextError(caught instanceof Error ? caught.message : "Unable to create vehicle instance");
    } finally {
      setInstanceSaving(false);
    }
  }, [instanceForm, refreshVehicleHierarchy]);

  const submitFleetAccess = useCallback(async () => {
    if (!selectedFleetId) {
      setAccessError("Select a fleet before assigning users.");
      return;
    }
    if (!accessForm.subject.trim()) {
      setAccessError("User subject is required.");
      return;
    }

    setFleetGrantSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      await grantFleetUserAccess(selectedFleetId, {
        ...accessForm,
        subject: accessForm.subject.trim(),
        email: accessForm.email?.trim() || undefined,
        preferredUsername: accessForm.preferredUsername?.trim() || undefined,
        displayName: accessForm.displayName?.trim() || undefined,
        permissions: normalizeAccessPolicy(accessForm.permissions),
      });
      await refreshFleetAccess(selectedFleetId);
      setAccessNotice("Fleet access updated.");
      setAccessForm((current) => ({ ...current, subject: "", email: "", preferredUsername: "", displayName: "" }));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to update fleet access");
    } finally {
      setFleetGrantSaving(false);
    }
  }, [accessForm, refreshFleetAccess, selectedFleetId]);

  const submitVehicleAccess = useCallback(async () => {
    if (!selectedVehicleId) {
      setAccessError("Select a vehicle before assigning users.");
      return;
    }
    if (!accessForm.subject.trim()) {
      setAccessError("User subject is required.");
      return;
    }

    setVehicleGrantSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      await grantVehicleUserAccess(selectedVehicleId, {
        ...accessForm,
        subject: accessForm.subject.trim(),
        email: accessForm.email?.trim() || undefined,
        preferredUsername: accessForm.preferredUsername?.trim() || undefined,
        displayName: accessForm.displayName?.trim() || undefined,
        permissions: normalizeAccessPolicy(accessForm.permissions),
      });
      await refreshVehicleAccess(selectedVehicleId);
      setAccessNotice("Vehicle access updated.");
      setAccessForm((current) => ({ ...current, subject: "", email: "", preferredUsername: "", displayName: "" }));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to update vehicle access");
    } finally {
      setVehicleGrantSaving(false);
    }
  }, [accessForm, refreshVehicleAccess, selectedVehicleId]);

  const submitTeam = useCallback(async () => {
    if (!teamForm.name.trim()) {
      setAccessError("Team name is required.");
      return;
    }

    setTeamSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      const created = await createTeam({
        name: teamForm.name.trim(),
        slug: teamForm.slug?.trim() || undefined,
        description: teamForm.description?.trim() || undefined,
      });
      setTeamForm(DEFAULT_TEAM_FORM);
      await refreshTeams(created.id);
      setAccessNotice("Team created.");
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to create team");
    } finally {
      setTeamSaving(false);
    }
  }, [refreshTeams, teamForm]);

  const submitTeamMember = useCallback(async () => {
    if (!teamMemberForm.teamId) {
      setAccessError("Select a team before adding members.");
      return;
    }
    if (!teamMemberForm.subject.trim()) {
      setAccessError("Team member subject is required.");
      return;
    }

    setTeamMemberSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      await addTeamMember(teamMemberForm.teamId, {
        subject: teamMemberForm.subject.trim(),
        email: teamMemberForm.email?.trim() || undefined,
        preferredUsername: teamMemberForm.preferredUsername?.trim() || undefined,
        displayName: teamMemberForm.displayName?.trim() || undefined,
        role: teamMemberForm.role,
      });
      await refreshTeams(teamMemberForm.teamId);
      setAccessNotice("Team membership updated.");
      setTeamMemberForm((current) => ({
        ...current,
        subject: "",
        email: "",
        preferredUsername: "",
        displayName: "",
      }));
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to update team membership");
    } finally {
      setTeamMemberSaving(false);
    }
  }, [refreshTeams, teamMemberForm]);

  const submitFleetTeamAccess = useCallback(async () => {
    if (!selectedFleetId) {
      setAccessError("Select a fleet before assigning team access.");
      return;
    }
    if (!teamAccessForm.teamId) {
      setAccessError("Select a team before assigning fleet access.");
      return;
    }

    setFleetTeamGrantSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      await grantFleetTeamAccess(selectedFleetId, {
        teamId: teamAccessForm.teamId,
        permissions: normalizeAccessPolicy(teamAccessForm.permissions),
      });
      await refreshFleetTeamAccess(selectedFleetId);
      setAccessNotice("Fleet team access updated.");
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to update fleet team access");
    } finally {
      setFleetTeamGrantSaving(false);
    }
  }, [refreshFleetTeamAccess, selectedFleetId, teamAccessForm]);

  const submitVehicleTeamAccess = useCallback(async () => {
    if (!selectedVehicleId) {
      setAccessError("Select a vehicle before assigning team access.");
      return;
    }
    if (!teamAccessForm.teamId) {
      setAccessError("Select a team before assigning vehicle access.");
      return;
    }

    setVehicleTeamGrantSaving(true);
    setAccessError(null);
    setAccessNotice(null);
    try {
      await grantVehicleTeamAccess(selectedVehicleId, {
        teamId: teamAccessForm.teamId,
        permissions: normalizeAccessPolicy(teamAccessForm.permissions),
      });
      await refreshVehicleTeamAccess(selectedVehicleId);
      setAccessNotice("Vehicle team access updated.");
    } catch (caught) {
      setAccessError(caught instanceof Error ? caught.message : "Unable to update vehicle team access");
    } finally {
      setVehicleTeamGrantSaving(false);
    }
  }, [refreshVehicleTeamAccess, selectedVehicleId, teamAccessForm]);

  const openCapture = useCallback(async (capture: CaptureRecord) => {
    setCaptureLoadingId(capture.id);
    setCapturesError(null);
    try {
      const page = await fetchCaptureMessages(capture.id, { offset: 0, limit: 100 });
      saveCaptureSession({ capture, page });
      navigate("/messages");
    } catch (caught) {
      setCapturesError(
        caught instanceof Error ? caught.message : "Unable to open capture",
      );
    } finally {
      setCaptureLoadingId(null);
    }
  }, [navigate]);

  const renderedScopeSummary = (() => {
    if (scopeKind === "fleet") return selectedFleet?.name ?? "Choose a fleet";
    if (scopeKind === "vehicle") return selectedVehicle?.name ?? "Choose a vehicle";
    if (scopeKind === "vehicle_instance") {
      return selectedVehicleVersion?.name ?? "Choose a version";
    }
    return "Applies to your base protocol set";
  })();

  return (
    <AnalysisShell
      active="vehicles"
      hasVehicleDataSelection={hasVehicleDataSelection}
      capture={
        session
          ? {
              fileName: session.capture.fileName,
              fileSize: session.capture.fileSize,
              totalMessages: session.page.totalMatchingMessages ?? session.capture.totalMessageCount,
            }
          : null
      }
      selectionSummary={selectionSummary}
      onOpenDataSelect={() => navigate(isFleetMode ? "/fleets" : "/vehicles")}
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
          <div className="flex min-w-0 items-center gap-3">
            <Database className="h-3.5 w-3.5 shrink-0 text-primary" />
            <div className="min-w-0">
              <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                {workspaceTitle}
              </div>
              <div className="truncate text-[12px] font-medium text-foreground">
                {vehicleWorkspaceTitle}
              </div>
            </div>
          </div>
          <Button size="sm" variant="outline" className="h-8 px-3 text-[11px]" onClick={() => {
            void refreshCaptures();
            void refreshDatabases();
            void refreshVehicleHierarchy();
          }} disabled={capturesPending || databasesPending || contextPending}>
            Refresh
          </Button>
        </div>

        <div className="flex h-10 shrink-0 items-stretch border-b border-border bg-card/20 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
          <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
            <span>{isFleetMode ? "Vehicles" : "Protocols"}</span>
            <span className="tabular-nums text-[12px] font-semibold text-foreground">{isFleetMode ? tertiaryStatValue : filteredDatabases.length}</span>
          </div>
          <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
            <span>Captures</span>
            <span className="tabular-nums text-[12px] font-semibold text-foreground">{filteredCaptures.length}</span>
          </div>
          <div className="flex flex-1 items-center gap-2 border-r border-border px-4">
            <span>{isFleetMode ? "Teams" : tertiaryStatLabel}</span>
            <span className="tabular-nums text-[12px] font-semibold text-foreground">{isFleetMode ? teams.length : tertiaryStatValue}</span>
          </div>
          {!isFleetMode ? <div className="flex flex-1 items-center gap-2 px-4">
            <span>Scope</span>
            <span className="truncate text-[11px] normal-case tracking-normal text-foreground">{renderedScopeSummary}</span>
          </div> : null}
        </div>

        <div className={`grid border-b border-border xl:grid-cols-[1.2fr_0.8fr]`}>
          <div className={`border-b border-border xl:border-b-0 xl:border-r`}>
            <div className="flex h-8 shrink-0 items-center border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              {isFleetMode ? "Fleet Selector" : "Vehicle Tracker"}
            </div>
            <div className={`grid gap-2 px-4 py-2.5 ${isFleetMode ? "md:grid-cols-1" : "md:grid-cols-3"}`}>
              <label className="flex flex-col gap-1">
                <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Fleet</span>
                <select
                  value={selectedFleetId}
                  onChange={(event) => {
                    const fleetId = event.target.value;
                    const nextFleet = fleets.find((fleet) => fleet.id === fleetId) ?? null;
                    setSelectedFleetId(fleetId);
                    setSelectedVehicleId(isFleetMode ? "" : nextFleet?.vehicles[0]?.id ?? "");
                    setSelectedVehicleInstanceId("");
                  }}
                  className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
                >
                  <option value="">All fleets</option>
                  {fleets.map((fleet) => (
                    <option key={fleet.id} value={fleet.id}>{fleet.name}</option>
                  ))}
                </select>
              </label>

              {!isFleetMode ? <label className="flex flex-col gap-1">
                <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Vehicle</span>
                <select
                  value={selectedVehicleId}
                  onChange={(event) => {
                    setSelectedVehicleId(event.target.value);
                    setSelectedVehicleInstanceId("");
                  }}
                  className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
                >
                  <option value="">All vehicles</option>
                  {visibleVehicleOptions.map((vehicle) => (
                    <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>
                  ))}
                </select>
              </label> : null}

              {!isFleetMode ? <label className="flex flex-col gap-1">
                <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Version</span>
                <select
                  value={selectedVehicleInstanceId}
                  onChange={(event) => setSelectedVehicleInstanceId(event.target.value)}
                  className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
                >
                  <option value="">All versions</option>
                  {instanceOptions.map((instance) => (
                    <option key={instance.id} value={instance.id}>{instance.name}</option>
                  ))}
                </select>
              </label> : null}
            </div>
          </div>

          <div>
            <div className="flex h-8 shrink-0 items-center border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Current Selection
            </div>
            <div className="px-4 py-2.5">
              <div className="text-[12px] font-medium text-foreground">{vehicleWorkspaceTitle}</div>
              <div className="mt-0.5 text-[10px] leading-4.5 text-muted-foreground">
                {isFleetMode
                  ? selectedFleet
                    ? `Every vehicle, capture, and access rule attached to ${selectedFleet.name}.`
                    : "Full fleet catalog across every vehicle and capture."
                  : selectedVehicleVersion
                  ? `Focused on the ${selectedVehicleVersion.name} version of ${selectedVehicle?.name ?? "the selected vehicle"}.`
                  : selectedVehicle
                    ? `Every capture for ${selectedVehicle.name} including version-specific entries.`
                    : selectedFleet
                      ? `All vehicles and capture activity inside ${selectedFleet.name}.`
                      : "Full fleet catalog. Protocols are managed in the protocol library."}
              </div>
            </div>

            {!isFleetMode && instanceOptions.length > 0 ? (
              <div className="border-t border-border">
                <div className="flex h-8 items-center border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                  Vehicle Versions
                </div>
                <div className="max-h-32 overflow-auto">
                  {instanceOptions.map((instance) => (
                    <button
                      key={instance.id}
                      type="button"
                      onClick={() => setSelectedVehicleInstanceId(instance.id)}
                      className={`flex w-full items-center justify-between gap-3 border-b border-border px-4 py-1.5 text-left transition-colors last:border-b-0 ${selectedVehicleInstanceId === instance.id ? "bg-primary/8 text-foreground" : "text-muted-foreground hover:bg-accent/20"}`}
                    >
                      <div className="min-w-0">
                        <div className="truncate text-[11px] font-medium text-foreground">{instance.name}</div>
                        <div className="text-[10px] text-muted-foreground">{instance.instanceKey}</div>
                      </div>
                      <span className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">Version</span>
                    </button>
                  ))}
                </div>
              </div>
            ) : null}

            <div className={`border-t border-border ${workspaceTab === "access" ? "" : "hidden"}`}>
              <div className="flex h-8 items-center gap-2 border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                <ShieldCheck className="h-3 w-3" />
                Access Control
              </div>
              <div className={`px-4 pt-3 leading-5 text-muted-foreground ${isFleetMode ? "text-[11px]" : "text-[12px]"}`}>
                {isFleetMode
                  ? "Grant fleet-level user and team access."
                  : "Grant users and teams explicit view, create, edit, and delete rights on the selected fleet or vehicle."}
              </div>

              <div className={`grid gap-3 ${isFleetMode ? "mt-3" : "mt-4"}`}>
                <input
                  value={accessForm.subject}
                  onChange={(event) => setAccessForm((current) => ({ ...current, subject: event.target.value }))}
                  className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  placeholder="User subject"
                />
                <input
                  value={accessForm.displayName}
                  onChange={(event) => setAccessForm((current) => ({ ...current, displayName: event.target.value }))}
                  className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  placeholder="Display name"
                />
                <div className="grid gap-3 sm:grid-cols-2">
                  <input
                    value={accessForm.email}
                    onChange={(event) => setAccessForm((current) => ({ ...current, email: event.target.value }))}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    placeholder="Email"
                  />
                  <input
                    value={accessForm.preferredUsername}
                    onChange={(event) => setAccessForm((current) => ({ ...current, preferredUsername: event.target.value }))}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    placeholder="Username"
                  />
                </div>
                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                    <input
                      type="checkbox"
                      checked={accessForm.permissions.canView}
                      onChange={(event) => setAccessForm((current) => ({
                        ...current,
                        permissions: normalizeAccessPolicy({
                          ...current.permissions,
                          canView: event.target.checked,
                        }),
                      }))}
                      className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                    />
                    <span>
                      <span className="block font-medium">View</span>
                      <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">See the resource and its related uploads.</span>
                    </span>
                  </label>
                  <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                    <input
                      type="checkbox"
                      checked={accessForm.permissions.canCreate}
                      onChange={(event) => setAccessForm((current) => ({
                        ...current,
                        permissions: normalizeAccessPolicy({
                          ...current.permissions,
                          canCreate: event.target.checked,
                        }),
                      }))}
                      className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                    />
                    <span>
                      <span className="block font-medium">Create</span>
                      <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Add vehicles, versions, or related decoder uploads.</span>
                    </span>
                  </label>
                  <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                    <input
                      type="checkbox"
                      checked={accessForm.permissions.canEdit}
                      onChange={(event) => setAccessForm((current) => ({
                        ...current,
                        permissions: normalizeAccessPolicy({
                          ...current.permissions,
                          canEdit: event.target.checked,
                        }),
                      }))}
                      className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                    />
                    <span>
                      <span className="block font-medium">Edit</span>
                      <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Modify the resource and update existing data.</span>
                    </span>
                  </label>
                  <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                    <input
                      type="checkbox"
                      checked={accessForm.permissions.canDelete}
                      onChange={(event) => setAccessForm((current) => ({
                        ...current,
                        permissions: normalizeAccessPolicy({
                          ...current.permissions,
                          canDelete: event.target.checked,
                        }),
                      }))}
                      className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                    />
                    <span>
                      <span className="block font-medium">Delete</span>
                      <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Remove the resource and manage high-impact access decisions.</span>
                    </span>
                  </label>
                </div>
              </div>

              <div className={`mt-4 grid gap-3 ${isFleetMode ? "sm:grid-cols-1" : "sm:grid-cols-2"}`}>
                <Button
                  type="button"
                  variant="outline"
                  className="w-full gap-2"
                  disabled={!selectedFleetId || fleetGrantSaving}
                  onClick={() => void submitFleetAccess()}
                >
                  <Users className="h-4 w-4" />
                  {fleetGrantSaving ? "Saving…" : "Grant Fleet Access"}
                </Button>
                {!isFleetMode ? <Button
                  type="button"
                  variant="outline"
                  className="w-full gap-2"
                  disabled={!selectedVehicleId || vehicleGrantSaving}
                  onClick={() => void submitVehicleAccess()}
                >
                  <Users className="h-4 w-4" />
                  {vehicleGrantSaving ? "Saving…" : "Grant Vehicle Access"}
                </Button> : null}
              </div>

              {accessError ? (
                <div className="mt-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {accessError}
                </div>
              ) : null}
              {accessNotice ? (
                <div className="mt-4 rounded-lg border border-primary/25 bg-primary/8 px-3 py-2 text-xs text-primary">
                  {accessNotice}
                </div>
              ) : null}

              <div className={`grid gap-4 ${isFleetMode ? "mt-4 xl:grid-cols-1" : "mt-5 xl:grid-cols-2"}`}>
                <div className="rounded-2xl border border-border bg-background/55 p-3">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Fleet Users</div>
                  <div className="mt-3 max-h-40 space-y-2 overflow-auto pr-1">
                    {fleetAccessPending ? (
                      <div className="text-[12px] text-muted-foreground">Loading fleet access…</div>
                    ) : fleetAccess.length > 0 ? fleetAccess.map((grant) => (
                      <div key={`fleet-${grant.subject}`} className="rounded-xl border border-border bg-card/35 px-3 py-2">
                        <div className="flex items-center justify-between gap-3">
                          <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                            {grant.displayName || grant.preferredUsername || grant.subject}
                          </div>
                          <div className="flex flex-wrap justify-end gap-1">
                            {accessPolicyLabels(grant.permissions).map((label) => (
                              <span key={`${grant.subject}-${label}`} className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                                {label}
                              </span>
                            ))}
                          </div>
                        </div>
                        <div className="mt-1 text-[11px] text-muted-foreground">
                          {grant.email || grant.subject}
                        </div>
                      </div>
                    )) : (
                      <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                        {selectedFleetId ? "No explicit fleet users yet." : "Select a fleet to manage users."}
                      </div>
                    )}
                  </div>
                </div>

                {!isFleetMode ? <div className="rounded-2xl border border-border bg-background/55 p-3">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Vehicle Users</div>
                  <div className="mt-3 max-h-40 space-y-2 overflow-auto pr-1">
                    {vehicleAccessPending ? (
                      <div className="text-[12px] text-muted-foreground">Loading vehicle access…</div>
                    ) : vehicleAccess.length > 0 ? vehicleAccess.map((grant) => (
                      <div key={`vehicle-${grant.subject}`} className="rounded-xl border border-border bg-card/35 px-3 py-2">
                        <div className="flex items-center justify-between gap-3">
                          <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                            {grant.displayName || grant.preferredUsername || grant.subject}
                          </div>
                          <div className="flex flex-wrap justify-end gap-1">
                            {accessPolicyLabels(grant.permissions).map((label) => (
                              <span key={`${grant.subject}-${label}`} className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                                {label}
                              </span>
                            ))}
                          </div>
                        </div>
                        <div className="mt-1 text-[11px] text-muted-foreground">
                          {grant.email || grant.subject}
                        </div>
                      </div>
                    )) : (
                      <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                        {selectedVehicleId ? "No explicit vehicle users yet." : "Select a vehicle to manage users."}
                      </div>
                    )}
                  </div>
                </div> : null}
              </div>

              <div className={`grid gap-4 ${isFleetMode ? "mt-4 xl:grid-cols-2" : "mt-5 xl:grid-cols-[0.95fr_1.05fr]"}`}>
                <div className={`rounded-2xl border border-border bg-background/55 ${isFleetMode ? "p-2.5" : "p-3"}`}>
                  <div className="flex items-center justify-between gap-3">
                    <div>
                      <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Team Directory</div>
                      {!isFleetMode ? <div className="mt-1 text-[12px] text-muted-foreground">
                        Teams are the shared collaboration layer for fleets, vehicles, and protocol work.
                      </div> : null}
                    </div>
                    <div className="text-[11px] text-muted-foreground">{teams.length} team{teams.length === 1 ? "" : "s"}</div>
                  </div>

                  <div className="mt-4 grid gap-3">
                    <input
                      value={teamForm.name}
                      onChange={(event) => setTeamForm((current) => ({ ...current, name: event.target.value }))}
                      className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      placeholder="Team name"
                    />
                    <div className="grid gap-3 sm:grid-cols-2">
                      <input
                        value={teamForm.slug}
                        onChange={(event) => setTeamForm((current) => ({ ...current, slug: event.target.value }))}
                        className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                        placeholder="Slug"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        className="w-full gap-2"
                        disabled={teamSaving}
                        onClick={() => void submitTeam()}
                      >
                        <Users className="h-4 w-4" />
                        {teamSaving ? "Creating…" : "Create Team"}
                      </Button>
                    </div>
                    <textarea
                      value={teamForm.description}
                      onChange={(event) => setTeamForm((current) => ({ ...current, description: event.target.value }))}
                      className={`w-full rounded-xl border border-border bg-background/70 px-3 py-3 text-sm outline-none transition-colors focus:border-primary/40 ${isFleetMode ? "min-h-[64px]" : "min-h-[88px]"}`}
                      placeholder="Description"
                    />
                  </div>

                  <div className="mt-4 rounded-2xl border border-border bg-card/35 p-3">
                    <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Existing Teams</div>
                    <div className="mt-3 max-h-48 space-y-2 overflow-auto pr-1">
                      {teamsPending ? (
                        <div className="text-[12px] text-muted-foreground">Loading teams…</div>
                      ) : teams.length > 0 ? teams.map((team) => (
                        <button
                          key={team.id}
                          type="button"
                          onClick={() => {
                            setTeamMemberForm((current) => ({ ...current, teamId: team.id }));
                            setTeamAccessForm((current) => ({ ...current, teamId: team.id }));
                          }}
                          className={`w-full rounded-xl border px-3 py-3 text-left transition-colors ${teamMemberForm.teamId === team.id || teamAccessForm.teamId === team.id ? "border-primary/30 bg-primary/8" : "border-border bg-background/55 hover:border-primary/20 hover:bg-background/75"}`}
                        >
                          <div className="flex items-start justify-between gap-3">
                            <div className="min-w-0">
                              <div className="truncate text-[12px] font-medium text-foreground">{team.name}</div>
                              <div className="mt-1 text-[11px] text-muted-foreground">{team.slug}</div>
                            </div>
                            <span className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                              {team.membershipRole}
                            </span>
                          </div>
                          {team.description ? (
                            <div className="mt-2 text-[11px] leading-4 text-muted-foreground">{team.description}</div>
                          ) : null}
                        </button>
                      )) : (
                        <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                          Create the first team to start sharing fleets and vehicles.
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="mt-4 rounded-2xl border border-border bg-card/35 p-3">
                    <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Team Members</div>
                    <div className="mt-3 grid gap-3">
                      <select
                        value={teamMemberForm.teamId}
                        onChange={(event) => setTeamMemberForm((current) => ({ ...current, teamId: event.target.value }))}
                        className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      >
                        <option value="">Select team</option>
                        {teams.map((team) => (
                          <option key={team.id} value={team.id}>{team.name}</option>
                        ))}
                      </select>
                      <div className="grid gap-3 sm:grid-cols-2">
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
                      </div>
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
                      <Button
                        type="button"
                        variant="outline"
                        className="w-full gap-2"
                        disabled={!teamMemberForm.teamId || teamMemberSaving}
                        onClick={() => void submitTeamMember()}
                      >
                        <Users className="h-4 w-4" />
                        {teamMemberSaving ? "Saving…" : "Add Team Member"}
                      </Button>
                    </div>

                    <div className="mt-4 max-h-40 space-y-2 overflow-auto pr-1">
                      {selectedManagedTeam ? selectedManagedTeam.members.map((member) => (
                        <div key={`${selectedManagedTeam.id}-${member.subject}`} className="rounded-xl border border-border bg-background/55 px-3 py-2">
                          <div className="flex items-center justify-between gap-3">
                            <div className="min-w-0 truncate text-[12px] font-medium text-foreground">
                              {member.displayName || member.preferredUsername || member.subject}
                            </div>
                            <span className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                              {member.role}
                            </span>
                          </div>
                          <div className="mt-1 text-[11px] text-muted-foreground">{member.email || member.subject}</div>
                        </div>
                      )) : (
                        <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                          {teams.length > 0 ? "Select a team to view and edit its members." : "No teams available yet."}
                        </div>
                      )}
                    </div>
                  </div>
                </div>

                <div className={`rounded-2xl border border-border bg-background/55 ${isFleetMode ? "p-2.5" : "p-3"}`}>
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Team Resource Access</div>
                  {!isFleetMode ? <div className="mt-1 text-[12px] text-muted-foreground">
                    Grant the selected team the same action-based access model as individual users.
                  </div> : null}

                  <div className="mt-4 grid gap-3">
                    <select
                      value={teamAccessForm.teamId}
                      onChange={(event) => setTeamAccessForm((current) => ({ ...current, teamId: event.target.value }))}
                      className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    >
                      <option value="">Select team</option>
                      {teams.map((team) => (
                        <option key={team.id} value={team.id}>{team.name}</option>
                      ))}
                    </select>

                    <div className="grid gap-3 sm:grid-cols-2">
                      <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                        <input
                          type="checkbox"
                          checked={teamAccessForm.permissions.canView}
                          onChange={(event) => setTeamAccessForm((current) => ({
                            ...current,
                            permissions: normalizeAccessPolicy({
                              ...current.permissions,
                              canView: event.target.checked,
                            }),
                          }))}
                          className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                        />
                        <span>
                          <span className="block font-medium">View</span>
                          <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">See the resource and its related uploads.</span>
                        </span>
                      </label>
                      <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                        <input
                          type="checkbox"
                          checked={teamAccessForm.permissions.canCreate}
                          onChange={(event) => setTeamAccessForm((current) => ({
                            ...current,
                            permissions: normalizeAccessPolicy({
                              ...current.permissions,
                              canCreate: event.target.checked,
                            }),
                          }))}
                          className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                        />
                        <span>
                          <span className="block font-medium">Create</span>
                          <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Add vehicles, versions, or related decoder uploads.</span>
                        </span>
                      </label>
                      <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                        <input
                          type="checkbox"
                          checked={teamAccessForm.permissions.canEdit}
                          onChange={(event) => setTeamAccessForm((current) => ({
                            ...current,
                            permissions: normalizeAccessPolicy({
                              ...current.permissions,
                              canEdit: event.target.checked,
                            }),
                          }))}
                          className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                        />
                        <span>
                          <span className="block font-medium">Edit</span>
                          <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Modify the resource and update existing data.</span>
                        </span>
                      </label>
                      <label className="flex items-start gap-3 rounded-xl border border-border bg-background/55 px-3 py-3 text-sm text-foreground">
                        <input
                          type="checkbox"
                          checked={teamAccessForm.permissions.canDelete}
                          onChange={(event) => setTeamAccessForm((current) => ({
                            ...current,
                            permissions: normalizeAccessPolicy({
                              ...current.permissions,
                              canDelete: event.target.checked,
                            }),
                          }))}
                          className="mt-0.5 h-4 w-4 rounded border-border bg-background"
                        />
                        <span>
                          <span className="block font-medium">Delete</span>
                          <span className="mt-1 block text-[11px] leading-4 text-muted-foreground">Remove the resource and manage high-impact access decisions.</span>
                        </span>
                      </label>
                    </div>
                  </div>

                  <div className={`mt-4 grid gap-3 ${isFleetMode ? "sm:grid-cols-1" : "sm:grid-cols-2"}`}>
                    <Button
                      type="button"
                      variant="outline"
                      className="w-full gap-2"
                      disabled={!selectedFleetId || !teamAccessForm.teamId || fleetTeamGrantSaving}
                      onClick={() => void submitFleetTeamAccess()}
                    >
                      <Users className="h-4 w-4" />
                      {fleetTeamGrantSaving ? "Saving…" : "Grant Fleet Team Access"}
                    </Button>
                    {!isFleetMode ? <Button
                      type="button"
                      variant="outline"
                      className="w-full gap-2"
                      disabled={!selectedVehicleId || !teamAccessForm.teamId || vehicleTeamGrantSaving}
                      onClick={() => void submitVehicleTeamAccess()}
                    >
                      <Users className="h-4 w-4" />
                      {vehicleTeamGrantSaving ? "Saving…" : "Grant Vehicle Team Access"}
                    </Button> : null}
                  </div>

                  <div className={`mt-5 grid gap-4 ${isFleetMode ? "xl:grid-cols-1" : "xl:grid-cols-2"}`}>
                    <div className="rounded-2xl border border-border bg-card/35 p-3">
                      <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Fleet Teams</div>
                      <div className="mt-3 max-h-40 space-y-2 overflow-auto pr-1">
                        {fleetTeamAccessPending ? (
                          <div className="text-[12px] text-muted-foreground">Loading fleet team access…</div>
                        ) : fleetTeamAccess.length > 0 ? fleetTeamAccess.map((grant) => (
                          <div key={`fleet-team-${grant.id}`} className="rounded-xl border border-border bg-card/35 px-3 py-2">
                            <div className="flex items-center justify-between gap-3">
                              <div className="min-w-0 truncate text-[12px] font-medium text-foreground">{grant.name}</div>
                              <div className="flex flex-wrap justify-end gap-1">
                                {accessPolicyLabels(grant.permissions).map((label) => (
                                  <span key={`${grant.id}-${label}`} className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                                    {label}
                                  </span>
                                ))}
                              </div>
                            </div>
                            <div className="mt-1 text-[11px] text-muted-foreground">{grant.slug}</div>
                          </div>
                        )) : (
                          <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                            {selectedFleetId ? "No explicit fleet teams yet." : "Select a fleet to manage team access."}
                          </div>
                        )}
                      </div>
                    </div>

                    {!isFleetMode ? <div className="rounded-2xl border border-border bg-card/35 p-3">
                      <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Vehicle Teams</div>
                      <div className="mt-3 max-h-40 space-y-2 overflow-auto pr-1">
                        {vehicleTeamAccessPending ? (
                          <div className="text-[12px] text-muted-foreground">Loading vehicle team access…</div>
                        ) : vehicleTeamAccess.length > 0 ? vehicleTeamAccess.map((grant) => (
                          <div key={`vehicle-team-${grant.id}`} className="rounded-xl border border-border bg-card/35 px-3 py-2">
                            <div className="flex items-center justify-between gap-3">
                              <div className="min-w-0 truncate text-[12px] font-medium text-foreground">{grant.name}</div>
                              <div className="flex flex-wrap justify-end gap-1">
                                {accessPolicyLabels(grant.permissions).map((label) => (
                                  <span key={`${grant.id}-${label}`} className="rounded-full border border-border px-2 py-0.5 text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                                    {label}
                                  </span>
                                ))}
                              </div>
                            </div>
                            <div className="mt-1 text-[11px] text-muted-foreground">{grant.slug}</div>
                          </div>
                        )) : (
                          <div className="rounded-2xl border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
                            {selectedVehicleId ? "No explicit vehicle teams yet." : "Select a vehicle to manage team access."}
                          </div>
                        )}
                      </div>
                    </div> : null}
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <div className="flex h-10 shrink-0 items-stretch border-b border-border bg-card/20">
          {([
            { id: "catalog", label: "Catalog" },
            { id: "access", label: "Access" },
            { id: "captures", label: "Captures" },
            ...(!isFleetMode ? [{ id: "studio", label: "Studio" }] : []),
          ] as const).map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => setWorkspaceTab(tab.id as WorkspaceTab)}
              className={`flex h-full items-center px-4 text-[11px] font-semibold uppercase tracking-[0.14em] transition-colors ${workspaceTab === tab.id ? "border-b-2 border-primary text-foreground" : "border-b-2 border-transparent text-muted-foreground hover:bg-accent/30"}`}
            >
              {tab.label}
            </button>
          ))}
          <button
            type="button"
            onClick={() => navigate("/protocols")}
            className="flex h-full items-center border-b-2 border-transparent px-4 text-[11px] font-semibold uppercase tracking-[0.14em] text-muted-foreground transition-colors hover:bg-accent/30"
          >
            Protocol Library
          </button>
        </div>

        <div className="grid min-h-0 flex-1 overflow-hidden">
          <div className={`min-h-0 overflow-y-auto px-4 py-3 ${workspaceTab === "protocols" ? "" : "hidden"}`}>
            <Tabs value={studioTab} onValueChange={setStudioTab} className="flex h-full min-h-0 flex-col gap-0">
              <div className="mb-5 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Persisted Protocols
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    {isFleetMode
                      ? "Upload and review protocol overlays for the selected fleet scope."
                      : "Choose a scope, upload a compiled database, or author ANDF directly in the studio."}
                  </div>
                </div>
                {!isFleetMode ? <TabsList className="h-10 rounded-xl bg-background/60 p-1">
                  <TabsTrigger value="dbc" className="gap-2 px-4 text-[12px]">DBC / VSDB</TabsTrigger>
                  <TabsTrigger value="andf" className="gap-2 px-4 text-[12px]">ANDF</TabsTrigger>
                </TabsList> : null}
              </div>

              <div className="mb-5 rounded-[20px] border border-border bg-card/30 p-4">
                <div className="mb-3 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                      Protocol Scope
                    </div>
                    <div className="mt-1 text-[12px] text-muted-foreground">
                      Current target: {scopeLabel(scopeKind)} · {renderedScopeSummary}
                    </div>
                  </div>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="sm:col-span-2">
                    <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Scope Kind</label>
                    <select
                      value={scopeKind}
                      onChange={(event) => {
                        const nextScope = event.target.value as ScopeKind;
                        setScopeKind(nextScope);
                        if (nextScope === "user") {
                          setSelectedFleetId("");
                          setSelectedVehicleId("");
                          setSelectedVehicleInstanceId("");
                        }
                      }}
                      className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    >
                      <option value="user">User baseline</option>
                      <option value="fleet">Fleet</option>
                      <option value="vehicle">Vehicle</option>
                      <option value="vehicle_instance">Vehicle version</option>
                    </select>
                  </div>

                  {(scopeKind === "fleet" || scopeKind === "vehicle" || scopeKind === "vehicle_instance") ? (
                    <div className="sm:col-span-2">
                      <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Fleet</label>
                      <select
                        value={selectedFleetId}
                        onChange={(event) => {
                          const fleetId = event.target.value;
                          setSelectedFleetId(fleetId);
                          if (scopeKind !== "fleet") {
                            const firstVehicle = fleets.find((fleet) => fleet.id === fleetId)?.vehicles[0]?.id ?? "";
                            setSelectedVehicleId(firstVehicle);
                            if (scopeKind === "vehicle_instance") {
                              const firstInstance = fleets.find((fleet) => fleet.id === fleetId)?.vehicles[0]?.instances[0]?.id ?? "";
                              setSelectedVehicleInstanceId(firstInstance);
                            }
                          }
                        }}
                        className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      >
                        <option value="">Select fleet</option>
                        {fleets.map((fleet) => (
                          <option key={fleet.id} value={fleet.id}>{fleet.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : null}

                  {(scopeKind === "vehicle" || scopeKind === "vehicle_instance") ? (
                    <div className="sm:col-span-2">
                      <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Vehicle</label>
                      <select
                        value={selectedVehicleId}
                        onChange={(event) => {
                          const vehicleId = event.target.value;
                          setSelectedVehicleId(vehicleId);
                          if (scopeKind === "vehicle_instance") {
                            const firstInstance = vehicleOptions.find((vehicle) => vehicle.id === vehicleId)?.instances[0]?.id ?? "";
                            setSelectedVehicleInstanceId(firstInstance);
                          }
                        }}
                        className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      >
                        <option value="">Select vehicle</option>
                        {vehicleOptions.map((vehicle) => (
                          <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : null}

                  {scopeKind === "vehicle_instance" ? (
                    <div className="sm:col-span-2">
                      <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Vehicle Version</label>
                      <select
                        value={selectedVehicleInstanceId}
                        onChange={(event) => setSelectedVehicleInstanceId(event.target.value)}
                        className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      >
                        <option value="">Select version</option>
                        {instanceOptions.map((instance) => (
                          <option key={instance.id} value={instance.id}>{instance.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : null}
                </div>
              </div>

              <TabsContent value="dbc" className={`min-h-0 flex-1 ${isFleetMode ? "data-[state=active]:block" : "data-[state=inactive]:hidden"}`}>
                <div className="space-y-5">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                      Add Persisted Database
                    </div>
                    <div className="mt-2 text-sm text-foreground">
                      Upload a `.dbc` or `.vsdb` file and attach it to the selected scope.
                    </div>
                  </div>

                  <button
                    type="button"
                    onClick={() => databaseInputRef.current?.click()}
                    className="flex w-full flex-col items-center justify-center rounded-[20px] border-2 border-dashed border-border bg-card/30 px-6 py-12 text-center transition-colors hover:border-primary/30 hover:bg-card/50"
                  >
                    <div className="mb-3 rounded-full border border-border bg-card p-3 text-muted-foreground">
                      <Database className="h-6 w-6" />
                    </div>
                    <div className="text-sm font-medium">Choose DBC or VSDB file</div>
                    <div className="mt-1 text-[12px] text-muted-foreground">The file will be stored on the server and used for future decodes at this scope.</div>
                    <Button size="sm" className="mt-5 h-8 px-4 text-xs" disabled={databaseLoading}>
                      {databaseLoading ? "Uploading…" : "Browse Protocol File"}
                    </Button>
                    <input
                      ref={databaseInputRef}
                      type="file"
                      accept=".dbc,.vsdb"
                      className="hidden"
                      onChange={(event) => {
                        const file = event.target.files?.[0];
                        if (file) void processDatabaseFile(file);
                      }}
                    />
                  </button>

                  {databaseError ? (
                    <div className="rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                      {databaseError}
                    </div>
                  ) : null}

                  <div className="rounded-2xl border border-border bg-card/35 p-4">
                    <div className="mb-3 flex items-center justify-between gap-3">
                      <div>
                        <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                          Uploaded Databases
                        </div>
                        <div className="mt-1 text-[12px] text-muted-foreground">
                          These are used automatically for future decode work.
                        </div>
                      </div>
                      <Button
                        size="sm"
                        variant="outline"
                        className="h-8 px-3 text-xs"
                        onClick={() => void refreshDatabases()}
                        disabled={databasesPending}
                      >
                        {databasesPending ? "Refreshing…" : "Refresh"}
                      </Button>
                    </div>

                    {databasesPending ? (
                      <div className="text-[12px] text-muted-foreground">Loading databases…</div>
                    ) : filteredDatabases.length > 0 ? (
                      <div className="space-y-2">
                        {filteredDatabases.map((database) => (
                          <div
                            key={database.id}
                            className="flex items-center justify-between gap-4 rounded-2xl border border-border bg-background/55 px-4 py-3"
                          >
                            <div className="min-w-0">
                              <div className="truncate text-[13px] font-medium text-foreground">{database.name}</div>
                              <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                                <span>{formatBytes(database.fileSize)}</span>
                                <span>•</span>
                                <span>{new Date(database.uploadedAt).toLocaleString()}</span>
                              </div>
                            </div>
                            <FileArchive className="h-5 w-5 shrink-0 text-muted-foreground" />
                          </div>
                        ))}
                      </div>
                    ) : (
                      <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                        No uploaded DBC databases yet.
                      </div>
                    )}
                  </div>
                </div>
              </TabsContent>

              {!isFleetMode ? <TabsContent value="andf" className="min-h-0 flex-1 data-[state=inactive]:hidden">
                <div className="space-y-5">
                  <div className="rounded-2xl border border-border bg-card/35 p-4">
                    <div className="mb-3 flex items-center justify-between gap-3">
                      <div>
                        <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                          Draft Controls
                        </div>
                        <div className="mt-1 text-[12px] text-muted-foreground">
                          Load existing ANDF, author new hooks, then persist the resulting protocol file to the selected scope.
                        </div>
                      </div>
                    </div>

                    <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-1 2xl:grid-cols-2">
                      <Button type="button" variant="outline" className="justify-start gap-2" onClick={() => andfInputRef.current?.click()}>
                        <FileCode2 className="h-4 w-4" />
                        Upload ANDF
                      </Button>
                      <Button type="button" variant="outline" className="justify-start gap-2" onClick={resetDraft}>
                        <Sparkles className="h-4 w-4" />
                        New Draft
                      </Button>
                      <Button type="button" variant="outline" className="justify-start gap-2" onClick={() => void copyDraft()}>
                        <Copy className="h-4 w-4" />
                        Copy YAML
                      </Button>
                      <Button type="button" variant="outline" className="justify-start gap-2" onClick={downloadDraft}>
                        <Download className="h-4 w-4" />
                        Download YAML
                      </Button>
                    </div>

                    <input
                      ref={andfInputRef}
                      type="file"
                      accept=".yml,.yaml,.andf"
                      className="hidden"
                      onChange={(event) => {
                        const file = event.target.files?.[0];
                        if (file) void processAndfFile(file);
                      }}
                    />
                  </div>

                  <div>
                    <label className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground" htmlFor="andf-name">
                      Protocol File Name
                    </label>
                    <input
                      id="andf-name"
                      value={andfName}
                      onChange={(event) => setAndfName(event.target.value)}
                      className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm text-foreground outline-none transition-colors focus:border-primary/40"
                      placeholder="custom-protocol.yml"
                    />
                  </div>

                  <Button type="button" className="w-full gap-2" disabled={andfSaving} onClick={() => void saveAndfDraft()}>
                    <UploadCloud className="h-4 w-4" />
                    {andfSaving ? "Persisting…" : "Persist ANDF To Scope"}
                  </Button>

                  {andfError ? (
                    <div className="rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                      {andfError}
                    </div>
                  ) : null}
                  {andfNotice ? (
                    <div className="rounded-lg border border-primary/25 bg-primary/8 px-3 py-2 text-xs text-primary">
                      {andfNotice}
                    </div>
                  ) : null}
                </div>
              </TabsContent> : null}

              <div className="mt-5 min-h-0 rounded-2xl border border-border bg-card/35 p-4">
                <div className="mb-3 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                      Selected Vehicle Protocols
                    </div>
                    <div className="mt-1 text-[12px] text-muted-foreground">
                      These overlays apply to the current fleet, vehicle, or selected version.
                    </div>
                  </div>
                  <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refreshDatabases()} disabled={databasesPending}>
                    {databasesPending ? "Refreshing…" : "Refresh"}
                  </Button>
                </div>

                {databasesPending ? (
                  <div className="text-[12px] text-muted-foreground">Loading protocols…</div>
                ) : filteredDatabases.length > 0 ? (
                  <div className="space-y-2">
                    {filteredDatabases.map((database) => (
                      <div
                        key={database.id}
                        className="flex items-center justify-between gap-4 rounded-2xl border border-border bg-background/55 px-4 py-3"
                      >
                        <div className="min-w-0">
                          <div className="truncate text-[13px] font-medium text-foreground">{database.name}</div>
                          <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                            <span>{fileKindLabel(database.fileKind)}</span>
                            <span>•</span>
                            <span>{scopeLabel(database.scopeKind)}</span>
                            <span>•</span>
                            <span>{database.vehicleInstanceName || database.vehicleName || database.fleetName || "Baseline"}</span>
                            <span>•</span>
                            <span>{formatBytes(database.fileSize)}</span>
                          </div>
                        </div>
                        <FileArchive className="h-5 w-5 shrink-0 text-muted-foreground" />
                      </div>
                    ))}
                  </div>
                ) : (
                  <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                    No protocol overlays match this selection yet.
                  </div>
                )}
              </div>
            </Tabs>
          </div>

          <div className={`grid min-h-0 gap-6 ${workspaceTab === "catalog" || workspaceTab === "captures" || workspaceTab === "studio" ? "" : "hidden"}`}>
            <div className={`min-h-0 overflow-y-auto px-4 py-3 ${workspaceTab === "catalog" ? "" : "hidden"}`}>
              <div className="mb-4 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Fleet Catalog
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    {isFleetMode
                      ? "Organize fleets and vehicles before drilling into version-specific work."
                      : "Organize fleets, vehicles, and versions before attaching protocol overlays."}
                  </div>
                </div>
                <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refreshVehicleHierarchy()} disabled={contextPending}>
                  {contextPending ? "Refreshing…" : "Refresh"}
                </Button>
              </div>

              {contextError ? (
                <div className="mb-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {contextError}
                </div>
              ) : null}

              <div className={`grid gap-3 ${isFleetMode ? "sm:grid-cols-2" : "sm:grid-cols-3"}`}>
                <Button type="button" variant="outline" className="justify-start gap-2" onClick={() => setFleetDialogOpen(true)}>
                  <Plus className="h-4 w-4" />
                  New Fleet
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  className="justify-start gap-2"
                  onClick={() => {
                    setVehicleForm((current) => ({ ...current, fleetId: current.fleetId || selectedFleetId }));
                    setVehicleDialogOpen(true);
                  }}
                >
                  <Plus className="h-4 w-4" />
                  New Vehicle
                </Button>
                {!isFleetMode ? <Button
                  type="button"
                  variant="outline"
                  className="justify-start gap-2"
                  onClick={() => {
                    setInstanceForm((current) => ({ ...current, vehicleId: current.vehicleId || selectedVehicleId }));
                    setVersionDialogOpen(true);
                  }}
                >
                  <Plus className="h-4 w-4" />
                  New Version
                </Button> : null}
              </div>

              <Dialog open={fleetDialogOpen} onOpenChange={setFleetDialogOpen}>
                <DialogPopup>
                  <DialogHeader>
                    <DialogTitle>Create Fleet</DialogTitle>
                    <DialogDescription>Add a new fleet container for vehicles and permissions.</DialogDescription>
                  </DialogHeader>
                  <DialogBody className="space-y-3">
                    <input value={fleetForm.name} onChange={(event) => setFleetForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Fleet name" />
                    <input value={fleetForm.slug} onChange={(event) => setFleetForm((current) => ({ ...current, slug: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="fleet-slug" />
                    <textarea value={fleetForm.description} onChange={(event) => setFleetForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                  </DialogBody>
                  <DialogFooter>
                    <Button type="button" variant="outline" onClick={() => setFleetDialogOpen(false)}>Cancel</Button>
                    <Button type="button" className="gap-2" disabled={fleetSaving} onClick={() => void submitFleet()}>
                      <Plus className="h-4 w-4" />
                      {fleetSaving ? "Creating…" : "Create Fleet"}
                    </Button>
                  </DialogFooter>
                </DialogPopup>
              </Dialog>

              <Dialog open={vehicleDialogOpen} onOpenChange={setVehicleDialogOpen}>
                <DialogPopup>
                  <DialogHeader>
                    <DialogTitle>Create Vehicle</DialogTitle>
                    <DialogDescription>Add a vehicle inside the selected fleet.</DialogDescription>
                  </DialogHeader>
                  <DialogBody className="space-y-3">
                    <select value={vehicleForm.fleetId} onChange={(event) => setVehicleForm((current) => ({ ...current, fleetId: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40">
                      <option value="">Select fleet</option>
                      {fleets.map((fleet) => <option key={fleet.id} value={fleet.id}>{fleet.name}</option>)}
                    </select>
                    <input value={vehicleForm.name} onChange={(event) => setVehicleForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Vehicle name" />
                    <input value={vehicleForm.slug} onChange={(event) => setVehicleForm((current) => ({ ...current, slug: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="vehicle-slug" />
                    <textarea value={vehicleForm.description} onChange={(event) => setVehicleForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                  </DialogBody>
                  <DialogFooter>
                    <Button type="button" variant="outline" onClick={() => setVehicleDialogOpen(false)}>Cancel</Button>
                    <Button type="button" className="gap-2" disabled={vehicleSaving} onClick={() => void submitVehicle()}>
                      <Plus className="h-4 w-4" />
                      {vehicleSaving ? "Creating…" : "Create Vehicle"}
                    </Button>
                  </DialogFooter>
                </DialogPopup>
              </Dialog>

              {!isFleetMode ? <Dialog open={versionDialogOpen} onOpenChange={setVersionDialogOpen}>
                <DialogPopup>
                  <DialogHeader>
                    <DialogTitle>Create Version</DialogTitle>
                    <DialogDescription>Add a version record for the selected vehicle.</DialogDescription>
                  </DialogHeader>
                  <DialogBody className="space-y-3">
                    <select value={instanceForm.vehicleId} onChange={(event) => setInstanceForm((current) => ({ ...current, vehicleId: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40">
                      <option value="">Select vehicle</option>
                      {fleets.flatMap((fleet) => fleet.vehicles).map((vehicle: VehicleRecord) => <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>)}
                    </select>
                    <input value={instanceForm.name} onChange={(event) => setInstanceForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Version display name" />
                    <input value={instanceForm.instanceKey} onChange={(event) => setInstanceForm((current) => ({ ...current, instanceKey: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="version-key" />
                    <textarea value={instanceForm.description} onChange={(event) => setInstanceForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                  </DialogBody>
                  <DialogFooter>
                    <Button type="button" variant="outline" onClick={() => setVersionDialogOpen(false)}>Cancel</Button>
                    <Button type="button" className="gap-2" disabled={instanceSaving} onClick={() => void submitInstance()}>
                      <Plus className="h-4 w-4" />
                      {instanceSaving ? "Creating…" : "Create Version"}
                    </Button>
                  </DialogFooter>
                </DialogPopup>
              </Dialog> : null}

              <div className="mt-4 max-h-56 space-y-3 overflow-auto pr-1">
                {fleets.length > 0 ? fleets.map((fleet) => (
                  <div key={fleet.id} className="rounded-2xl border border-border bg-card/30 px-4 py-3">
                    <div className="text-[13px] font-medium text-foreground">{fleet.name}</div>
                    <div className="mt-1 text-[11px] text-muted-foreground">{fleet.slug}</div>
                    {fleet.vehicles.length > 0 ? (
                      <div className="mt-3 space-y-2">
                        {fleet.vehicles.map((vehicle) => (
                          <div key={vehicle.id} className="rounded-xl border border-border bg-background/55 px-3 py-2">
                            <div className="text-[12px] font-medium text-foreground">{vehicle.name}</div>
                            <div className="mt-1 text-[11px] text-muted-foreground">
                              {vehicle.instances.length > 0
                                ? vehicle.instances.map((instance) => instance.name).join(" · ")
                                : "No versions yet"}
                            </div>
                          </div>
                        ))}
                      </div>
                    ) : null}
                  </div>
                )) : (
                  <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                    No fleet hierarchy yet.
                  </div>
                )}
              </div>
            </div>

            <div className={`min-h-0 overflow-y-auto px-4 py-3 ${workspaceTab === "captures" ? "" : "hidden"}`}>
              <div className="mb-4 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Vehicle Data
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    {isFleetMode
                      ? "Open captures attached to the selected fleet."
                      : "Open captures that belong to the current fleet or vehicle selection."}
                  </div>
                </div>
                <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refreshCaptures()} disabled={capturesPending}>
                  {capturesPending ? "Refreshing…" : "Refresh"}
                </Button>
              </div>

              {capturesError ? (
                <div className="mb-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {capturesError}
                </div>
              ) : null}

              <div className="max-h-64 space-y-2 overflow-auto pr-1">
                {capturesPending ? (
                  <div className="text-[12px] text-muted-foreground">Loading captures…</div>
                ) : filteredCaptures.length > 0 ? (
                  filteredCaptures.map((capture) => (
                    <div
                      key={capture.id}
                      className="flex items-center justify-between gap-4 rounded-2xl border border-border bg-card/35 px-4 py-3"
                    >
                      <div className="min-w-0">
                        <div className="truncate text-[13px] font-medium text-foreground">{capture.fileName}</div>
                        <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                          <span>{capture.totalMessageCount} msgs</span>
                          <span>•</span>
                          <span>{formatBytes(capture.fileSize)}</span>
                          <span>•</span>
                          <span>{new Date(capture.uploadedAt).toLocaleString()}</span>
                          {capture.vehicleInstanceName || capture.vehicleName || capture.fleetName ? (
                            <>
                              <span>•</span>
                              <span>{capture.vehicleInstanceName || capture.vehicleName || capture.fleetName}</span>
                            </>
                          ) : null}
                        </div>
                      </div>
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        className="h-8 px-3 text-xs"
                        disabled={captureLoadingId === capture.id}
                        onClick={() => void openCapture(capture)}
                      >
                        {captureLoadingId === capture.id ? "Opening…" : "Open in Messages"}
                      </Button>
                    </div>
                  ))
                ) : (
                  <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                    No captures match this vehicle selection yet.
                  </div>
                )}
              </div>
            </div>

            {!isFleetMode ? <div className={`min-h-0 overflow-y-auto px-4 py-3 ${workspaceTab === "studio" ? "" : "hidden"}`}>
              <div className="grid h-full min-h-0 gap-6 xl:grid-cols-[0.62fr_1fr]">
              <div className="space-y-4 rounded-[20px] border border-border bg-card/30 p-4">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Hook Builder
                  </div>
                  <div className="mt-1 text-[12px] leading-5 text-muted-foreground">
                    Compose a hook scaffold and insert it at the current cursor position in the ANDF editor.
                  </div>
                </div>

                <div>
                  <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Expression</label>
                  <input
                    value={hookDraft.expression}
                    onChange={(event) => setHookDraft((current) => ({ ...current, expression: event.target.value }))}
                    className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  />
                </div>

                <div>
                  <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Location</label>
                  <input
                    value={hookDraft.location}
                    onChange={(event) => setHookDraft((current) => ({ ...current, location: event.target.value }))}
                    className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  />
                </div>

                <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-1 2xl:grid-cols-2">
                  <div>
                    <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Decoding Name</label>
                    <input
                      value={hookDraft.decodingName}
                      onChange={(event) => setHookDraft((current) => ({ ...current, decodingName: event.target.value }))}
                      className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    />
                  </div>
                  <div>
                    <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Decoding Tag</label>
                    <input
                      value={hookDraft.decodingTag}
                      onChange={(event) => setHookDraft((current) => ({ ...current, decodingTag: event.target.value }))}
                      className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                    />
                  </div>
                </div>

                <div>
                  <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Fields YAML</label>
                  <textarea
                    value={hookDraft.fieldsYaml}
                    onChange={(event) => setHookDraft((current) => ({ ...current, fieldsYaml: event.target.value }))}
                    className="mt-2 min-h-44 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40"
                    spellCheck={false}
                  />
                </div>

                <Button type="button" className="w-full gap-2" onClick={insertHookAtCursor}>
                  <Plus className="h-4 w-4" />
                  Insert Hook At Cursor
                </Button>
              </div>

              <div className="flex min-h-0 flex-col rounded-[20px] border border-border bg-card/30 p-4">
                <div className="mb-4 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                      ANDF Editor
                    </div>
                    <div className="mt-1 text-[12px] text-muted-foreground">
                      Edit raw YAML directly, then persist it to the selected fleet, vehicle, or instance scope.
                    </div>
                  </div>
                  <div className="rounded-full border border-border px-3 py-1 text-[10px] uppercase tracking-[0.18em] text-muted-foreground">
                    Persistable draft
                  </div>
                </div>

                <textarea
                  ref={andfEditorRef}
                  value={andfDraft}
                  onChange={(event) => setAndfDraft(event.target.value)}
                  className="min-h-0 flex-1 rounded-[18px] border border-border bg-background/75 px-4 py-4 font-mono text-[12px] leading-5 text-foreground outline-none transition-colors focus:border-primary/40"
                  spellCheck={false}
                />
              </div>
            </div>
            </div> : null}
          </div>
        </div>
      </section>
    </AnalysisShell>
  );
}