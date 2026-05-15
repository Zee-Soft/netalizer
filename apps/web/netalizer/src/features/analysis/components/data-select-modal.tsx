import { CarFront, FileArchive, Radio, Trash2, UploadCloud } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Dialog,
  DialogBody,
  DialogDescription,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import {
  deleteCapture,
  fetchCaptureMessages,
  listCaptures,
  listVehicleContext,
  uploadCapture,
} from "@/features/analysis/lib/parser-client";
import type {
  CaptureRecord,
  CaptureSession,
  FleetRecord,
  PlatformRecord,
} from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

const ALL_VEHICLES = "__all__" as const;
const UNASSIGNED = "__unassigned__" as const;

type SourceKind = "capture" | "upload" | "live";

type DataSelectModalProps = {
  open: boolean;
  mode: "messages" | "signals";
  currentCaptureId?: string | null;
  /** When set, locks the vehicle picker to this vehicle (e.g. fleet-page row uploads). */
  lockedVehicleId?: string | null;
  onOpenChange: (open: boolean) => void;
  onSelectSession: (session: CaptureSession) => void;
  onCaptureDeleted?: (captureId: string) => void;
};

export function DataSelectModal({
  open,
  mode,
  currentCaptureId,
  lockedVehicleId,
  onOpenChange,
  onSelectSession,
  onCaptureDeleted,
}: DataSelectModalProps) {
  const captureInputRef = useRef<HTMLInputElement>(null);
  const [draggingCapture, setDraggingCapture] = useState(false);
  const [captureLoading, setCaptureLoading] = useState(false);
  const [captureError, setCaptureError] = useState<string | null>(null);
  const [capturesPending, setCapturesPending] = useState(false);
  const [capturesError, setCapturesError] = useState<string | null>(null);
  const [deletePendingId, setDeletePendingId] = useState<string | null>(null);
  const [captures, setCaptures] = useState<CaptureRecord[]>([]);
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [_platforms, setPlatforms] = useState<PlatformRecord[]>([]);
  const [source, setSource] = useState<SourceKind>("capture");
  const [selectedFleetId, setSelectedFleetId] = useState("");
  const [selectedVehicleId, setSelectedVehicleId] = useState<string>(ALL_VEHICLES);

  const vehicleOptions = useMemo(() => {
    const fleet = fleets.find((item) => item.id === selectedFleetId);
    return fleet ? fleet.vehicles : fleets.flatMap((item) => item.vehicles);
  }, [fleets, selectedFleetId]);

  const selectedVehicle = useMemo(
    () =>
      selectedVehicleId === ALL_VEHICLES
        ? null
        : vehicleOptions.find((vehicle) => vehicle.id === selectedVehicleId) ?? null,
    [selectedVehicleId, vehicleOptions],
  );

  const refresh = useCallback(async () => {
    setCapturesPending(true);
    setCapturesError(null);
    try {
      const [captureList, context] = await Promise.all([
        listCaptures(),
        listVehicleContext().catch(() => ({
          fleets: [] as FleetRecord[],
          platforms: [] as PlatformRecord[],
        })),
      ]);
      setCaptures(captureList);
      setFleets(context.fleets);
      setPlatforms(context.platforms);
    } catch (caught) {
      setCapturesError(
        caught instanceof Error ? caught.message : "Unable to load captures",
      );
    } finally {
      setCapturesPending(false);
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    void refresh();
  }, [open, refresh]);

  // Hydrate the picker from `lockedVehicleId` once fleets are loaded.
  useEffect(() => {
    if (!lockedVehicleId || fleets.length === 0) return;
    const fleet = fleets.find((f) =>
      f.vehicles.some((v) => v.id === lockedVehicleId),
    );
    if (fleet) setSelectedFleetId(fleet.id);
    setSelectedVehicleId(lockedVehicleId);
  }, [lockedVehicleId, fleets]);

  const processCaptureFile = useCallback(
    async (file: File) => {
      setCaptureLoading(true);
      setCaptureError(null);
      try {
        // Uploads from the messages/signals workspace are persisted but
        // unassigned — no fleet/vehicle association is set at upload time.
        // Users can assign the capture to a vehicle afterwards from the
        // fleet view (TODO: surface that action on the captures list row).
        const session = await uploadCapture(file, {});
        onSelectSession(session);
      } catch (caught) {
        setCaptureError(
          caught instanceof Error ? caught.message : "Unable to upload capture",
        );
      } finally {
        setCaptureLoading(false);
      }
    },
    [onSelectSession],
  );

  const openCapture = useCallback(
    async (capture: CaptureRecord) => {
      setCaptureLoading(true);
      setCaptureError(null);
      try {
        const page = await fetchCaptureMessages(capture.id, {
          offset: 0,
          limit: 100,
        });
        onSelectSession({ capture, page });
      } catch (caught) {
        setCaptureError(
          caught instanceof Error ? caught.message : "Unable to open capture",
        );
      } finally {
        setCaptureLoading(false);
      }
    },
    [onSelectSession],
  );

  const removeCapture = useCallback(
    async (capture: CaptureRecord) => {
      setDeletePendingId(capture.id);
      setCapturesError(null);
      try {
        await deleteCapture(capture.id);
        setCaptures((current) => current.filter((item) => item.id !== capture.id));
        if (capture.id === currentCaptureId) {
          onCaptureDeleted?.(capture.id);
        }
      } catch (caught) {
        setCapturesError(
          caught instanceof Error ? caught.message : "Unable to delete capture",
        );
      } finally {
        setDeletePendingId(null);
      }
    },
    [currentCaptureId, onCaptureDeleted],
  );

  // Filter captures by the selected fleet/vehicle scope.
  const visibleCaptures = useMemo(() => {
    const sorted = captures
      .slice()
      .sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
    if (selectedVehicleId === UNASSIGNED) {
      return sorted.filter(
        (capture) => !capture.vehicleId && !capture.fleetId,
      );
    }
    if (selectedVehicleId !== ALL_VEHICLES) {
      return sorted.filter((capture) => capture.vehicleId === selectedVehicleId);
    }
    if (selectedFleetId) {
      return sorted.filter((capture) => capture.fleetId === selectedFleetId);
    }
    return sorted;
  }, [captures, selectedVehicleId, selectedFleetId]);

  const scopeLabel = useMemo(() => {
    if (selectedVehicleId === UNASSIGNED) return "Unassigned";
    if (selectedVehicle) {
      const fleetName =
        fleets.find((f) => f.id === selectedFleetId)?.name ??
        selectedVehicle.fleetName;
      return fleetName ? `${selectedVehicle.name} · ${fleetName}` : selectedVehicle.name;
    }
    if (selectedFleetId) {
      return fleets.find((f) => f.id === selectedFleetId)?.name ?? "Fleet";
    }
    return "All vehicles";
  }, [selectedVehicleId, selectedVehicle, selectedFleetId, fleets]);

  const modeLabel = mode === "messages" ? "Messages" : "Signals";

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup className="rounded-[24px]">
        <DialogHeader>
          <DialogTitle>Open data — {modeLabel}</DialogTitle>
          <DialogDescription>
            Pick a vehicle to load its captures, upload a new one, or stream
            live data when that connector lands.
          </DialogDescription>
        </DialogHeader>
        <DialogBody className="space-y-4">
          {/* Source switcher */}
          <div className="inline-flex items-center gap-1 rounded-full border border-border bg-background/40 p-1">
            <button
              type="button"
              onClick={() => setSource("capture")}
              className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-medium transition-colors ${
                source === "capture"
                  ? "bg-primary/15 text-primary"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              <FileArchive className="h-3.5 w-3.5" />
              Vehicle capture
            </button>
            <button
              type="button"
              onClick={() => setSource("upload")}
              className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-medium transition-colors ${
                source === "upload"
                  ? "bg-primary/15 text-primary"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              <UploadCloud className="h-3.5 w-3.5" />
              Upload new
            </button>
            <button
              type="button"
              disabled
              title="Live streaming will be available in a future release"
              className="inline-flex cursor-not-allowed items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-medium text-muted-foreground/60"
            >
              <Radio className="h-3.5 w-3.5" />
              Live
              <span className="ml-1 rounded-full border border-border bg-background/60 px-1.5 py-0.5 text-[9px] uppercase tracking-[0.14em]">
                Soon
              </span>
            </button>
          </div>

          {/* Vehicle scope picker — only used to filter the captures list. */}
          {source === "capture" ? (
            <div className="rounded-2xl border border-border bg-background/35 p-4">
              <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                <CarFront className="h-3.5 w-3.5" />
                Vehicle scope
              </div>
              <div className="mt-3 grid gap-3 sm:grid-cols-2">
                <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                  Fleet
                  <select
                    value={selectedFleetId}
                    disabled={Boolean(lockedVehicleId)}
                    onChange={(event) => {
                      const fleetId = event.target.value;
                      setSelectedFleetId(fleetId);
                      setSelectedVehicleId(ALL_VEHICLES);
                    }}
                    className="h-9 w-full rounded-lg border border-border bg-background/70 px-3 text-sm text-foreground outline-none transition-colors focus:border-primary/40 disabled:cursor-not-allowed disabled:opacity-60"
                  >
                    <option value="">All fleets</option>
                    {fleets.map((fleet) => (
                      <option key={fleet.id} value={fleet.id}>
                        {fleet.name}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="flex flex-col gap-1 text-[11px] text-muted-foreground">
                  Vehicle
                  <select
                    value={selectedVehicleId}
                    disabled={Boolean(lockedVehicleId)}
                    onChange={(event) =>
                      setSelectedVehicleId(event.target.value || ALL_VEHICLES)
                    }
                    className="h-9 w-full rounded-lg border border-border bg-background/70 px-3 text-sm text-foreground outline-none transition-colors focus:border-primary/40 disabled:cursor-not-allowed disabled:opacity-60"
                  >
                    <option value={ALL_VEHICLES}>All vehicles</option>
                    <option value={UNASSIGNED}>Unassigned</option>
                    {vehicleOptions.map((vehicle) => (
                      <option key={vehicle.id} value={vehicle.id}>
                        {vehicle.name}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            </div>
          ) : null}

          {source === "capture" ? (
            /* Captures list */
            <div className="rounded-2xl border border-border bg-background/35 p-4">
              <div className="mb-3 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Captures · {scopeLabel}
                  </div>
                  <div className="mt-1 text-[11px] text-muted-foreground">
                    {visibleCaptures.length} available
                  </div>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  className="h-7 px-3 text-[11px]"
                  onClick={() => void refresh()}
                  disabled={capturesPending}
                >
                  {capturesPending ? "Refreshing…" : "Refresh"}
                </Button>
              </div>

              {capturesPending ? (
                <div className="text-[12px] text-muted-foreground">
                  Loading captures…
                </div>
              ) : capturesError ? (
                <div className="rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {capturesError}
                </div>
              ) : visibleCaptures.length > 0 ? (
                <div className="max-h-[42vh] space-y-2 overflow-y-auto pr-1">
                  {visibleCaptures.map((capture) => {
                    const isCurrent = currentCaptureId === capture.id;
                    const canDelete = capture.effectivePermission === "owner";
                    const deletePending = deletePendingId === capture.id;
                    return (
                      <div
                        key={capture.id}
                        role="button"
                        tabIndex={0}
                        onClick={() => void openCapture(capture)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            void openCapture(capture);
                          }
                        }}
                        className={`flex w-full cursor-pointer items-center justify-between gap-4 rounded-xl border px-3 py-2.5 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 ${
                          isCurrent
                            ? "border-primary/30 bg-primary/8"
                            : "border-border bg-card/35 hover:border-primary/20 hover:bg-card/55"
                        }`}
                      >
                        <div className="min-w-0">
                          <div className="truncate text-[13px] font-medium text-foreground">
                            {capture.fileName}
                          </div>
                          <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                            <span>{formatBytes(capture.fileSize)}</span>
                            <span>•</span>
                            <span>{capture.totalMessageCount} msgs</span>
                            <span>•</span>
                            <span>
                              {new Date(capture.uploadedAt).toLocaleString()}
                            </span>
                            {capture.vehicleName ||
                            capture.platformName ||
                            capture.fleetName ? (
                              <>
                                <span>•</span>
                                <span>
                                  {capture.vehicleName ||
                                    capture.platformName ||
                                    capture.fleetName}
                                </span>
                              </>
                            ) : null}
                          </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-2">
                          {canDelete ? (
                            <button
                              type="button"
                              onClick={(event) => {
                                event.stopPropagation();
                                void removeCapture(capture);
                              }}
                              disabled={deletePending}
                              className="inline-flex h-7 items-center justify-center rounded-md border border-border bg-background/60 px-2 text-[10px] text-muted-foreground transition-colors hover:border-destructive/30 hover:text-destructive disabled:opacity-50"
                              aria-label={`Delete ${capture.fileName}`}
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          ) : null}
                          {isCurrent ? (
                            <span className="rounded-full border border-primary/30 bg-primary/10 px-2 py-0.5 text-[10px] font-medium text-primary">
                              Current
                            </span>
                          ) : null}
                          <FileArchive className="h-4 w-4 text-muted-foreground" />
                        </div>
                      </div>
                    );
                  })}
                </div>
              ) : (
                <div className="rounded-xl border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
                  <div>
                    No captures for {scopeLabel.toLowerCase()} yet.
                  </div>
                  <Button
                    size="sm"
                    variant="outline"
                    className="mt-3 h-7 px-3 text-[11px]"
                    onClick={() => setSource("upload")}
                  >
                    <UploadCloud className="h-3 w-3" />
                    Upload one
                  </Button>
                </div>
              )}
            </div>
          ) : source === "upload" ? (
            /* Upload */
            <div className="rounded-2xl border border-border bg-background/35 p-4">
              <div className="mb-2 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Upload new capture
                  </div>
                  <div className="mt-1 text-[11px] text-muted-foreground">
                    The capture starts <span className="text-foreground">unassigned</span>. Open it now for analysis and assign it to a vehicle later from the fleet view.
                  </div>
                </div>
                <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">
                  PCAP · PCAPNG · MF4 · VSB
                </span>
              </div>

              <div
                role="button"
                tabIndex={0}
                onClick={() => captureInputRef.current?.click()}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    captureInputRef.current?.click();
                  }
                }}
                onDrop={(event) => {
                  event.preventDefault();
                  setDraggingCapture(false);
                  const file = event.dataTransfer.files[0];
                  if (file) void processCaptureFile(file);
                }}
                onDragOver={(event) => {
                  event.preventDefault();
                  setDraggingCapture(true);
                }}
                onDragLeave={() => setDraggingCapture(false)}
                className={`group flex min-h-56 w-full cursor-pointer flex-col items-center justify-center rounded-xl border-2 border-dashed px-6 py-10 text-center transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/40 ${
                  draggingCapture
                    ? "border-primary/60 bg-primary/5"
                    : "border-border bg-background/30 hover:border-primary/30 hover:bg-card/50"
                }`}
              >
                <div className="mb-3 rounded-full border border-border bg-card p-3 text-muted-foreground transition-colors group-hover:text-primary">
                  <UploadCloud className="h-6 w-6" />
                </div>
                <p className="text-[13px] font-medium">
                  Drop a capture file or click to browse
                </p>
                <Button
                  size="sm"
                  className="mt-4 h-8 px-4 text-xs"
                  disabled={captureLoading}
                  onClick={(event) => {
                    event.stopPropagation();
                    captureInputRef.current?.click();
                  }}
                >
                  {captureLoading ? "Loading…" : "Browse capture"}
                </Button>
                <input
                  ref={captureInputRef}
                  type="file"
                  accept=".pcap,.pcapng,.blf,.mf4,.vsb,.zst,.pcap.zst,.pcapng.zst,.mf4.zst"
                  className="hidden"
                  onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) void processCaptureFile(file);
                  }}
                />
              </div>

              {captureError ? (
                <div className="mt-3 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {captureError}
                </div>
              ) : null}
            </div>
          ) : (
            <div className="rounded-2xl border border-dashed border-border bg-background/30 px-6 py-16 text-center">
              <Radio className="mx-auto h-7 w-7 text-muted-foreground" />
              <div className="mt-3 text-sm font-medium">
                Live streaming is on the way
              </div>
              <div className="mx-auto mt-2 max-w-md text-[12px] text-muted-foreground">
                Soon you'll be able to attach this workspace to a live vehicle
                connector and stream {modeLabel.toLowerCase()} in real time.
              </div>
            </div>
          )}
        </DialogBody>
      </DialogPopup>
    </Dialog>
  );
}
