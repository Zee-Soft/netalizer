import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { Separator } from "@/components/ui/separator";
import { SignalPreviewCard } from "@/features/analysis/components/signal-view/signal-preview-card";
import { SignalSidePanel } from "@/features/analysis/components/signal-view/signal-side-panel";
import type {
  AnalysisSocketSignalDefinition,
  AnalysisSocketSignalSeries,
} from "@/features/analysis/lib/analysis-socket";
import {
  evaluateCaptureSignal,
  evaluatePersistedCaptureSignal,
} from "@/features/analysis/lib/parser-client";
import { formatSignalValue, getSignalFormat } from "@/features/analysis/lib/signal-format";
import {
  createSavedSignalDefinition,
  deleteSignalDefinition,
  listSavedSignals,
  saveSignalDefinition,
  type SavedSignalDefinition,
} from "@/features/analysis/lib/signal-presets";
import type { ParsedMessage } from "@/features/analysis/types/analysis";
import {
  parseSignalTimestamp,
  isNumericSignalValue,
  type ResolvedSignalSeries,
  type SignalCatalogEntry,
  type SignalChartRow,
  type SignalPoint,
} from "./signal-view/types";

interface SignalViewProps {
  captureId?: string | null;
  messages: ParsedMessage[];
  replayElapsedMs?: number;
  selectedMessageId: string | null;
  signalFormats?: Record<string, string>;
  evaluatePersistedSignals?: (
    definitions: AnalysisSocketSignalDefinition[],
    replayElapsedMs?: number,
  ) => Promise<AnalysisSocketSignalSeries[]>;
}

const SIGNAL_PANEL_DEFAULT_WIDTH = 336;
const SIGNAL_PANEL_MIN_WIDTH = 280;
const SIGNAL_PANEL_MAX_WIDTH = 520;
const SIGNAL_PANEL_COLLAPSE_THRESHOLD = 120;
const SIGNAL_PANEL_STORAGE_KEY = "netalizer.signalPanelWidth";
const SIGNAL_SERIES_COLORS = [
  "oklch(0.72 0.14 85)",
  "oklch(0.68 0.17 220)",
  "oklch(0.7 0.16 150)",
  "oklch(0.73 0.16 20)",
  "oklch(0.76 0.12 310)",
] as const;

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

function canUseLocalStorage() {
  return typeof window !== "undefined" && typeof window.localStorage !== "undefined";
}

function normalizeSignalPanelWidth(width: number) {
  if (width <= SIGNAL_PANEL_COLLAPSE_THRESHOLD) {
    return 0;
  }

  return Math.min(SIGNAL_PANEL_MAX_WIDTH, Math.max(SIGNAL_PANEL_MIN_WIDTH, width));
}

function readSignalPanelWidth() {
  if (!canUseLocalStorage()) {
    return SIGNAL_PANEL_DEFAULT_WIDTH;
  }

  const raw = window.localStorage.getItem(SIGNAL_PANEL_STORAGE_KEY);
  const parsed = raw ? Number.parseInt(raw, 10) : NaN;

  return Number.isFinite(parsed)
    ? normalizeSignalPanelWidth(parsed)
    : SIGNAL_PANEL_DEFAULT_WIDTH;
}

function applyReplayWindowToPoints(points: SignalPoint[], replayElapsedMs?: number) {
  if (replayElapsedMs == null || points.length === 0) {
    return points;
  }

  const replayStartMs = points[0].timestampMs;
  const replayCutoffMs = replayStartMs + replayElapsedMs;
  return points.filter((point) => point.timestampMs <= replayCutoffMs);
}

