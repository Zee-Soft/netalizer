import { Ellipsis, Info, PanelRightClose, Plus, Save, Trash2 } from "lucide-react";
import type { Dispatch, SetStateAction } from "react";
import { ManualExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { cn } from "@/lib/utils";
import type { SavedSignalDefinition } from "@/features/analysis/lib/signal-presets";
import type { SignalCatalogEntry } from "./types";

interface SignalSidePanelProps {
  canSaveSignal: boolean;
  confirmDeleteSignalId: string | null;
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
  closePanel?: () => void;
  exitSignalEditorMode: () => void;
  handleDeleteSignal: (signalId: string) => void;
  handleSaveSignal: () => void;
  selectSignal: (signalId: string) => void;
  setConfirmDeleteSignalId: (signalId: string | null) => void;
  setDraftSignal: Dispatch<SetStateAction<SavedSignalDefinition>>;
  setEditorError: Dispatch<SetStateAction<string | null>>;
  showPanelClose?: boolean;
  startNewSignal: () => void;
  surface?: "card" | "sheet";
  togglePlottedSignal: (signalId: string) => void;
  valueValidationError: string | null;
  valueValidationPending: boolean;
}

export function SignalSidePanel({
  canSaveSignal,
  confirmDeleteSignalId,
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
  closePanel,
  exitSignalEditorMode,
  handleDeleteSignal,
  handleSaveSignal,
  selectSignal,
  setConfirmDeleteSignalId,
  setDraftSignal,
  setEditorError,
  showPanelClose = false,
  startNewSignal,
  surface = "card",
  togglePlottedSignal,
  valueValidationError,
  valueValidationPending,
}: Readonly<SignalSidePanelProps>) {
  return (
    <div className="h-full min-h-0 overflow-hidden">
      <Card
        size="sm"
        className={cn(
          "h-full min-h-0 bg-card",
          surface === "sheet"
            ? "rounded-none border-0 shadow-none"
            : "rounded-xl border border-border/70 shadow-sm",
        )}
      >
        <CardHeader className="gap-2 border-b border-border/70">
          <CardTitle className="flex items-center gap-2 text-sm font-medium text-foreground">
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
              <Badge variant="outline" className="text-[10px] font-medium">
                Editing
              </Badge>
            ) : null}
          </CardTitle>
          <CardDescription className="text-[11px]">
            {isCreatingSignal
              ? "Define a new derived signal from the current capture."
              : isEditingSignal
                ? "Adjust the selected signal and save your changes."
                : "Create and reuse derived signals from the current capture."}
          </CardDescription>
          <CardAction className="flex items-center gap-1">
            {showSignalEditor ? (
              <Button
                type="button"
                variant="ghost"
                size="xs"
                onClick={exitSignalEditorMode}
              >
                {isCreatingSignal ? "Cancel" : "Back"}
              </Button>
            ) : null}
            {showPanelClose && closePanel ? (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={closePanel}
                aria-label="Hide signals panel"
              >
                <PanelRightClose className="h-4 w-4" />
                Hide
              </Button>
            ) : null}
          </CardAction>
        </CardHeader>
        <CardContent className="min-h-0 flex-1 overflow-hidden px-3 py-3">
          <div className={cn("space-y-2", isEditingSignal ? "flex h-full min-h-0 flex-col space-y-0" : "") }>
            {signalPanelMode === "list" && hasSavedSignals ? (
              <section className="space-y-2.5">
                <div className="text-[10px] text-muted-foreground">
                  Plot with the checkbox. Use actions to edit or delete.
                </div>
                <div className="space-y-2">
                  <button
                    type="button"
                    onClick={startNewSignal}
                    className="flex w-full items-center justify-between gap-3 rounded-xl border border-dashed border-primary/30 bg-primary/[0.06] px-3 py-2.5 text-left text-foreground transition-colors hover:border-primary/45 hover:bg-primary/[0.09] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/35 focus-visible:ring-offset-0"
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
                          "group flex items-center gap-2.5 rounded-xl border px-3 py-2.5 transition-colors",
                          isPlotted
                            ? "border-primary/35 bg-primary/[0.08] text-foreground"
                            : "border-border/80 bg-background/40 text-muted-foreground hover:border-border hover:bg-accent/30 hover:text-foreground",
                          isSelected ? "border-foreground/15 bg-accent/40" : "",
                        )}
                      >
                        <label className="flex shrink-0 cursor-pointer items-center">
                          <input
                            type="checkbox"
                            checked={isPlotted}
                            onChange={() => togglePlottedSignal(signal.id)}
                            aria-label={`Plot ${signal.name}`}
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
                            <div className="pointer-events-none absolute right-0 top-8 z-20 w-64 rounded-lg border border-border/70 bg-popover px-3 py-2 text-[10px] text-popover-foreground opacity-0 shadow-lg transition-opacity duration-100 group-hover/info:opacity-100 group-focus-within/info:opacity-100">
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
                          <div className="absolute right-0 top-7 z-10 min-w-32 rounded-lg border border-border/70 bg-popover p-1 shadow-lg">
                            <button
                              type="button"
                              onClick={() => selectSignal(signal.id)}
                              className="flex w-full rounded-sm px-2 py-1.5 text-left text-[11px] text-foreground transition-colors hover:bg-accent"
                            >
                              Edit
                            </button>
                            <button
                              type="button"
                              onClick={() => handleDeleteSignal(signal.id)}
                              className="flex w-full rounded-sm px-2 py-1.5 text-left text-[11px] text-destructive transition-colors hover:bg-destructive/10"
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
              <section className={cn("space-y-3", isEditingSignal ? "flex min-h-0 flex-1 flex-col" : "") }>
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="text-[10px] font-medium text-foreground">
                      {isCreatingSignal ? "New Signal" : "Signal Definition"}
                    </div>
                    <div className="mt-1 text-[11px] text-muted-foreground">
                      {isCreatingSignal
                        ? "Give the signal a name and define how points are produced."
                        : "Adjust the selected signal and save your changes."}
                    </div>
                  </div>
                </div>

                <div className={cn(isEditingSignal ? "min-h-0 flex-1 overflow-y-auto pr-1" : "") }>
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

                    <div className="text-[10px] text-muted-foreground">
                      Define one expression for the value and another for which messages should contribute points.
                    </div>

                    <div className="space-y-3">
                      <div className="space-y-1">
                        <div className="mb-1 flex items-center justify-between gap-2">
                          <span className="text-[10px] font-medium text-foreground">
                            Value Expression
                          </span>
                          <span className="text-[10px] text-muted-foreground">
                            Numeric result per included message
                          </span>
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
                        <div className="mb-1 flex items-center justify-between gap-2">
                          <span className="text-[10px] font-medium text-foreground">
                            Include Expression
                          </span>
                          <span className="text-[10px] text-muted-foreground">
                            Blank means every message is eligible
                          </span>
                        </div>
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
                      </div>
                    </div>

                    <div className="text-[10px] text-muted-foreground">
                      The value expression is evaluated only for messages that satisfy the include expression.
                    </div>

                    {editorError ? (
                      <div className="text-[11px] text-destructive">{editorError}</div>
                    ) : null}
                  </div>
                </div>

                {!isEditingSignal ? (
                  <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border/70 pt-3">
                    <Button
                      type="button"
                      onClick={handleSaveSignal}
                      disabled={!canSaveSignal}
                      size="xs"
                    >
                      <Save className="h-3 w-3" />
                      Create Signal
                    </Button>
                  </div>
                ) : null}
              </section>
            ) : !hasSavedSignals ? (
              <div className="rounded-xl border border-dashed border-border px-4 py-5 text-center">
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
        </CardContent>
        {isEditingSignal ? (
          <CardFooter className="sticky bottom-0 shrink-0 items-center justify-between gap-2 border-t border-border/70 bg-card px-3 py-3">
            <div className="flex flex-wrap items-center gap-1.5">
              {selectedSignalId ? (
                confirmDeleteSignalId === selectedSignalId ? (
                  <>
                    <Button
                      type="button"
                      onClick={() => setConfirmDeleteSignalId(null)}
                      variant="ghost"
                      size="xs"
                    >
                      Cancel
                    </Button>
                    <Button
                      type="button"
                      onClick={() => handleDeleteSignal(selectedSignalId)}
                      variant="destructive"
                      size="xs"
                    >
                      <Trash2 className="h-3 w-3" />
                      Confirm Delete
                    </Button>
                  </>
                ) : (
                  <Button
                    type="button"
                    onClick={() => setConfirmDeleteSignalId(selectedSignalId)}
                    variant="ghost"
                    size="xs"
                    className="text-muted-foreground hover:text-destructive"
                  >
                    <Trash2 className="h-3 w-3" />
                    Delete
                  </Button>
                )
              ) : null}
            </div>
            <Button
              type="button"
              onClick={handleSaveSignal}
              disabled={!canSaveSignal}
              size="xs"
            >
              <Save className="h-3 w-3" />
              Save Changes
            </Button>
          </CardFooter>
        ) : null}
      </Card>
    </div>
  );
}
