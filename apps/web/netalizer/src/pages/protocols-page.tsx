import { FileArchive, Plus, RefreshCw, SquarePen } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import {
  listProtocolDatabases,
  listVehicleContext,
} from "@/features/analysis/lib/parser-client";
import type {
  FleetRecord,
  ProtocolDatabaseRecord,
} from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function scopeLabel(scopeKind: string) {
  switch (scopeKind) {
    case "fleet":
      return "Legacy Fleet";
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

export default function ProtocolsPage() {
  const navigate = useNavigate();
  const [databasesPending, setDatabasesPending] = useState(false);
  const [contextPending, setContextPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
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
    if (selectedVehicleId) {
      const vehicle = vehicleOptions.find((item) => item.id === selectedVehicleId);
      return vehicle ? vehicle.instances : [];
    }
    return vehicleOptions.flatMap((item) => item.instances);
  }, [selectedVehicleId, vehicleOptions]);

  useEffect(() => {
    if (selectedVehicleId && !vehicleOptions.some((vehicle) => vehicle.id === selectedVehicleId)) {
      setSelectedVehicleId("");
      setSelectedVehicleInstanceId("");
    }
  }, [selectedVehicleId, vehicleOptions]);

  useEffect(() => {
    if (selectedVehicleInstanceId && !instanceOptions.some((instance) => instance.id === selectedVehicleInstanceId)) {
      setSelectedVehicleInstanceId("");
    }
  }, [instanceOptions, selectedVehicleInstanceId]);

  const refresh = useCallback(async () => {
    setDatabasesPending(true);
    setContextPending(true);
    setError(null);
    try {
      const [databaseList, hierarchy] = await Promise.all([
        listProtocolDatabases(),
        listVehicleContext(),
      ]);
      setDatabases(databaseList);
      setFleets(hierarchy);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to load protocols");
    } finally {
      setDatabasesPending(false);
      setContextPending(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const selectedFleet = useMemo(
    () => fleets.find((fleet) => fleet.id === selectedFleetId) ?? null,
    [fleets, selectedFleetId],
  );
  const selectedVehicle = useMemo(
    () => vehicleOptions.find((vehicle) => vehicle.id === selectedVehicleId) ?? null,
    [selectedVehicleId, vehicleOptions],
  );
  const selectedVehicleVersion = useMemo(
    () => instanceOptions.find((instance) => instance.id === selectedVehicleInstanceId) ?? null,
    [instanceOptions, selectedVehicleInstanceId],
  );

  const filteredDatabases = useMemo(
    () => databases.filter((database) => matchesProtocolSelection(database, {
      fleetId: selectedFleetId,
      vehicleId: selectedVehicleId,
      vehicleInstanceId: selectedVehicleInstanceId,
    })),
    [databases, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId],
  );

  const selectionSummary = selectedVehicleVersion?.name
    ?? selectedVehicle?.name
    ?? (selectedFleet ? `${selectedFleet.name} vehicles` : null)
    ?? "Protocol library";

  const editorHref = useMemo(() => {
    const params = new URLSearchParams();
    params.set(
      "scopeKind",
      selectedVehicleInstanceId
        ? "vehicle_instance"
        : selectedVehicleId
          ? "vehicle"
          : "user",
    );
    if (selectedFleetId) params.set("fleetId", selectedFleetId);
    if (selectedVehicleId) params.set("vehicleId", selectedVehicleId);
    if (selectedVehicleInstanceId) params.set("vehicleInstanceId", selectedVehicleInstanceId);
    return `/protocols/editor${params.size > 0 ? `?${params.toString()}` : ""}`;
  }, [selectedFleetId, selectedVehicleId, selectedVehicleInstanceId]);

  return (
    <AnalysisShell active="protocols" selectionSummary={selectionSummary}>
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
          <div className="min-w-0">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Protocol Library
            </div>
            <div className="truncate text-[12px] font-medium text-foreground">
              {selectionSummary} · {filteredDatabases.length} protocol{filteredDatabases.length === 1 ? "" : "s"}
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={databasesPending || contextPending}>
              <RefreshCw className="h-3.5 w-3.5" />
              {databasesPending || contextPending ? "Refreshing…" : "Refresh"}
            </Button>
            <Button type="button" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => navigate(editorHref)}>
              <Plus className="h-3.5 w-3.5" />
              New
            </Button>
            <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => navigate("/protocols/editor")}>
              <SquarePen className="h-3.5 w-3.5" />
              Editor
            </Button>
          </div>
        </div>

        <div className="grid min-h-0 flex-1 overflow-hidden xl:grid-cols-[260px_minmax(0,1fr)]">
          <div className="flex min-h-0 flex-col overflow-y-auto border-b border-border xl:border-b-0 xl:border-r">
            <div className="flex h-8 shrink-0 items-center border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Filter Scope
            </div>
            <div className="flex flex-col gap-2 px-4 py-3">
              <label className="flex flex-col gap-1">
                <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Fleet</span>
                <select
                  value={selectedFleetId}
                  onChange={(event) => {
                    setSelectedFleetId(event.target.value);
                    setSelectedVehicleId("");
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
              <label className="flex flex-col gap-1">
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
                  {vehicleOptions.map((vehicle) => (
                    <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>
                  ))}
                </select>
              </label>
              <label className="flex flex-col gap-1">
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
              </label>
            </div>

            <div className="flex h-10 shrink-0 items-stretch border-y border-border bg-card/20 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
              <div className="flex flex-1 items-center gap-2 border-r border-border px-3">
                <span>Visible</span>
                <span className="tabular-nums text-[12px] font-semibold text-foreground">{filteredDatabases.length}</span>
              </div>
              <div className="flex flex-1 items-center gap-2 px-3">
                <span className="truncate normal-case tracking-normal text-foreground/80">{selectionSummary}</span>
              </div>
            </div>
          </div>

          <div className="flex min-h-0 flex-col overflow-hidden">
            <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
              <span className="font-semibold">Protocols</span>
              <span>{filteredDatabases.length} result{filteredDatabases.length === 1 ? "" : "s"}</span>
            </div>

            {error ? (
              <div className="border-b border-destructive/30 bg-destructive/8 px-4 py-2 text-[11px] text-red-300">{error}</div>
            ) : null}

            <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
              {databasesPending ? (
                <div className="px-4 py-6 text-[11px] text-muted-foreground">Loading protocols…</div>
              ) : filteredDatabases.length > 0 ? filteredDatabases.map((database) => {
                const openProtocol = () => {
                  const params = new URLSearchParams();
                  params.set("databaseId", database.id);
                  if (selectedFleetId) params.set("fleetId", selectedFleetId);
                  if (selectedVehicleId) params.set("vehicleId", selectedVehicleId);
                  if (selectedVehicleInstanceId) params.set("vehicleInstanceId", selectedVehicleInstanceId);
                  params.set("scopeKind", database.scopeKind || "user");
                  navigate(`/protocols/editor?${params.toString()}`);
                };
                return (
                <button
                  key={database.id}
                  type="button"
                  onClick={openProtocol}
                  className="flex w-full items-center justify-between gap-4 border-b border-border px-4 py-2 text-left last:border-b-0 transition-colors hover:bg-accent/20 focus:bg-accent/30 focus:outline-none"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <FileArchive className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                      <span className="truncate text-[12px] font-medium text-foreground">{database.name}</span>
                    </div>
                    <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                      {fileKindLabel(database.fileKind)} · {scopeLabel(database.scopeKind)} · {database.vehicleInstanceName || database.vehicleName || database.fleetName || "User baseline"} · {formatBytes(database.fileSize)} · {new Date(database.uploadedAt).toLocaleString()}
                    </div>
                  </div>
                  <span className="h-7 shrink-0 rounded border border-border px-2.5 text-[10px] leading-7 text-foreground">
                    Open
                  </span>
                </button>
                );
              }) : (
                <div className="px-4 py-8 text-center text-[11px] text-muted-foreground">
                  No protocols match this selection yet.
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </AnalysisShell>
  );
}