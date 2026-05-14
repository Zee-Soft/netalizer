import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { DevicesList } from "@/features/devices/components/devices-list";

export default function DevicesPage() {
  return (
    <AnalysisShell active="devices">
      <div className="flex h-full min-h-0 flex-col">
        <div className="border-b border-border px-4 py-3">
          <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            Devices
          </div>
          <div className="mt-0.5 text-[14px] font-semibold text-foreground">
            Registered Netalizer devices
          </div>
          <div className="mt-1 text-[11px] text-muted-foreground">
            Register a device for each agent you run in the field, then assign
            it to the vehicle it is wired to.
          </div>
        </div>
        <DevicesList />
      </div>
    </AnalysisShell>
  );
}
