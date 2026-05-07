import { CarFront, FileArchive, FileUp, Network, Rows3, Settings2, Waves } from "lucide-react";
import { NavLink } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

function formatBytes(bytes?: number | null) {
  if (!bytes || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

type AnalysisShellProps = {
  active: "messages" | "signals" | "vehicles" | "protocols" | "settings";
  capture?: {
    fileName: string;
    fileSize: number;
    totalMessages?: number;
  } | null;
  selectionSummary?: string | null;
  hasVehicleDataSelection?: boolean;
  onOpenDataSelect?: () => void;
  children: React.ReactNode;
};

const navItems = [
  { key: "vehicles", to: "/vehicles", label: "Workspace", icon: CarFront },
  { key: "protocols", to: "/protocols", label: "Protocols", icon: FileArchive },
  { key: "messages", to: "/messages", label: "Messages", icon: Rows3 },
  { key: "signals", to: "/signals", label: "Signals", icon: Waves },
] as const;

export function AnalysisShell({
  active,
  capture,
  selectionSummary,
  hasVehicleDataSelection = true,
  onOpenDataSelect,
  children,
}: AnalysisShellProps) {
  return (
    <main className="flex h-full min-h-0 flex-col overflow-hidden bg-background">
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-card/60 px-3">
        <div className="flex min-w-0 items-center gap-4 overflow-hidden">
          <div className="flex shrink-0 items-center gap-2">
            <Network className="h-3.5 w-3.5 shrink-0 text-primary" />
            <span className="text-[11px] font-semibold tracking-[0.18em] text-primary">
              NETALIZER
            </span>
          </div>

          <nav className="flex shrink-0 items-center rounded-lg border border-border/80 bg-background/65 p-1 shadow-sm">
            {navItems.map((item) => {
              const Icon = item.icon;
              const isDisabled =
                (item.key === "messages" || item.key === "signals") && !hasVehicleDataSelection;

              if (isDisabled) {
                return (
                  <span
                    key={item.key}
                    className="inline-flex h-7 items-center gap-1.5 rounded-md border border-transparent px-3 text-[11px] font-medium text-muted-foreground/55"
                    aria-disabled="true"
                  >
                    <Icon className="h-3 w-3" />
                    {item.label}
                  </span>
                );
              }

              return (
                <NavLink
                  key={item.key}
                  to={item.to}
                  className={({ isActive }) =>
                    cn(
                      "inline-flex h-7 items-center gap-1.5 rounded-md border px-3 text-[11px] font-medium transition-colors",
                      isActive || active === item.key
                        ? "border-primary/20 bg-primary text-primary-foreground"
                        : "border-transparent text-muted-foreground hover:border-primary/20 hover:text-foreground",
                    )
                  }
                >
                  <Icon className="h-3 w-3" />
                  {item.label}
                </NavLink>
              );
            })}
          </nav>
        </div>

        <div className="flex min-w-0 items-center gap-2">
          {capture ? (
            <div className="flex min-w-0 items-center gap-2 rounded-lg border border-border/80 bg-background/55 px-2.5 py-1 text-[11px] text-muted-foreground">
              <span className="truncate">{capture.fileName}</span>
              <span className="text-border">·</span>
              <span className="shrink-0 tabular-nums">
                {capture.totalMessages ?? 0} msgs
              </span>
              <span className="text-border">·</span>
              <span className="shrink-0 tabular-nums">
                {formatBytes(capture.fileSize)}
              </span>
            </div>
          ) : (
            <div className="rounded-lg border border-dashed border-border/80 bg-background/40 px-2.5 py-1 text-[11px] text-muted-foreground">
              No capture selected
            </div>
          )}

          {selectionSummary ? (
            <div className="flex min-w-0 items-center gap-2 rounded-lg border border-border/70 bg-card/70 px-2.5 py-1 text-[10px] text-muted-foreground">
              <span className="max-w-65 truncate">{selectionSummary}</span>
            </div>
          ) : null}

          <NavLink
            to="/settings"
            className={({ isActive }) =>
              cn(
                "inline-flex h-7 items-center gap-1 rounded-md border px-2.5 text-[11px] font-medium transition-colors",
                isActive || active === "settings"
                  ? "border-primary/20 bg-primary/10 text-foreground"
                  : "border-transparent text-muted-foreground hover:border-primary/20 hover:text-foreground",
              )
            }
          >
            <Settings2 className="h-3 w-3" />
            Settings
          </NavLink>

          {onOpenDataSelect ? (
            <Button
              variant="ghost"
              size="sm"
              className="h-7 gap-1 px-2.5 text-[11px] text-muted-foreground hover:text-foreground"
              onClick={onOpenDataSelect}
            >
              <FileUp className="h-3 w-3" />
              New Data
            </Button>
          ) : null}
        </div>
      </header>

      <div className="min-h-0 flex-1 overflow-hidden">{children}</div>
    </main>
  );
}