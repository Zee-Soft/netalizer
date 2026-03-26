import { Plus, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ClauseValueInput,
  isRestrictedComparisonFormat,
  isMaskedAddressOperator,
} from "@/components/analysis/expression-dialog/clause-value-input";
import { SavedFiltersPanel } from "@/components/analysis/expression-dialog/saved-filters-panel";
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
  addExpressionBuilderClause,
  addExpressionBuilderGroup,
  buildExpressionBuilderExpression,
  buildGroupExpression,
  clearExpressionBuilder,
  createExpressionModel,
  getExpressionModelExpression,
  removeExpressionBuilderClause,
  removeExpressionBuilderGroup,
  replaceExpressionBuilder,
  setExpressionBuilderActiveTarget,
  cloneExpressionModel,
  setExpressionModelMode,
  updateExpressionBuilderClause,
  updateExpressionBuilderGroup,
  updateManualExpression,
  type ExpressionBuilderGroupMode,
  type ExpressionBuilderOperator,
  type ExpressionModel,
} from "@/lib/expression-builder";
import {
  deleteExpressionFilter,
  listSavedExpressionFilters,
  saveExpressionFilter,
  type SavedExpressionFilter,
} from "@/lib/expression-presets";
import { formatSignalValue, getSignalFormat } from "@/lib/signal-format";
import type { ParsedCapture } from "@/types/analysis";

interface SignalEntry {
  path: string;
  count: number;
  sample: string;
  format?: string;
  protocol: string;
}

interface SignalGroup {
  protocol: string;
  signals: SignalEntry[];
}

const TOKEN_RE = /[a-zA-Z0-9_.]/;

function getProtocolPrefix(path: string) {
  const prefix = path.split(".", 1)[0]?.trim();
  return prefix || "other";
}

function getTokenAtCursor(text: string, cursor: number) {
  let start = cursor;
  let end = cursor;
  while (start > 0 && TOKEN_RE.test(text[start - 1])) start--;
  while (end < text.length && TOKEN_RE.test(text[end])) end++;
  return { token: text.slice(start, end), start, end };
}

function collectSignals(capture: ParsedCapture): SignalEntry[] {
  const signals = new Map<string, { count: number; sample: string; format?: string }>();

  for (const [path, format] of Object.entries(capture.signalFormats)) {
    signals.set(path, {
      count: 0,
      sample: "",
      format,
    });
  }

  for (const message of capture.messages) {
    for (const [path, value] of Object.entries(message.flattenedSignals)) {
      const format = getSignalFormat(
        capture.signalFormats,
        path,
        value,
        message.flattenedSignals,
      );
      const sample = formatSignalValue(
        value,
        format,
        path,
        message.flattenedSignals,
      );
      const existing = signals.get(path);
      if (existing) {
        existing.count += 1;
        if (!existing.sample && sample) {
          existing.sample = sample;
        }
        if (!existing.format && format) {
          existing.format = format;
        }
        continue;
      }
      signals.set(path, {
        count: 1,
        sample,
        format,
      });
    }
  }

  return [...signals.entries()]
    .map(([path, meta]) => ({
      path,
      count: meta.count,
      sample: meta.sample || meta.format || "",
      format: meta.format ?? capture.signalFormats[path],
      protocol: getProtocolPrefix(path),
    }))
    .sort(
      (a, b) =>
        a.protocol.localeCompare(b.protocol) ||
        b.count - a.count ||
        a.path.localeCompare(b.path),
    );
}

function groupSignalsByProtocol(signals: SignalEntry[]): SignalGroup[] {
  const grouped = new Map<string, SignalEntry[]>();

  for (const signal of signals) {
    const existing = grouped.get(signal.protocol);
    if (existing) {
      existing.push(signal);
      continue;
    }
    grouped.set(signal.protocol, [signal]);
  }

  return [...grouped.entries()].map(([protocol, protocolSignals]) => ({
    protocol,
    signals: protocolSignals,
  }));
}

interface ExpressionDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  capture: ParsedCapture;
  expression: ExpressionModel;
  onApply: (expression: ExpressionModel) => void;
  expressionError?: string | null;
}

