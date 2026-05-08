import { RefreshCw, UploadCloud } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import {
  fetchCaptureMessages,
  listCaptures,
  listVehicleContext,
  loadCaptureSession,
  saveCaptureSession,
  uploadCapture,
} from "@/features/analysis/lib/parser-client";
import type {
  CaptureRecord,
  FleetRecord,
} from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

const compactSelect =
  "h-7 border border-border bg-background/70 px-2 text-[11px] outline-none focus:border-primary/40";

const sectionLabelClass =
  "text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground";

export default function CapturesPage() {
  const navigate = useNavigate();
  const session = loadCaptureSession();
  const captureInputRef = useRef<HTMLInputElement>(null);

  const [fleets, setFleets] = useState<FleetRecord[]>([]);
  const [captures, setCaptures] = useState<CaptureRecord[]>([]);
  const [contextPending, setContextPending] = useState(false);
  const [capturesPending, setCapturesPending] = useState(false);
  const [captureLoading, setCaptureLoading] = useState(false);
  const [captureLoadingId, setCaptureLoadingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [fleetId, setFleetId] = useState("");
  const [vehicleId, setVehicleId] = useState("");

  const refreshHierarchy = useCallback(async () => {
    setContextPending(true);
    setError(null);
    try {
      const ctx = await listVehicleContext();
      setFleets(ctx.fleets);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to load fleets");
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

  const selectedFleet = useMemo(
    () => fleets.find((f) => f.id === fleetId) ?? null,
    [fleets, fleetId],
  );

  const vehicleOptions = useMemo(() => {
    if (!selectedFleet) return [];
    return selectedFleet.vehicles;
  }, [selectedFleet]);

  // Reset vehicle when fleet changes / vehicle no longer in fleet
  useEffect(() => {
    if (!vehicleId) return;
    if (vehicleOptions.some((v) => v.id === vehicleId)) return;
    setVehicleId("");
  }, [vehicleOptions, vehicleId]);

  const filteredCaptures = useMemo(() => {
    if (!vehicleId) return [];
    return captures
      .filter((c) => c.vehicleId === vehicleId)
      .slice()
      .sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
  }, [captures, vehicleId]);

  const processCaptureFile = useCallback(
    async (file: File) => {
      if (!vehicleId) {
        setError("Pick a vehicle before uploading a capture.");
        return;
      }
      setCaptureLoading(true);
      setError(null);
      try {
        await uploadCapture(file, { vehicleId });
        await refreshCaptures();
        setNotice(`Uploaded ${file.name}`);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to upload capture");
      } finally {
        setCaptureLoading(false);
      }
    },
    [vehicleId, refreshCaptures],
  );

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

  const refreshing = contextPending || capturesPending;
  const selectedVehicleName = vehicleOptions.find((v) => v.id === vehicleId)?.name;
  const selectionSummary = selectedVehicleName
    ? `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicleName}`
    : "Captures";

  return (
    <AnalysisShell
      active="captures"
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
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
          <div className="min-w-0">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Captures
            </div>
            <div className="truncate text-[12px] font-medium text-foreground">
              Vehicle captures
              <span className="ml-2 font-normal text-muted-foreground">{selectionSummary}</span>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => captureInputRef.current?.click()}
              disabled={captureLoading || !vehicleId}
            >
              <UploadCloud className="h-3.5 w-3.5" />
              {captureLoading ? "Uploading…" : "Upload capture"}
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

        <div className="flex h-10 shrink-0 items-center gap-3 border-b border-border px-4">
          <span className={sectionLabelClass}>Fleet</span>
          <select
            value={fleetId}
            onChange={(e) => {
              setFleetId(e.target.value);
              setVehicleId("");
            }}
            className={compactSelect}
          >
            <option value="">Select fleet</option>
            {fleets.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </select>
          <span className={sectionLabelClass}>Vehicle</span>
          <select
            value={vehicleId}
            onChange={(e) => setVehicleId(e.target.value)}
            disabled={!selectedFleet}
            className={compactSelect}
          >
            <option value="">{selectedFleet ? "Select vehicle" : "—"}</option>
            {vehicleOptions.map((v) => (
              <option key={v.id} value={v.id}>
                {v.name}
              </option>
            ))}
          </select>
          {vehicleId ? (
            <span className="ml-auto text-[11px] text-muted-foreground">
              {filteredCaptures.length} capture{filteredCaptures.length === 1 ? "" : "s"}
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

        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          {!vehicleId ? (
            <div className="px-4 py-12 text-center text-[11px] text-muted-foreground">
              Pick a fleet and vehicle to view its captures.
            </div>
          ) : capturesPending ? (
            <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading…</div>
          ) : filteredCaptures.length === 0 ? (
            <div className="px-4 py-12 text-center text-[11px] text-muted-foreground">
              No captures uploaded for this vehicle yet.
            </div>
          ) : (
            filteredCaptures.map((capture) => (
              <div
                key={capture.id}
                className="flex items-center justify-between gap-4 border-b border-border px-4 py-2 last:border-b-0 hover:bg-accent/20"
              >
                <div className="min-w-0">
                  <div className="truncate text-[12px] font-medium text-foreground">
                    {capture.fileName}
                  </div>
                  <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                    {formatBytes(capture.fileSize)} ·{" "}
                    {new Date(capture.uploadedAt).toLocaleString()}
                  </div>
                </div>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="h-7 px-3 text-[11px]"
                  disabled={captureLoadingId === capture.id}
                  onClick={() => void openCapture(capture)}
                >
                  {captureLoadingId === capture.id ? "Opening…" : "Load"}
                </Button>
              </div>
            ))
          )}
        </div>
      </section>
    </AnalysisShell>
  );
}
