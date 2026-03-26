import { ChevronRight, Ellipsis, Info, Plus, Save } from "lucide-react";
import { useEffect, useState, type Dispatch, type SetStateAction } from "react";
import {
  ExpressionSyntaxHelpButton,
  ManualExpressionEditor,
} from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { SavedSignalDefinition } from "@/features/analysis/lib/signal-presets";
import type { SignalCatalogEntry } from "./types";

interface SignalSidePanelProps {
  canSaveSignal: boolean;
  draftSignal: SavedSignalDefinition;
  editorError: string | null;
  hasSavedSignals: boolean;
  includeValidationError: string | null;
  includeValidationPending: boolean;
  isCreatingSignal: boolean;
  isEditingSignal: boolean;
  plottedSignalIds: string[];
  savedSignals: SavedSignalDefinition[];
  selectedSignalId: string | null;
  showSignalEditor: boolean;
  signalCatalog: SignalCatalogEntry[];
  signalPanelMode: "list" | "create" | "edit";
  exitSignalEditorMode: () => void;
  handleDeleteSignal: (signalId: string) => void;
  handleSaveSignal: () => void;
  selectSignal: (signalId: string) => void;
  setDraftSignal: Dispatch<SetStateAction<SavedSignalDefinition>>;
  setEditorError: Dispatch<SetStateAction<string | null>>;
  startNewSignal: () => void;
  surface?: "card" | "sheet";
  togglePlottedSignal: (signalId: string) => void;
  valueValidationError: string | null;
  valueValidationPending: boolean;
}

