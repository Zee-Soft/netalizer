import { Activity, Link as LinkIcon, UploadCloud } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Dialog,
  DialogBody,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import {
  assignCapture,
  uploadCapture,
} from "@/features/analysis/lib/parser-client";
import type {
  CaptureRecord,
  FleetRecord,
  VehicleRecord,
} from "@/features/analysis/types/analysis";

type TabKind = "attach" | "upload";

type VehicleDataModalProps = {
  open: boolean;
  fleet: FleetRecord;
  vehicle: VehicleRecord;
  /** All captures the current user can see (filtering happens inside the modal). */
  captures: CaptureRecord[];
  onOpenChange: (open: boolean) => void;
  /** Called after a successful attach or upload so the parent can refresh state. */
  onCompleted: () => void;
};

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

const ACCEPTED_EXTENSIONS =
  ".pcap,.pcapng,.blf,.asc,.mf4,.csv,.parquet,.zst,.pcap.zst,.pcapng.zst,.mf4.zst";

export function VehicleDataModal({
  open,
  fleet,
  vehicle,
  captures,
  onOpenChange,
  onCompleted,
}: VehicleDataModalProps) {
  const [tab, setTab] = useState<TabKind>("attach");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [pendingCaptureId, setPendingCaptureId] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  // Reset transient state whenever the dialog (re)opens.
  useEffect(() => {
    if (!open) return;
    setTab("attach");
    setError(null);
    setBusy(false);
    setPendingCaptureId(null);
    setDragging(false);
  }, [open]);

  const attachable = useMemo(() => {
    return captures
      .filter((capture) => capture.vehicleId !== vehicle.id)
      .sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
  }, [captures, vehicle.id]);

  const handleAttach = useCallback(
    async (capture: CaptureRecord) => {
      if (busy) return;
      setBusy(true);
      setError(null);
      setPendingCaptureId(capture.id);
      try {
        await assignCapture(capture.id, vehicle.id);
        onCompleted();
        onOpenChange(false);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to attach capture");
      } finally {
        setBusy(false);
        setPendingCaptureId(null);
      }
    },
    [busy, onCompleted, onOpenChange, vehicle.id],
  );

  const handleUpload = useCallback(
    async (file: File) => {
      if (busy) return;
      setBusy(true);
      setError(null);
      try {
        await uploadCapture(file, { vehicleId: vehicle.id });
        onCompleted();
        onOpenChange(false);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Unable to upload capture");
      } finally {
        setBusy(false);
      }
    },
    [busy, onCompleted, onOpenChange, vehicle.id],
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup className="rounded-[24px]">
        <DialogHeader>
          <DialogTitle>
            Add capture · {vehicle.name}
            <span className="ml-2 text-[11px] font-normal text-muted-foreground">
              {fleet.name}
            </span>
          </DialogTitle>
          <DialogDescription>
            Attach an existing capture you own, or upload a new file directly to
            this vehicle.
          </DialogDescription>
        </DialogHeader>
        <DialogBody className="space-y-4">
          <div className="flex items-center gap-1 border-b border-border">
            <TabButton
              active={tab === "attach"}
              onClick={() => setTab("attach")}
              icon={<LinkIcon className="h-3.5 w-3.5" />}
              label="Attach existing"
              count={attachable.length}
            />
            <TabButton
              active={tab === "upload"}
              onClick={() => setTab("upload")}
              icon={<UploadCloud className="h-3.5 w-3.5" />}
              label="Upload new"
            />
          </div>

          {error ? (
            <div className="border border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-red-300">
              {error}
            </div>
          ) : null}

          {tab === "attach" ? (
            <AttachList
              captures={attachable}
              vehicleId={vehicle.id}
              busy={busy}
              pendingCaptureId={pendingCaptureId}
              onAttach={(capture) => void handleAttach(capture)}
            />
          ) : (
            <UploadDropzone
              dragging={dragging}
              busy={busy}
              onDragChange={setDragging}
              onPick={() => fileInputRef.current?.click()}
              onFile={(file) => void handleUpload(file)}
            />
          )}

          <input
            ref={fileInputRef}
            type="file"
            accept={ACCEPTED_EXTENSIONS}
            className="hidden"
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (file) void handleUpload(file);
            }}
          />
        </DialogBody>
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={busy}
          >
            {busy ? "Working…" : "Close"}
          </Button>
        </DialogFooter>
      </DialogPopup>
    </Dialog>
  );
}

