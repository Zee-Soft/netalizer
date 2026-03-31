import { Plus, Trash2, X } from "lucide-react";
import { useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  ClauseValueInput,
  isMaskedAddressOperator,
  isRestrictedComparisonFormat,
} from "@/features/analysis/components/expression-dialog/clause-value-input";
import { groupSignalsByProtocol, type SignalEntry } from "@/features/analysis/components/expression-dialog/signal-catalog";
import {
  addExpressionBuilderClause,
  addExpressionBuilderGroup,
  buildExpressionBuilderExpression,
  buildGroupExpression,
  clearExpressionBuilder,
  removeExpressionBuilderClause,
  removeExpressionBuilderGroup,
  setExpressionBuilderActiveTarget,
  updateExpressionBuilderClause,
  updateExpressionBuilderGroup,
  type ExpressionBuilderGroupMode,
  type ExpressionBuilderOperator,
  type ExpressionBuilderState,
} from "@/features/analysis/lib/expression-builder";

interface ExpressionBuilderEditorProps {
  builder: ExpressionBuilderState;
  signals: SignalEntry[];
  signalFormats: Record<string, string>;
  onChange: (builder: ExpressionBuilderState) => void;
}

export function ExpressionBuilderEditor({
  builder,
  signals,
  signalFormats,
  onChange,
}: Readonly<ExpressionBuilderEditorProps>) {
  const [builderDropdownIndex, setBuilderDropdownIndex] = useState(0);
  const [dropdownRect, setDropdownRect] = useState<{
    top: number;
    left: number;
    width: number;
  } | null>(null);

  const signalFormatByPath = useMemo(
    () => new Map(signals.map((signal) => [signal.path, signal.format])),
    [signals],
  );

  const builderFilteredSignals = useMemo(() => {
    const target = builder.activeTarget;
    if (!target) return [];
    const group = builder.groups.find((candidate) => candidate.id === target.groupId);
    const clause = group?.clauses.find((candidate) => candidate.id === target.clauseId);
    const query = (clause?.signalPath ?? "").trim().toLowerCase();
    if (!query) return signals;
    const isExact = signals.some((signal) => signal.path === clause?.signalPath);
    if (isExact) return signals;
    return signals.filter((signal) => signal.path.toLowerCase().includes(query));
  }, [builder.activeTarget, builder.groups, signals]);

  const builderSignalGroups = useMemo(
    () => groupSignalsByProtocol(builderFilteredSignals),
    [builderFilteredSignals],
  );

  const builderExpression = useMemo(
    () => buildExpressionBuilderExpression(builder),
    [builder],
  );

  function updateDropdownRect(input: HTMLInputElement) {
    const rect = input.getBoundingClientRect();
    setDropdownRect({
      top: rect.bottom + 4,
      left: rect.left,
      width: rect.width,
    });
  }

  function getClauseSignalPatch(
    signalFormat: string | undefined,
    clause:
      | {
          operator: ExpressionBuilderOperator;
          signalFormat?: string;
          value: string;
        }
      | undefined,
  ) {
    if (!clause) {
      return {
        signalFormat,
      };
    }

    const shouldResetValue =
      signalFormat !== undefined && signalFormat !== clause.signalFormat;

    return {
      signalFormat,
      ...(isRestrictedComparisonFormat(signalFormat) && !isMaskedAddressOperator(clause.operator)
        ? { operator: "==" as const }
        : {}),
      ...(shouldResetValue ? { value: "" } : {}),
    };
  }

  function pickBuilderSignal(groupId: string, clauseId: string, signalPath: string) {
    const signalFormat = signalFormatByPath.get(signalPath) ?? signalFormats[signalPath];
    const group = builder.groups.find((candidate) => candidate.id === groupId);
    const clause = group?.clauses.find((candidate) => candidate.id === clauseId);

    onChange(
      setExpressionBuilderActiveTarget(
        updateExpressionBuilderClause(builder, groupId, clauseId, {
          signalPath,
          ...getClauseSignalPatch(signalFormat, clause),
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
    const signalFormat = signalFormatByPath.get(signalPath) ?? signalFormats[signalPath];
    const group = builder.groups.find((candidate) => candidate.id === groupId);
    const clause = group?.clauses.find((candidate) => candidate.id === clauseId);

    onChange(
      updateExpressionBuilderClause(builder, groupId, clauseId, {
        signalPath,
        ...getClauseSignalPatch(signalFormat, clause),
      }),
    );
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-muted-foreground">
          Query Groups
        </span>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => onChange(addExpressionBuilderGroup(builder))}
            className="inline-flex h-6 items-center gap-1 rounded border border-border bg-background/70 px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
          >
            <Plus className="h-3 w-3" />
            Add Group
          </button>
          <button
            type="button"
            onClick={() => onChange(clearExpressionBuilder())}
            className="inline-flex h-6 items-center rounded border border-border bg-background/70 px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
          >
            Reset
          </button>
        </div>
      </div>

      <div className="space-y-2">
        {builder.groups.map((group, groupIndex) => {
          const groupExpr = buildGroupExpression(group);
          const isActiveGroup = builder.activeTarget?.groupId === group.id;
          const isAll = group.mode === "all";
          const pillColor = isAll
            ? "bg-sky-500/10 text-sky-400 border-sky-500/20 hover:bg-sky-500/15"
            : "bg-amber-500/10 text-amber-400 border-amber-500/20 hover:bg-amber-500/15";

          return (
            <div key={group.id}>
              {groupIndex > 0 && (
                <div className="flex items-center gap-2 px-4 py-1">
                  <div className="h-px flex-1 bg-border" />
                  <span className="text-[10px] font-bold uppercase tracking-widest text-primary">
                    AND
                  </span>
                  <div className="h-px flex-1 bg-border" />
                </div>
              )}

              <div
                className={`flex overflow-hidden rounded-lg border transition-colors ${
                  isActiveGroup ? "border-primary/40" : "border-border"
                }`}
              >
                <button
                  type="button"
                  onClick={() =>
                    onChange(
                      updateExpressionBuilderGroup(builder, group.id, (candidate) => ({
                        ...candidate,
                        mode:
                          candidate.mode === "all"
                            ? ("any" as ExpressionBuilderGroupMode)
                            : ("all" as ExpressionBuilderGroupMode),
                      })),
                    )
                  }
                  className={`flex w-10 shrink-0 cursor-pointer flex-col items-center justify-center border-r transition-colors ${pillColor}`}
                  title={`Click to switch to ${isAll ? "OR" : "AND"}`}
                >
                  <span className="select-none text-[11px] font-bold uppercase tracking-widest [writing-mode:vertical-rl] rotate-180">
                    {isAll ? "AND" : "OR"}
                  </span>
                </button>

                <div className="flex-1 space-y-1.5 bg-background/30 p-2.5">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() =>
                          onChange(
                            updateExpressionBuilderGroup(builder, group.id, (candidate) => ({
                              ...candidate,
                              negated: !candidate.negated,
                            })),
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
                      onClick={() => onChange(removeExpressionBuilderGroup(builder, group.id))}
                      className="inline-flex h-5 w-5 items-center justify-center rounded text-muted-foreground/60 transition-colors hover:text-destructive"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>

                  {group.clauses.map((clause) => {
                    const isActiveClause =
                      builder.activeTarget?.groupId === group.id &&
                      builder.activeTarget?.clauseId === clause.id;
                    const clauseSignalFormat =
                      clause.signalFormat ??
                      signalFormatByPath.get(clause.signalPath) ??
                      signalFormats[clause.signalPath];

                    return (
                      <div
                        key={clause.id}
                        className="grid grid-cols-[minmax(0,1fr)_80px_minmax(0,1fr)_24px] items-center gap-1.5"
                      >
                        <div>
                          <input
                            value={clause.signalPath}
                            onFocus={(event) => {
                              onChange(
                                setExpressionBuilderActiveTarget(builder, {
                                  groupId: group.id,
                                  clauseId: clause.id,
                                }),
                              );
                              setBuilderDropdownIndex(0);
                              updateDropdownRect(event.currentTarget);
                            }}
                            onBlur={(event) => {
                              if ((event.relatedTarget as HTMLElement)?.closest?.("[data-signal-dropdown]")) {
                                return;
                              }

                              onChange(setExpressionBuilderActiveTarget(builder, null));
                              setDropdownRect(null);
                            }}
                            onChange={(event) => {
                              updateBuilderClauseSignalPath(group.id, clause.id, event.target.value);
                              setBuilderDropdownIndex(0);
                              updateDropdownRect(event.target);
                            }}
                            onKeyDown={(event) => {
                              if (!isActiveClause || builderFilteredSignals.length === 0) return;
                              if (event.key === "ArrowDown") {
                                event.preventDefault();
                                setBuilderDropdownIndex((index) =>
                                  index < builderFilteredSignals.length - 1 ? index + 1 : 0,
                                );
                              } else if (event.key === "ArrowUp") {
                                event.preventDefault();
                                setBuilderDropdownIndex((index) =>
                                  index > 0 ? index - 1 : builderFilteredSignals.length - 1,
                                );
                              } else if (event.key === "Enter" || event.key === "Tab") {
                                if (builderFilteredSignals[builderDropdownIndex]) {
                                  event.preventDefault();
                                  pickBuilderSignal(
                                    group.id,
                                    clause.id,
                                    builderFilteredSignals[builderDropdownIndex].path,
                                  );
                                }
                              } else if (event.key === "Escape") {
                                event.preventDefault();
                                onChange(setExpressionBuilderActiveTarget(builder, null));
                              }
                            }}
                            placeholder="Signal path"
                            className={`h-7 w-full rounded border bg-background/90 px-2 font-mono text-xs text-foreground placeholder:text-muted-foreground/60 outline-none ${
                              isActiveClause ? "border-primary/40" : "border-border"
                            }`}
                          />
                          {isActiveClause && builderFilteredSignals.length > 0 && dropdownRect && (() => {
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
                                          onMouseDown={(event) => {
                                            event.preventDefault();
                                            pickBuilderSignal(group.id, clause.id, signal.path);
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
                          onChange={(event) =>
                            onChange(
                              updateExpressionBuilderClause(builder, group.id, clause.id, {
                                operator: event.target.value as ExpressionBuilderOperator,
                              }),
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
                            onChange(
                              updateExpressionBuilderClause(builder, group.id, clause.id, { value }),
                            )
                          }
                        />
                        <button
                          type="button"
                          onClick={() => onChange(removeExpressionBuilderClause(builder, group.id, clause.id))}
                          className="inline-flex h-6 w-6 items-center justify-center rounded text-muted-foreground/60 transition-colors hover:text-destructive"
                        >
                          <X className="h-3 w-3" />
                        </button>
                      </div>
                    );
                  })}

                  <button
                    type="button"
                    onClick={() => onChange(addExpressionBuilderClause(builder, group.id))}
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
  );
}