async function buildCustomSignalSeries(
  definition: SavedSignalDefinition,
  messages: ParsedMessage[],
  replayElapsedMs?: number,
  captureId?: string | null,
): Promise<SignalPoint[]> {
  const valueExpression = definition.valueExpression.trim();
  if (!valueExpression) {
    return [];
  }

  if (captureId) {
    const result = await evaluatePersistedCaptureSignal(
      captureId,
      valueExpression,
      definition.includeExpression.trim(),
      replayElapsedMs,
    );

    return result.points
      .flatMap((point) => {
        const timestampMs = parseSignalTimestamp(point.timestamp);
        if (timestampMs == null || !isNumericSignalValue(point.value)) {
          return [];
        }

        return [{
          messageId: point.messageId,
          index: point.index,
          timestamp: point.timestamp,
          timestampMs,
          value: point.value,
        }];
      })
      .sort((left, right) => left.timestampMs - right.timestampMs || left.index - right.index);
  }

  const result = await evaluateCaptureSignal(
    valueExpression,
    definition.includeExpression.trim(),
    messages,
  );
  const messageById = new Map(messages.map((message) => [message.id, message]));

  const points = result.points
    .flatMap((point) => {
      const message = messageById.get(point.messageId);
      const timestampMs = message ? parseSignalTimestamp(message.timestamp) : null;

      if (!message || timestampMs == null || !isNumericSignalValue(point.value)) {
        return [];
      }

      return [{
        messageId: message.id,
        index: message.index,
        timestamp: message.timestamp,
        timestampMs,
        value: point.value,
      }];
    })
    .sort((left, right) => left.timestampMs - right.timestampMs || left.index - right.index);

  return applyReplayWindowToPoints(points, replayElapsedMs);
}

function buildPersistedSignalPoints(series: AnalysisSocketSignalSeries): SignalPoint[] {
  return series.points
    .flatMap((point) => {
      const timestampMs = parseSignalTimestamp(point.timestamp);
      if (timestampMs == null || !isNumericSignalValue(point.value)) {
        return [];
      }

      return [{
        messageId: point.messageId,
        index: point.index,
        timestamp: point.timestamp,
        timestampMs,
        value: point.value,
      }];
    })
    .sort((left, right) => left.timestampMs - right.timestampMs || left.index - right.index);
}

