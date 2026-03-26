import { useEffect, useMemo, useState } from "react";
import { ExpressionBuilderEditor } from "@/features/analysis/components/expression-dialog/expression-builder-editor";
import { ManualExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import { SavedFiltersPanel } from "@/features/analysis/components/expression-dialog/saved-filters-panel";
import { collectSignals } from "@/features/analysis/components/expression-dialog/signal-catalog";
import {
  Dialog,
  DialogBody,
  DialogClose,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import {
  cloneExpressionModel,
  createExpressionModel,
  getExpressionModelExpression,
  setExpressionModelMode,
  updateManualExpression,
  type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";
import {
  deleteExpressionFilter,
  listSavedExpressionFilters,
  saveExpressionFilter,
  type SavedExpressionFilter,
} from "@/features/analysis/lib/expression-presets";
import { evaluateCaptureExpression } from "@/features/analysis/lib/parser-client";
import type { ParsedCapture } from "@/features/analysis/types/analysis";

interface ExpressionDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  capture: ParsedCapture;
  expression: ExpressionModel;
  onApply: (expression: ExpressionModel) => void;
  expressionError?: string | null;
  onValidateExpression?: (expression: string) => Promise<void>;
}

export function ExpressionDialog({
  open,
  onOpenChange,
  capture,
  expression,
  onApply,
  expressionError,
  onValidateExpression,
}: Readonly<ExpressionDialogProps>) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPopup className="w-[min(calc(100vw-2rem),820px)]">
        {open && (
          <ExpressionDialogContent
            capture={capture}
            expression={expression}
            onApply={onApply}
            onClose={() => onOpenChange(false)}
            expressionError={expressionError}
            onValidateExpression={onValidateExpression}
          />
        )}
      </DialogPopup>
    </Dialog>
  );
}

