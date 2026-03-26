import { Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { getExpressionModelExpression } from "@/features/analysis/lib/expression-builder";
import type { SavedExpressionFilter } from "@/features/analysis/lib/expression-presets";

interface SavedFiltersPanelProps {
  savedFilters: SavedExpressionFilter[];
  saveName: string;
  saveError: string | null;
  onSaveNameChange: (value: string) => void;
  onSave: () => void;
  onLoad: (filter: SavedExpressionFilter) => void;
  onDelete: (id: string) => void;
}

export function SavedFiltersPanel({
  savedFilters,
  saveName,
  saveError,
  onSaveNameChange,
  onSave,
  onLoad,
  onDelete,
}: Readonly<SavedFiltersPanelProps>) {
  return (
    <div className="space-y-3 rounded border border-border bg-background/20 p-3">
      <div className="flex items-center justify-between gap-3">
        <div>
          <div className="text-xs font-semibold text-foreground">
            Saved Filters
          </div>
          <div className="text-[11px] text-muted-foreground">
            Name the current expression so you can load it later.
          </div>
        </div>
        <div className="text-[10px] tabular-nums text-muted-foreground">
          {savedFilters.length} saved
        </div>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="text"
          value={saveName}
          onChange={(event) => onSaveNameChange(event.target.value)}
          placeholder="Filter name"
          className="h-8 min-w-0 flex-1 rounded border border-border bg-background/60 px-2 text-[12px] text-foreground placeholder:text-muted-foreground/60 outline-none focus:border-primary/40"
        />
        <Button
          type="button"
          size="sm"
          variant="outline"
          onClick={onSave}
          disabled={!saveName.trim()}
        >
          Save
        </Button>
      </div>

      {saveError ? (
        <div className="text-[11px] text-destructive">{saveError}</div>
      ) : null}

      {savedFilters.length > 0 ? (
        <div className="max-h-40 space-y-1 overflow-y-auto pr-1">
          {savedFilters.map((filter) => {
            const filterExpression = getExpressionModelExpression(filter.expression);
            return (
              <div
                key={filter.id}
                className="flex items-start gap-2 rounded border border-border bg-background/40 px-2 py-1.5"
              >
                <button
                  type="button"
                  onClick={() => onLoad(filter)}
                  className="min-w-0 flex-1 text-left"
                >
                  <div className="truncate text-[12px] font-medium text-foreground hover:text-primary">
                    {filter.name}
                  </div>
                  <div className="truncate font-mono text-[10px] text-muted-foreground">
                    {filterExpression || "Empty expression"}
                  </div>
                </button>
                <Button
                  type="button"
                  size="icon-xs"
                  variant="ghost"
                  onClick={() => onDelete(filter.id)}
                  aria-label={`Delete saved filter ${filter.name}`}
                >
                  <Trash2 className="h-3 w-3" />
                </Button>
              </div>
            );
          })}
        </div>
      ) : (
        <div className="rounded border border-dashed border-border px-3 py-4 text-[11px] text-muted-foreground">
          No saved filters yet.
        </div>
      )}
    </div>
  );
}