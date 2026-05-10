import { ChevronRight, Filter, Pause, Play, RotateCcw, X } from "lucide-react";
import { type PointerEvent as ReactPointerEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { GridApi, IDatasource } from "ag-grid-community";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { DataSelectModal } from "@/features/analysis/components/data-select-modal";
import { ExpressionDialog } from "@/features/analysis/components/expression-dialog";
import { MessageGrid } from "@/features/analysis/components/message-grid";
import { SignalView } from "@/features/analysis/components/overview-charts";
import { SignalTree } from "@/features/analysis/components/signal-tree";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { Separator } from "@/components/ui/separator";
import { EMPTY_FILTERS, type Filters } from "@/features/analysis/lib/analysis-filters";
import {
  createAnalysisSocketClient,
  type AnalysisSocketClient,
} from "@/features/analysis/lib/analysis-socket";
import {
  clearCaptureSession,
  evaluateCaptureExpression,
  fetchCaptureMessages,
  loadCaptureSession,
  saveCaptureSession,
} from "@/features/analysis/lib/parser-client";
import {
  createExpressionBuilderClause,
  createExpressionBuilderGroup,
  createExpressionModel,
  getExpressionModelExpression,
  type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";
import { getMessageSummary } from "@/features/analysis/lib/message-summary";
import { formatSignalValue, getSignalFormat } from "@/features/analysis/lib/signal-format";
import type {
  CaptureSession,
  ParsedCapture,
  ParsedCaptureMessagesPage,
  ParsedMessage,
} from "@/features/analysis/types/analysis";

const MESSAGE_PANEL_STORAGE_KEY = "netalizer.message-panel-width";
const MESSAGE_PANEL_MIN_WIDTH = 300;
const MESSAGE_PANEL_MAX_WIDTH = 520;
const MESSAGE_PANEL_DEFAULT_WIDTH = 360;
const MESSAGE_PANEL_COLLAPSE_THRESHOLD = 180;
const REPLAY_TICK_MS = 250;
const REPLAY_SPEED_OPTIONS = [0.25, 0.5, 1, 2, 4, 8] as const;

function canUseLocalStorage() {
  return typeof window !== "undefined" && typeof window.localStorage !== "undefined";
}

function normalizeMessagePanelWidth(width: number) {
  if (width <= MESSAGE_PANEL_COLLAPSE_THRESHOLD) {
    return 0;
  }

  return Math.min(MESSAGE_PANEL_MAX_WIDTH, Math.max(MESSAGE_PANEL_MIN_WIDTH, width));
}

function readMessagePanelWidth() {
  if (!canUseLocalStorage()) {
    return MESSAGE_PANEL_DEFAULT_WIDTH;
  }

  const raw = window.localStorage.getItem(MESSAGE_PANEL_STORAGE_KEY);
  const parsed = raw ? Number.parseInt(raw, 10) : Number.NaN;

  return Number.isFinite(parsed)
    ? normalizeMessagePanelWidth(parsed)
    : MESSAGE_PANEL_DEFAULT_WIDTH;
}

function formatHexDump(hex: string): string {
  const bytes = hex.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  for (let i = 0; i < bytes.length; i += 8) {
    const offset = i.toString(16).padStart(4, "0");
    const chunk = bytes.slice(i, i + 8);
    const hexPart = chunk.join(" ");
    const ascii = chunk
      .map((b) => {
        const code = Number.parseInt(b, 16);
        return code >= 0x20 && code <= 0x7e ? String.fromCodePoint(code) : ".";
      })
      .join("");
    lines.push(`${offset}   ${hexPart.padEnd(23)}  ${ascii}`);
  }
  return lines.join("\n");
}

function buildSignalFilterValue(
  value: ParsedMessage["flattenedSignals"][string],
  format: string | undefined,
  path: string,
  signals: ParsedMessage["flattenedSignals"],
): string {
  if (value == null) {
    return "";
  }

  if (typeof value === "boolean") {
    return value ? "true" : "false";
  }

  if (typeof value === "string") {
    return formatSignalValue(value, format, path, signals);
  }

  if (typeof value === "number") {
    switch (format) {
      case "boolean":
      case "tf":
        return value === 0 ? "false" : "true";
      case "ipv4_address":
      case "mac_address":
        return formatSignalValue(value, format, path, signals);
      case "hex":
        return `0x${Math.trunc(value).toString(16)}`;
      case "hex_decimal":
        return `${Math.trunc(value)}`;
      case "unix_timestamp":
      case "unix_timestamp_ms":
      case "unix_timestamp_us":
      case "unix_timestamp_ns":
      case "ntp_timestamp":
      case "unix_timespec": {
        const formatted = formatSignalValue(value, format, path, signals);
        return formatted.endsWith("Z") ? formatted.slice(0, -1) : formatted;
      }
      default:
        return `${value}`;
    }
  }

  return String(value);
}

function createSignalFilterExpression(
  signalPath: string,
  signalValue: ParsedMessage["flattenedSignals"][string],
  signalFormat: string | undefined,
  signals: ParsedMessage["flattenedSignals"],
): ExpressionModel {
  const model = createExpressionModel();
  const clause = {
    ...createExpressionBuilderClause(),
    signalPath,
    signalFormat,
    operator: "==" as const,
    value: buildSignalFilterValue(signalValue, signalFormat, signalPath, signals),
  };
  const group = {
    ...createExpressionBuilderGroup(),
    clauses: [clause],
  };

  return {
    ...model,
    builder: {
      groups: [group],
      activeTarget: {
        groupId: group.id,
        clauseId: clause.id,
      },
    },
  };
}

type MessageInspectorPanelProps = {
  selectedMessage: ParsedMessage | null;
  signalFormats: Record<string, string>;
  selectedMessageSignalTree: ParsedMessage["signalTree"];
  selectedSignalColumnSet: Set<string>;
  onApplySignalFilter: (signalPath: string, signalValue: ParsedMessage["flattenedSignals"][string]) => void;
  toggleSignalColumn: (signalPath: string) => void;
  onClose?: () => void;
};

type MessageInspectorSectionProps = {
  title: string;
  meta?: string;
  defaultOpen?: boolean;
  children: React.ReactNode;
};

function MessageInspectorSection({
  title,
  meta,
  defaultOpen = true,
  children,
}: Readonly<MessageInspectorSectionProps>) {
  const [open, setOpen] = useState(defaultOpen);

  return (
    <section className="border-b border-border last:border-b-0">
      <button
        type="button"
        onClick={() => setOpen((current) => !current)}
        className="flex h-10 w-full items-center justify-between gap-3 px-4 text-left transition-colors hover:bg-accent/30"
        aria-expanded={open}
      >
        <div className="flex min-w-0 items-center gap-2">
          <ChevronRight
            className={`h-3.5 w-3.5 shrink-0 text-muted-foreground transition-transform ${open ? "rotate-90" : ""}`}
          />
          <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            {title}
          </span>
        </div>
        {meta ? <span className="truncate text-[10px] text-muted-foreground">{meta}</span> : null}
      </button>
      {open ? children : null}
    </section>
  );
}

function MessageInspectorPanel({
  selectedMessage,
  signalFormats,
  selectedMessageSignalTree,
  selectedSignalColumnSet,
  onApplySignalFilter,
  toggleSignalColumn,
  onClose,
}: Readonly<MessageInspectorPanelProps>) {
  const selectedSignals = Object.entries(selectedMessage?.flattenedSignals ?? {});

  return (
    <div className="flex h-full min-h-0 flex-col bg-card/20">
      <div className="flex h-14 shrink-0 items-center justify-between border-b border-border px-4">
        <div className="min-w-0">
          <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            Message detail
          </div>
          <div className="truncate text-[12px] font-medium text-foreground">
            {selectedMessage ? getMessageSummary(selectedMessage) : "Select a message"}
          </div>
        </div>
        {onClose ? (
          <Button variant="ghost" size="sm" className="h-8 rounded-none px-3 text-[11px]" onClick={onClose}>
            Close
          </Button>
        ) : null}
      </div>

      {selectedMessage ? (
        <div className="min-h-0 flex-1 overflow-y-auto">
          <MessageInspectorSection
            title="Signal tree"
            meta={`${selectedSignals.length} fields`}
          >
            <div className="border-t border-border">
              <SignalTree
                nodes={selectedMessageSignalTree}
                signalFormats={signalFormats}
                activeColumnPaths={selectedSignalColumnSet}
                onToggleColumn={toggleSignalColumn}
              />
            </div>
          </MessageInspectorSection>

          <MessageInspectorSection title="Metadata" meta="Frame">
            <div className="space-y-4 border-t border-border px-4 py-4 text-[11px]">
              <div className="grid grid-cols-[72px_1fr] gap-x-3 gap-y-1">
                <span className="text-muted-foreground">Protocol</span>
                <span>{selectedMessage.protocol}</span>
                <span className="text-muted-foreground">Time</span>
                <span className="font-mono text-[10px]">{selectedMessage.timestamp}</span>
                <span className="text-muted-foreground">Summary</span>
                <span>{getMessageSummary(selectedMessage)}</span>
                <span className="text-muted-foreground">Size</span>
                <span className="tabular-nums">{selectedMessage.sizeBytes} B</span>
              </div>

              <div className="space-y-1.5">
                <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                  Raw
                </div>
                <pre className="overflow-x-auto border border-border bg-background/50 px-3 py-2 font-mono text-[10px] leading-[1.6] text-muted-foreground">
                  {formatHexDump(selectedMessage.rawHex)}
                </pre>
              </div>
            </div>
          </MessageInspectorSection>

          <MessageInspectorSection
            title="Signal list"
            meta={selectedSignals.length ? `${selectedSignals.length} decoded` : "Empty"}
          >
            <div className="border-t border-border bg-background/40">
              {selectedSignals.length > 0 ? (
                selectedSignals.map(([key, value]) => (
                  <div key={key} className="group border-b border-border/80 px-4 py-2 text-[10px] last:border-b-0">
                    <div className="flex items-center gap-3">
                      <div className="min-w-0 flex-1 truncate text-muted-foreground">{key}</div>
                      <div className="ml-auto flex shrink-0 items-center gap-2">
                        <div className="flex shrink-0 items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
                          <button
                            type="button"
                            onClick={() => onApplySignalFilter(key, value)}
                            className="inline-flex h-5 w-5 items-center justify-center border border-border text-muted-foreground transition-colors hover:border-primary/30 hover:text-primary"
                            aria-label={`Filter by ${key}`}
                          >
                            <Filter className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => toggleSignalColumn(key)}
                            className={`inline-flex h-5 w-5 items-center justify-center border transition-colors ${
                              selectedSignalColumnSet.has(key)
                                ? "border-primary/30 bg-primary/12 text-primary"
                                : "border-border text-muted-foreground hover:border-primary/30 hover:text-primary"
                            }`}
                            aria-label={
                              selectedSignalColumnSet.has(key)
                                ? `Remove ${key} column`
                                : `Add ${key} column`
                            }
                          >
                            {selectedSignalColumnSet.has(key) ? (
                              <X className="h-3 w-3" />
                            ) : (
                              <span className="text-[10px] leading-none">+</span>
                            )}
                          </button>
                        </div>
                        <div className="min-w-0 text-right font-mono text-[11px] text-foreground">
                          {formatSignalValue(
                            value,
                            getSignalFormat(signalFormats, key, value, selectedMessage.flattenedSignals),
                            key,
                            selectedMessage.flattenedSignals,
                          )}
                        </div>
                      </div>
                    </div>
                  </div>
                ))
              ) : (
                <div className="px-4 py-4 text-[11px] text-muted-foreground">
                  No decoded signals for this message.
                </div>
              )}
            </div>
          </MessageInspectorSection>
        </div>
      ) : (
        <div className="flex flex-1 items-center justify-center px-6 text-center text-[11px] text-muted-foreground">
          Select a message to inspect its signal tree, raw bytes, and decoded fields.
        </div>
      )}
    </div>
  );
}

type AnalysisWorkspaceProps = {
  view: "messages" | "signals";
  dataSelectOpen?: boolean;
};

export function AnalysisWorkspace({
  view,
  dataSelectOpen = false,
}: AnalysisWorkspaceProps) {
  const navigate = useNavigate();
  const basePath = `/${view}`;
  const [session, setSession] = useState<CaptureSession | null>(() => loadCaptureSession());
  const [page, setPage] = useState<ParsedCaptureMessagesPage | null>(
    () => loadCaptureSession()?.page ?? null,
  );
  const [messages, setMessages] = useState<ParsedMessage[]>(
    () => loadCaptureSession()?.page.messages ?? [],
  );
  const [selectedMessageId, setSelectedMessageId] = useState<string | null>(null);
  const [filters, setFilters] = useState<Filters>(EMPTY_FILTERS);
  const [signalColumns, setSignalColumns] = useState<string[]>([]);
  const [pagingError, setPagingError] = useState<string | null>(null);
  const [pagingPending, setPagingPending] = useState(false);
  const [jumpOffsetText, setJumpOffsetText] = useState("0");
  const [expressionError, setExpressionError] = useState<string | null>(null);
  const [expressionPending, setExpressionPending] = useState(false);
  const [expressionDialogOpen, setExpressionDialogOpen] = useState(false);
  const [isMessageSheetOpen, setIsMessageSheetOpen] = useState(false);
  const [messagePanelWidth, setMessagePanelWidth] = useState<number>(() => readMessagePanelWidth());
  const [isResizingMessagePanel, setIsResizingMessagePanel] = useState(false);
  const [replayEnabled, setReplayEnabled] = useState(false);
  const [replayPlaying, setReplayPlaying] = useState(false);
  const [replayElapsedMs, setReplayElapsedMs] = useState(0);
  const [replaySpeed, setReplaySpeed] = useState<(typeof REPLAY_SPEED_OPTIONS)[number]>(1);
  const [analysisSocket, setAnalysisSocket] = useState<AnalysisSocketClient | null>(null);
  const messagePanelResizeState = useRef<{ startX: number; startWidth: number } | null>(null);
  const gridApiRef = useRef<GridApi<ParsedMessage> | null>(null);
  const hasVehicleDataSelection = Boolean(session?.capture.vehicleId);
  const replayQueryElapsedMs = replayEnabled ? replayElapsedMs : undefined;

  const expressionText = useMemo(
    () => getExpressionModelExpression(filters.expression),
    [filters.expression],
  );
  const activeExpression = expressionText.trim();
  const sourceFilters = useMemo(() => [...filters.sources].sort(), [filters.sources]);
  const destinationFilters = useMemo(() => [...filters.destinations].sort(), [filters.destinations]);
  const analysisSocketFilters = useMemo(() => ({
    query: filters.quickFilter || undefined,
    protocol: filters.protocol ?? undefined,
    source: sourceFilters.length > 0 ? sourceFilters : undefined,
    destination: destinationFilters.length > 0 ? destinationFilters : undefined,
    expression: activeExpression || undefined,
    replayElapsedMs: replayQueryElapsedMs,
  }), [activeExpression, destinationFilters, filters.protocol, filters.quickFilter, replayQueryElapsedMs, sourceFilters]);

  const messageDatasource = useMemo<IDatasource | undefined>(() => {
    if (!analysisSocket) return undefined;
    return {
      rowCount: undefined,
      getRows: (params) => {
        analysisSocket
          .setViewport(params.startRow, params.endRow)
          .then((block) => {
            params.successCallback(block.rows, block.lastRow);
          })
          .catch((error) => {
            console.error("setViewport failed", error);
            params.failCallback();
          });
      },
    };
  }, [analysisSocket]);

  const capture = useMemo<ParsedCapture | null>(() => {
    if (!session || !page) return null;
    return {
      id: session.capture.id,
      fileName: session.capture.fileName,
      fileSize: session.capture.fileSize,
      ingestedAt: page.ingestedAt,
      signalFormats: page.signalFormats ?? {},
      messages,
      protocols: page.protocols,
    };
  }, [messages, page, session]);

  const applySession = (nextSession: CaptureSession) => {
    setSession(nextSession);
    setPage(nextSession.page);
    setMessages(nextSession.page.messages);
    setSelectedMessageId(nextSession.page.messages[0]?.id ?? null);
    setJumpOffsetText(String(nextSession.page.offset));
    setPagingError(null);
    saveCaptureSession(nextSession);
  };

  useEffect(() => {
    setReplayEnabled(false);
    setReplayPlaying(false);
    setReplayElapsedMs(0);
    setReplaySpeed(1);
  }, [session?.capture.id]);

  useEffect(() => {
    if (!session || session.mockCapture) {
      setAnalysisSocket(null);
      return;
    }

    const nextSocket = createAnalysisSocketClient(session.capture.id);
    const unsubscribe = nextSocket.subscribe({
      onBlock: (event) => {
        setPagingPending(false);
        setExpressionPending(false);
        setPagingError(null);
        if (event.rows.length === 0 && (event.lastRow ?? 0) === 0) {
          // empty dataset
          setMessages([]);
        } else {
          setMessages((current) => {
            const byId = new Map(current.map((m) => [m.id, m]));
            for (const row of event.rows) byId.set(row.id, row);
            return [...byId.values()].sort((l, r) => l.index - r.index);
          });
        }
        setSelectedMessageId((current) => current ?? event.rows[0]?.id ?? null);
        setPage((currentPage) =>
          currentPage
            ? {
                ...currentPage,
                totalMatchingMessages: event.totalMatching,
                protocols: event.protocols,
              }
            : currentPage,
        );
      },
      onCachePurged: (event) => {
        setPagingError(null);
        setMessages([]);
        setSelectedMessageId(null);
        gridApiRef.current?.purgeInfiniteCache();
        setPage((currentPage) =>
          currentPage
            ? {
                ...currentPage,
                totalMatchingMessages: event.totalMatching,
                protocols: event.protocols,
              }
            : currentPage,
        );
        setSession((currentSession) => {
          if (!currentSession) return currentSession;
          const nextSession: CaptureSession = {
            ...currentSession,
            page: {
              ...currentSession.page,
              totalMatchingMessages: event.totalMatching,
              protocols: event.protocols,
              messages: [],
            },
          };
          saveCaptureSession(nextSession);
          return nextSession;
        });
      },
      onTransaction: (event) => {
        const api = gridApiRef.current;

        // Removes can't be expressed in the Infinite Row Model without
        // punching holes, so we purge and let the grid re-fetch.
        if (event.remove.length > 0) {
          api?.purgeInfiniteCache();
        }

        // In-place updates: targeted setData on each affected row node.
        if (api && event.update.length > 0) {
          for (const row of event.update) {
            const node = api.getRowNode(row.id);
            node?.setData(row);
          }
        }

        // Live tail (Wireshark-style): grow the grid's known row count to
        // match the server's totalMatching. ag-grid's Infinite RM exposes
        // setRowCount(count, isLastRowKnown) for exactly this.
        if (api) {
          api.setRowCount(event.totalMatching, event.lastRow !== undefined);
        }

        // Keep the local accumulator coherent so the Signals catalogue still
        // sees freshly-arrived rows.
        if (event.add.length > 0 || event.update.length > 0 || event.remove.length > 0) {
          setMessages((current) => {
            const byId = new Map(current.map((m) => [m.id, m]));
            for (const id of event.remove) byId.delete(id);
            for (const row of event.update) {
              if (byId.has(row.id)) byId.set(row.id, row);
            }
            for (const row of event.add) byId.set(row.id, row);
            return [...byId.values()].sort((l, r) => l.index - r.index);
          });
        }
      },
      onError: (event) => {
        if (event.scope === "signals") {
          return;
        }
        setPagingPending(false);
        setExpressionPending(false);
        setPagingError(event.message);
      },
    });
    setAnalysisSocket(nextSocket);

    return () => {
      unsubscribe();
      setAnalysisSocket((current) => current === nextSocket ? null : current);
      nextSocket.dispose();
    };
  }, [session?.capture.id, session?.mockCapture]);

  useEffect(() => {
    if (!replayEnabled || !replayPlaying) {
      return;
    }

    const intervalId = window.setInterval(() => {
      setReplayElapsedMs((current) => current + REPLAY_TICK_MS * replaySpeed);
    }, REPLAY_TICK_MS);

    return () => {
      window.clearInterval(intervalId);
    };
  }, [replayEnabled, replayPlaying, replaySpeed]);

  useEffect(() => {
    if (!analysisSocket) {
      return;
    }

    setPagingPending(true);
    setPagingError(null);
    setExpressionPending(Boolean(activeExpression));
    setExpressionError(null);
    analysisSocket.setFilters(analysisSocketFilters);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [analysisSocket, analysisSocketFilters]);

  const selectedMessage: ParsedMessage | null = useMemo(() => {
    if (!messages.length) return null;
    if (!selectedMessageId) return messages[0];
    return messages.find((m) => m.id === selectedMessageId) ?? messages[0];
  }, [messages, selectedMessageId]);

  const selectedMessageSignalTree = selectedMessage?.signalTree ?? [];
  const selectedSignalColumnSet = useMemo(() => new Set(signalColumns), [signalColumns]);

  useEffect(() => {
    if (!selectedMessage && isMessageSheetOpen) {
      setIsMessageSheetOpen(false);
    }
  }, [isMessageSheetOpen, selectedMessage]);

  useEffect(() => {
    if (!canUseLocalStorage()) {
      return;
    }

    window.localStorage.setItem(MESSAGE_PANEL_STORAGE_KEY, String(messagePanelWidth));
  }, [messagePanelWidth]);

  useEffect(() => {
    if (!isResizingMessagePanel) {
      return;
    }

    function handlePointerMove(event: PointerEvent) {
      const resizeState = messagePanelResizeState.current;
      if (!resizeState) {
        return;
      }

      const deltaX = resizeState.startX - event.clientX;
      setMessagePanelWidth(normalizeMessagePanelWidth(resizeState.startWidth + deltaX));
    }

    function handlePointerUp() {
      messagePanelResizeState.current = null;
      setIsResizingMessagePanel(false);
    }

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);

    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
    };
  }, [isResizingMessagePanel]);

  const desktopMessageGridColumns = `minmax(0,1fr) ${messagePanelWidth}px`;

  const startMessagePanelResize = useCallback((event: ReactPointerEvent<HTMLButtonElement>) => {
    if (event.button !== 0) {
      return;
    }

    messagePanelResizeState.current = {
      startX: event.clientX,
      startWidth: messagePanelWidth,
    };
    setIsResizingMessagePanel(true);
    event.preventDefault();
  }, [messagePanelWidth]);

  function toggleSignalColumn(signalPath: string) {
    setSignalColumns((current) =>
      current.includes(signalPath)
        ? current.filter((item) => item !== signalPath)
        : [...current, signalPath],
    );
  }

  function removeSignalColumn(signalPath: string) {
    setSignalColumns((current) => current.filter((item) => item !== signalPath));
  }
  function applySignalFilter(
    signalPath: string,
    signalValue: ParsedMessage["flattenedSignals"][string],
  ) {
    if (!selectedMessage) {
      return;
    }

    const signalFormat = getSignalFormat(
      page?.signalFormats,
      signalPath,
      signalValue,
      selectedMessage.flattenedSignals,
    );

    setExpressionPending(true);
    setExpressionError(null);

    setFilters((current) => ({
      ...current,
      expression: createSignalFilterExpression(
        signalPath,
        signalValue,
        signalFormat,
        selectedMessage.flattenedSignals,
      ),
    }));
  }

  function jumpToOffset() {
    if (!session) return;
    const parsed = Number.parseInt(jumpOffsetText, 10);
    if (Number.isNaN(parsed) || parsed < 0) {
      setPagingError("Jump offset must be a non-negative integer");
      return;
    }

    if (session.mockCapture) {
      setPagingPending(true);
      setPagingError(null);
      void fetchCaptureMessages(session.capture.id, {
        offset: parsed,
        limit: page?.limit ?? 100,
        ...analysisSocketFilters,
      })
        .then((nextPage) => {
          setPage(nextPage);
          setMessages(nextPage.messages);
          setSelectedMessageId(nextPage.messages[0]?.id ?? null);
        })
        .catch((error: unknown) => {
          setPagingError(
            error instanceof Error ? error.message : "Failed to jump to offset",
          );
        })
        .finally(() => setPagingPending(false));
      return;
    }

    if (!analysisSocket) {
      return;
    }

    setPagingError(null);
    gridApiRef.current?.ensureIndexVisible(parsed, "top");
  }

  return (
    <>
      <AnalysisShell
        active={view}
        hasVehicleDataSelection={hasVehicleDataSelection}
        capture={
          session
            ? {
                fileName: session.capture.fileName,
                fileSize: session.capture.fileSize,
                totalMessages:
                  page?.totalMatchingMessages ?? session.capture.totalMessageCount,
                vehicleName: session.capture.vehicleName,
                fleetName: session.capture.fleetName,
                platformName: session.capture.platformName,
                // No streaming-capture concept yet on the backend; every uploaded
                // capture is a sealed recording. Surface that explicitly so the
                // user can see what they are inspecting.
                sourceKind: session.mockCapture ? undefined : "playback",
              }
            : null
        }
        selectionSummary={selectedMessage ? getMessageSummary(selectedMessage) : null}
        onOpenDataSelect={() => navigate(`${basePath}/data-select`)}
      >
        <section className="flex min-h-0 h-full flex-col overflow-hidden">
          {!capture ? (
            <div className="flex flex-1 items-center justify-center bg-card/10 px-6">
              <div className="max-w-md rounded-[24px] border border-dashed border-border bg-card/30 px-6 py-10 text-center">
                <div className="text-base font-medium">No capture selected</div>
                <div className="mt-2 text-[12px] text-muted-foreground">
                  Pick a playback recorded against a specific vehicle, or browse
                  captures from your desktop.
                </div>
                <div className="mt-5 flex flex-col items-stretch justify-center gap-2 sm:flex-row sm:items-center">
                  <Button onClick={() => navigate(`${basePath}/data-select`)}>
                    Choose vehicle playback
                  </Button>
                  <Button
                    variant="outline"
                    onClick={() => navigate(`${basePath}/data-select`)}
                  >
                    Browse desktop captures
                  </Button>
                </div>
              </div>
            </div>
          ) : (
            <>
              <div className="flex min-h-0 shrink-0 flex-wrap items-center gap-2 border-b border-border bg-card/20 px-3 py-2">
                <Button
                  type="button"
                  variant={replayEnabled ? "default" : "ghost"}
                  size="sm"
                  className="h-8 rounded-none px-3 text-[11px]"
                  onClick={() => {
                    setReplayEnabled((current) => {
                      const next = !current;
                      if (!next) {
                        setReplayPlaying(false);
                        setReplayElapsedMs(0);
                      }
                      return next;
                    });
                  }}
                >
                  Replay
                </Button>
                {replayEnabled ? (
                  <>
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="h-8 rounded-none px-3 text-[11px]"
                      onClick={() => setReplayPlaying((current) => !current)}
                    >
                      {replayPlaying ? <Pause className="mr-1.5 h-3.5 w-3.5" /> : <Play className="mr-1.5 h-3.5 w-3.5" />}
                      {replayPlaying ? "Pause" : "Play"}
                    </Button>
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      className="h-8 rounded-none px-3 text-[11px]"
                      onClick={() => {
                        setReplayPlaying(false);
                        setReplayElapsedMs(0);
                      }}
                    >
                      <RotateCcw className="mr-1.5 h-3.5 w-3.5" />
                      Reset
                    </Button>
                    <label className="ml-auto flex items-center gap-2 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                      Speed
                      <select
                        value={String(replaySpeed)}
                        onChange={(event) => setReplaySpeed(Number(event.target.value) as (typeof REPLAY_SPEED_OPTIONS)[number])}
                        className="h-8 border border-border bg-background/60 px-2 text-[11px] text-foreground outline-none focus:border-primary/40"
                      >
                        {REPLAY_SPEED_OPTIONS.map((speed) => (
                          <option key={speed} value={speed}>
                            {speed}x
                          </option>
                        ))}
                      </select>
                    </label>
                    <div className="border border-border bg-background/50 px-3 py-1.5 font-mono text-[11px] text-foreground">
                      {formatReplayElapsed(replayElapsedMs)}
                    </div>
                  </>
                ) : null}
              </div>

              {view === "messages" ? (
                <>
                  <div
                    className="grid h-full min-h-0 grid-cols-1 overflow-hidden xl:[grid-template-columns:var(--message-layout-columns)]"
                    style={{
                      ["--message-layout-columns" as string]: desktopMessageGridColumns,
                    }}
                  >
                <div className="flex min-h-0 flex-col overflow-hidden bg-card/20">
                  <div className="flex min-h-0 shrink-0 flex-wrap items-center gap-2 border-b border-border px-3 py-3 xl:h-14 xl:flex-nowrap xl:py-0">
                    <button
                      type="button"
                      onClick={() => setExpressionDialogOpen(true)}
                      className="inline-flex h-8 items-center gap-1.5 border border-border bg-background/60 px-3 text-[11px] text-muted-foreground transition-colors hover:border-primary/40 hover:text-foreground"
                    >
                      <Filter className="h-3 w-3" />
                      {expressionText.trim() ? "Edit Expression" : "Add Expression Filter"}
                    </button>

                    {expressionText.trim() ? (
                      <>
                        <div className="min-w-0 flex-1 truncate border border-primary/20 bg-primary/8 px-3 py-1.5 font-mono text-[10px] text-primary">
                          {expressionText}
                        </div>
                        {expressionPending ? (
                          <span className="shrink-0 text-[10px] text-primary">Evaluating…</span>
                        ) : null}
                        {!expressionPending && activeExpression && page ? (
                          <span className="shrink-0 text-[10px] tabular-nums text-muted-foreground">
                            {page.totalMatchingMessages} matched
                          </span>
                        ) : null}
                        {expressionError ? (
                          <span className="shrink-0 text-[10px] text-destructive">Error</span>
                        ) : null}
                        <button
                          type="button"
                          onClick={() => setFilters((f) => ({ ...f, expression: createExpressionModel() }))}
                          className="inline-flex h-8 w-8 shrink-0 items-center justify-center border border-border text-muted-foreground transition-colors hover:border-destructive/30 hover:text-destructive"
                          aria-label="Clear expression filter"
                        >
                          <X className="h-3 w-3" />
                        </button>
                      </>
                    ) : (
                      <div className="hidden min-w-0 flex-1 xl:block" />
                    )}

                    <div className="ml-auto flex items-center gap-2">
                      {selectedMessage ? (
                        <Button
                          variant="ghost"
                          size="sm"
                          className="h-8 rounded-none px-3 text-[11px] xl:hidden"
                          onClick={() => setIsMessageSheetOpen(true)}
                        >
                          Details
                        </Button>
                      ) : null}

                      {session ? (
                        <>
                          <label className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
                            Jump
                            <input
                              value={jumpOffsetText}
                              onChange={(event) => setJumpOffsetText(event.target.value)}
                              className="h-8 w-24 border border-border bg-background/60 px-2 text-[11px] text-foreground outline-none focus:border-primary/40"
                            />
                          </label>
                          <Button size="sm" variant="ghost" className="h-8 rounded-none px-3 text-[11px]" onClick={jumpToOffset}>
                            Go
                          </Button>
                        </>
                      ) : null}
                    </div>
                  </div>

                  {signalColumns.length > 0 ? (
                    <div className="flex min-h-0 shrink-0 items-center gap-1 overflow-x-auto border-b border-border bg-background/30 px-3 py-2">
                      <span className="shrink-0 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                        Columns
                      </span>
                      {signalColumns.map((signalPath) => (
                        <button
                          key={signalPath}
                          type="button"
                          onClick={() => removeSignalColumn(signalPath)}
                          className="inline-flex shrink-0 items-center gap-1 border border-border bg-background/60 px-2 py-1 text-[10px] text-foreground transition-colors hover:border-primary/30 hover:text-primary"
                        >
                          <span className="max-w-40 truncate">{signalPath}</span>
                          <X className="h-3 w-3" />
                        </button>
                      ))}
                    </div>
                  ) : null}

                  <div className="min-h-0 flex-1 overflow-hidden">
                    <MessageGrid
                      messages={session?.mockCapture ? messages : undefined}
                      datasource={session?.mockCapture ? undefined : messageDatasource}
                      onGridReady={(api) => {
                        gridApiRef.current = api;
                      }}
                      signalFormats={page?.signalFormats ?? {}}
                      selectedMessageId={selectedMessage?.id ?? null}
                      onSelectMessage={(message) => setSelectedMessageId(message.id)}
                      quickFilter={filters.quickFilter}
                      signalColumns={signalColumns}
                    />
                  </div>

                  <div className="flex h-14 shrink-0 items-center justify-between border-t border-border bg-card/20 px-3 text-[10px] text-muted-foreground">
                    <span>
                      Loaded {messages.length} / {page?.totalMatchingMessages ?? messages.length}
                    </span>
                    <span>
                      {pagingPending ? "Loading…" : page?.nextOffset != null ? `Next ${page.nextOffset}` : "End"}
                    </span>
                  </div>
                </div>

                <div
                  className="relative hidden min-h-0 overflow-visible xl:block"
                  aria-hidden={messagePanelWidth === 0}
                >
                  <button
                    type="button"
                    onPointerDown={startMessagePanelResize}
                    aria-label="Resize message detail panel"
                    className="absolute inset-y-0 left-0 z-10 hidden w-3 -translate-x-1/2 cursor-col-resize items-center justify-center xl:flex"
                  >
                    <span className="flex h-full w-full items-center justify-center">
                      <Separator
                        orientation="vertical"
                        className={isResizingMessagePanel ? "bg-primary" : "bg-border/80"}
                      />
                      <span
                        className={isResizingMessagePanel
                          ? "absolute h-12 w-1.5 bg-primary/70"
                          : "absolute h-10 w-1 bg-border/90 transition-colors hover:bg-foreground/30"
                        }
                      />
                    </span>
                  </button>

                  <MessageInspectorPanel
                    selectedMessage={selectedMessage}
                    signalFormats={page?.signalFormats ?? {}}
                    selectedMessageSignalTree={selectedMessageSignalTree}
                    selectedSignalColumnSet={selectedSignalColumnSet}
                    onApplySignalFilter={applySignalFilter}
                    toggleSignalColumn={toggleSignalColumn}
                  />
                </div>
                  </div>

                  <Sheet open={isMessageSheetOpen} onOpenChange={setIsMessageSheetOpen}>
                    <SheetContent side="right" className="w-[min(calc(100vw-1rem),28rem)] p-0">
                      <MessageInspectorPanel
                        selectedMessage={selectedMessage}
                        signalFormats={page?.signalFormats ?? {}}
                        selectedMessageSignalTree={selectedMessageSignalTree}
                        selectedSignalColumnSet={selectedSignalColumnSet}
                        onApplySignalFilter={applySignalFilter}
                        toggleSignalColumn={toggleSignalColumn}
                        onClose={() => setIsMessageSheetOpen(false)}
                      />
                    </SheetContent>
                  </Sheet>
                </>
              ) : (
                <div className="min-h-0 flex-1 overflow-hidden p-2">
                  <SignalView
                    captureId={session?.mockCapture ? null : session?.capture.id ?? null}
                    evaluatePersistedSignals={analysisSocket
                      ? (definitions) =>
                        analysisSocket.evaluateSignalsOnce(definitions)
                      : undefined}
                    messages={messages}
                    replayElapsedMs={replayQueryElapsedMs}
                    selectedMessageId={selectedMessage?.id ?? null}
                    signalFormats={page?.signalFormats ?? {}}
                  />
                </div>
              )}
            </>
          )}
        </section>
      </AnalysisShell>

      {capture ? (
        <ExpressionDialog
          open={expressionDialogOpen}
          onOpenChange={setExpressionDialogOpen}
          capture={capture}
          expression={filters.expression}
          onApply={(expression: ExpressionModel) => setFilters((f) => ({ ...f, expression }))}
          expressionError={expressionError}
          onValidateExpression={async (expression) => {
            await evaluateCaptureExpression(expression, []);
          }}
        />
      ) : null}

      <DataSelectModal
        open={dataSelectOpen}
        mode={view}
        currentCaptureId={session?.capture.id ?? null}
        onOpenChange={(nextOpen) => {
          if (!nextOpen) navigate(basePath);
        }}
        onSelectSession={(nextSession) => {
          applySession(nextSession);
          navigate(basePath);
        }}
        onCaptureDeleted={(captureId) => {
          if (session?.capture.id === captureId) {
            clearCaptureSession();
            setSession(null);
            setPage(null);
            setMessages([]);
            setSelectedMessageId(null);
          }
        }}
      />

      {pagingError ? (
        <div className="absolute bottom-3 right-3 rounded border border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-destructive">
          {pagingError}
        </div>
      ) : null}
    </>
  );
}

function formatReplayElapsed(elapsedMs: number) {
  return `${(elapsedMs / 1000).toFixed(2)}s`;
}