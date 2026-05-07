import { Copy, Database, Download, FileArchive, FileCode2, Plus, Sparkles, UploadCloud } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  createFleet,
  createVehicle,
  createVehicleInstance,
  listProtocolDatabases,
  listVehicleContext,
  loadCaptureSession,
  uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type {
  CreateFleetInput,
  CreateVehicleInput,
  CreateVehicleInstanceInput,
  FleetRecord,
  ProtocolDatabaseRecord,
  ProtocolDatabaseUploadOptions,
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
      return "Instance";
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

export default function DatabasesPage() {
  const navigate = useNavigate();
  const session = loadCaptureSession();
  const databaseInputRef = useRef<HTMLInputElement>(null);
  const andfInputRef = useRef<HTMLInputElement>(null);
  const andfEditorRef = useRef<HTMLTextAreaElement>(null);
  const [databaseLoading, setDatabaseLoading] = useState(false);
  const [andfSaving, setAndfSaving] = useState(false);
  const [databasesPending, setDatabasesPending] = useState(false);
  const [contextPending, setContextPending] = useState(false);
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [contextError, setContextError] = useState<string | null>(null);
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [studioTab, setStudioTab] = useState("andf");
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

  const instanceOptions = useMemo(() => {
    if (selectedVehicle) return selectedVehicle.instances;
    return vehicleOptions.flatMap((vehicle) => vehicle.instances);
  }, [selectedVehicle, vehicleOptions]);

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

  const refreshVehicleHierarchy = useCallback(async () => {
    setContextPending(true);
    setContextError(null);
    try {
      const hierarchy = await listVehicleContext();
      setFleets(hierarchy);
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
  }, []);

  useEffect(() => {
    void refreshDatabases();
    void refreshVehicleHierarchy();
  }, [refreshDatabases, refreshVehicleHierarchy]);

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
      await refreshVehicleHierarchy();
    } catch (caught) {
      setContextError(caught instanceof Error ? caught.message : "Unable to create vehicle instance");
    } finally {
      setInstanceSaving(false);
    }
  }, [instanceForm, refreshVehicleHierarchy]);

  const renderedScopeSummary = (() => {
    if (scopeKind === "fleet") return selectedFleet?.name ?? "Choose a fleet";
    if (scopeKind === "vehicle") return selectedVehicle?.name ?? "Choose a vehicle";
    if (scopeKind === "vehicle_instance") {
      return instanceOptions.find((instance) => instance.id === selectedVehicleInstanceId)?.name ?? "Choose an instance";
    }
    return "Applies to your base protocol set";
  })();

  return (
    <AnalysisShell
      active="databases"
      capture={
        session
          ? {
              fileName: session.capture.fileName,
              fileSize: session.capture.fileSize,
              totalMessages: session.page.totalMatchingMessages ?? session.capture.totalMessageCount,
            }
          : null
      }
      onOpenDataSelect={() => navigate("/messages/data-select")}
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden px-6 py-6">
        <div className="mb-6 grid gap-4 xl:grid-cols-[0.9fr_0.9fr_1.2fr]">
          <div className="rounded-[24px] border border-border bg-background/30 p-5">
            <div className="flex items-center gap-3">
              <div className="rounded-2xl bg-primary/12 p-3 text-primary">
                <Database className="h-5 w-5" />
              </div>
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                  Decode Runtime
                </div>
                <div className="mt-1 text-sm font-medium text-foreground">Scoped decode overlays are live</div>
              </div>
            </div>
            <div className="mt-4 text-[12px] leading-5 text-muted-foreground">
              Persist DBC, VSDB, and ANDF files directly to the server and apply them at user, fleet, vehicle, or instance scope.
            </div>
          </div>

          <div className="rounded-[24px] border border-border bg-background/30 p-5">
            <div className="flex items-center gap-3">
              <div className="rounded-2xl bg-primary/12 p-3 text-primary">
                <FileCode2 className="h-5 w-5" />
              </div>
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                  ANDF Studio
                </div>
                <div className="mt-1 text-sm font-medium text-foreground">Vehicle context is now first-class</div>
              </div>
            </div>
            <div className="mt-4 text-[12px] leading-5 text-muted-foreground">
              Model fleets, engineering vehicles, and one-off prototypes so decode overlays follow the exact hardware and software under development.
            </div>
          </div>

          <div className="rounded-[24px] border border-border bg-background/30 p-5">
            <div className="flex items-center gap-3">
              <div className="rounded-2xl bg-primary/12 p-3 text-primary">
                <Sparkles className="h-5 w-5" />
              </div>
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                  Hook Workflow
                </div>
                <div className="mt-1 text-sm font-medium text-foreground">Baseline plus override workflow</div>
              </div>
            </div>
            <div className="mt-4 text-[12px] leading-5 text-muted-foreground">
              Keep baseline protocols at fleet or vehicle level, then layer instance-specific overrides when a single mule or bench rig diverges during active OEM development.
            </div>
          </div>
        </div>

        <div className="grid min-h-0 flex-1 gap-6 xl:grid-cols-[0.95fr_1.05fr]">
          <div className="min-h-0 rounded-[24px] border border-border bg-background/30 p-5">
            <Tabs value={studioTab} onValueChange={setStudioTab} className="flex h-full min-h-0 flex-col gap-0">
              <div className="mb-5 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Persisted Protocols
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    Choose a scope, upload a compiled database, or author ANDF directly in the studio.
                  </div>
                </div>
                <TabsList className="h-10 rounded-xl bg-background/60 p-1">
                  <TabsTrigger value="dbc" className="gap-2 px-4 text-[12px]">DBC / VSDB</TabsTrigger>
                  <TabsTrigger value="andf" className="gap-2 px-4 text-[12px]">ANDF</TabsTrigger>
                </TabsList>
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
                      <option value="vehicle_instance">Vehicle instance</option>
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
                      <label className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Vehicle Instance</label>
                      <select
                        value={selectedVehicleInstanceId}
                        onChange={(event) => setSelectedVehicleInstanceId(event.target.value)}
                        className="mt-2 h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                      >
                        <option value="">Select instance</option>
                        {instanceOptions.map((instance) => (
                          <option key={instance.id} value={instance.id}>{instance.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : null}
                </div>
              </div>

              <TabsContent value="dbc" className="min-h-0 flex-1 data-[state=inactive]:hidden">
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
                    ) : databases.length > 0 ? (
                      <div className="space-y-2">
                        {databases.map((database) => (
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

              <TabsContent value="andf" className="min-h-0 flex-1 data-[state=inactive]:hidden">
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
              </TabsContent>

              <div className="mt-5 min-h-0 rounded-2xl border border-border bg-card/35 p-4">
                <div className="mb-3 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                      Persisted Protocol Set
                    </div>
                    <div className="mt-1 text-[12px] text-muted-foreground">
                      Visible overlays are stored server-side and applied automatically during decode.
                    </div>
                  </div>
                  <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refreshDatabases()} disabled={databasesPending}>
                    {databasesPending ? "Refreshing…" : "Refresh"}
                  </Button>
                </div>

                {databasesPending ? (
                  <div className="text-[12px] text-muted-foreground">Loading protocols…</div>
                ) : databases.length > 0 ? (
                  <div className="space-y-2">
                    {databases.map((database) => (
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
                    No persisted protocol overlays yet.
                  </div>
                )}
              </div>
            </Tabs>
          </div>

          <div className="grid min-h-0 gap-6 xl:grid-rows-[0.9fr_1.1fr]">
            <div className="min-h-0 rounded-[24px] border border-border bg-background/30 p-5">
              <div className="mb-4 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Vehicle Hierarchy
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    Organize fleets, vehicles, and specific development instances before attaching protocol overlays.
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

              <div className="grid gap-4 lg:grid-cols-3">
                <div className="rounded-2xl border border-border bg-card/35 p-4">
                  <div className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">New Fleet</div>
                  <div className="mt-3 space-y-3">
                    <input value={fleetForm.name} onChange={(event) => setFleetForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Fleet name" />
                    <input value={fleetForm.slug} onChange={(event) => setFleetForm((current) => ({ ...current, slug: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="fleet-slug" />
                    <textarea value={fleetForm.description} onChange={(event) => setFleetForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                    <Button type="button" className="w-full gap-2" disabled={fleetSaving} onClick={() => void submitFleet()}>
                      <Plus className="h-4 w-4" />
                      {fleetSaving ? "Creating…" : "Create Fleet"}
                    </Button>
                  </div>
                </div>

                <div className="rounded-2xl border border-border bg-card/35 p-4">
                  <div className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">New Vehicle</div>
                  <div className="mt-3 space-y-3">
                    <select value={vehicleForm.fleetId} onChange={(event) => setVehicleForm((current) => ({ ...current, fleetId: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40">
                      <option value="">Select fleet</option>
                      {fleets.map((fleet) => <option key={fleet.id} value={fleet.id}>{fleet.name}</option>)}
                    </select>
                    <input value={vehicleForm.name} onChange={(event) => setVehicleForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Vehicle name" />
                    <input value={vehicleForm.slug} onChange={(event) => setVehicleForm((current) => ({ ...current, slug: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="vehicle-slug" />
                    <textarea value={vehicleForm.description} onChange={(event) => setVehicleForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                    <Button type="button" className="w-full gap-2" disabled={vehicleSaving} onClick={() => void submitVehicle()}>
                      <Plus className="h-4 w-4" />
                      {vehicleSaving ? "Creating…" : "Create Vehicle"}
                    </Button>
                  </div>
                </div>

                <div className="rounded-2xl border border-border bg-card/35 p-4">
                  <div className="text-[11px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">New Instance</div>
                  <div className="mt-3 space-y-3">
                    <select value={instanceForm.vehicleId} onChange={(event) => setInstanceForm((current) => ({ ...current, vehicleId: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40">
                      <option value="">Select vehicle</option>
                      {fleets.flatMap((fleet) => fleet.vehicles).map((vehicle: VehicleRecord) => <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>)}
                    </select>
                    <input value={instanceForm.name} onChange={(event) => setInstanceForm((current) => ({ ...current, name: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="Instance display name" />
                    <input value={instanceForm.instanceKey} onChange={(event) => setInstanceForm((current) => ({ ...current, instanceKey: event.target.value }))} className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40" placeholder="instance-key" />
                    <textarea value={instanceForm.description} onChange={(event) => setInstanceForm((current) => ({ ...current, description: event.target.value }))} className="min-h-24 w-full rounded-2xl border border-border bg-background/70 px-3 py-3 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40" placeholder="Description" />
                    <Button type="button" className="w-full gap-2" disabled={instanceSaving} onClick={() => void submitInstance()}>
                      <Plus className="h-4 w-4" />
                      {instanceSaving ? "Creating…" : "Create Instance"}
                    </Button>
                  </div>
                </div>
              </div>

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
                                : "No instance overrides yet"}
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

            <div className="min-h-0 rounded-[24px] border border-border bg-background/30 p-5">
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
          </div>
        </div>
      </div>
      </section>
    </AnalysisShell>
  );
}