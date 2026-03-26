import { Plus, Save } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { ManualExpressionEditor } from "@/components/analysis/expression-dialog/manual-expression-editor";
import { evaluateCaptureSignal } from "@/lib/parser-client";
import { formatSignalValue, getSignalFormat } from "@/lib/signal-format";
import {
  createSavedSignalDefinition,
  deleteSignalDefinition,
  listSavedSignals,
  saveSignalDefinition,
  type SavedSignalDefinition,
} from "@/lib/signal-presets";
import {
  Area,
  AreaChart,
  CartesianGrid,
  Line,
  ReferenceLine,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { ParsedMessage, SignalValue } from "@/types/analysis";

interface SignalViewProps {
  messages: ParsedMessage[];
  selectedMessageId: string | null;
  signalFormats?: Record<string, string>;
}

interface SignalPoint {
  messageId: string;
  index: number;
  value: number;
}

interface SignalCatalogEntry {
  path: string;
  protocol: string;
  count: number;
  sample: string;
  format?: string;
  numericCount: number;
  lastSeenOrder?: number;
}

function isNumericSignalValue(value: SignalValue): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function formatSignalNumber(value: number): string {
  if (
    Math.abs(value) >= 1_000_000 ||
    (Math.abs(value) > 0 && Math.abs(value) < 0.001)
  ) {
    return value.toExponential(3);
  }

  return value.toLocaleString(undefined, { maximumFractionDigits: 6 });
}

function getProtocolPrefix(path: string) {
  const prefix = path.split(".", 1)[0]?.trim();
  return prefix || "other";
}

function collectSignalCatalog(
  messages: ParsedMessage[],
  signalFormats: Record<string, string>,
): SignalCatalogEntry[] {
  const catalog = new Map<
    string,
    {
      count: number;
      sample: string;
      format?: string;
      numericCount: number;
      lastSeenOrder: number;
    }
  >();
  let signalOrder = 0;

  for (const [path, format] of Object.entries(signalFormats)) {
    catalog.set(path, {
      count: 0,
      sample: "",
      format,
      numericCount: 0,
      lastSeenOrder: -1,
    });
  }

  for (const message of messages) {
    for (const [path, value] of Object.entries(message.flattenedSignals)) {
      signalOrder += 1;
      const format = getSignalFormat(signalFormats, path, value, message.flattenedSignals);
      const sample = formatSignalValue(value, format, path, message.flattenedSignals);
      const existing = catalog.get(path);
      if (existing) {
        existing.count += 1;
        existing.numericCount += isNumericSignalValue(value) ? 1 : 0;
        existing.lastSeenOrder = signalOrder;
        if (!existing.sample && sample) {
          existing.sample = sample;
        }
        if (!existing.format && format) {
          existing.format = format;
        }
        continue;
      }

      catalog.set(path, {
        count: 1,
        sample,
        format,
        numericCount: isNumericSignalValue(value) ? 1 : 0,
        lastSeenOrder: signalOrder,
      });
    }
  }

  return [...catalog.entries()]
    .map(([path, meta]) => ({
      path,
      protocol: getProtocolPrefix(path),
      count: meta.count,
      sample: meta.sample || meta.format || "",
      format: meta.format ?? signalFormats[path],
      numericCount: meta.numericCount,
      lastSeenOrder: meta.lastSeenOrder,
    }))
    .sort(
      (left, right) =>
        left.protocol.localeCompare(right.protocol) ||
        right.numericCount - left.numericCount ||
        right.count - left.count ||
        left.path.localeCompare(right.path),
    );
}

function cloneSavedSignalDefinition(signal: SavedSignalDefinition): SavedSignalDefinition {
  return { ...signal };
}

async function buildCustomSignalSeries(
  definition: SavedSignalDefinition,
  messages: ParsedMessage[],
): Promise<SignalPoint[]> {
  const valueExpression = definition.valueExpression.trim();
  if (!valueExpression) {
    return [];
  }

  const result = await evaluateCaptureSignal(
    valueExpression,
    definition.includeExpression.trim(),
    messages,
  );
  const messageById = new Map(messages.map((message) => [message.id, message]));

  return result.points
    .flatMap((point) => {
      const message = messageById.get(point.messageId);
      if (!message || !isNumericSignalValue(point.value)) {
        return [];
      }

      return [{
        messageId: message.id,
        index: message.index,
        value: point.value,
      }];
    })
    .sort((left, right) => left.index - right.index);
}

export function SignalView({
  messages,
  selectedMessageId,
  signalFormats = {},
}: Readonly<SignalViewProps>) {
  const signalCatalog = useMemo(
    () => collectSignalCatalog(messages, signalFormats),
    [messages, signalFormats],
  );
  const [savedSignals, setSavedSignals] = useState<SavedSignalDefinition[]>(() =>
    listSavedSignals(),
  );
  const [selectedSignalId, setSelectedSignalId] = useState<string | null>(null);
  const [isCreatingSignal, setIsCreatingSignal] = useState(false);
  const [draftSignal, setDraftSignal] = useState<SavedSignalDefinition>(() =>
    createSavedSignalDefinition(),
  );
  const [editorError, setEditorError] = useState<string | null>(null);
  const [chartError, setChartError] = useState<string | null>(null);
  const [signalPending, setSignalPending] = useState(false);
  const [resolvedCustomSeries, setResolvedCustomSeries] = useState<SignalPoint[]>([]);
  const [valueValidationError, setValueValidationError] = useState<string | null>(null);
  const [includeValidationError, setIncludeValidationError] = useState<string | null>(null);
  const [valueValidationPending, setValueValidationPending] = useState(false);
  const [includeValidationPending, setIncludeValidationPending] = useState(false);

  const activeSavedSignal = useMemo(
    () => savedSignals.find((signal) => signal.id === selectedSignalId) ?? null,
    [savedSignals, selectedSignalId],
  );
  const showSignalEditor = isCreatingSignal || activeSavedSignal != null;
  const previewSignalDefinition = showSignalEditor
    ? draftSignal
    : activeSavedSignal;

  useEffect(() => {
    if (savedSignals.length === 0) {
      if (selectedSignalId != null) {
        setSelectedSignalId(null);
      }
      return;
    }

    if (!savedSignals.some((signal) => signal.id === selectedSignalId)) {
      setSelectedSignalId(savedSignals[0].id);
    }
  }, [savedSignals, selectedSignalId]);

  useEffect(() => {
    if (!activeSavedSignal || isCreatingSignal) {
      return;
    }

    setDraftSignal(cloneSavedSignalDefinition(activeSavedSignal));
    setEditorError(null);
  }, [activeSavedSignal, isCreatingSignal]);

  useEffect(() => {
    const valueExpression = draftSignal.valueExpression.trim();
    if (!valueExpression) {
      setValueValidationPending(false);
      setValueValidationError(null);
      return;
    }

    let cancelled = false;
    const timeoutId = window.setTimeout(() => {
      if (cancelled) return;
      setValueValidationPending(true);
      setValueValidationError(null);

      void evaluateCaptureSignal(valueExpression, "", [])
        .then(() => {
          if (!cancelled) {
            setValueValidationError(null);
          }
        })
        .catch((error: unknown) => {
          if (!cancelled) {
            setValueValidationError(
              error instanceof Error ? error.message : "Failed to validate value expression",
            );
          }
        })
        .finally(() => {
          if (!cancelled) {
            setValueValidationPending(false);
          }
        });
    }, 300);

    return () => {
      cancelled = true;
      window.clearTimeout(timeoutId);
    };
  }, [draftSignal.valueExpression]);

  useEffect(() => {
    const includeExpression = draftSignal.includeExpression.trim();
    if (!includeExpression) {
      setIncludeValidationPending(false);
      setIncludeValidationError(null);
      return;
    }

    let cancelled = false;
    const timeoutId = window.setTimeout(() => {
      if (cancelled) return;
      setIncludeValidationPending(true);
      setIncludeValidationError(null);

      void evaluateCaptureSignal("1", includeExpression, [])
        .then(() => {
          if (!cancelled) {
            setIncludeValidationError(null);
          }
        })
        .catch((error: unknown) => {
          if (!cancelled) {
            setIncludeValidationError(
              error instanceof Error ? error.message : "Failed to validate include expression",
            );
          }
        })
        .finally(() => {
          if (!cancelled) {
            setIncludeValidationPending(false);
          }
        });
    }, 300);

    return () => {
      cancelled = true;
      window.clearTimeout(timeoutId);
    };
  }, [draftSignal.includeExpression]);

  useEffect(() => {
    if (!previewSignalDefinition) {
      setResolvedCustomSeries([]);
      setChartError(null);
      setSignalPending(false);
      return;
    }

    let cancelled = false;
    setSignalPending(true);
    setChartError(null);

    void buildCustomSignalSeries(previewSignalDefinition, messages)
      .then((series) => {
        if (cancelled) {
          return;
        }

        setResolvedCustomSeries(series);
      })
      .catch((error: unknown) => {
        if (cancelled) {
          return;
        }

        setResolvedCustomSeries([]);
        setChartError(
          error instanceof Error ? error.message : "Failed to evaluate signal conditions",
        );
      })
      .finally(() => {
        if (!cancelled) {
          setSignalPending(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [messages, previewSignalDefinition]);

  const signalSeries = resolvedCustomSeries;

  const selectedPoint = useMemo(
    () => signalSeries.find((point) => point.messageId === selectedMessageId) ?? null,
    [selectedMessageId, signalSeries],
  );

  const stats = useMemo(() => {
    if (!signalSeries.length) {
      return null;
    }

    let min = signalSeries[0].value;
    let max = signalSeries[0].value;

    for (const point of signalSeries) {
      min = Math.min(min, point.value);
      max = Math.max(max, point.value);
    }

    return {
      samples: signalSeries.length,
      min,
      max,
      latest: signalSeries.at(-1)?.value ?? signalSeries[0].value,
      delta:
        (signalSeries.at(-1)?.value ?? signalSeries[0].value) - signalSeries[0].value,
    };
  }, [signalSeries]);

  function startNewSignal() {
    setDraftSignal(createSavedSignalDefinition());
    setEditorError(null);
    setIsCreatingSignal(true);
  }

  function selectSignal(signalId: string) {
    setSelectedSignalId(signalId);
    setIsCreatingSignal(false);
    setEditorError(null);
  }

  function handleSaveSignal() {
    try {
      const saved = saveSignalDefinition(draftSignal);
      const nextSignals = listSavedSignals();
      setSavedSignals(nextSignals);
      setDraftSignal(cloneSavedSignalDefinition(saved));
      setSelectedSignalId(saved.id);
      setEditorError(null);
      setIsCreatingSignal(false);
    } catch (error) {
      setEditorError(error instanceof Error ? error.message : "Failed to save signal");
    }
  }

  function exitCreateSignalMode() {
    if (!isCreatingSignal) {
      return;
    }

    if (savedSignals.length > 0) {
      const fallbackSignalId = selectedSignalId ?? savedSignals[0]?.id ?? null;
      if (fallbackSignalId) {
        setSelectedSignalId(fallbackSignalId);
      }
    }

    setEditorError(null);
    setIsCreatingSignal(false);
  }

  function handleDeleteSignal(signalId: string) {
    deleteSignalDefinition(signalId);
    const nextSignals = listSavedSignals();
    setSavedSignals(nextSignals);
    setEditorError(null);

    if (selectedSignalId === signalId) {
      setDraftSignal(createSavedSignalDefinition());
      setIsCreatingSignal(false);
    }
  }

  if (!savedSignals.length && signalCatalog.length === 0) {
    return (
      <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
        No signals available in the current message set.
      </div>
    );
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-1 gap-2 xl:grid-cols-[1.2fr_0.8fr]">
      <div className="flex min-h-0 flex-col rounded border border-border bg-card/30">
        <div className="flex h-7 shrink-0 items-center justify-between gap-2 border-b border-border px-2">
          <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            {previewSignalDefinition?.name?.trim() || "Signal Preview"}
          </span>
        </div>
        <div className="min-h-0 flex-1 p-1">
          {!previewSignalDefinition ? (
            <div className="flex h-full items-center justify-center px-6 text-center text-[11px] text-muted-foreground">
              Create a signal first, then choose the value variable and expression filter for each rule.
            </div>
          ) : signalPending ? (
            <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
              Resolving signal…
            </div>
          ) : chartError ? (
            <div className="flex h-full items-center justify-center px-6 text-center text-[11px] text-destructive">
              {chartError}
            </div>
          ) : signalSeries.length > 0 ? (
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart
                data={signalSeries}
                margin={{ left: 8, right: 8, top: 6, bottom: 4 }}
              >
                <CartesianGrid stroke="rgba(255,255,255,0.06)" vertical={false} />
                <XAxis
                  dataKey="index"
                  tick={{ fontSize: 9 }}
                  tickLine={false}
                  axisLine={false}
                />
                <YAxis
                  tick={{ fontSize: 9 }}
                  tickLine={false}
                  axisLine={false}
                  width={40}
                />
                <Tooltip
                  contentStyle={{
                    background: "rgba(18,18,18,0.96)",
                    border: "1px solid rgba(255,255,255,0.08)",
                    fontSize: 10,
                    padding: "4px 8px",
                  }}
                  formatter={(value) => [
                    formatSignalNumber(Number(value ?? 0)),
                    previewSignalDefinition.name.trim() || "signal",
                  ]}
                  labelFormatter={(label) => `#${label}`}
                />
                {selectedPoint ? (
                  <ReferenceLine
                    x={selectedPoint.index}
                    stroke="rgba(248,250,252,0.4)"
                    strokeDasharray="3 3"
                  />
                ) : null}
                <Area
                  type="monotone"
                  dataKey="value"
                  stroke="oklch(0.72 0.14 85)"
                  fill="oklch(0.72 0.14 85 / 0.12)"
                  strokeWidth={1.5}
                />
                <Line
                  type="monotone"
                  dataKey="value"
                  stroke="oklch(0.72 0.14 85)"
                  strokeWidth={1.5}
                  dot={false}
                  activeDot={{
                    r: 4,
                    fill: "#f8fafc",
                    stroke: "oklch(0.72 0.14 85)",
                    strokeWidth: 2,
                  }}
                />
              </AreaChart>
            </ResponsiveContainer>
          ) : (
            <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
              No numeric samples for this signal.
            </div>
          )}
        </div>
        <div className="grid shrink-0 grid-cols-4 gap-px border-t border-border bg-border">
          {[
            { label: "Samples", value: stats ? `${stats.samples}` : "-" },
            { label: "Latest", value: stats ? formatSignalNumber(stats.latest) : "-" },
            {
              label: "Range",
              value: stats
                ? `${formatSignalNumber(stats.min)} - ${formatSignalNumber(stats.max)}`
                : "-",
            },
            { label: "Delta", value: stats ? formatSignalNumber(stats.delta) : "-" },
          ].map((entry) => (
            <div
              key={entry.label}
              className="bg-card/30 px-2 py-1.5"
            >
              <div className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                {entry.label}
              </div>
              <div className="mt-0.5 truncate font-mono text-[11px] text-foreground">
                {entry.value}
              </div>
            </div>
          ))}
        </div>
      </div>

      <div className="flex min-h-0 flex-col rounded border border-border bg-card/30">
        <div className="flex h-7 shrink-0 items-center justify-between border-b border-border px-2">
          <div className="flex items-center gap-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            <span>Signals</span>
            <span className="text-[9px] font-medium normal-case tracking-normal text-muted-foreground">
              {savedSignals.length} saved
            </span>
          </div>
          <button
            type="button"
            onClick={startNewSignal}
            className="inline-flex h-5 items-center gap-1 rounded border border-border bg-background/60 px-1.5 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
          >
            <Plus className="h-3 w-3" />
            Create Signal
          </button>
        </div>
        <div className="flex-1 overflow-y-auto p-2">
          <div className="space-y-2">
            {savedSignals.length > 0 ? (
              <div className="rounded border border-border bg-background/40 p-2">
                <div className="mb-2 text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                  Saved Signals
                </div>
                <div className="space-y-1">
                  {savedSignals.map((signal) => {
                    const isActive = !isCreatingSignal && signal.id === selectedSignalId;
                    return (
                      <button
                        key={signal.id}
                        type="button"
                        onClick={() => selectSignal(signal.id)}
                        className={`flex w-full items-center justify-between rounded border px-2 py-1.5 text-left text-[11px] transition-colors ${
                          isActive
                            ? "border-primary/40 bg-primary/10 text-foreground"
                            : "border-border bg-background/30 text-muted-foreground hover:border-primary/30 hover:text-foreground"
                        }`}
                      >
                        <span className="truncate font-medium">{signal.name}</span>
                        <span className="shrink-0 text-[10px] text-muted-foreground">
                          {signal.includeExpression.trim() ? "filtered" : "all messages"}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            ) : null}

            {showSignalEditor ? (
              <div className="rounded border border-border bg-background/40 p-2">
                <div className="mb-2 flex items-center justify-between gap-2">
                  <div className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                    Signal Definition
                  </div>
                  <div className="flex items-center gap-1">
                    {isCreatingSignal ? (
                      <button
                        type="button"
                        onClick={exitCreateSignalMode}
                        className="inline-flex h-6 items-center rounded border border-border px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-foreground"
                      >
                        Back
                      </button>
                    ) : null}
                    {!isCreatingSignal && selectedSignalId ? (
                      <button
                        type="button"
                        onClick={() => handleDeleteSignal(selectedSignalId)}
                        className="inline-flex h-6 items-center rounded border border-border px-2 text-[10px] text-muted-foreground transition-colors hover:border-destructive/30 hover:text-destructive"
                      >
                        Delete
                      </button>
                    ) : null}
                    <button
                      type="button"
                      onClick={handleSaveSignal}
                      className="inline-flex h-6 items-center gap-1 rounded border border-border bg-background/60 px-2 text-[10px] text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
                    >
                      <Save className="h-3 w-3" />
                      Save
                    </button>
                  </div>
                </div>

                <input
                  value={draftSignal.name}
                  onChange={(event) => {
                    setDraftSignal((current) => ({ ...current, name: event.target.value }));
                    if (editorError) {
                      setEditorError(null);
                    }
                  }}
                  placeholder="Signal name"
                  className="mb-2 h-8 w-full rounded border border-border bg-background/60 px-2 text-[12px] text-foreground outline-none focus:border-primary/40"
                />

                <div className="mb-2 text-[10px] text-muted-foreground">
                  Define one expression for the value and another for which messages should contribute points.
                </div>

                <div className="space-y-2">
                  <div className="rounded border border-border bg-background/30 p-2">
                    <div className="mb-1 flex items-center justify-between gap-2">
                      <span className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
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

                  <div className="rounded border border-border bg-background/30 p-2">
                    <div className="mb-1 flex items-center justify-between gap-2">
                      <span className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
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

                <div className="mt-2 text-[10px] text-muted-foreground">
                  The value expression is evaluated only for messages that satisfy the include expression.
                </div>

                {editorError ? (
                  <div className="mt-2 text-[11px] text-destructive">{editorError}</div>
                ) : null}
              </div>
            ) : (
              <div className="rounded border border-dashed border-border px-3 py-4 text-[11px] text-muted-foreground">
                Select a saved signal or create a new one.
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