function ExpressionDialogContent({
  capture,
  expression,
  onApply,
  onClose,
  expressionError,
  onValidateExpression,
}: Readonly<{
  capture: ParsedCapture;
  expression: ExpressionModel;
  onApply: (expression: ExpressionModel) => void;
  onClose: () => void;
  expressionError?: string | null;
  onValidateExpression?: (expression: string) => Promise<void>;
}>) {
  const [draft, setDraft] = useState<ExpressionModel>(expression);
  const [savedFilters, setSavedFilters] = useState<SavedExpressionFilter[]>(() =>
    listSavedExpressionFilters(),
  );
  const [saveName, setSaveName] = useState("");
  const [saveError, setSaveError] = useState<string | null>(null);
  const [liveValidationError, setLiveValidationError] = useState<string | null>(expressionError ?? null);
  const [liveValidationPending, setLiveValidationPending] = useState(false);

  const signals = useMemo(() => collectSignals(capture), [capture]);
  const draftExpressionText = useMemo(
    () => getExpressionModelExpression(draft),
    [draft],
  );
  const activeValidation = draft.mode === "manual" ? liveValidationError : expressionError;

  useEffect(() => {
    if (draft.mode !== "manual") {
      setLiveValidationPending(false);
      setLiveValidationError(null);
      return;
    }

    const expressionText = draftExpressionText.trim();
    if (!expressionText) {
      setLiveValidationPending(false);
      setLiveValidationError(null);
      return;
    }

    const validateExpression = onValidateExpression
      ?? (async (expression: string) => {
        await evaluateCaptureExpression(expression, []);
      });

    let cancelled = false;
    const timeoutId = window.setTimeout(() => {
      if (cancelled) return;
      setLiveValidationPending(true);
      setLiveValidationError(null);

      void validateExpression(expressionText)
        .then(() => {
          if (cancelled) return;
          setLiveValidationError(null);
        })
        .catch((error: unknown) => {
          if (cancelled) return;
          setLiveValidationError(
            error instanceof Error ? error.message : "Failed to validate expression",
          );
        })
        .finally(() => {
          if (!cancelled) {
            setLiveValidationPending(false);
          }
        });
    }, 300);

    return () => {
      cancelled = true;
      window.clearTimeout(timeoutId);
    };
  }, [draft.mode, draftExpressionText, onValidateExpression]);

  function patchDraft(next: ExpressionModel) {
    setDraft(next);
  }

  function handleApply() {
    onApply(draft);
    onClose();
  }

  function handleSaveFilter() {
    try {
      const saved = saveExpressionFilter(saveName, draft);
      setSavedFilters(listSavedExpressionFilters());
      setSaveName(saved.name);
      setSaveError(null);
    } catch (error) {
      setSaveError(
        error instanceof Error ? error.message : "Failed to save expression filter",
      );
    }
  }

  function handleLoadFilter(filter: SavedExpressionFilter) {
    patchDraft(cloneExpressionModel(filter.expression));
    setSaveName(filter.name);
    setSaveError(null);
  }

  function handleDeleteFilter(id: string) {
    deleteExpressionFilter(id);
    setSavedFilters(listSavedExpressionFilters());
    setSaveError(null);
  }

  function handleClear() {
    onApply(createExpressionModel());
    onClose();
  }

  const isBuilderMode = draft.mode === "builder";

  return (
    <>
      <DialogHeader>
        <DialogTitle>Expression Filter</DialogTitle>
      </DialogHeader>

      <DialogBody className="space-y-4">
        <div className="flex items-center gap-1 rounded border border-border bg-background/40 p-0.5">
          <button
            type="button"
            onClick={() => patchDraft(setExpressionModelMode(draft, "builder"))}
            className={`flex-1 rounded px-3 py-1.5 text-xs font-medium transition-colors ${
              isBuilderMode
                ? "bg-primary/15 text-primary"
                : "text-muted-foreground hover:text-foreground"
            }`}
          >
            Visual Builder
          </button>
          <button
            type="button"
            onClick={() => patchDraft(setExpressionModelMode(draft, "manual"))}
            className={`flex-1 rounded px-3 py-1.5 text-xs font-medium transition-colors ${
              isBuilderMode
                ? "text-muted-foreground hover:text-foreground"
                : "bg-primary/15 text-primary"
            }`}
          >
            Manual Expression
          </button>
        </div>

        <SavedFiltersPanel
          savedFilters={savedFilters}
          saveName={saveName}
          saveError={saveError}
          onSaveNameChange={(value) => {
            setSaveName(value);
            if (saveError) setSaveError(null);
          }}
          onSave={handleSaveFilter}
          onLoad={handleLoadFilter}
          onDelete={handleDeleteFilter}
        />

        {isBuilderMode ? (
          <ExpressionBuilderEditor
            builder={draft.builder}
            signals={signals}
            signalFormats={capture.signalFormats}
            onChange={(builder) => patchDraft({ ...draft, builder })}
          />
        ) : (
          <ManualExpressionEditor
            value={draftExpressionText}
            signals={signals}
            onChange={(value) => patchDraft(updateManualExpression(draft, value))}
            validationState={
              liveValidationPending
                ? "validating"
                : activeValidation
                  ? "invalid"
                  : draftExpressionText.trim()
                    ? "valid"
                    : "idle"
            }
            validationMessage={activeValidation}
          />
        )}

        {activeValidation && isBuilderMode && (
          <div className="rounded border border-destructive/30 bg-destructive/5 px-3 py-2 text-xs text-destructive">
            {activeValidation}
          </div>
        )}
      </DialogBody>

      <DialogFooter>
        <Button
          variant="ghost"
          size="sm"
          className="text-xs text-muted-foreground"
          onClick={handleClear}
        >
          Clear Filter
        </Button>
        <DialogClose
          render={
            <Button variant="outline" size="sm" className="text-xs">
              Cancel
            </Button>
          }
        />
        <Button
          size="sm"
          className="text-xs"
          onClick={handleApply}
          disabled={draft.mode === "manual" && draftExpressionText.trim() !== "" && (liveValidationPending || activeValidation != null)}
        >
          Apply Filter
        </Button>
      </DialogFooter>
    </>
  );
}