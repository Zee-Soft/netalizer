import { ChevronRight, Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import { ScrollArea } from "@/components/ui/scroll-area";
import { EMPTY_FILTERS, type Filters } from "@/features/analysis/lib/analysis-filters";
import { getExpressionModelExpression } from "@/features/analysis/lib/expression-builder";
import { formatSignalValue, getSignalFormat } from "@/features/analysis/lib/signal-format";
import type { ParsedCapture } from "@/features/analysis/types/analysis";

interface FilterPanelProps {
  capture: ParsedCapture;
  filters: Filters;
  onFiltersChange: (filters: Filters) => void;
  filteredCount: number;
  totalCount?: number;
}

interface FacetEntry {
  value: string;
  count: number;
}

function toggleSet(current: Set<string>, value: string): Set<string> {
  const next = new Set(current);
  if (next.has(value)) next.delete(value);
  else next.add(value);
  return next;
}

function extractFacet(capture: ParsedCapture, ...keys: string[]): FacetEntry[] {
  const counts = new Map<string, number>();
  for (const msg of capture.messages) {
    for (const key of keys) {
      const val = msg.flattenedSignals[key];
      const formatted = formatSignalValue(
        val,
        getSignalFormat(capture.signalFormats, key, val, msg.flattenedSignals),
        key,
        msg.flattenedSignals,
      );
      if (formatted) {
        counts.set(formatted, (counts.get(formatted) ?? 0) + 1);
        break;
      }
    }
  }
  return [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .map(([value, count]) => ({ value, count }));
}

function FilterSection({
  title,
  entries,
  selected,
  onToggle,
  onClear,
}: Readonly<{
  title: string;
  entries: FacetEntry[];
  selected: Set<string>;
  onToggle: (value: string) => void;
  onClear: () => void;
}>) {
  const [open, setOpen] = useState(true);

  if (!entries.length) return null;

  return (
    <div>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center gap-1 px-2 py-1.5 text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground hover:text-foreground"
      >
        <ChevronRight
          className={`h-3 w-3 transition-transform ${open ? "rotate-90" : ""}`}
        />
        <span className="flex-1 text-left">{title}</span>
        {selected.size > 0 && (
          <button
            type="button"
            className="rounded bg-primary/20 px-1 text-[9px] tabular-nums text-primary"
            onClick={(e) => {
              e.stopPropagation();
              onClear();
            }}
          >
            {selected.size}
            <X className="ml-0.5 inline h-2 w-2" />
          </button>
        )}
      </button>
      {open && (
        <div className="space-y-px px-1 pb-1">
          {entries.map((entry) => {
            const active = selected.has(entry.value);
            return (
              <button
                key={entry.value}
                type="button"
                onClick={() => onToggle(entry.value)}
                className={`flex w-full items-center justify-between rounded px-2 py-0.5 text-[11px] transition-colors ${
                  active
                    ? "bg-primary/15 text-primary"
                    : "text-muted-foreground hover:bg-accent hover:text-foreground"
                }`}
              >
                <span className="min-w-0 truncate font-mono text-[10px]">
                  {entry.value}
                </span>
                <span className="ml-1 shrink-0 tabular-nums text-[10px]">
                  {entry.count}
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

export function FilterPanel({
  capture,
  filters,
  onFiltersChange,
  filteredCount,
  totalCount,
}: Readonly<FilterPanelProps>) {
  const sources = useMemo(
    () => extractFacet(capture, "ipv4.src", "eth.source"),
    [capture],
  );
  const destinations = useMemo(
    () => extractFacet(capture, "ipv4.dst", "eth.destination"),
    [capture],
  );

  const expressionText = useMemo(
    () => getExpressionModelExpression(filters.expression),
    [filters.expression],
  );

  const hasActiveFilters =
    filters.protocol !== null ||
    filters.sources.size > 0 ||
    filters.destinations.size > 0 ||
    filters.quickFilter !== "" ||
    expressionText.trim() !== "";

  return (
    <aside className="flex min-h-0 flex-col border-r border-border bg-card/30">
      {/* Quick search */}
      <div className="relative shrink-0 border-b border-border px-2 py-1.5">
        <Search className="absolute left-3.5 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
        <input
          type="text"
          placeholder="Quick search…"
          value={filters.quickFilter}
          onChange={(e) =>
            onFiltersChange({ ...filters, quickFilter: e.target.value })
          }
          className="h-6 w-full rounded border border-border bg-background/60 pl-7 pr-2 text-[11px] text-foreground placeholder:text-muted-foreground/60 outline-none focus:border-primary/40"
        />
      </div>

      {/* Filter count + clear */}
      <div className="flex shrink-0 items-center justify-between border-b border-border px-2 py-1">
        <span className="text-[10px] tabular-nums text-muted-foreground">
          {filteredCount} / {totalCount ?? capture.messages.length}
        </span>
        {hasActiveFilters && (
          <button
            type="button"
            className="text-[10px] text-primary hover:underline"
            onClick={() => onFiltersChange(EMPTY_FILTERS)}
          >
            Clear all
          </button>
        )}
      </div>

      <ScrollArea className="min-h-0 flex-1">
        {/* Protocols */}
        <div>
          <div className="flex w-full items-center gap-1 px-2 py-1.5 text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
            Protocols
          </div>
          <div className="space-y-px px-1 pb-1">
            <button
              type="button"
              onClick={() => onFiltersChange({ ...filters, protocol: null })}
              className={`flex w-full items-center justify-between rounded px-2 py-0.5 text-[11px] transition-colors ${
                filters.protocol === null
                  ? "bg-primary/15 text-primary"
                  : "text-muted-foreground hover:bg-accent hover:text-foreground"
              }`}
            >
              <span>ALL</span>
              <span className="tabular-nums text-[10px]">
                {totalCount ?? capture.messages.length}
              </span>
            </button>
            {capture.protocols.map((p) => (
              <button
                key={p.name}
                type="button"
                onClick={() =>
                  onFiltersChange({
                    ...filters,
                    protocol: filters.protocol === p.name ? null : p.name,
                  })
                }
                className={`flex w-full items-center justify-between rounded px-2 py-0.5 text-[11px] transition-colors ${
                  filters.protocol === p.name
                    ? "bg-primary/15 text-primary"
                    : "text-muted-foreground hover:bg-accent hover:text-foreground"
                }`}
              >
                <span>{p.name}</span>
                <span className="tabular-nums text-[10px]">{p.count}</span>
              </button>
            ))}
          </div>
        </div>

        {/* Source addresses */}
        <FilterSection
          title="Source"
          entries={sources}
          selected={filters.sources}
          onToggle={(v) =>
            onFiltersChange({
              ...filters,
              sources: toggleSet(filters.sources, v),
            })
          }
          onClear={() => onFiltersChange({ ...filters, sources: new Set() })}
        />

        {/* Destination addresses */}
        <FilterSection
          title="Destination"
          entries={destinations}
          selected={filters.destinations}
          onToggle={(v) =>
            onFiltersChange({
              ...filters,
              destinations: toggleSet(filters.destinations, v),
            })
          }
          onClear={() =>
            onFiltersChange({ ...filters, destinations: new Set() })
          }
        />
      </ScrollArea>
    </aside>
  );
}