function TabButton({
  active,
  onClick,
  icon,
  label,
  count,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
  count?: number;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`-mb-px flex items-center gap-1.5 border-b-2 px-3 py-2 text-[12px] font-medium transition-colors ${
        active
          ? "border-primary text-foreground"
          : "border-transparent text-muted-foreground hover:text-foreground"
      }`}
    >
      {icon}
      <span>{label}</span>
      {typeof count === "number" ? (
        <span className="text-[10px] tabular-nums text-muted-foreground">
          {count}
        </span>
      ) : null}
    </button>
  );
}

function AttachList({
  captures,
  vehicleId,
  busy,
  pendingCaptureId,
  onAttach,
}: {
  captures: CaptureRecord[];
  vehicleId: string;
  busy: boolean;
  pendingCaptureId: string | null;
  onAttach: (capture: CaptureRecord) => void;
}) {
  if (captures.length === 0) {
    return (
      <div className="border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
        No other captures are available to attach.
        <div className="mt-1 text-[11px]">
          Switch to “Upload new” to add a fresh file.
        </div>
      </div>
    );
  }

  return (
    <ul className="max-h-[320px] overflow-y-auto border border-border">
      {captures.map((capture) => {
        const isPending = pendingCaptureId === capture.id;
        const writable =
          capture.effectivePermission === "owner" ||
          capture.effectivePermission === "delete" ||
          capture.effectivePermission === "edit";
        const scopeLabel = capture.vehicleId
          ? capture.vehicleName
            ? `${capture.vehicleName}${
                capture.fleetName ? ` · ${capture.fleetName}` : ""
              }`
            : "Another vehicle"
          : "Unassigned";
        const ownerLabel = capture.ownerDisplayName ?? capture.ownerSubject;
        return (
          <li
            key={capture.id}
            className="flex items-center justify-between gap-3 border-b border-border px-3 py-2 last:border-b-0"
          >
            <div className="flex min-w-0 items-center gap-2">
              <Activity className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="truncate text-[12px] font-medium text-foreground">
                    {capture.fileName}
                  </span>
                  <span
                    className={`shrink-0 rounded px-1.5 py-0.5 text-[9px] font-semibold uppercase tracking-wide ${
                      capture.vehicleId
                        ? "bg-amber-500/15 text-amber-600 dark:text-amber-400"
                        : "bg-muted text-muted-foreground"
                    }`}
                  >
                    {scopeLabel}
                  </span>
                  <span
                    className={`shrink-0 rounded px-1.5 py-0.5 text-[9px] font-semibold uppercase tracking-wide ${
                      writable
                        ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                        : "bg-muted text-muted-foreground"
                    }`}
                    title={`Your permission on this capture: ${capture.effectivePermission}`}
                  >
                    {capture.effectivePermission}
                  </span>
                </div>
                <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                  Owned by {ownerLabel} · {formatBytes(capture.fileSize)} ·{" "}
                  {new Date(capture.uploadedAt).toLocaleString()}
                </div>
              </div>
            </div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              className="h-7 px-3 text-[11px]"
              disabled={
                busy || capture.vehicleId === vehicleId || !writable
              }
              title={
                writable
                  ? undefined
                  : `You only have ${capture.effectivePermission} access on this capture`
              }
              onClick={() => onAttach(capture)}
            >
              {isPending ? "Attaching…" : writable ? "Attach" : "Read-only"}
            </Button>
          </li>
        );
      })}
    </ul>
  );
}

function UploadDropzone({
  dragging,
  busy,
  onDragChange,
  onPick,
  onFile,
}: {
  dragging: boolean;
  busy: boolean;
  onDragChange: (next: boolean) => void;
  onPick: () => void;
  onFile: (file: File) => void;
}) {
  return (
    <div
      role="button"
      tabIndex={0}
      onClick={onPick}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onPick();
        }
      }}
      onDragOver={(event) => {
        event.preventDefault();
        onDragChange(true);
      }}
      onDragLeave={() => onDragChange(false)}
      onDrop={(event) => {
        event.preventDefault();
        onDragChange(false);
        const file = event.dataTransfer.files?.[0];
        if (file) onFile(file);
      }}
      className={`flex cursor-pointer flex-col items-center justify-center gap-2 border border-dashed px-4 py-10 text-center text-[12px] transition-colors ${
        dragging
          ? "border-primary bg-primary/10 text-foreground"
          : "border-border text-muted-foreground hover:border-primary/40 hover:text-foreground"
      } ${busy ? "pointer-events-none opacity-60" : ""}`}
    >
      <UploadCloud className="h-6 w-6" />
      <div className="font-medium text-foreground">
        {busy ? "Uploading…" : "Drop a capture here"}
      </div>
      <div className="text-[11px] text-muted-foreground">
        or click to browse · accepts {ACCEPTED_EXTENSIONS.split(",").join(" ")}
      </div>
    </div>
  );
}
