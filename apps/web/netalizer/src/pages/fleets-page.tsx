import {
  Activity,
  CarFront,
  ChevronDown,
  ChevronRight,
  FolderOpen,
  Plus,
  RefreshCw,
  UploadCloud,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { DevicesList } from "@/features/devices/components/devices-list";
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
import {
  createFleet,
  createVehicle,
  fetchCaptureMessages,
  listCaptures,
  listPlatformVersions,
  listVehicleContext,
  loadCaptureSession,
  saveCaptureSession,
  uploadCapture,
} from "@/features/analysis/lib/parser-client";
import type {
  CaptureRecord,
  CreateFleetInput,
  CreateVehicleInput,
  FleetRecord,
  PlatformRecord,
  PlatformVersionRecord,
  VehicleRecord,
} from "@/features/analysis/types/analysis";

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";

const DEFAULT_FLEET_FORM: CreateFleetInput = { name: "", slug: "", description: "" };
const DEFAULT_VEHICLE_FORM: CreateVehicleInput = {
  fleetId: "",
  platformId: "",
  platformVersionId: "",
  name: "",
  slug: "",
  description: "",
};

function slugify(value: string) {
  return value
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

type Selection =
  | { kind: "none" }
  | { kind: "fleet"; fleetId: string }
  | { kind: "vehicle"; fleetId: string; vehicleId: string }
  | { kind: "capture"; fleetId: string; vehicleId: string; captureId: string };

type TextProps = {
  value: string | null | undefined;
  onValue: (next: string) => void;
  placeholder?: string;
};

function TextInput({ value, onValue, placeholder }: TextProps) {
  return (
    <input
      value={value ?? ""}
      onChange={(e) => onValue(e.target.value)}
      placeholder={placeholder}
      className={inputClass}
    />
  );
}

function TextArea({ value, onValue, placeholder }: TextProps) {
  return (
    <textarea
      value={value ?? ""}
      onChange={(e) => onValue(e.target.value)}
      placeholder={placeholder}
      className={textareaClass}
    />
  );
}

function Select({
  value,
  onValue,
  options,
  placeholder,
}: {
  value: string;
  onValue: (next: string) => void;
  options: { value: string; label: string }[];
  placeholder?: string;
}) {
  return (
    <select
      value={value}
      onChange={(e) => onValue(e.target.value)}
      className={inputClass}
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

export default function FleetsPage() {
  const navigate = useNavigate();
  const session = loadCaptureSession();

  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [platforms, setPlatforms] = useState<PlatformRecord[]>([]);
  const [captures, setCaptures] = useState<CaptureRecord[]>([]);
  const [contextPending, setContextPending] = useState(false);
  const [capturesPending, setCapturesPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [selection, setSelection] = useState<Selection>({ kind: "none" });
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});

  const [fleetDialogOpen, setFleetDialogOpen] = useState(false);
  const [fleetForm, setFleetForm] = useState<CreateFleetInput>(DEFAULT_FLEET_FORM);
  const [fleetSaving, setFleetSaving] = useState(false);

  const [vehicleDialogOpen, setVehicleDialogOpen] = useState(false);
  const [vehicleForm, setVehicleForm] = useState<CreateVehicleInput>(DEFAULT_VEHICLE_FORM);
  const [vehicleSaving, setVehicleSaving] = useState(false);
  const [versionsByPlatform, setVersionsByPlatform] = useState<
    Record<string, PlatformVersionRecord[]>
  >({});

  const ensurePlatformVersions = useCallback(
    async (platformId: string) => {
      if (!platformId) return [] as PlatformVersionRecord[];
      const existing = versionsByPlatform[platformId];
      if (existing) return existing;
      try {
        const list = await listPlatformVersions(platformId);
        setVersionsByPlatform((prev) => ({ ...prev, [platformId]: list }));
        return list;
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to load versions");
        return [] as PlatformVersionRecord[];
      }
    },
    [versionsByPlatform],
  );

  const [captureLoading, setCaptureLoading] = useState(false);
  const [openingCaptureId, setOpeningCaptureId] = useState<string | null>(null);
  const captureInputRef = useRef<HTMLInputElement>(null);

  const refreshHierarchy = useCallback(async () => {
    setContextPending(true);
    setError(null);
    try {
      const ctx = await listVehicleContext();
      setFleets(ctx.fleets);
      setPlatforms(ctx.platforms);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load fleet hierarchy");
    } finally {
      setContextPending(false);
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

  useEffect(() => {
    void refreshHierarchy();
    void refreshCaptures();
  }, [refreshHierarchy, refreshCaptures]);

  // Auto-expand the first fleet on first load.
  useEffect(() => {
    if (fleets.length === 0) return;
    setExpanded((prev) => {
      if (Object.keys(prev).length > 0) return prev;
      return { [`fleet:${fleets[0].id}`]: true };
    });
  }, [fleets]);

  const capturesByVehicle = useMemo(() => {
    const map = new Map<string, CaptureRecord[]>();
    for (const capture of captures) {
      if (!capture.vehicleId) continue;
      const list = map.get(capture.vehicleId) ?? [];
      list.push(capture);
      map.set(capture.vehicleId, list);
    }
    for (const list of map.values()) {
      list.sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
    }
    return map;
  }, [captures]);

  const selectedFleet: FleetRecord | null = useMemo(() => {
    if (selection.kind === "none") return null;
    return fleets.find((f) => f.id === selection.fleetId) ?? null;
  }, [fleets, selection]);

  const selectedVehicle: VehicleRecord | null = useMemo(() => {
    if (
      selection.kind !== "vehicle" &&
      selection.kind !== "capture"
    ) {
      return null;
    }
    return (
      selectedFleet?.vehicles.find((v) => v.id === selection.vehicleId) ?? null
    );
  }, [selectedFleet, selection]);

  const selectedCapture: CaptureRecord | null = useMemo(() => {
    if (selection.kind !== "capture") return null;
    return captures.find((c) => c.id === selection.captureId) ?? null;
  }, [captures, selection]);

  // Load versions for the platform whenever the vehicle dialog references a new platform.
  useEffect(() => {
    if (!vehicleDialogOpen || !vehicleForm.platformId) return;
    void ensurePlatformVersions(vehicleForm.platformId);
  }, [ensurePlatformVersions, vehicleDialogOpen, vehicleForm.platformId]);

  // Load versions for the selected vehicle's platform so we can display its version label.
  useEffect(() => {
    if (!selectedVehicle?.platformId) return;
    void ensurePlatformVersions(selectedVehicle.platformId);
  }, [ensurePlatformVersions, selectedVehicle?.platformId]);

  const selectionSummary = useMemo(() => {
    switch (selection.kind) {
      case "capture":
        return selectedCapture
          ? `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle?.name ?? "Vehicle"} / ${selectedCapture.fileName}`
          : "Capture";
      case "vehicle":
        return `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle?.name ?? "Vehicle"}`;
      case "fleet":
        return selectedFleet?.name ?? "Fleet";
      default:
        return "Fleet workspace";
    }
  }, [selection, selectedFleet, selectedVehicle, selectedCapture]);

  const toggle = (key: string) => {
    setExpanded((prev) => ({ ...prev, [key]: !prev[key] }));
  };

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
      setNotice("Fleet created.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create fleet");
    } finally {
      setFleetSaving(false);
    }
  }, [fleetForm, refreshHierarchy]);

  const submitVehicle = useCallback(async () => {
    if (!vehicleForm.fleetId || !vehicleForm.platformId || !vehicleForm.name.trim()) {
      setError("Fleet, platform, and vehicle name are required.");
      return;
    }
    setVehicleSaving(true);
    setError(null);
    try {
      await createVehicle({
        ...vehicleForm,
        name: vehicleForm.name.trim(),
        slug: (vehicleForm.slug?.trim() || slugify(vehicleForm.name)) as string,
        platformVersionId: vehicleForm.platformVersionId || null,
      });
      setVehicleForm((c) => ({
        ...DEFAULT_VEHICLE_FORM,
        fleetId: c.fleetId,
        platformId: c.platformId,
      }));
      setVehicleDialogOpen(false);
      setExpanded((prev) => ({ ...prev, [`fleet:${vehicleForm.fleetId}`]: true }));
      await refreshHierarchy();
      setNotice("Vehicle created.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create vehicle");
    } finally {
      setVehicleSaving(false);
    }
  }, [refreshHierarchy, vehicleForm]);

  const uploadCaptureFile = useCallback(
    async (file: File, vehicleId: string) => {
      setCaptureLoading(true);
      setError(null);
      try {
        await uploadCapture(file, { vehicleId });
        await refreshCaptures();
        setExpanded((prev) => ({ ...prev, [`vehicle:${vehicleId}`]: true }));
        setNotice(`Uploaded ${file.name}`);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to upload capture");
      } finally {
        setCaptureLoading(false);
      }
    },
    [refreshCaptures],
  );

  const openCapture = useCallback(
    async (capture: CaptureRecord) => {
      setOpeningCaptureId(capture.id);
      setError(null);
      try {
        const page = await fetchCaptureMessages(capture.id, { offset: 0, limit: 100 });
        saveCaptureSession({ capture, page });
        navigate("/messages");
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to open capture");
      } finally {
        setOpeningCaptureId(null);
      }
    },
    [navigate],
  );

  const refreshing = contextPending || capturesPending;

  return (
    <AnalysisShell
      active="fleets"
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
      onOpenDataSelect={() => navigate("/messages/data-select")}
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
          <div className="min-w-0">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Fleet Workspace
            </div>
            <div className="truncate text-[12px] font-medium text-foreground">
              Fleets, vehicles &amp; captures
              <span className="ml-2 font-normal text-muted-foreground">
                {selectionSummary}
              </span>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => {
                setFleetForm(DEFAULT_FLEET_FORM);
                setFleetDialogOpen(true);
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              New fleet
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => {
                setVehicleForm({
                  ...DEFAULT_VEHICLE_FORM,
                  fleetId:
                    selection.kind === "fleet" ||
                    selection.kind === "vehicle" ||
                    selection.kind === "capture"
                      ? selection.fleetId
                      : fleets[0]?.id ?? "",
                  platformId: platforms[0]?.id ?? "",
                });
                setVehicleDialogOpen(true);
              }}
              disabled={fleets.length === 0 || platforms.length === 0}
            >
              <Plus className="h-3.5 w-3.5" />
              New vehicle
            </Button>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => {
                void refreshHierarchy();
                void refreshCaptures();
              }}
              disabled={refreshing}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              {refreshing ? "Refreshing…" : "Refresh"}
            </Button>
          </div>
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

        <div className="grid h-full min-h-0 flex-1 grid-cols-[320px_1fr] overflow-hidden">
          {/* Left: tree */}
          <div className="flex min-h-0 flex-col overflow-y-auto border-r border-border">
            <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-3 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              <span>Hierarchy</span>
              <span className="tabular-nums">
                {fleets.length} fleet{fleets.length === 1 ? "" : "s"}
              </span>
            </div>
            {fleets.length === 0 ? (
              <div className="px-3 py-6 text-[11px] text-muted-foreground">
                {contextPending ? "Loading…" : "No fleets yet."}
              </div>
            ) : (
              <ul className="py-1">
                {fleets.map((fleet) => {
                  const fleetKey = `fleet:${fleet.id}`;
                  const isFleetExpanded = expanded[fleetKey] ?? false;
                  const isFleetSelected =
                    selection.kind !== "none" &&
                    selection.fleetId === fleet.id &&
                    selection.kind === "fleet";
                  return (
                    <li key={fleet.id}>
                      <div
                        className={`flex items-center gap-1 px-1 ${
                          isFleetSelected ? "bg-primary/10" : ""
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => toggle(fleetKey)}
                          className="flex h-6 w-5 shrink-0 items-center justify-center text-muted-foreground hover:text-foreground"
                          aria-label={isFleetExpanded ? "Collapse" : "Expand"}
                        >
                          {isFleetExpanded ? (
                            <ChevronDown className="h-3 w-3" />
                          ) : (
                            <ChevronRight className="h-3 w-3" />
                          )}
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            setSelection({ kind: "fleet", fleetId: fleet.id })
                          }
                          className="flex min-w-0 flex-1 items-center gap-2 py-1 text-left"
                        >
                          <FolderOpen className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                          <span className="truncate text-[12px] font-medium text-foreground">
                            {fleet.name}
                          </span>
                          <span className="ml-auto text-[10px] text-muted-foreground tabular-nums">
                            {fleet.vehicles.length}
                          </span>
                        </button>
                      </div>
                      {isFleetExpanded ? (
                        <ul className="ml-5 border-l border-border/60">
                          {fleet.vehicles.length === 0 ? (
                            <li className="px-3 py-1 text-[11px] text-muted-foreground">
                              No vehicles
                            </li>
                          ) : (
                            fleet.vehicles.map((vehicle) => {
                              const vehicleKey = `vehicle:${vehicle.id}`;
                              const isVehicleExpanded =
                                expanded[vehicleKey] ?? false;
                              const isVehicleSelected =
                                selection.kind === "vehicle" &&
                                selection.vehicleId === vehicle.id;
                              const vehicleCaptures =
                                capturesByVehicle.get(vehicle.id) ?? [];
                              return (
                                <li key={vehicle.id}>
                                  <div
                                    className={`flex items-center gap-1 px-1 ${
                                      isVehicleSelected ? "bg-primary/10" : ""
                                    }`}
                                  >
                                    <button
                                      type="button"
                                      onClick={() => toggle(vehicleKey)}
                                      className="flex h-6 w-5 shrink-0 items-center justify-center text-muted-foreground hover:text-foreground"
                                      aria-label={
                                        isVehicleExpanded ? "Collapse" : "Expand"
                                      }
                                    >
                                      {isVehicleExpanded ? (
                                        <ChevronDown className="h-3 w-3" />
                                      ) : (
                                        <ChevronRight className="h-3 w-3" />
                                      )}
                                    </button>
                                    <button
                                      type="button"
                                      onClick={() =>
                                        setSelection({
                                          kind: "vehicle",
                                          fleetId: fleet.id,
                                          vehicleId: vehicle.id,
                                        })
                                      }
                                      className="flex min-w-0 flex-1 items-center gap-2 py-1 text-left"
                                    >
                                      <CarFront className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                                      <span className="truncate text-[12px] text-foreground">
                                        {vehicle.name}
                                      </span>
                                      <span className="ml-auto text-[10px] text-muted-foreground tabular-nums">
                                        {vehicleCaptures.length}
                                      </span>
                                    </button>
                                  </div>
                                  {isVehicleExpanded ? (
                                    <ul className="ml-5 border-l border-border/60">
                                      {vehicleCaptures.length === 0 ? (
                                        <li className="px-3 py-1 text-[11px] text-muted-foreground">
                                          {capturesPending
                                            ? "Loading…"
                                            : "No captures"}
                                        </li>
                                      ) : (
                                        vehicleCaptures.map((capture) => {
                                          const isCaptureSelected =
                                            selection.kind === "capture" &&
                                            selection.captureId === capture.id;
                                          return (
                                            <li key={capture.id}>
                                              <button
                                                type="button"
                                                onClick={() =>
                                                  setSelection({
                                                    kind: "capture",
                                                    fleetId: fleet.id,
                                                    vehicleId: vehicle.id,
                                                    captureId: capture.id,
                                                  })
                                                }
                                                className={`flex w-full items-center gap-2 px-2 py-1 text-left ${
                                                  isCaptureSelected
                                                    ? "bg-primary/10"
                                                    : ""
                                                }`}
                                              >
                                                <Activity className="h-3 w-3 shrink-0 text-muted-foreground" />
                                                <span className="truncate text-[11px] text-foreground">
                                                  {capture.fileName}
                                                </span>
                                              </button>
                                            </li>
                                          );
                                        })
                                      )}
                                    </ul>
                                  ) : null}
                                </li>
                              );
                            })
                          )}
                        </ul>
                      ) : null}
                    </li>
                  );
                })}
              </ul>
            )}
          </div>

          {/* Right: detail */}
          <div className="flex min-h-0 flex-col overflow-hidden">
            {selection.kind === "none" ? (
              <EmptyDetail />
            ) : selection.kind === "fleet" && selectedFleet ? (
              <FleetDetail
                fleet={selectedFleet}
                platforms={platforms}
                onAddVehicle={() => {
                  setVehicleForm({
                    ...DEFAULT_VEHICLE_FORM,
                    fleetId: selectedFleet.id,
                    platformId: platforms[0]?.id ?? "",
                  });
                  setVehicleDialogOpen(true);
                }}
                onSelectVehicle={(vehicleId) =>
                  setSelection({
                    kind: "vehicle",
                    fleetId: selectedFleet.id,
                    vehicleId,
                  })
                }
              />
            ) : (selection.kind === "vehicle" || selection.kind === "capture") &&
              selectedFleet &&
              selectedVehicle ? (
              <VehicleDetail
                fleet={selectedFleet}
                vehicle={selectedVehicle}
                platform={
                  platforms.find((p) => p.id === selectedVehicle.platformId) ?? null
                }
                platformVersion={
                  selectedVehicle.platformVersionId
                    ? (versionsByPlatform[selectedVehicle.platformId]?.find(
                        (v) => v.id === selectedVehicle.platformVersionId,
                      ) ?? null)
                    : null
                }
                captures={capturesByVehicle.get(selectedVehicle.id) ?? []}
                capturesPending={capturesPending}
                captureLoading={captureLoading}
                openingCaptureId={openingCaptureId}
                selectedCaptureId={
                  selection.kind === "capture" ? selection.captureId : null
                }
                onSelectCapture={(captureId) =>
                  setSelection({
                    kind: "capture",
                    fleetId: selectedFleet.id,
                    vehicleId: selectedVehicle.id,
                    captureId,
                  })
                }
                onUpload={() => captureInputRef.current?.click()}
                onOpen={openCapture}
              />
            ) : null}
          </div>
        </div>

        <input
          ref={captureInputRef}
          type="file"
          accept=".pcap,.pcapng,.blf,.asc,.mf4,.csv,.parquet"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            const vehicleId =
              selection.kind === "vehicle" || selection.kind === "capture"
                ? selection.vehicleId
                : null;
            if (file && vehicleId) void uploadCaptureFile(file, vehicleId);
            e.target.value = "";
          }}
        />
      </section>

      {/* New fleet dialog */}
      <Dialog open={fleetDialogOpen} onOpenChange={setFleetDialogOpen}>
        <DialogPopup>
          <DialogHeader>
            <DialogTitle>New fleet</DialogTitle>
            <DialogDescription>
              Group vehicles for shared captures and permissions.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <TextInput
              value={fleetForm.name}
              onValue={(name) =>
                setFleetForm((c) => ({
                  ...c,
                  name,
                  slug:
                    !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
                }))
              }
              placeholder="Fleet name"
            />
            <TextInput
              value={fleetForm.slug}
              onValue={(v) => setFleetForm((c) => ({ ...c, slug: v }))}
              placeholder="fleet-slug"
            />
            <TextArea
              value={fleetForm.description}
              onValue={(v) => setFleetForm((c) => ({ ...c, description: v }))}
              placeholder="Description (optional)"
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setFleetDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              className="gap-2"
              disabled={fleetSaving}
              onClick={() => void submitFleet()}
            >
              <Plus className="h-4 w-4" />
              {fleetSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>

      {/* New vehicle dialog */}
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
              value={vehicleForm.platformId}
              onValue={(v) =>
                setVehicleForm((c) => ({
                  ...c,
                  platformId: v,
                  platformVersionId: "",
                }))
              }
              placeholder="Select platform"
              options={platforms.map((p) => ({ value: p.id, label: p.name }))}
            />
            <Select
              value={vehicleForm.platformVersionId ?? ""}
              onValue={(v) =>
                setVehicleForm((c) => ({ ...c, platformVersionId: v }))
              }
              placeholder={
                vehicleForm.platformId
                  ? "Latest version (auto)"
                  : "Select a platform first"
              }
              options={(versionsByPlatform[vehicleForm.platformId] ?? []).map(
                (ver) => ({
                  value: ver.id,
                  label: `v${ver.versionNumber}${
                    ver.label ? ` · ${ver.label}` : ""
                  }`,
                }),
              )}
            />
            <TextInput
              value={vehicleForm.name}
              onValue={(name) =>
                setVehicleForm((c) => ({
                  ...c,
                  name,
                  slug:
                    !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
                }))
              }
              placeholder="Vehicle name"
            />
            <TextInput
              value={vehicleForm.slug}
              onValue={(v) => setVehicleForm((c) => ({ ...c, slug: v }))}
              placeholder="vehicle-slug"
            />
            <TextArea
              value={vehicleForm.description}
              onValue={(v) => setVehicleForm((c) => ({ ...c, description: v }))}
              placeholder="Description (optional)"
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setVehicleDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              className="gap-2"
              disabled={vehicleSaving}
              onClick={() => void submitVehicle()}
            >
              <Plus className="h-4 w-4" />
              {vehicleSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>
    </AnalysisShell>
  );
}

function EmptyDetail() {
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center px-6 py-10 text-center text-[12px] text-muted-foreground">
      Select a fleet, vehicle, or capture from the tree to view details.
    </div>
  );
}

function FleetDetail({
  fleet,
  platforms,
  onAddVehicle,
  onSelectVehicle,
}: {
  fleet: FleetRecord;
  platforms: PlatformRecord[];
  onAddVehicle: () => void;
  onSelectVehicle: (vehicleId: string) => void;
}) {
  return (
    <div className="flex min-h-0 flex-col overflow-y-auto">
      <div className="border-b border-border px-4 py-3">
        <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
          Fleet
        </div>
        <div className="mt-0.5 truncate text-[14px] font-semibold text-foreground">
          {fleet.name}
        </div>
        <div className="mt-1 text-[11px] text-muted-foreground">
          {fleet.slug}
          {fleet.description ? ` · ${fleet.description}` : ""}
        </div>
      </div>
      <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <span>Vehicles</span>
        <div className="flex items-center gap-2">
          <span className="tabular-nums">{fleet.vehicles.length}</span>
          <Button
            size="sm"
            variant="outline"
            className="h-6 gap-1 text-[10px]"
            onClick={onAddVehicle}
          >
            <Plus className="h-3 w-3" />
            Add
          </Button>
        </div>
      </div>
      {fleet.vehicles.length === 0 ? (
        <div className="px-4 py-6 text-[11px] text-muted-foreground">
          No vehicles in this fleet yet.
        </div>
      ) : (
        fleet.vehicles.map((vehicle) => {
          const platformName =
            platforms.find((p) => p.id === vehicle.platformId)?.name ?? "—";
          return (
            <button
              key={vehicle.id}
              type="button"
              onClick={() => onSelectVehicle(vehicle.id)}
              className="flex items-center justify-between gap-4 border-b border-border px-4 py-2 text-left last:border-b-0 hover:bg-accent/20"
            >
              <div className="min-w-0">
                <div className="truncate text-[12px] font-medium text-foreground">
                  {vehicle.name}
                </div>
                <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                  {platformName}
                  {vehicle.description ? ` · ${vehicle.description}` : ""}
                </div>
              </div>
              <ChevronRight className="h-3 w-3 shrink-0 text-muted-foreground" />
            </button>
          );
        })
      )}
    </div>
  );
}

function VehicleDetail({
  fleet,
  vehicle,
  platform,
  platformVersion,
  captures,
  capturesPending,
  captureLoading,
  openingCaptureId,
  selectedCaptureId,
  onSelectCapture,
  onUpload,
  onOpen,
}: {
  fleet: FleetRecord;
  vehicle: VehicleRecord;
  platform: PlatformRecord | null;
  platformVersion: PlatformVersionRecord | null;
  captures: CaptureRecord[];
  capturesPending: boolean;
  captureLoading: boolean;
  openingCaptureId: string | null;
  selectedCaptureId: string | null;
  onSelectCapture: (captureId: string) => void;
  onUpload: () => void;
  onOpen: (capture: CaptureRecord) => Promise<void>;
}) {
  return (
    <div className="flex min-h-0 flex-col overflow-y-auto">
      <div className="border-b border-border px-4 py-3">
        <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
          Vehicle
        </div>
        <div className="mt-0.5 truncate text-[14px] font-semibold text-foreground">
          {vehicle.name}
        </div>
        <div className="mt-1 grid grid-cols-2 gap-x-4 gap-y-1 text-[11px] text-muted-foreground">
          <div>
            <span className="font-semibold text-foreground/70">Fleet:</span>{" "}
            {fleet.name}
          </div>
          <div>
            <span className="font-semibold text-foreground/70">Platform:</span>{" "}
            {platform?.name ?? "—"}
          </div>
          <div>
            <span className="font-semibold text-foreground/70">Version:</span>{" "}
            {platformVersion
              ? `v${platformVersion.versionNumber}${
                  platformVersion.label ? ` · ${platformVersion.label}` : ""
                }`
              : vehicle.platformVersionId
                ? "Loading…"
                : "Latest"}
          </div>
          <div className="col-span-2">
            <span className="font-semibold text-foreground/70">Slug:</span>{" "}
            {vehicle.slug}
          </div>
          {vehicle.description ? (
            <div className="col-span-2">
              <span className="font-semibold text-foreground/70">Notes:</span>{" "}
              {vehicle.description}
            </div>
          ) : null}
        </div>
      </div>

      <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <span>Captures</span>
        <div className="flex items-center gap-2">
          <span className="tabular-nums">{captures.length}</span>
          <Button
            size="sm"
            variant="outline"
            className="h-6 gap-1 text-[10px]"
            onClick={onUpload}
            disabled={captureLoading}
          >
            <UploadCloud className="h-3 w-3" />
            {captureLoading ? "Uploading…" : "Upload"}
          </Button>
        </div>
      </div>

      {captures.length === 0 ? (
        <div className="px-4 py-6 text-[11px] text-muted-foreground">
          {capturesPending ? "Loading…" : "No captures uploaded for this vehicle yet."}
        </div>
      ) : (
        captures.map((capture) => {
          const isSelected = selectedCaptureId === capture.id;
          return (
            <div
              key={capture.id}
              className={`flex items-center justify-between gap-4 border-b border-border last:border-b-0 hover:bg-accent/20 ${
                isSelected ? "bg-primary/10" : ""
              }`}
            >
              <button
                type="button"
                onClick={() => onSelectCapture(capture.id)}
                className="flex min-w-0 flex-1 items-center gap-2 px-4 py-2 text-left"
              >
                <Activity className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-[12px] font-medium text-foreground">
                      {capture.fileName}
                    </span>
                    <span
                      className={`shrink-0 rounded px-1.5 py-0.5 text-[9px] font-semibold uppercase tracking-wide ${
                        capture.captureKind === "signal"
                          ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                          : "bg-sky-500/15 text-sky-600 dark:text-sky-400"
                      }`}
                    >
                      {capture.captureKind}
                    </span>
                  </div>
                  <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                    {formatBytes(capture.fileSize)} ·{" "}
                    {new Date(capture.uploadedAt).toLocaleString()}
                    {typeof capture.totalMessageCount === "number"
                      ? ` · ${capture.totalMessageCount} messages`
                      : ""}
                  </div>
                </div>
              </button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="mr-3 h-7 px-3 text-[11px]"
                disabled={openingCaptureId === capture.id}
                onClick={() => void onOpen(capture)}
              >
                {openingCaptureId === capture.id ? "Opening…" : "Open"}
              </Button>
            </div>
          );
        })
      )}

      <div className="mt-4 border-t border-border">
        <DevicesList vehicleId={vehicle.id} title="Devices on this vehicle" />
      </div>
    </div>
  );
}