export function SignalSidePanel({
  canSaveSignal,
  draftSignal,
  editorError,
  hasSavedSignals,
  includeValidationError,
  includeValidationPending,
  isCreatingSignal,
  isEditingSignal,
  plottedSignalIds,
  savedSignals,
  selectedSignalId,
  showSignalEditor,
  signalCatalog,
  signalPanelMode,
  exitSignalEditorMode,
  handleDeleteSignal,
  handleSaveSignal,
  selectSignal,
  setDraftSignal,
  setEditorError,
  startNewSignal,
  surface = "card",
  togglePlottedSignal,
  valueValidationError,
  valueValidationPending,
}: Readonly<SignalSidePanelProps>) {
  const [showIncludeEditor, setShowIncludeEditor] = useState(() => Boolean(draftSignal.includeExpression.trim()));

  useEffect(() => {
    if (!showSignalEditor) {
      return;
    }

    setShowIncludeEditor(Boolean(draftSignal.includeExpression.trim()));
  }, [draftSignal.includeExpression, selectedSignalId, showSignalEditor, signalPanelMode]);

  return (
    <div className="h-full min-h-0 overflow-hidden">
      <div
        className={cn(
          "flex h-full min-h-0 flex-col overflow-hidden bg-card/20",
          surface === "sheet" ? "bg-card" : "",
        )}
      >
        <div className="grid auto-rows-min items-start gap-2 border-b border-border px-3 py-3">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <div className="flex items-center gap-2 text-sm font-medium text-foreground">
                <span>Signals</span>
                {signalPanelMode === "list" ? (
                  <Badge variant="outline" className="text-[10px] font-medium text-muted-foreground">
                    {savedSignals.length} saved
                  </Badge>
                ) : null}
                {isCreatingSignal ? (
                  <Badge className="text-[10px] font-medium">
                    Creating
                  </Badge>
                ) : isEditingSignal ? (
                  <Badge className="text-[10px] font-medium">
                    Editing
                  </Badge>
                ) : null}
              </div>
              <div className="mt-1 text-[10px] text-muted-foreground">
                {isCreatingSignal
                  ? "Create a derived signal from the current capture."
                  : isEditingSignal
                    ? "Update the selected signal."
                    : "Save signal definitions and check the ones you want plotted."}
              </div>
            </div>
          </div>
        </div>
        <div className="min-h-0 flex-1 overflow-hidden px-3 py-3">
          <div className={cn("space-y-3", showSignalEditor ? "flex h-full min-h-0 flex-col space-y-0" : "") }>
            {signalPanelMode === "list" && hasSavedSignals ? (
              <section className="space-y-3">
                <div className="space-y-2">
                  <button
                    type="button"
                    onClick={startNewSignal}
                    className="flex w-full items-center justify-between gap-3 rounded-lg border border-dashed border-border bg-background/70 px-3 py-2.5 text-left text-foreground transition-colors hover:border-primary/30 hover:bg-background focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35 focus-visible:ring-offset-0"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[11px] font-medium">Create Signal</div>
                      <div className="mt-1 text-[10px] text-muted-foreground/90">
                        Add a derived signal definition.
                      </div>
                    </div>
                    <Plus className="h-3.5 w-3.5 text-primary" />
                  </button>
                  {savedSignals.map((signal) => {
                    const isPlotted = plottedSignalIds.includes(signal.id);
                    const isSelected = selectedSignalId === signal.id;
                    const signalValue = signal.valueExpression.trim() || "None";
                    const signalFilter = signal.includeExpression.trim() || "All messages";
                    return (
                      <div
                        key={signal.id}
                        className={cn(
                          "group flex items-center gap-2.5 rounded-lg border px-3 py-2.5 transition-colors",
                          isPlotted
                            ? "border-primary/30 bg-primary/10 text-foreground"
                            : "border-border/80 bg-background/40 text-muted-foreground hover:border-border hover:bg-accent/20 hover:text-foreground",
                          isSelected ? "ring-1 ring-inset ring-foreground/10" : "",
                        )}
                      >
                        <label className="flex shrink-0 cursor-pointer items-center">
                          <input
                            type="checkbox"
                            checked={isPlotted}
                            onChange={() => togglePlottedSignal(signal.id)}
                            className="h-3.5 w-3.5 rounded border-border bg-background/70 text-primary accent-[color:var(--primary)]"
                          />
                        </label>
                        <div className="min-w-0 flex-1">
                          <div className="min-w-0 flex-1">
                            <div className="flex min-w-0 items-center gap-2">
                              <div className="min-w-0 truncate text-[11px] font-medium text-foreground">{signal.name}</div>
                              {signal.includeExpression.trim() ? (
                                <span className="shrink-0 text-[9px] font-medium uppercase tracking-[0.12em] text-muted-foreground/80">
                                  Filtered
                                </span>
                              ) : null}
                            </div>
                          </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-1">
                          <div className="group/info relative flex shrink-0 items-center">
                            <button
                              type="button"
                              aria-label={`Signal details for ${signal.name}`}
                              className="inline-flex size-6 items-center justify-center rounded-md text-muted-foreground/75 transition-colors hover:bg-accent hover:text-foreground focus-visible:bg-accent focus-visible:text-foreground focus-visible:outline-none"
                            >
                              <Info className="h-3.5 w-3.5" />
                            </button>
                            <div className="pointer-events-none absolute right-0 top-8 z-20 w-64 rounded border border-border bg-popover px-3 py-2 text-[10px] text-popover-foreground opacity-0 shadow-lg transition-opacity duration-100 group-hover/info:opacity-100 group-focus-within/info:opacity-100">
                              <div className="space-y-1">
                                <div>
                                  <span className="font-medium text-foreground">Value:</span>{" "}
                                  <span className="font-mono text-muted-foreground">{signalValue}</span>
                                </div>
                                <div>
                                  <span className="font-medium text-foreground">Filter:</span>{" "}
                                  <span className="text-muted-foreground">{signalFilter}</span>
                                </div>
                              </div>
                            </div>
                          </div>
                          <details className="relative shrink-0">
                            <summary
                              aria-label={`Actions for ${signal.name}`}
                              className="flex size-6 cursor-pointer list-none items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none"
                            >
                              <Ellipsis className="h-3.5 w-3.5" />
                            </summary>
                            <div className="absolute right-0 top-7 z-10 min-w-32 rounded-lg border border-border bg-popover p-1 shadow-lg">
                              <button
                                type="button"
                                onClick={() => selectSignal(signal.id)}
                                className="flex w-full rounded-md px-2 py-1.5 text-left text-[11px] text-foreground transition-colors hover:bg-accent"
                              >
                                Edit
                              </button>
                              <button
                                type="button"
                                onClick={() => handleDeleteSignal(signal.id)}
                                className="flex w-full rounded-md px-2 py-1.5 text-left text-[11px] text-destructive transition-colors hover:bg-destructive/10"
                              >
                                Delete
                              </button>
                            </div>
                          </details>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>
            ) : null}

            {showSignalEditor ? (
              <section className="flex min-h-0 flex-1 flex-col space-y-3">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="text-[10px] font-medium text-foreground">
                      {isCreatingSignal ? "New Signal" : "Signal Definition"}
                    </div>
                  </div>
                </div>

                <div className="min-h-0 flex-1 overflow-y-auto pr-1">
                  <div className="space-y-3">
                    <input
                      value={draftSignal.name}
                      onChange={(event) => {
                        setDraftSignal((current) => ({ ...current, name: event.target.value }));
                        if (editorError) {
                          setEditorError(null);
                        }
                      }}
                      placeholder="Signal name"
                      className="h-9 w-full rounded-lg border border-border bg-background/60 px-3 text-[12px] text-foreground outline-none focus:border-primary/40"
                    />

                    <div className="space-y-3">
                      <div className="space-y-1">
                        <div className="mb-1 flex items-center justify-between gap-2">
                          <span className="text-[10px] font-medium text-foreground">
                            Value Expression
                          </span>
                          <div className="flex items-center gap-2">
                            <span className="text-[10px] text-muted-foreground">
                              Number to plot for each matching message
                            </span>
                            <ExpressionSyntaxHelpButton
                              validationState={
                                valueValidationPending
                                  ? "validating"
                                  : valueValidationError
                                    ? "invalid"
                                    : draftSignal.valueExpression.trim()
                                      ? "valid"
                                      : "idle"
                              }
                              validationMessage={valueValidationError}
                            />
                          </div>
                        </div>
                        <ManualExpressionEditor
                          value={draftSignal.valueExpression}
                          signals={signalCatalog}
                          onChange={(value) => {
                            setDraftSignal((current) => ({
                              ...current,
                              valueExpression: value,
                            }));
                            if (editorError) {
                              setEditorError(null);
                            }
                          }}
                          placeholder="udp.length * 8"
                          validationState={
                            valueValidationPending
                              ? "validating"
                              : valueValidationError
                                ? "invalid"
                                : draftSignal.valueExpression.trim()
                                  ? "valid"
                                  : "idle"
                          }
                          validationMessage={valueValidationError}
                        />
                      </div>

                      <div className="space-y-1">
                        <button
                          type="button"
                          onClick={() => setShowIncludeEditor((current) => !current)}
                          className="flex w-full items-center justify-between gap-3 rounded-lg border border-border/80 bg-background/40 px-3 py-2 text-left transition-colors hover:border-border hover:bg-accent/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35 focus-visible:ring-offset-0"
                        >
                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              <ChevronRight
                                className={cn(
                                  "h-3.5 w-3.5 text-muted-foreground transition-transform",
                                  showIncludeEditor ? "rotate-90" : "rotate-0",
                                )}
                              />
                              <span className="text-[10px] font-medium text-foreground">
                                Optional Filter
                              </span>
                            </div>
                            <div className="mt-1 pl-5 text-[10px] text-muted-foreground">
                              {draftSignal.includeExpression.trim()
                                ? "Only matching messages will contribute points."
                                : "Add this only if not every message should contribute."}
                            </div>
                          </div>
                        </button>
                        {showIncludeEditor ? (
                          <ManualExpressionEditor
                            value={draftSignal.includeExpression}
                            signals={signalCatalog}
                            onChange={(value) => {
                              setDraftSignal((current) => ({
                                ...current,
                                includeExpression: value,
                              }));
                              if (editorError) {
                                setEditorError(null);
                              }
                            }}
                            placeholder="dhcp || udp.dst_port == 67"
                            validationState={
                              includeValidationPending
                                ? "validating"
                                : includeValidationError
                                  ? "invalid"
                                  : draftSignal.includeExpression.trim()
                                    ? "valid"
                                    : "idle"
                            }
                            validationMessage={includeValidationError}
                          />
                        ) : null}
                      </div>
                    </div>

                    {editorError ? (
                      <div className="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-destructive">{editorError}</div>
                    ) : null}
                  </div>
                </div>
              </section>
            ) : !hasSavedSignals ? (
              <div className="rounded-lg border border-dashed border-border px-4 py-5 text-center">
                <div className="text-[11px] font-medium text-foreground">No saved signals yet</div>
                <div className="mt-1 text-[10px] text-muted-foreground">
                  Capture signals are available, but you have not created a saved derived signal yet.
                </div>
                <Button
                  type="button"
                  onClick={startNewSignal}
                  size="xs"
                  className="mt-3"
                >
                  <Plus className="h-3 w-3" />
                  Create Signal
                </Button>
              </div>
            ) : null}
          </div>
        </div>
        {showSignalEditor ? (
          <div className="sticky bottom-0 flex h-14 shrink-0 items-center justify-between gap-2 border-t border-border bg-card/20 px-3 py-3 backdrop-blur">
            <Button
              type="button"
              onClick={exitSignalEditorMode}
              variant="ghost"
              size="xs"
            >
              Cancel
            </Button>
            <Button
              type="button"
              onClick={handleSaveSignal}
              disabled={!canSaveSignal}
              size="xs"
            >
              <Save className="h-3 w-3" />
              {isCreatingSignal ? "Create Signal" : "Save Changes"}
            </Button>
          </div>
        ) : null}
      </div>
    </div>
  );
}