export function ExpressionDialog({
  open,
  onOpenChange,
  capture,
  expression,
  onApply,
  expressionError,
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
}: Readonly<{
  capture: ParsedCapture;
  expression: ExpressionModel;
  onApply: (expression: ExpressionModel) => void;
  onClose: () => void;
  expressionError?: string | null;
}>) {
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const suggestionsRef = useRef<HTMLDivElement | null>(null);
  const [draft, setDraft] = useState<ExpressionModel>(expression);
  const [cursorPos, setCursorPos] = useState(0);
  const [suggestionIndex, setSuggestionIndex] = useState(0);
  const [suggestionsOpen, setSuggestionsOpen] = useState(false);
  const [builderDropdownIndex, setBuilderDropdownIndex] = useState(0);
  const [savedFilters, setSavedFilters] = useState<SavedExpressionFilter[]>(() =>
    listSavedExpressionFilters(),
  );
  const [saveName, setSaveName] = useState("");
  const [saveError, setSaveError] = useState<string | null>(null);
  const [dropdownRect, setDropdownRect] = useState<{
    top: number;
    left: number;
    width: number;
  } | null>(null);

  const signals = useMemo(() => collectSignals(capture), [capture]);
  const signalFormatByPath = useMemo(
    () => new Map(signals.map((signal) => [signal.path, signal.format])),
    [signals],
  );

  // Filtered signal list for the active clause's signal-path input
  const builderFilteredSignals = useMemo(() => {
    const target = draft.builder.activeTarget;
    if (!target) return [];
    const group = draft.builder.groups.find((g) => g.id === target.groupId);
    const clause = group?.clauses.find((c) => c.id === target.clauseId);
    const query = (clause?.signalPath ?? "").trim().toLowerCase();
    if (!query) return signals;
    // Exact match → show all signals so the user can pick a different one
    const isExact = signals.some((s) => s.path === clause?.signalPath);
    if (isExact) return signals;
    return signals.filter((s) => s.path.toLowerCase().includes(query));
  }, [draft.builder.activeTarget, draft.builder.groups, signals]);

  const builderSignalGroups = useMemo(
    () => groupSignalsByProtocol(builderFilteredSignals),
    [builderFilteredSignals],
  );

  const draftExpressionText = useMemo(
    () => getExpressionModelExpression(draft),
    [draft],
  );
  const builderExpression = useMemo(
    () => buildExpressionBuilderExpression(draft.builder),
    [draft.builder],
  );

  function patchDraft(next: ExpressionModel) {
    setDraft(next);
  }

  function replaceBuilder(nextBuilder: ExpressionModel["builder"]) {
    patchDraft(replaceExpressionBuilder(draft, nextBuilder));
  }

  // ── Autocomplete helpers ──
  const autocompleteSuggestions = useMemo(() => {
    if (!suggestionsOpen) return [];
    const { token } = getTokenAtCursor(draftExpressionText, cursorPos);
    if (token.length < 1) return [];
    const q = token.toLowerCase();
    return signals
      .filter((s) => s.path.toLowerCase().includes(q) && s.path !== token)
      .slice(0, 12);
  }, [suggestionsOpen, draftExpressionText, cursorPos, signals]);

  const syncCursorAndSuggestions = useCallback(
    (textarea: HTMLTextAreaElement) => {
      const pos = textarea.selectionStart;
      setCursorPos(pos);
      const text = textarea.value;
      const { token } = getTokenAtCursor(text, pos);
      if (token.length >= 1) {
        setSuggestionsOpen(true);
        setSuggestionIndex(0);
      } else {
        setSuggestionsOpen(false);
      }
    },
    [],
  );

  function acceptSuggestion(signalPath: string) {
    const text = draftExpressionText;
    const { start, end } = getTokenAtCursor(text, cursorPos);
    const newText = text.slice(0, start) + signalPath + text.slice(end);
    const newCaret = start + signalPath.length;
    patchDraft(updateManualExpression(draft, newText));
    setSuggestionsOpen(false);

    requestAnimationFrame(() => {
      const ta = textareaRef.current;
      if (!ta) return;
      ta.focus();
      ta.setSelectionRange(newCaret, newCaret);
    });
  }

  // Close suggestions when clicking outside
  useEffect(() => {
    if (!suggestionsOpen) return;
    function handleClickOutside(e: MouseEvent) {
      const ta = textareaRef.current;
      const sg = suggestionsRef.current;
      if (
        ta &&
        !ta.contains(e.target as Node) &&
        sg &&
        !sg.contains(e.target as Node)
      ) {
        setSuggestionsOpen(false);
      }
    }
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [suggestionsOpen]);

  function updateDropdownRect(input: HTMLInputElement) {
    const rect = input.getBoundingClientRect();
    setDropdownRect({
      top: rect.bottom + 4,
      left: rect.left,
      width: rect.width,
    });
  }

  function pickBuilderSignal(
    groupId: string,
    clauseId: string,
    signalPath: string,
  ) {
    const signalFormat = signalFormatByPath.get(signalPath) ?? capture.signalFormats[signalPath];
    const group = draft.builder.groups.find((candidate) => candidate.id === groupId);
    const clause = group?.clauses.find((candidate) => candidate.id === clauseId);

    replaceBuilder(
      setExpressionBuilderActiveTarget(
        updateExpressionBuilderClause(draft.builder, groupId, clauseId, {
          signalPath,
          signalFormat,
          ...(isRestrictedComparisonFormat(signalFormat) && clause && !isMaskedAddressOperator(clause.operator)
            ? { operator: "==" as const }
            : {}),
        }),
        null,
      ),
    );
  }

  function updateBuilderClauseSignalPath(
    groupId: string,
    clauseId: string,
    signalPath: string,
  ) {
    const signalFormat = signalFormatByPath.get(signalPath) ?? capture.signalFormats[signalPath];
    const group = draft.builder.groups.find((candidate) => candidate.id === groupId);
    const clause = group?.clauses.find((candidate) => candidate.id === clauseId);

    replaceBuilder(
      updateExpressionBuilderClause(draft.builder, groupId, clauseId, {
        signalPath,
        signalFormat,
        ...(isRestrictedComparisonFormat(signalFormat) && clause && !isMaskedAddressOperator(clause.operator)
          ? { operator: "==" as const }
          : {}),
      }),
    );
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
        {/* ── Mode tabs ── */}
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

        {/* ── Builder mode ── */}
        {isBuilderMode ? (
          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-muted-foreground">
                Query Groups
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() =>
                    replaceBuilder(addExpressionBuilderGroup(draft.builder))
                  }
                  className="inline-flex h-6 items-center gap-1 rounded border border-border bg-background/70 px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
                >
                  <Plus className="h-3 w-3" />
                  Add Group
                </button>
                <button
                  type="button"
                  onClick={() => replaceBuilder(clearExpressionBuilder())}
                  className="inline-flex h-6 items-center rounded border border-border bg-background/70 px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
                >
                  Reset
                </button>
              </div>
            </div>

            <div className="space-y-2">
              {draft.builder.groups.map((group, groupIndex) => {
                const groupExpr = buildGroupExpression(group);
                const isActiveGroup =
                  draft.builder.activeTarget?.groupId === group.id;
                const isAll = group.mode === "all";
                const pillColor = isAll
                  ? "bg-sky-500/10 text-sky-400 border-sky-500/20 hover:bg-sky-500/15"
                  : "bg-amber-500/10 text-amber-400 border-amber-500/20 hover:bg-amber-500/15";

                return (
                  <div key={group.id}>
                    {/* AND separator between groups */}
                    {groupIndex > 0 && (
                      <div className="flex items-center gap-2 px-4 py-1">
                        <div className="h-px flex-1 bg-border" />
                        <span className="text-[10px] font-bold uppercase tracking-widest text-primary">
                          AND
                        </span>
                        <div className="h-px flex-1 bg-border" />
                      </div>
                    )}

                    {/* Everlaw-style vertical container */}
                    <div
                      className={`flex overflow-hidden rounded-lg border transition-colors ${
                        isActiveGroup ? "border-primary/40" : "border-border"
                      }`}
                    >
                      {/* ── Left operator pill ── */}
                      <button
                        type="button"
                        onClick={() =>
                          replaceBuilder(
                            updateExpressionBuilderGroup(
                              draft.builder,
                              group.id,
                              (c) => ({
                                ...c,
                                mode:
                                  c.mode === "all"
                                    ? ("any" as ExpressionBuilderGroupMode)
                                    : ("all" as ExpressionBuilderGroupMode),
                              }),
                            ),
                          )
                        }
                        className={`flex w-10 shrink-0 cursor-pointer flex-col items-center justify-center border-r transition-colors ${pillColor}`}
                        title={`Click to switch to ${isAll ? "OR" : "AND"}`}
                      >
                        <span className="select-none text-[11px] font-bold uppercase tracking-widest [writing-mode:vertical-rl] rotate-180">
                          {isAll ? "AND" : "OR"}
                        </span>
                      </button>

                      {/* ── Right: clauses + controls ── */}
                      <div className="flex-1 space-y-1.5 bg-background/30 p-2.5">
                        {/* Group controls row */}
                        <div className="flex items-center justify-between">
                          <div className="flex items-center gap-1.5">
                            <button
                              type="button"
                              onClick={() =>
                                replaceBuilder(
                                  updateExpressionBuilderGroup(
                                    draft.builder,
                                    group.id,
                                    (c) => ({
                                      ...c,
                                      negated: !c.negated,
                                    }),
                                  ),
                                )
                              }
                              className={`inline-flex h-5 items-center rounded px-1.5 text-[10px] font-bold uppercase tracking-wider transition-colors ${
                                group.negated
                                  ? "bg-red-500/15 text-red-400"
                                  : "text-muted-foreground/60 hover:text-muted-foreground"
                              }`}
                            >
                              NOT
                            </button>
                            {groupExpr && (
                              <span className="min-w-0 truncate font-mono text-[10px] text-muted-foreground/50">
                                {groupExpr}
                              </span>
                            )}
                          </div>
                          <button
                            type="button"
                            onClick={() =>
                              replaceBuilder(
                                removeExpressionBuilderGroup(
                                  draft.builder,
                                  group.id,
                                ),
                              )
                            }
                            className="inline-flex h-5 w-5 items-center justify-center rounded text-muted-foreground/60 transition-colors hover:text-destructive"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>

                        {/* Clause rows */}
                        {group.clauses.map((clause) => {
                          const isActiveClause =
                            draft.builder.activeTarget?.groupId === group.id &&
                            draft.builder.activeTarget?.clauseId === clause.id;
                          const clauseSignalFormat =
                            clause.signalFormat ??
                            signalFormatByPath.get(clause.signalPath) ??
                            capture.signalFormats[clause.signalPath];

                          return (
                            <div
                              key={clause.id}
                              className="grid grid-cols-[minmax(0,1fr)_80px_minmax(0,1fr)_24px] items-center gap-1.5"
                            >
                              {/* Signal path combobox */}
                              <div>
                                <input
                                  value={clause.signalPath}
                                  onFocus={(e) => {
                                    replaceBuilder(
                                      setExpressionBuilderActiveTarget(
                                        draft.builder,
                                        {
                                          groupId: group.id,
                                          clauseId: clause.id,
                                        },
                                      ),
                                    );
                                    setBuilderDropdownIndex(0);
                                    updateDropdownRect(e.currentTarget);
                                  }}
                                  onBlur={(e) => {
                                    // Keep dropdown open if clicking inside it
                                    if (
                                      (
                                        e.relatedTarget as HTMLElement
                                      )?.closest?.("[data-signal-dropdown]")
                                    )
                                      return;
                                    replaceBuilder(
                                      setExpressionBuilderActiveTarget(
                                        draft.builder,
                                        null,
                                      ),
                                    );
                                    setDropdownRect(null);
                                  }}
                                  onChange={(e) => {
                                    updateBuilderClauseSignalPath(
                                      group.id,
                                      clause.id,
                                      e.target.value,
                                    );
                                    setBuilderDropdownIndex(0);
                                    updateDropdownRect(e.target);
                                  }}
                                  onKeyDown={(e) => {
                                    if (
                                      !isActiveClause ||
                                      builderFilteredSignals.length === 0
                                    )
                                      return;
                                    if (e.key === "ArrowDown") {
                                      e.preventDefault();
                                      setBuilderDropdownIndex((i) =>
                                        i < builderFilteredSignals.length - 1
                                          ? i + 1
                                          : 0,
                                      );
                                    } else if (e.key === "ArrowUp") {
                                      e.preventDefault();
                                      setBuilderDropdownIndex((i) =>
                                        i > 0
                                          ? i - 1
                                          : builderFilteredSignals.length - 1,
                                      );
                                    } else if (
                                      e.key === "Enter" ||
                                      e.key === "Tab"
                                    ) {
                                      if (
                                        builderFilteredSignals[
                                          builderDropdownIndex
                                        ]
                                      ) {
                                        e.preventDefault();
                                        pickBuilderSignal(
                                          group.id,
                                          clause.id,
                                          builderFilteredSignals[
                                            builderDropdownIndex
                                          ].path,
                                        );
                                      }
                                    } else if (e.key === "Escape") {
                                      e.preventDefault();
                                      replaceBuilder(
                                        setExpressionBuilderActiveTarget(
                                          draft.builder,
                                          null,
                                        ),
                                      );
                                    }
                                  }}
                                  placeholder="Signal path"
                                  className={`h-7 w-full rounded border bg-background/90 px-2 font-mono text-xs text-foreground placeholder:text-muted-foreground/60 outline-none ${
                                    isActiveClause
                                      ? "border-primary/40"
                                      : "border-border"
                                  }`}
                                />
                                {isActiveClause &&
                                  builderFilteredSignals.length > 0 &&
                                  dropdownRect &&
                                  (() => {
                                    let flatIndex = -1;

                                    return createPortal(
                                      <div
                                        data-signal-dropdown
                                        tabIndex={-1}
                                        style={{
                                          position: "fixed",
                                          top: dropdownRect.top,
                                          left: dropdownRect.left,
                                          width: dropdownRect.width,
                                        }}
                                        className="z-[100] max-h-48 overflow-y-auto rounded-lg border border-border bg-background shadow-lg"
                                      >
                                        {builderSignalGroups.map((signalGroup) => (
                                          <div key={signalGroup.protocol}>
                                            <div className="border-b border-border/50 bg-muted/40 px-2 py-1 text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                                              {signalGroup.protocol}
                                            </div>
                                            {signalGroup.signals.map((signal) => {
                                              flatIndex += 1;
                                              const signalIndex = flatIndex;

                                              return (
                                                <button
                                                  key={signal.path}
                                                  type="button"
                                                  tabIndex={-1}
                                                  onMouseDown={(e) => {
                                                    e.preventDefault();
                                                    pickBuilderSignal(
                                                      group.id,
                                                      clause.id,
                                                      signal.path,
                                                    );
                                                  }}
                                                  className={`flex w-full items-center justify-between gap-2 px-2 py-1 text-left text-[11px] transition-colors ${
                                                    signalIndex === builderDropdownIndex
                                                      ? "bg-primary/10 text-foreground"
                                                      : "text-muted-foreground hover:bg-accent hover:text-foreground"
                                                  }`}
                                                >
                                                  <span className="min-w-0 flex-1 truncate font-mono text-[11px]">
                                                    {signal.path}
                                                  </span>
                                                  <span className="max-w-24 shrink-0 truncate text-[10px] text-muted-foreground">
                                                    {signal.sample}
                                                  </span>
                                                </button>
                                              );
                                            })}
                                          </div>
                                        ))}
                                      </div>,
                                      document.body,
                                    );
                                  })()}
                              </div>
                              <select
                                value={clause.operator}
                                onChange={(e) =>
                                  replaceBuilder(
                                    updateExpressionBuilderClause(
                                      draft.builder,
                                      group.id,
                                      clause.id,
                                      {
                                        operator: e.target
                                          .value as ExpressionBuilderOperator,
                                      },
                                    ),
                                  )
                                }
                                className="h-7 rounded border border-border bg-background/90 px-2 text-xs text-foreground outline-none focus:border-primary/40"
                              >
                                <option value="==">==</option>
                                <option value="!=">!=</option>
                                {!isRestrictedComparisonFormat(clauseSignalFormat) && (
                                  <>
                                    <option value=">">&gt;</option>
                                    <option value=">=">&gt;=</option>
                                    <option value="<">&lt;</option>
                                    <option value="<=">&lt;=</option>
                                  </>
                                )}
                              </select>
                              <ClauseValueInput
                                format={clauseSignalFormat}
                                value={clause.value}
                                onChange={(value) =>
                                  replaceBuilder(
                                    updateExpressionBuilderClause(
                                      draft.builder,
                                      group.id,
                                      clause.id,
                                      { value },
                                    ),
                                  )
                                }
                              />
                              <button
                                type="button"
                                onClick={() =>
                                  replaceBuilder(
                                    removeExpressionBuilderClause(
                                      draft.builder,
                                      group.id,
                                      clause.id,
                                    ),
                                  )
                                }
                                className="inline-flex h-6 w-6 items-center justify-center rounded text-muted-foreground/60 transition-colors hover:text-destructive"
                              >
                                <X className="h-3 w-3" />
                              </button>
                            </div>
                          );
                        })}

                        {/* Add condition */}
                        <button
                          type="button"
                          onClick={() =>
                            replaceBuilder(
                              addExpressionBuilderClause(
                                draft.builder,
                                group.id,
                              ),
                            )
                          }
                          className="inline-flex h-6 items-center gap-1 rounded px-1.5 text-[10px] text-muted-foreground transition-colors hover:text-primary"
                        >
                          <Plus className="h-2.5 w-2.5" />
                          Add Condition
                        </button>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>

            {/* Generated expression preview */}
            {builderExpression && (
              <div className="rounded border border-border bg-background/40 p-2.5">
                <div className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">
                  Generated Expression
                </div>
                <pre className="rounded border border-border/80 bg-background/70 px-3 py-2 font-mono text-xs leading-relaxed text-foreground">
                  {builderExpression}
                </pre>
              </div>
            )}
          </div>
        ) : (
          /* ── Manual mode ── */
          <div className="space-y-3">
            <div className="relative">
              <textarea
                ref={textareaRef}
                placeholder="udp.dst_port == 30490 && someip.service_id == 0x1234"
                value={draftExpressionText}
                onChange={(e) => {
                  patchDraft(updateManualExpression(draft, e.target.value));
                  syncCursorAndSuggestions(e.target);
                }}
                onClick={(e) =>
                  syncCursorAndSuggestions(e.target as HTMLTextAreaElement)
                }
                onKeyDown={(e) => {
                  if (!suggestionsOpen || autocompleteSuggestions.length === 0)
                    return;
                  if (e.key === "ArrowDown") {
                    e.preventDefault();
                    setSuggestionIndex((i) =>
                      i < autocompleteSuggestions.length - 1 ? i + 1 : 0,
                    );
                  } else if (e.key === "ArrowUp") {
                    e.preventDefault();
                    setSuggestionIndex((i) =>
                      i > 0 ? i - 1 : autocompleteSuggestions.length - 1,
                    );
                  } else if (e.key === "Enter" || e.key === "Tab") {
                    e.preventDefault();
                    acceptSuggestion(
                      autocompleteSuggestions[suggestionIndex].path,
                    );
                  } else if (e.key === "Escape") {
                    e.preventDefault();
                    setSuggestionsOpen(false);
                  }
                }}
                className="min-h-28 w-full resize-y rounded border border-border bg-background/60 px-3 py-2 font-mono text-xs text-foreground placeholder:text-muted-foreground/60 outline-none focus:border-primary/40"
              />

              {/* Autocomplete dropdown */}
              {suggestionsOpen && autocompleteSuggestions.length > 0 && (
                <div
                  ref={suggestionsRef}
                  className="absolute left-0 right-0 z-50 mt-1 max-h-48 overflow-y-auto rounded-lg border border-border bg-background shadow-lg"
                >
                  {autocompleteSuggestions.map((signal, i) => (
                    <button
                      key={signal.path}
                      type="button"
                      onMouseDown={(e) => {
                        e.preventDefault();
                        acceptSuggestion(signal.path);
                      }}
                      className={`flex w-full items-center justify-between gap-2 px-3 py-1.5 text-left text-xs transition-colors ${
                        i === suggestionIndex
                          ? "bg-primary/10 text-foreground"
                          : "text-muted-foreground hover:bg-accent hover:text-foreground"
                      }`}
                    >
                      <span className="min-w-0 flex-1 truncate font-mono text-xs">
                        {signal.path}
                      </span>
                      <span className="shrink-0 truncate text-[10px] text-muted-foreground max-w-28">
                        {signal.sample}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>
            <p className="text-[11px] text-muted-foreground">
              Rust expression syntax: ==, !=, &amp;&amp;, ||, &gt;, &lt;, hex
              like 0x0800, paths like ipv4.protocol
            </p>
          </div>
        )}

        {/* Error */}
        {expressionError && (
          <div className="rounded border border-destructive/30 bg-destructive/5 px-3 py-2 text-xs text-destructive">
            {expressionError}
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
        <Button size="sm" className="text-xs" onClick={handleApply}>
          Apply Filter
        </Button>
      </DialogFooter>
    </>
  );
}

