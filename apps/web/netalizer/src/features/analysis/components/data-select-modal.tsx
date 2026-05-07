import { FileArchive, Trash2, UploadCloud } from "lucide-react";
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
  listProtocolDatabases,
  listVehicleContext,
  uploadCapture,
} from "@/features/analysis/lib/parser-client";
import type { CaptureRecord, CaptureSession, FleetRecord, ProtocolDatabaseRecord } from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

type DataSelectModalProps = {
  open: boolean;
  mode: "messages" | "signals";
  currentCaptureId?: string | null;
  onOpenChange: (open: boolean) => void;
  onSelectSession: (session: CaptureSession) => void;
  onCaptureDeleted?: (captureId: string) => void;
};

export function DataSelectModal({
  open,
  mode,
  currentCaptureId,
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
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [selectedFleetId, setSelectedFleetId] = useState("");
  const [selectedVehicleId, setSelectedVehicleId] = useState("");
  const [selectedVehicleInstanceId, setSelectedVehicleInstanceId] = useState("");

  const vehicleOptions = useMemo(() => {
    const fleet = fleets.find((item) => item.id === selectedFleetId);
    return fleet ? fleet.vehicles : fleets.flatMap((item) => item.vehicles);
  }, [fleets, selectedFleetId]);

  const instanceOptions = useMemo(() => {
    const vehicle = vehicleOptions.find((item) => item.id === selectedVehicleId);
    return vehicle ? vehicle.instances : vehicleOptions.flatMap((item) => item.instances);
  }, [selectedVehicleId, vehicleOptions]);

  const refresh = useCallback(async () => {
    setCapturesPending(true);
    setCapturesError(null);
    try {
      const [captureList, databaseList, hierarchy] = await Promise.all([
        listCaptures(),
        listProtocolDatabases().catch(() => []),
        listVehicleContext().catch(() => []),
      ]);
      setCaptures(captureList);
      setDatabases(databaseList);
      setFleets(hierarchy);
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

  const processCaptureFile = useCallback(
    async (file: File) => {
      setCaptureLoading(true);
      setCaptureError(null);
      try {
        const session = await uploadCapture(file, {
          vehicleInstanceId: selectedVehicleInstanceId || undefined,
        });
        onSelectSession(session);
      } catch (caught) {
        setCaptureError(
          caught instanceof Error ? caught.message : "Unable to upload capture",
        );
      } finally {
        setCaptureLoading(false);
      }
    },
    [onSelectSession, selectedVehicleInstanceId],
  );

  const openCapture = useCallback(
    async (capture: CaptureRecord) => {
      setCaptureLoading(true);
      setCaptureError(null);
      try {
        const page = await fetchCaptureMessages(capture.id, { offset: 0, limit: 100 });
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

  const recentCaptures = useMemo(
    () => captures.slice().sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt)),
    [captures],
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup className="w-[min(calc(100vw-2rem),960px)] rounded-[24px] border-border bg-card/95 backdrop-blur-sm">
        <DialogHeader className="border-border px-6 py-5">
          <DialogTitle>Select Data</DialogTitle>
          <DialogDescription>
            Choose an existing capture or upload a new one for the {mode} workspace.
          </DialogDescription>
        </DialogHeader>
        <DialogBody className="space-y-6 p-6">
          <div className="grid gap-6 lg:grid-cols-[1.05fr_0.95fr]">
            <div className="rounded-[24px] border border-border bg-background/35 p-5">
              <div className="mb-4 flex items-start justify-between gap-4">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Upload New Capture
                  </div>
                  <div className="mt-2 text-sm text-foreground">
                    Drop a file here or browse to add new data without leaving analysis.
                  </div>
                </div>
                <div className="rounded-2xl border border-border bg-card/40 px-3 py-2 text-right">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                    Databases
                  </div>
                  <div className="text-lg font-semibold tabular-nums">{databases.length}</div>
                </div>
              </div>

              <button
                type="button"
                onClick={() => captureInputRef.current?.click()}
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
                className={`group flex min-h-72 w-full flex-col items-center justify-center rounded-[24px] border-2 border-dashed px-8 py-14 text-center transition-colors ${
                  draggingCapture
                    ? "border-primary/60 bg-primary/5"
                    : "border-border bg-background/30 hover:border-primary/30 hover:bg-card/50"
                }`}
              >
                <div className="mb-4 rounded-full border border-border bg-card p-4 text-muted-foreground transition-colors group-hover:text-primary">
                  <UploadCloud className="h-8 w-8" />
                </div>
                <p className="text-base font-medium">Drop a capture file or click to browse</p>
                <p className="mt-2 text-[12px] text-muted-foreground">PCAP · PCAPNG · MF4 · VSB</p>
                <Button size="sm" className="mt-6 h-8 px-4 text-xs" disabled={captureLoading}>
                  {captureLoading ? "Loading…" : "Browse Capture"}
                </Button>
                <input
                  ref={captureInputRef}
                  type="file"
                  accept=".pcap,.pcapng,.blf,.mf4,.vsb"
                  className="hidden"
                  onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) void processCaptureFile(file);
                  }}
                />
              </button>

              <div className="mt-4 rounded-2xl border border-border bg-card/35 p-4">
                <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">Decode Vehicle Context</div>
                <div className="mt-2 text-[12px] text-muted-foreground">
                  Select a development instance to load fleet, vehicle, and instance-specific protocol overlays for this capture.
                </div>

                <div className="mt-3 grid gap-3">
                  <select
                    value={selectedFleetId}
                    onChange={(event) => {
                      const fleetId = event.target.value;
                      setSelectedFleetId(fleetId);
                      const firstVehicle = fleets.find((fleet) => fleet.id === fleetId)?.vehicles[0]?.id ?? "";
                      setSelectedVehicleId(firstVehicle);
                      const firstInstance = fleets.find((fleet) => fleet.id === fleetId)?.vehicles[0]?.instances[0]?.id ?? "";
                      setSelectedVehicleInstanceId(firstInstance);
                    }}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  >
                    <option value="">No fleet scope</option>
                    {fleets.map((fleet) => (
                      <option key={fleet.id} value={fleet.id}>{fleet.name}</option>
                    ))}
                  </select>

                  <select
                    value={selectedVehicleId}
                    onChange={(event) => {
                      const vehicleId = event.target.value;
                      setSelectedVehicleId(vehicleId);
                      const firstInstance = vehicleOptions.find((vehicle) => vehicle.id === vehicleId)?.instances[0]?.id ?? "";
                      setSelectedVehicleInstanceId(firstInstance);
                    }}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  >
                    <option value="">No vehicle scope</option>
                    {vehicleOptions.map((vehicle) => (
                      <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>
                    ))}
                  </select>

                  <select
                    value={selectedVehicleInstanceId}
                    onChange={(event) => setSelectedVehicleInstanceId(event.target.value)}
                    className="h-10 w-full rounded-xl border border-border bg-background/70 px-3 text-sm outline-none transition-colors focus:border-primary/40"
                  >
                    <option value="">Use baseline protocols only</option>
                    {instanceOptions.map((instance) => (
                      <option key={instance.id} value={instance.id}>{instance.name}</option>
                    ))}
                  </select>
                </div>
              </div>

              {captureError ? (
                <div className="mt-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {captureError}
                </div>
              ) : null}
            </div>

            <div className="rounded-[24px] border border-border bg-background/35 p-5">
              <div className="mb-4 flex items-center justify-between gap-3">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Existing Captures
                  </div>
                  <div className="mt-1 text-[12px] text-muted-foreground">
                    Select previously uploaded data and stay inside the current workspace.
                  </div>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 px-3 text-xs"
                  onClick={() => void refresh()}
                  disabled={capturesPending}
                >
                  {capturesPending ? "Refreshing…" : "Refresh"}
                </Button>
              </div>

              {capturesPending ? (
                <div className="text-[12px] text-muted-foreground">Loading captures…</div>
              ) : capturesError ? (
                <div className="rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                  {capturesError}
                </div>
              ) : recentCaptures.length > 0 ? (
                <div className="space-y-2">
                  {recentCaptures.map((capture) => {
                    const isCurrent = currentCaptureId === capture.id;
                    const canDelete = capture.effectivePermission === "owner";
                    const deletePending = deletePendingId === capture.id;
                    return (
                      <button
                        key={capture.id}
                        type="button"
                        onClick={() => void openCapture(capture)}
                        className={`flex w-full items-center justify-between gap-4 rounded-2xl border px-4 py-3 text-left transition-colors ${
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
                            <span>{new Date(capture.uploadedAt).toLocaleString()}</span>
                            {capture.vehicleInstanceName || capture.vehicleName || capture.fleetName ? (
                              <>
                                <span>•</span>
                                <span>{capture.vehicleInstanceName || capture.vehicleName || capture.fleetName}</span>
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
                              className="inline-flex h-8 items-center justify-center rounded-lg border border-border bg-background/60 px-2 text-[10px] text-muted-foreground transition-colors hover:border-destructive/30 hover:text-destructive disabled:opacity-50"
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
                          <FileArchive className="h-5 w-5 text-muted-foreground" />
                        </div>
                      </button>
                    );
                  })}
                </div>
              ) : (
                <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                  No captures available yet.
                </div>
              )}
            </div>
          </div>

          <div className="rounded-[20px] border border-border bg-background/35 px-4 py-3 text-[12px] text-muted-foreground">
            Protocol selection is now part of analysis. Manage fleet, vehicle, and instance overlays in the protocols page without leaving this workspace.
          </div>
        </DialogBody>
      </DialogPopup>
    </Dialog>
  );
}