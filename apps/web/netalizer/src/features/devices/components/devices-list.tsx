import { CarFront, Cpu, Pencil, Plus, RefreshCw, Trash2, Unlink } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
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
  assignDeviceToVehicle,
  createDevice,
  deleteDevice,
  listDevices,
  listVehicleContext,
  updateDevice,
  type CreateDeviceRequest,
  type DeviceRecord,
} from "@/features/analysis/lib/parser-client";
import type { FleetRecord, VehicleRecord } from "@/features/analysis/types/analysis";

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";

type DevicesListProps = {
  /**
   * When set, the list only shows devices assigned to this vehicle and
   * new registrations are pre-filled with the vehicle assignment. Hides
   * the per-row vehicle column.
   */
  vehicleId?: string;
  /** Optional title shown above the table. */
  title?: string;
};

type VehicleOption = {
  id: string;
  name: string;
  fleetName: string;
};

/**
 * Reusable device CRUD view. Used both by the top-level `/devices` page
 * and embedded in the vehicle detail panel of the fleets page.
 */
export function DevicesList({ vehicleId, title = "Devices" }: DevicesListProps) {
  const [devices, setDevices] = useState<DeviceRecord[]>([]);
  const [vehicles, setVehicles] = useState<VehicleOption[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [registerOpen, setRegisterOpen] = useState(false);
  const [editing, setEditing] = useState<DeviceRecord | null>(null);
  const [assigning, setAssigning] = useState<DeviceRecord | null>(null);
  const [deleting, setDeleting] = useState<DeviceRecord | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await listDevices();
      setDevices(
        vehicleId ? list.filter((d) => d.vehicleId === vehicleId) : list,
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [vehicleId]);

  // Vehicles are needed for the assign-vehicle picker and the optional
  // assignment in the register dialog. We fetch them lazily on first open
  // so the embedded (vehicle-scoped) usage doesn't pay the cost.
  const ensureVehiclesLoaded = useCallback(async () => {
    if (vehicles.length > 0) return;
    try {
      const ctx = await listVehicleContext();
      const flattened: VehicleOption[] = [];
      for (const fleet of ctx.fleets as FleetRecord[]) {
        for (const v of fleet.vehicles as VehicleRecord[]) {
          flattened.push({ id: v.id, name: v.name, fleetName: fleet.name });
        }
      }
      setVehicles(flattened);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, [vehicles.length]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = useCallback(
    async (form: CreateDeviceRequest) => {
      await createDevice({ ...form, vehicleId: vehicleId ?? form.vehicleId });
      await refresh();
    },
    [refresh, vehicleId],
  );

  const handleUpdate = useCallback(
    async (id: string, name: string, description?: string) => {
      await updateDevice(id, { name, description });
      await refresh();
    },
    [refresh],
  );

  const handleAssign = useCallback(
    async (id: string, nextVehicleId: string | null) => {
      await assignDeviceToVehicle(id, nextVehicleId);
      await refresh();
    },
    [refresh],
  );

  const handleUnassign = useCallback(
    async (id: string) => {
      await assignDeviceToVehicle(id, null);
      await refresh();
    },
    [refresh],
  );

  const handleDelete = useCallback(
    async (id: string) => {
      await deleteDevice(id);
      await refresh();
    },
    [refresh],
  );

  const empty = !loading && devices.length === 0;

  return (
    <div className="flex min-h-0 flex-col">
      <div className="flex h-9 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <span className="inline-flex items-center gap-1.5">
          <Cpu className="h-3 w-3" />
          {title}
          <span className="ml-1 normal-case tracking-normal tabular-nums text-muted-foreground/80">
            ({devices.length})
          </span>
        </span>
        <div className="flex items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            className="h-6 gap-1 text-[10px]"
            onClick={() => {
              void refresh();
            }}
            disabled={loading}
          >
            <RefreshCw className={`h-3 w-3 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
          <Button
            size="sm"
            variant="default"
            className="h-6 gap-1 text-[10px]"
            onClick={() => {
              void ensureVehiclesLoaded();
              setRegisterOpen(true);
            }}
          >
            <Plus className="h-3 w-3" />
            Register
          </Button>
        </div>
      </div>

      {error ? (
        <div className="border-b border-destructive/30 bg-destructive/10 px-4 py-2 text-[11px] text-destructive">
          {error}
        </div>
      ) : null}

      {empty ? (
        <div className="px-4 py-6 text-[11px] text-muted-foreground">
          No devices registered{vehicleId ? " for this vehicle" : ""} yet.
        </div>
      ) : (
        <DevicesTable
          devices={devices}
          showVehicle={!vehicleId}
          onEdit={setEditing}
          onAssign={(d) => {
            void ensureVehiclesLoaded();
            setAssigning(d);
          }}
          onUnassign={(d) => {
            void handleUnassign(d.id);
          }}
          onDelete={setDeleting}
        />
      )}

      <RegisterDeviceDialog
        open={registerOpen}
        onOpenChange={setRegisterOpen}
        vehicles={vehicles}
        lockedVehicleId={vehicleId ?? null}
        onSubmit={handleCreate}
      />

      <EditDeviceDialog
        device={editing}
        onClose={() => setEditing(null)}
        onSubmit={handleUpdate}
      />

      <AssignDeviceVehicleDialog
        device={assigning}
        vehicles={vehicles}
        onClose={() => setAssigning(null)}
        onSubmit={handleAssign}
      />

      <ConfirmDeleteDeviceDialog
        device={deleting}
        onClose={() => setDeleting(null)}
        onConfirm={handleDelete}
      />
    </div>
  );
}

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

function formatLastSeen(iso?: string) {
  if (!iso) return "—";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString();
}

function DevicesTable({
  devices,
  showVehicle,
  onEdit,
  onAssign,
  onUnassign,
  onDelete,
}: {
  devices: DeviceRecord[];
  showVehicle: boolean;
  onEdit: (device: DeviceRecord) => void;
  onAssign: (device: DeviceRecord) => void;
  onUnassign: (device: DeviceRecord) => void;
  onDelete: (device: DeviceRecord) => void;
}) {
  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <table className="w-full table-fixed border-collapse text-[11px]">
        <thead className="sticky top-0 z-10 bg-card/80 backdrop-blur">
          <tr className="border-b border-border text-left text-[10px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
            <th className="px-4 py-2">Name</th>
            <th className="w-40 px-2 py-2">Agent ID</th>
            {showVehicle ? <th className="w-56 px-2 py-2">Vehicle</th> : null}
            <th className="w-32 px-2 py-2">Status</th>
            <th className="w-44 px-2 py-2">Last seen</th>
            <th className="w-48 px-2 py-2 text-right">Actions</th>
          </tr>
        </thead>
        <tbody>
          {devices.map((d) => {
            const online = Boolean(d.live);
            return (
              <tr
                key={d.id}
                className="border-b border-border/60 hover:bg-accent/15"
              >
                <td className="px-4 py-2">
                  <div className="truncate font-medium text-foreground">
                    {d.name}
                  </div>
                  {d.description ? (
                    <div className="truncate text-[10px] text-muted-foreground">
                      {d.description}
                    </div>
                  ) : null}
                </td>
                <td className="px-2 py-2 font-mono text-[10px] text-muted-foreground">
                  {d.agentId}
                </td>
                {showVehicle ? (
                  <td className="px-2 py-2">
                    {d.vehicleName ? (
                      <div className="flex min-w-0 items-center gap-1.5 text-foreground">
                        <CarFront className="h-3 w-3 shrink-0 text-muted-foreground" />
                        <span className="truncate">{d.vehicleName}</span>
                        {d.fleetName ? (
                          <span className="shrink-0 text-muted-foreground">
                            · {d.fleetName}
                          </span>
                        ) : null}
                      </div>
                    ) : (
                      <span className="text-muted-foreground">Unassigned</span>
                    )}
                  </td>
                ) : null}
                <td className="px-2 py-2">
                  <span
                    className={
                      "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide " +
                      (online
                        ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                        : "bg-muted text-muted-foreground")
                    }
                  >
                    <span
                      className={
                        "h-1.5 w-1.5 rounded-full " +
                        (online
                          ? "animate-pulse bg-emerald-500"
                          : "bg-muted-foreground/50")
                      }
                    />
                    {online ? "Online" : "Offline"}
                  </span>
                  {d.live?.interfaces?.length ? (
                    <div className="mt-1 text-[10px] text-muted-foreground">
                      {d.live.interfaces.length} iface
                      {d.live.interfaces.length === 1 ? "" : "s"}
                    </div>
                  ) : null}
                </td>
                <td className="px-2 py-2 text-[10px] text-muted-foreground">
                  {formatLastSeen(d.live?.lastSeen)}
                </td>
                <td className="px-2 py-2">
                  <div className="flex justify-end gap-1">
                    <Button
                      size="sm"
                      variant="ghost"
                      className="h-6 w-6 p-0"
                      title="Edit"
                      onClick={() => onEdit(d)}
                    >
                      <Pencil className="h-3 w-3" />
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      className="h-6 w-6 p-0"
                      title="Assign vehicle"
                      onClick={() => onAssign(d)}
                    >
                      <CarFront className="h-3 w-3" />
                    </Button>
                    {d.vehicleId ? (
                      <Button
                        size="sm"
                        variant="ghost"
                        className="h-6 w-6 p-0"
                        title="Unassign vehicle"
                        onClick={() => onUnassign(d)}
                      >
                        <Unlink className="h-3 w-3" />
                      </Button>
                    ) : null}
                    <Button
                      size="sm"
                      variant="ghost"
                      className="h-6 w-6 p-0 text-destructive hover:text-destructive"
                      title="Delete"
                      onClick={() => onDelete(d)}
                    >
                      <Trash2 className="h-3 w-3" />
                    </Button>
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Dialogs
// ---------------------------------------------------------------------------

function RegisterDeviceDialog({
  open,
  onOpenChange,
  vehicles,
  lockedVehicleId,
  onSubmit,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  vehicles: VehicleOption[];
  lockedVehicleId: string | null;
  onSubmit: (form: CreateDeviceRequest) => Promise<void>;
}) {
  const [agentId, setAgentId] = useState("");
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [vehicleId, setVehicleId] = useState<string>("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setAgentId("");
    setName("");
    setDescription("");
    setVehicleId(lockedVehicleId ?? "");
    setError(null);
  }, [open, lockedVehicleId]);

  const canSubmit = agentId.trim().length > 0 && name.trim().length > 0;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!canSubmit || saving) return;
            setSaving(true);
            setError(null);
            try {
              await onSubmit({
                agentId: agentId.trim(),
                name: name.trim(),
                description: description.trim() || undefined,
                vehicleId: vehicleId || undefined,
              });
              onOpenChange(false);
            } catch (err) {
              setError(err instanceof Error ? err.message : String(err));
            } finally {
              setSaving(false);
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>Register device</DialogTitle>
            <DialogDescription>
              The agent ID must match the <code>--device-id</code> flag the
              device's agent publishes under. It is globally unique.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              autoFocus
              value={agentId}
              onChange={(e) => setAgentId(e.target.value)}
              placeholder="agent-id (e.g. lab-pi-1)"
              className={inputClass}
            />
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Display name"
              className={inputClass}
            />
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Description (optional)"
              className={textareaClass}
            />
            {lockedVehicleId ? (
              <div className="text-[10px] text-muted-foreground">
                Will be assigned to the current vehicle.
              </div>
            ) : (
              <select
                value={vehicleId}
                onChange={(e) => setVehicleId(e.target.value)}
                className={inputClass}
              >
                <option value="">Unassigned (no vehicle)</option>
                {vehicles.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.name} · {v.fleetName}
                  </option>
                ))}
              </select>
            )}
            {error ? (
              <div className="text-[11px] text-destructive">{error}</div>
            ) : null}
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
            >
              Cancel
            </Button>
            <Button type="submit" disabled={!canSubmit || saving}>
              {saving ? "Registering…" : "Register"}
            </Button>
          </DialogFooter>
        </form>
      </DialogPopup>
    </Dialog>
  );
}

function EditDeviceDialog({
  device,
  onClose,
  onSubmit,
}: {
  device: DeviceRecord | null;
  onClose: () => void;
  onSubmit: (id: string, name: string, description?: string) => Promise<void>;
}) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!device) return;
    setName(device.name);
    setDescription(device.description ?? "");
    setError(null);
  }, [device]);

  const open = device !== null;
  const canSubmit = name.trim().length > 0;

  return (
    <Dialog open={open} onOpenChange={(v) => !v && onClose()}>
      <DialogPopup>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!device || !canSubmit || saving) return;
            setSaving(true);
            setError(null);
            try {
              await onSubmit(
                device.id,
                name.trim(),
                description.trim() || undefined,
              );
              onClose();
            } catch (err) {
              setError(err instanceof Error ? err.message : String(err));
            } finally {
              setSaving(false);
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>Edit device</DialogTitle>
            <DialogDescription>
              {device ? `Agent ID: ${device.agentId}` : ""}
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Display name"
              className={inputClass}
            />
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Description (optional)"
              className={textareaClass}
            />
            {error ? (
              <div className="text-[11px] text-destructive">{error}</div>
            ) : null}
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={!canSubmit || saving}>
              {saving ? "Saving…" : "Save"}
            </Button>
          </DialogFooter>
        </form>
      </DialogPopup>
    </Dialog>
  );
}

function AssignDeviceVehicleDialog({
  device,
  vehicles,
  onClose,
  onSubmit,
}: {
  device: DeviceRecord | null;
  vehicles: VehicleOption[];
  onClose: () => void;
  onSubmit: (id: string, vehicleId: string | null) => Promise<void>;
}) {
  const [vehicleId, setVehicleId] = useState<string>("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!device) return;
    setVehicleId(device.vehicleId ?? "");
    setError(null);
  }, [device]);

  const open = device !== null;

  return (
    <Dialog open={open} onOpenChange={(v) => !v && onClose()}>
      <DialogPopup>
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            if (!device || saving) return;
            setSaving(true);
            setError(null);
            try {
              await onSubmit(device.id, vehicleId || null);
              onClose();
            } catch (err) {
              setError(err instanceof Error ? err.message : String(err));
            } finally {
              setSaving(false);
            }
          }}
        >
          <DialogHeader>
            <DialogTitle>Assign vehicle</DialogTitle>
            <DialogDescription>
              {device ? `Device: ${device.name}` : ""}
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <select
              autoFocus
              value={vehicleId}
              onChange={(e) => setVehicleId(e.target.value)}
              className={inputClass}
            >
              <option value="">Unassigned (no vehicle)</option>
              {vehicles.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.name} · {v.fleetName}
                </option>
              ))}
            </select>
            {error ? (
              <div className="text-[11px] text-destructive">{error}</div>
            ) : null}
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={saving}>
              {saving ? "Saving…" : "Save"}
            </Button>
          </DialogFooter>
        </form>
      </DialogPopup>
    </Dialog>
  );
}

function ConfirmDeleteDeviceDialog({
  device,
  onClose,
  onConfirm,
}: {
  device: DeviceRecord | null;
  onClose: () => void;
  onConfirm: (id: string) => Promise<void>;
}) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (device) setError(null);
  }, [device]);

  const open = device !== null;

  return (
    <Dialog open={open} onOpenChange={(v) => !v && onClose()}>
      <DialogPopup>
        <DialogHeader>
          <DialogTitle>Delete device</DialogTitle>
          <DialogDescription>
            This permanently removes the device record. Live heartbeats from
            the agent will continue but will appear unattributed until you
            re-register the device.
          </DialogDescription>
        </DialogHeader>
        <DialogBody className="space-y-2">
          {device ? (
            <div className="rounded border border-border bg-background/60 px-3 py-2 text-[11px]">
              <div className="font-medium text-foreground">{device.name}</div>
              <div className="font-mono text-[10px] text-muted-foreground">
                {device.agentId}
              </div>
            </div>
          ) : null}
          {error ? (
            <div className="text-[11px] text-destructive">{error}</div>
          ) : null}
        </DialogBody>
        <DialogFooter>
          <Button type="button" variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="button"
            variant="destructive"
            disabled={pending}
            onClick={async () => {
              if (!device) return;
              setPending(true);
              setError(null);
              try {
                await onConfirm(device.id);
                onClose();
              } catch (err) {
                setError(err instanceof Error ? err.message : String(err));
              } finally {
                setPending(false);
              }
            }}
          >
            {pending ? "Deleting…" : "Delete"}
          </Button>
        </DialogFooter>
      </DialogPopup>
    </Dialog>
  );
}

// Re-export the dialogs for tests / storybook if needed.
export {
  AssignDeviceVehicleDialog,
  ConfirmDeleteDeviceDialog,
  EditDeviceDialog,
  RegisterDeviceDialog,
};

