import { Plus, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  createFleet,
  createVehicle,
  createVehicleType,
  listVehicleContext,
  loadCaptureSession,
} from "@/features/analysis/lib/parser-client";
import type {
  CreateFleetInput,
  CreateVehicleInput,
  CreateVehicleTypeInput,
  FleetRecord,
  VehicleTypeRecord,
} from "@/features/analysis/types/analysis";

type FleetSubTab = "fleets" | "vehicles" | "types";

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

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";

function slugify(value: string) {
  return value
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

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
}: {
  value: string;
  onValue: (next: string) => void;
  options: SelectOption[];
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
  const [vehicleTypes, setVehicleTypes] = useState<VehicleTypeRecord[]>([]);
  const [contextPending, setContextPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [subTab, setSubTab] = useState<FleetSubTab>("fleets");

  const [selection, setSelection] = useState({
    fleetId: "",
    vehicleId: "",
    vehicleTypeId: "",
  });

  const [fleetDialogOpen, setFleetDialogOpen] = useState(false);
  const [vehicleDialogOpen, setVehicleDialogOpen] = useState(false);
  const [vehicleTypeDialogOpen, setVehicleTypeDialogOpen] = useState(false);

  const [fleetForm, setFleetForm] = useState<CreateFleetInput>(DEFAULT_FLEET_FORM);
  const [vehicleForm, setVehicleForm] = useState<CreateVehicleInput>(DEFAULT_VEHICLE_FORM);
  const [vehicleTypeForm, setVehicleTypeForm] =
    useState<CreateVehicleTypeInput>(DEFAULT_VEHICLE_TYPE_FORM);

  const [fleetSaving, setFleetSaving] = useState(false);
  const [vehicleSaving, setVehicleSaving] = useState(false);
  const [vehicleTypeSaving, setVehicleTypeSaving] = useState(false);

  const allVehicles = useMemo(
    () => fleets.flatMap((f) => f.vehicles.map((v) => ({ fleet: f, vehicle: v }))),
    [fleets],
  );

  const selectedFleet = useMemo(
    () => fleets.find((f) => f.id === selection.fleetId) ?? null,
    [fleets, selection.fleetId],
  );

  const selectedVehicle = useMemo(
    () =>
      allVehicles.find((entry) => entry.vehicle.id === selection.vehicleId)?.vehicle ?? null,
    [allVehicles, selection.vehicleId],
  );

  const selectedVehicleType = useMemo(
    () => vehicleTypes.find((vt) => vt.id === selection.vehicleTypeId) ?? null,
    [vehicleTypes, selection.vehicleTypeId],
  );

  const selectionSummary = useMemo(() => {
    if (selectedVehicle) {
      return `${selectedFleet?.name ?? "Fleet"} / ${selectedVehicle.name}`;
    }
    if (selectedFleet) return selectedFleet.name;
    if (selectedVehicleType) return selectedVehicleType.name;
    return "Fleets & Vehicles";
  }, [selectedFleet, selectedVehicle, selectedVehicleType]);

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

  useEffect(() => {
    void refreshHierarchy();
  }, [refreshHierarchy]);

  // Clear vehicle when not present
  useEffect(() => {
    if (!selection.vehicleId) return;
    if (allVehicles.some((v) => v.vehicle.id === selection.vehicleId)) return;
    setSelection((s) => ({ ...s, vehicleId: "" }));
  }, [allVehicles, selection.vehicleId]);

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
      setNotice("Vehicle created.");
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
      setNotice("Vehicle type created.");
    } catch (e) {
      setError(e instanceof Error ? e.message : "Unable to create vehicle type");
    } finally {
      setVehicleTypeSaving(false);
    }
  }, [refreshHierarchy, vehicleTypeForm]);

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
              Fleets &amp; Vehicles
              <span className="ml-2 font-normal text-muted-foreground">{selectionSummary}</span>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-3 text-[11px]"
              onClick={() => void refreshHierarchy()}
              disabled={contextPending}
            >
              <RefreshCw className="h-3.5 w-3.5" />
              {contextPending ? "Refreshing…" : "Refresh"}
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

        <div className="flex h-10 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4">
          <Tabs value={subTab} onValueChange={(v) => setSubTab(v as FleetSubTab)}>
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
              if (subTab === "fleets") setFleetDialogOpen(true);
              else if (subTab === "vehicles") {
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
            {subTab === "fleets"
              ? "New fleet"
              : subTab === "vehicles"
                ? "New vehicle"
                : "New vehicle type"}
          </Button>
        </div>

        {subTab === "fleets" ? (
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

        {subTab === "vehicles" ? (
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

        {subTab === "types" ? (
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
      </section>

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
                  slug: !c.slug || c.slug === slugify(c.name) ? slugify(name) : c.slug,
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

      <Dialog open={vehicleTypeDialogOpen} onOpenChange={setVehicleTypeDialogOpen}>
        <DialogPopup>
          <DialogHeader>
            <DialogTitle>New vehicle type</DialogTitle>
            <DialogDescription>
              A reusable type that vehicles can reference.
            </DialogDescription>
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
            <TextInput
              value={vehicleTypeForm.slug}
              onValue={(v) => setVehicleTypeForm((c) => ({ ...c, slug: v }))}
              placeholder="vehicle-type-slug"
            />
            <TextArea
              value={vehicleTypeForm.description}
              onValue={(v) => setVehicleTypeForm((c) => ({ ...c, description: v }))}
              placeholder="Description (optional)"
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setVehicleTypeDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              className="gap-2"
              disabled={vehicleTypeSaving}
              onClick={() => void submitVehicleType()}
            >
              <Plus className="h-4 w-4" />
              {vehicleTypeSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
        </DialogPopup>
      </Dialog>
    </AnalysisShell>
  );
}