export function SignalView({
  captureId = null,
  messages,
  replayElapsedMs,
  selectedMessageId,
  signalFormats = {},
  evaluatePersistedSignals,
}: Readonly<SignalViewProps>) {
  const [signalPanelMode, setSignalPanelMode] = useState<"list" | "create" | "edit">("list");
  const signalCatalog = useMemo(
    () => collectSignalCatalog(messages, signalFormats),
    [messages, signalFormats],
  );
  const [savedSignals, setSavedSignals] = useState<SavedSignalDefinition[]>(() =>
    listSavedSignals(),
  );
  const [selectedSignalId, setSelectedSignalId] = useState<string | null>(null);
  const [plottedSignalIds, setPlottedSignalIds] = useState<string[]>([]);
  const [draftSignal, setDraftSignal] = useState<SavedSignalDefinition>(() =>
    createSavedSignalDefinition(),
  );
  const [editorError, setEditorError] = useState<string | null>(null);
  const [chartError, setChartError] = useState<string | null>(null);
  const [signalPending, setSignalPending] = useState(false);
  const [resolvedSignalSeries, setResolvedSignalSeries] = useState<ResolvedSignalSeries[]>([]);
  const [valueValidationError, setValueValidationError] = useState<string | null>(null);
  const [includeValidationError, setIncludeValidationError] = useState<string | null>(null);
  const [valueValidationPending, setValueValidationPending] = useState(false);
  const [includeValidationPending, setIncludeValidationPending] = useState(false);
  const [isSignalSheetOpen, setIsSignalSheetOpen] = useState(false);
  const [signalPanelWidth, setSignalPanelWidth] = useState<number>(() => readSignalPanelWidth());
  const [isResizingSignalPanel, setIsResizingSignalPanel] = useState(false);
  const signalPanelResizeState = useRef<{ startX: number; startWidth: number } | null>(null);

  const activeSavedSignal = useMemo(
    () => savedSignals.find((signal) => signal.id === selectedSignalId) ?? null,
    [savedSignals, selectedSignalId],
  );
  const isCreatingSignal = signalPanelMode === "create";
  const isEditingSignal = signalPanelMode === "edit";
  const showSignalEditor = signalPanelMode !== "list";
  const plottedSavedSignals = useMemo(
    () => savedSignals.filter((signal) => plottedSignalIds.includes(signal.id)),
    [plottedSignalIds, savedSignals],
  );

  useEffect(() => {
    if (savedSignals.length === 0) {
      if (selectedSignalId != null) {
        setSelectedSignalId(null);
      }
      if (plottedSignalIds.length > 0) {
        setPlottedSignalIds([]);
      }
      return;
    }

    if (!savedSignals.some((signal) => signal.id === selectedSignalId)) {
      setSelectedSignalId(null);
    }

    const validPlottedSignalIds = plottedSignalIds.filter((signalId) =>
      savedSignals.some((signal) => signal.id === signalId),
    );

    if (validPlottedSignalIds.length !== plottedSignalIds.length) {
      setPlottedSignalIds(validPlottedSignalIds);
      return;
    }

  }, [plottedSignalIds, savedSignals, selectedSignalId]);

  useEffect(() => {
    if (!activeSavedSignal || !isEditingSignal) {
      return;
    }

    setDraftSignal(cloneSavedSignalDefinition(activeSavedSignal));
    setEditorError(null);
  }, [activeSavedSignal, isEditingSignal]);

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
    if (!canUseLocalStorage()) {
      return;
    }

    window.localStorage.setItem(SIGNAL_PANEL_STORAGE_KEY, String(signalPanelWidth));
  }, [signalPanelWidth]);

  useEffect(() => {
    if (captureId && evaluatePersistedSignals) {
      const definitions = (showSignalEditor ? [draftSignal] : plottedSavedSignals).map((signal) => ({
        signalId: signal.id,
        name: signal.name.trim() || "Draft signal",
        valueExpression: signal.valueExpression,
        includeExpression: signal.includeExpression,
      }));

      if (!definitions.length) {
        setResolvedSignalSeries([]);
        setChartError(null);
        setSignalPending(false);
        return;
      }

      let cancelled = false;
      setSignalPending(true);
      setChartError(null);

      void evaluatePersistedSignals(definitions, replayElapsedMs)
        .then((seriesCollection) => {
          if (cancelled) {
            return;
          }

          setResolvedSignalSeries(
            seriesCollection.map((series, index) => ({
              signalId: series.signalId,
              name: series.name.trim() || `Signal ${index + 1}`,
              color: SIGNAL_SERIES_COLORS[index % SIGNAL_SERIES_COLORS.length],
              points: buildPersistedSignalPoints(series),
            })),
          );
        })
        .catch((error: unknown) => {
          if (cancelled) {
            return;
          }

          setResolvedSignalSeries([]);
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
    }

    if (showSignalEditor) {
      let cancelled = false;
      setSignalPending(true);
      setChartError(null);

      void buildCustomSignalSeries(draftSignal, messages, replayElapsedMs, captureId)
        .then((points) => {
          if (cancelled) {
            return;
          }

          setResolvedSignalSeries([{
            signalId: draftSignal.id,
            name: draftSignal.name.trim() || "Draft signal",
            color: SIGNAL_SERIES_COLORS[0],
            points,
          }]);
        })
        .catch((error: unknown) => {
          if (cancelled) {
            return;
          }

          setResolvedSignalSeries([]);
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
    }

    if (!plottedSavedSignals.length) {
      setResolvedSignalSeries([]);
      setChartError(null);
      setSignalPending(false);
      return;
    }

    let cancelled = false;
    setSignalPending(true);
    setChartError(null);

    void Promise.all(
      plottedSavedSignals.map(async (signal, index) => ({
        signalId: signal.id,
        name: signal.name.trim() || `Signal ${index + 1}`,
        color: SIGNAL_SERIES_COLORS[index % SIGNAL_SERIES_COLORS.length],
        points: await buildCustomSignalSeries(signal, messages, replayElapsedMs, captureId),
      })),
    )
      .then((seriesCollection) => {
        if (cancelled) {
          return;
        }

        setResolvedSignalSeries(seriesCollection);
      })
      .catch((error: unknown) => {
        if (cancelled) {
          return;
        }

        setResolvedSignalSeries([]);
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
  }, [captureId, draftSignal, evaluatePersistedSignals, messages, plottedSavedSignals, replayElapsedMs, showSignalEditor]);

  const chartRows = useMemo(() => {
    const rows = new Map<number, SignalChartRow>();

    for (const series of resolvedSignalSeries) {
      for (const point of series.points) {
        const existing = rows.get(point.timestampMs) ?? {
          timestamp: point.timestamp,
          timestampMs: point.timestampMs,
          messageId: point.messageId,
        };
        existing[series.signalId] = point.value;
        rows.set(point.timestampMs, existing);
      }
    }

    return [...rows.values()].sort((left, right) => left.timestampMs - right.timestampMs);
  }, [resolvedSignalSeries]);

  const primaryPreviewSeries = resolvedSignalSeries[0]?.points ?? [];
  const hasSavedSignals = savedSignals.length > 0;
  const canSaveSignal =
    draftSignal.name.trim().length > 0 &&
    draftSignal.valueExpression.trim().length > 0 &&
    !valueValidationPending &&
    !includeValidationPending &&
    !valueValidationError &&
    !includeValidationError;

  useEffect(() => {
    if (!isResizingSignalPanel) {
      return;
    }

    function handlePointerMove(event: PointerEvent) {
      const resizeState = signalPanelResizeState.current;
      if (!resizeState) {
        return;
      }

      const deltaX = resizeState.startX - event.clientX;
      setSignalPanelWidth(normalizeSignalPanelWidth(resizeState.startWidth + deltaX));
    }

    function handlePointerUp() {
      signalPanelResizeState.current = null;
      setIsResizingSignalPanel(false);
    }

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);

    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
    };
  }, [isResizingSignalPanel]);

  const desktopGridColumns = `minmax(0,1fr) ${signalPanelWidth}px`;

  const startSignalPanelResize = useCallback((event: React.PointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) {
      return;
    }

    signalPanelResizeState.current = {
      startX: event.clientX,
      startWidth: signalPanelWidth,
    };
    setIsResizingSignalPanel(true);
    event.preventDefault();
  }, [signalPanelWidth]);

  const togglePlottedSignal = useCallback((signalId: string) => {
    setPlottedSignalIds((current) =>
      current.includes(signalId)
        ? current.filter((candidateId) => candidateId !== signalId)
        : [...current, signalId],
    );
  }, []);

  const selectedMessageTimestampMs = useMemo(() => {
    const selectedMessage = messages.find((message) => message.id === selectedMessageId);
    return selectedMessage ? parseSignalTimestamp(selectedMessage.timestamp) : null;
  }, [messages, selectedMessageId]);

  const selectedChartRow = useMemo(
    () => chartRows.find((row) => row.timestampMs === selectedMessageTimestampMs) ?? null,
    [chartRows, selectedMessageTimestampMs],
  );

  const stats = useMemo(() => {
    if (!primaryPreviewSeries.length) {
      return null;
    }

    let min = primaryPreviewSeries[0].value;
    let max = primaryPreviewSeries[0].value;

    for (const point of primaryPreviewSeries) {
      min = Math.min(min, point.value);
      max = Math.max(max, point.value);
    }

    return {
      samples: primaryPreviewSeries.length,
      min,
      max,
      latest: primaryPreviewSeries.at(-1)?.value ?? primaryPreviewSeries[0].value,
      delta:
        (primaryPreviewSeries.at(-1)?.value ?? primaryPreviewSeries[0].value) - primaryPreviewSeries[0].value,
    };
  }, [primaryPreviewSeries]);

  function startNewSignal() {
    setDraftSignal(createSavedSignalDefinition());
    setEditorError(null);
    setSignalPanelMode("create");
  }

  function selectSignal(signalId: string) {
    setSelectedSignalId(signalId);
    setSignalPanelMode("edit");
    setEditorError(null);
  }

  function handleSaveSignal() {
    try {
      const wasCreatingSignal = signalPanelMode === "create";
      const saved = saveSignalDefinition(draftSignal);
      const nextSignals = listSavedSignals();
      setSavedSignals(nextSignals);
      setDraftSignal(cloneSavedSignalDefinition(saved));
      setSelectedSignalId(saved.id);
      setPlottedSignalIds((current) => (current.includes(saved.id) ? current : [...current, saved.id]));
      setEditorError(null);
      setSignalPanelMode(wasCreatingSignal ? "list" : "edit");
    } catch (error) {
      setEditorError(error instanceof Error ? error.message : "Failed to save signal");
    }
  }

  function exitSignalEditorMode() {
    setSelectedSignalId(null);
    setEditorError(null);
    setSignalPanelMode("list");
  }

  function handleDeleteSignal(signalId: string) {
    deleteSignalDefinition(signalId);
    const nextSignals = listSavedSignals();
    setSavedSignals(nextSignals);
    setEditorError(null);

    if (selectedSignalId === signalId) {
      setDraftSignal(createSavedSignalDefinition());
      setSelectedSignalId(null);
      setSignalPanelMode("list");
    }

    setPlottedSignalIds((current) => current.filter((candidateId) => candidateId !== signalId));
  }

  if (!savedSignals.length && signalCatalog.length === 0) {
    return (
      <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
        No signals available in the current message set.
      </div>
    );
  }

  return (
    <div
      className="grid h-full min-h-0 grid-cols-1 overflow-hidden xl:[grid-template-columns:var(--signal-layout-columns)]"
      style={{
        ["--signal-layout-columns" as string]: desktopGridColumns,
      }}
    >
      <SignalPreviewCard
        chartError={chartError}
        chartRows={chartRows}
        plottedSavedSignalsCount={plottedSavedSignals.length}
        resolvedSignalSeries={resolvedSignalSeries}
        selectedChartRow={selectedChartRow}
        showSignalEditor={showSignalEditor}
        signalPending={signalPending}
        stats={stats}
      />

      <div
        className="relative hidden min-h-0 overflow-visible xl:block"
        aria-hidden={signalPanelWidth === 0}
      >
        <button
          type="button"
          onPointerDown={startSignalPanelResize}
          aria-label="Resize signals panel"
          className="absolute inset-y-0 left-0 z-10 hidden w-3 -translate-x-1/2 cursor-col-resize items-center justify-center xl:flex"
        >
          <span className="flex h-full w-full items-center justify-center">
            <Separator
              orientation="vertical"
              className={isResizingSignalPanel ? "bg-primary" : "bg-border/80"}
            />
            <span
              className={isResizingSignalPanel
                ? "absolute h-12 w-1.5 rounded-full bg-primary/70"
                : "absolute h-10 w-1 rounded-full bg-border/90 transition-colors hover:bg-foreground/30"
              }
            />
          </span>
        </button>
        <SignalSidePanel
          canSaveSignal={canSaveSignal}
          draftSignal={draftSignal}
          editorError={editorError}
          exitSignalEditorMode={exitSignalEditorMode}
          handleDeleteSignal={handleDeleteSignal}
          handleSaveSignal={handleSaveSignal}
          hasSavedSignals={hasSavedSignals}
          includeValidationError={includeValidationError}
          includeValidationPending={includeValidationPending}
          isCreatingSignal={isCreatingSignal}
          isEditingSignal={isEditingSignal}
          plottedSignalIds={plottedSignalIds}
          savedSignals={savedSignals}
          selectSignal={selectSignal}
          selectedSignalId={selectedSignalId}
          setDraftSignal={setDraftSignal}
          setEditorError={setEditorError}
          showSignalEditor={showSignalEditor}
          signalCatalog={signalCatalog}
          signalPanelMode={signalPanelMode}
          startNewSignal={startNewSignal}
          surface="card"
          togglePlottedSignal={togglePlottedSignal}
          valueValidationError={valueValidationError}
          valueValidationPending={valueValidationPending}
        />
      </div>

      <Sheet open={isSignalSheetOpen} onOpenChange={setIsSignalSheetOpen}>
        <SheetContent side="right" className="w-[min(calc(100vw-1rem),28rem)] p-0">
          <SignalSidePanel
            canSaveSignal={canSaveSignal}
            draftSignal={draftSignal}
            editorError={editorError}
            exitSignalEditorMode={exitSignalEditorMode}
            handleDeleteSignal={handleDeleteSignal}
            handleSaveSignal={handleSaveSignal}
            hasSavedSignals={hasSavedSignals}
            includeValidationError={includeValidationError}
            includeValidationPending={includeValidationPending}
            isCreatingSignal={isCreatingSignal}
            isEditingSignal={isEditingSignal}
            plottedSignalIds={plottedSignalIds}
            savedSignals={savedSignals}
            selectSignal={selectSignal}
            selectedSignalId={selectedSignalId}
            setDraftSignal={setDraftSignal}
            setEditorError={setEditorError}
            showSignalEditor={showSignalEditor}
            signalCatalog={signalCatalog}
            signalPanelMode={signalPanelMode}
            startNewSignal={startNewSignal}
            surface="sheet"
            togglePlottedSignal={togglePlottedSignal}
            valueValidationError={valueValidationError}
            valueValidationPending={valueValidationPending}
          />
        </SheetContent>
      </Sheet>
    </div>
  );
}

