import { Activity, FileUp, Filter, Network, Rows3, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";
import { ExpressionDialog } from "@/features/analysis/components/expression-dialog";
import { EMPTY_FILTERS, type Filters } from "@/features/analysis/lib/analysis-filters";
import { getMessageSummary } from "@/features/analysis/lib/message-summary";
import { MessageGrid } from "@/features/analysis/components/message-grid";
import { SignalView } from "@/features/analysis/components/overview-charts";
import { SignalTree } from "@/features/analysis/components/signal-tree";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  clearCaptureSession,
  evaluateCaptureExpression,
  fetchCaptureMessages,
  loadCaptureSession,
  saveCaptureSession,
} from "@/features/analysis/lib/parser-client";
import {
  createExpressionModel,
  getExpressionModelExpression,
  type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";
import { formatSignalValue, getSignalFormat } from "@/features/analysis/lib/signal-format";
import type {
  CaptureSession,
  ParsedCapture,
  ParsedCaptureMessagesPage,
  ParsedMessage,
} from "@/features/analysis/types/analysis";

function formatHexDump(hex: string): string {
  const bytes = hex.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  for (let i = 0; i < bytes.length; i += 16) {
    const offset = i.toString(16).padStart(4, "0");
    const chunk = bytes.slice(i, i + 16);
    const left = chunk.slice(0, 8).join(" ");
    const right = chunk.slice(8).join(" ");
    const hexPart = right ? `${left}  ${right}` : left;
    const ascii = chunk
      .map((b) => {
        const code = Number.parseInt(b, 16);
        return code >= 0x20 && code <= 0x7e ? String.fromCodePoint(code) : ".";
      })
      .join("");
    lines.push(`${offset}   ${hexPart.padEnd(49)}  ${ascii}`);
  }
  return lines.join("\n");
}

export default function AnalysisPage() {
  const navigate = useNavigate();
  const [session, setSession] = useState<CaptureSession | null>(() =>
    loadCaptureSession(),
  );
  const [page, setPage] = useState<ParsedCaptureMessagesPage | null>(
    () => loadCaptureSession()?.page ?? null,
  );
  const [messages, setMessages] = useState<ParsedMessage[]>(
    () => loadCaptureSession()?.page.messages ?? [],
  );
  const [selectedMessageId, setSelectedMessageId] = useState<string | null>(
    null,
  );
  const [filters, setFilters] = useState<Filters>(EMPTY_FILTERS);
  const [activeTab, setActiveTab] = useState("messages");
  const [signalColumns, setSignalColumns] = useState<string[]>([]);
  const [pagingError, setPagingError] = useState<string | null>(null);
  const [pagingPending, setPagingPending] = useState(false);
  const [jumpOffsetText, setJumpOffsetText] = useState("0");
  const [expressionMatchingIds, setExpressionMatchingIds] =
    useState<Set<string> | null>(null);
  const [expressionMatchedCount, setExpressionMatchedCount] = useState<
    number | null
  >(null);
  const [expressionError, setExpressionError] = useState<string | null>(null);
  const [expressionPending, setExpressionPending] = useState(false);
  const [expressionDialogOpen, setExpressionDialogOpen] = useState(false);
  const expressionText = useMemo(
    () => getExpressionModelExpression(filters.expression),
    [filters.expression],
  );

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

  useEffect(() => {
    setExpressionMatchingIds(null);
    setExpressionMatchedCount(null);
  }, [messages]);

  useEffect(() => {
    if (!session || session.mockCapture) {
      return;
    }

    let cancelled = false;
    setPagingPending(true);
    setPagingError(null);

    void fetchCaptureMessages(session.capture.id, {
      offset: 0,
      limit: 100,
      query: filters.quickFilter || undefined,
      protocol: filters.protocol ?? undefined,
    })
      .then((nextPage) => {
        if (cancelled) return;
        setPage(nextPage);
        setMessages(nextPage.messages);
        setSelectedMessageId(nextPage.messages[0]?.id ?? null);
        setJumpOffsetText(String(nextPage.offset));
        const nextSession = { ...session, page: nextPage };
        setSession(nextSession);
        saveCaptureSession(nextSession);
      })
      .catch((error: unknown) => {
        if (cancelled) return;
        setPagingError(
          error instanceof Error ? error.message : "Failed to load messages",
        );
      })
      .finally(() => {
        if (!cancelled) {
          setPagingPending(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [filters.protocol, filters.quickFilter, session?.capture.id, session?.mockCapture]);

  const candidateMessages = useMemo(() => {
    if (!capture) return [];
    return capture.messages.filter((m) => {
      if (filters.sources.size > 0) {
        const sourceKey =
          m.flattenedSignals["ipv4.src"] == null ? "eth.source" : "ipv4.src";
        const src = formatSignalValue(
          m.flattenedSignals[sourceKey] ?? "",
          getSignalFormat(
            page?.signalFormats,
            sourceKey,
            m.flattenedSignals[sourceKey] ?? "",
            m.flattenedSignals,
          ),
          sourceKey,
          m.flattenedSignals,
        );
        if (!filters.sources.has(src)) return false;
      }
      if (filters.destinations.size > 0) {
        const destinationKey =
          m.flattenedSignals["ipv4.dst"] == null
            ? "eth.destination"
            : "ipv4.dst";
        const dst = formatSignalValue(
          m.flattenedSignals[destinationKey] ?? "",
          getSignalFormat(
            page?.signalFormats,
            destinationKey,
            m.flattenedSignals[destinationKey] ?? "",
            m.flattenedSignals,
          ),
          destinationKey,
          m.flattenedSignals,
        );
        if (!filters.destinations.has(dst)) return false;
      }
      return true;
    });
  }, [capture, filters.protocol, filters.sources, filters.destinations]);

  useEffect(() => {
    const expression = expressionText.trim();
    if (!expression) {
      return;
    }

    let cancelled = false;
    queueMicrotask(() => {
      if (!cancelled) {
        setExpressionPending(true);
        setExpressionError(null);
      }
    });

    void evaluateCaptureExpression(expression, candidateMessages)
      .then((result) => {
        if (cancelled) return;
        setExpressionMatchingIds(new Set(result.matchingIds));
        setExpressionMatchedCount(result.matchedCount);
      })
      .catch((error: unknown) => {
        if (cancelled) return;
        setExpressionMatchingIds(new Set());
        setExpressionMatchedCount(0);
        setExpressionError(
          error instanceof Error
            ? error.message
            : "Failed to evaluate expression",
        );
      })
      .finally(() => {
        if (!cancelled) {
          setExpressionPending(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [candidateMessages, expressionText]);

  const filteredMessages = useMemo(() => {
    if (!expressionText.trim()) return candidateMessages;
    if (expressionMatchingIds == null) return candidateMessages;
    return candidateMessages.filter((message) =>
      expressionMatchingIds.has(message.id),
    );
  }, [candidateMessages, expressionMatchingIds, expressionText]);

  const selectedMessage: ParsedMessage | null = useMemo(() => {
    if (!filteredMessages.length) return null;
    if (!selectedMessageId) return filteredMessages[0];
    return (
      filteredMessages.find((m) => m.id === selectedMessageId) ??
      filteredMessages[0]
    );
  }, [filteredMessages, selectedMessageId]);

  const selectedMessageSignalTree = selectedMessage?.signalTree ?? [];

  const selectedSignalColumnSet = useMemo(
    () => new Set(signalColumns),
    [signalColumns],
  );

  function toggleSignalColumn(signalPath: string) {
    setSignalColumns((current) =>
      current.includes(signalPath)
        ? current.filter((item) => item !== signalPath)
        : [...current, signalPath],
    );
  }

  function removeSignalColumn(signalPath: string) {
    setSignalColumns((current) =>
      current.filter((item) => item !== signalPath),
    );
  }

  function loadMoreMessages() {
    if (!session || !page?.nextOffset || pagingPending) {
      return;
    }

    setPagingPending(true);
    setPagingError(null);
    void fetchCaptureMessages(session.capture.id, {
      offset: page.nextOffset,
      limit: page.limit,
      query: filters.quickFilter || undefined,
      protocol: filters.protocol ?? undefined,
    })
      .then((nextPage) => {
        setPage(nextPage);
        setMessages((current) => [...current, ...nextPage.messages]);
      })
      .catch((error: unknown) => {
        setPagingError(
          error instanceof Error ? error.message : "Failed to load more messages",
        );
      })
      .finally(() => setPagingPending(false));
  }

  function jumpToOffset() {
    if (!session) return;
    const parsed = Number.parseInt(jumpOffsetText, 10);
    if (Number.isNaN(parsed) || parsed < 0) {
      setPagingError("Jump offset must be a non-negative integer");
      return;
    }

    setPagingPending(true);
    setPagingError(null);
    void fetchCaptureMessages(session.capture.id, {
      offset: parsed,
      limit: page?.limit ?? 100,
      query: filters.quickFilter || undefined,
      protocol: filters.protocol ?? undefined,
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
  }

  if (!capture) return <Navigate to="/upload" replace />;

  return (
    <main className="flex h-full min-h-0 flex-col overflow-hidden bg-background">
      <Tabs
        value={activeTab}
        onValueChange={setActiveTab}
        className="flex min-h-0 flex-1 flex-col overflow-hidden"
      >
        <header className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-card/60 px-3">
          <div className="flex min-w-0 items-center gap-4 overflow-hidden">
            <div className="flex shrink-0 items-center gap-2">
              <Network className="h-3.5 w-3.5 shrink-0 text-primary" />
              <span className="text-[11px] font-semibold tracking-[0.18em] text-primary">
                NETALIZER
              </span>
            </div>
            <div className="flex shrink-0 items-center rounded-lg border border-border/80 bg-background/65 px-1 py-1 shadow-sm">
              <TabsList className="h-8 rounded-md bg-transparent p-0">
                <TabsTrigger
                  value="messages"
                  className="h-7 gap-1.5 rounded-md border border-transparent px-3 text-[11px] font-medium text-muted-foreground data-[state=active]:border-primary/20 data-[state=active]:bg-primary data-[state=active]:text-primary-foreground data-[state=active]:shadow-none"
                >
                  <Rows3 className="h-3 w-3" />
                  Messages
                </TabsTrigger>
                <TabsTrigger
                  value="signals"
                  className="h-7 gap-1.5 rounded-md border border-transparent px-3 text-[11px] font-medium text-muted-foreground data-[state=active]:border-primary/20 data-[state=active]:bg-primary data-[state=active]:text-primary-foreground data-[state=active]:shadow-none"
                >
                  <Activity className="h-3 w-3" />
                  Signals
                </TabsTrigger>
              </TabsList>
            </div>
          </div>
          <div className="flex min-w-0 items-center gap-2">
            <div className="flex min-w-0 items-center gap-2 rounded-lg border border-border/80 bg-background/55 px-2.5 py-1 text-[11px] text-muted-foreground">
              <span className="truncate">{capture.fileName}</span>
              <span className="text-border">·</span>
              <span className="shrink-0 tabular-nums">
                {page?.totalMatchingMessages ?? session?.capture.totalMessageCount ?? capture.messages.length} msgs
              </span>
              <span className="text-border">·</span>
              <span className="shrink-0 tabular-nums">
                {(capture.fileSize / 1024).toFixed(1)} KB
              </span>
            </div>
            <div className="flex min-w-0 items-center gap-2 rounded-lg border border-border/70 bg-card/70 px-2.5 py-1 text-[10px] text-muted-foreground">
              <span className="max-w-65 truncate">
                {selectedMessage ? getMessageSummary(selectedMessage) : "No selection"}
              </span>
            </div>
            <label className="flex items-center gap-1 text-[10px] text-muted-foreground">
              Jump
              <input
                value={jumpOffsetText}
                onChange={(event) => setJumpOffsetText(event.target.value)}
                className="h-6 w-20 rounded border border-border bg-background px-2 text-[11px] text-foreground outline-none focus:border-primary/40"
              />
            </label>
            <Button size="sm" variant="ghost" className="h-6 px-2 text-[11px]" onClick={jumpToOffset}>
              Go
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-6 gap-1 px-2 text-[11px] text-muted-foreground hover:text-foreground"
              onClick={() => {
                clearCaptureSession();
                setSession(null);
                navigate("/upload");
              }}
            >
              <FileUp className="h-3 w-3" />
              New
            </Button>
          </div>
        </header>

        <div className="min-h-0 flex-1 overflow-hidden">
          <section className="flex min-h-0 h-full flex-col overflow-hidden">
            {activeTab === "messages" ? (
              <div className="flex h-8 shrink-0 items-center gap-2 border-b border-border bg-card/40 px-2">
                <button
                  type="button"
                  onClick={() => setExpressionDialogOpen(true)}
                  className="inline-flex h-6 items-center gap-1.5 rounded border border-border bg-background/60 px-2 text-[11px] text-muted-foreground transition-colors hover:border-primary/40 hover:text-foreground"
                >
                  <Filter className="h-3 w-3" />
                  {expressionText.trim()
                    ? "Edit Expression"
                    : "Add Expression Filter"}
                </button>
                {expressionText.trim() && (
                  <>
                    <div className="min-w-0 flex-1 truncate rounded border border-primary/20 bg-primary/5 px-2 py-0.5 font-mono text-[10px] text-primary">
                      {expressionText}
                    </div>
                    {expressionPending && (
                      <span className="shrink-0 text-[10px] text-primary">
                        Evaluating…
                      </span>
                    )}
                    {!expressionPending && expressionMatchedCount != null && (
                      <span className="shrink-0 text-[10px] tabular-nums text-muted-foreground">
                        {expressionMatchedCount} matched
                      </span>
                    )}
                    {expressionError && (
                      <span className="shrink-0 text-[10px] text-destructive">
                        Error
                      </span>
                    )}
                    <button
                      type="button"
                      onClick={() =>
                        setFilters((f) => ({
                          ...f,
                          expression: createExpressionModel(),
                        }))
                      }
                      className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded border border-border text-muted-foreground transition-colors hover:border-destructive/30 hover:text-destructive"
                      aria-label="Clear expression filter"
                    >
                      <X className="h-3 w-3" />
                    </button>
                  </>
                )}
              </div>
            ) : null}

            <TabsContent
              value="messages"
              className="min-h-0 flex-1 p-0 data-[state=inactive]:hidden"
            >
              <div className="grid min-h-0 h-full grid-cols-[minmax(0,1fr)_320px] overflow-hidden">
                <div className="min-h-0 overflow-hidden border-r border-border">
                  <div className="flex min-h-0 h-full flex-col">
                    {signalColumns.length > 0 ? (
                      <div className="flex min-h-0 shrink-0 items-center gap-1 overflow-x-auto border-b border-border bg-card/30 px-2 py-1">
                        <span className="shrink-0 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                          Columns
                        </span>
                        {signalColumns.map((signalPath) => (
                          <button
                            key={signalPath}
                            type="button"
                            onClick={() => removeSignalColumn(signalPath)}
                            className="inline-flex shrink-0 items-center gap-1 rounded border border-border bg-background/70 px-1.5 py-0.5 text-[10px] text-foreground transition-colors hover:border-primary/30 hover:text-primary"
                          >
                            <span className="max-w-40 truncate">
                              {signalPath}
                            </span>
                            <X className="h-2.5 w-2.5" />
                          </button>
                        ))}
                      </div>
                    ) : null}

                    <div className="min-h-0 flex-1 overflow-hidden">
                      <MessageGrid
                        messages={filteredMessages}
                        signalFormats={page?.signalFormats ?? {}}
                        selectedMessageId={selectedMessage?.id ?? null}
                        onSelectMessage={(m) => setSelectedMessageId(m.id)}
                        quickFilter={filters.quickFilter}
                        signalColumns={signalColumns}
                        hasMore={Boolean(page?.nextOffset)}
                        loadingMore={pagingPending}
                        onReachEnd={loadMoreMessages}
                      />
                    </div>
                    <div className="flex h-7 shrink-0 items-center justify-between border-t border-border bg-card/20 px-2 text-[10px] text-muted-foreground">
                      <span>
                        Loaded {messages.length} / {page?.totalMatchingMessages ?? messages.length}
                      </span>
                      <span>
                        {pagingPending ? "Loading…" : page?.nextOffset != null ? `Next ${page.nextOffset}` : "End"}
                      </span>
                    </div>
                  </div>
                </div>

                <aside className="flex min-h-0 flex-col overflow-hidden bg-card/20">
                  <div className="flex min-h-0 basis-[55%] flex-col border-b border-border">
                    <div className="flex h-7 shrink-0 items-center gap-1.5 border-b border-border px-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                      Signal tree
                    </div>
                    {selectedMessage ? (
                      <SignalTree
                        nodes={selectedMessageSignalTree}
                        signalFormats={page?.signalFormats ?? {}}
                        activeColumnPaths={selectedSignalColumnSet}
                        onToggleColumn={toggleSignalColumn}
                      />
                    ) : (
                      <div className="flex flex-1 items-center justify-center text-[11px] text-muted-foreground">
                        Select a message
                      </div>
                    )}
                  </div>

                  <div className="flex min-h-0 basis-[45%] flex-col">
                    <div className="flex h-7 shrink-0 items-center border-b border-border px-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                      Detail
                    </div>
                    {selectedMessage ? (
                      <div className="flex-1 space-y-2 overflow-y-auto px-2 py-2 text-[11px]">
                        <div className="grid grid-cols-[72px_1fr] gap-x-2 gap-y-0.5">
                          <span className="text-muted-foreground">Protocol</span>
                          <span>{selectedMessage.protocol}</span>
                          <span className="text-muted-foreground">Time</span>
                          <span className="font-mono text-[10px]">{selectedMessage.timestamp}</span>
                          <span className="text-muted-foreground">Summary</span>
                          <span className="truncate">{getMessageSummary(selectedMessage)}</span>
                          <span className="text-muted-foreground">Size</span>
                          <span className="tabular-nums">{selectedMessage.sizeBytes} B</span>
                        </div>

                        <div>
                          <div className="mb-0.5 text-[9px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                            Raw
                          </div>
                          <pre className="overflow-x-auto rounded border border-border bg-background/60 p-1.5 font-mono text-[10px] leading-[1.6] text-muted-foreground">
                            {formatHexDump(selectedMessage.rawHex)}
                          </pre>
                        </div>

                        <div>
                          <div className="mb-0.5 text-[9px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                            Signals
                          </div>
                          <div className="grid grid-cols-[1fr_auto] gap-x-2 gap-y-px rounded border border-border bg-background/40 p-1.5">
                            {Object.entries(selectedMessage.flattenedSignals).map(([key, value]) => (
                              <div key={key} className="group contents text-[10px]">
                                <span className="truncate text-muted-foreground">{key}</span>
                                <div className="flex items-center justify-end gap-1">
                                  <button
                                    type="button"
                                    onClick={() => toggleSignalColumn(key)}
                                    className={`inline-flex h-4 w-4 items-center justify-center rounded border transition-colors ${
                                      selectedSignalColumnSet.has(key)
                                        ? "border-primary/30 bg-primary/12 text-primary opacity-100"
                                        : "border-border text-muted-foreground opacity-0 hover:border-primary/30 hover:text-primary group-hover:opacity-100 focus-visible:opacity-100"
                                    }`}
                                    aria-label={
                                      selectedSignalColumnSet.has(key)
                                        ? `Remove ${key} column`
                                        : `Add ${key} column`
                                    }
                                  >
                                    {selectedSignalColumnSet.has(key) ? (
                                      <X className="h-2.5 w-2.5" />
                                    ) : (
                                      <span className="text-[10px] leading-none">+</span>
                                    )}
                                  </button>
                                  <span className="text-right font-mono">
                                    {formatSignalValue(
                                      value,
                                      getSignalFormat(
                                        page?.signalFormats,
                                        key,
                                        value,
                                        selectedMessage?.flattenedSignals,
                                      ),
                                      key,
                                      selectedMessage?.flattenedSignals,
                                    )}
                                  </span>
                                </div>
                              </div>
                            ))}
                          </div>
                        </div>
                      </div>
                    ) : (
                      <div className="flex flex-1 items-center justify-center text-[11px] text-muted-foreground">
                        No message selected
                      </div>
                    )}
                  </div>
                </aside>
              </div>
            </TabsContent>

            <TabsContent
              value="signals"
              className="min-h-0 flex-1 p-2 data-[state=inactive]:hidden"
            >
              <SignalView
                captureId={session?.mockCapture ? null : session?.capture.id ?? null}
                messages={filteredMessages}
                selectedMessageId={selectedMessage?.id ?? null}
                signalFormats={page?.signalFormats ?? {}}
              />
            </TabsContent>
          </section>
        </div>
      </Tabs>

      {/* Expression filter dialog */}
      <ExpressionDialog
        open={expressionDialogOpen}
        onOpenChange={setExpressionDialogOpen}
        capture={capture}
        expression={filters.expression}
        onApply={(expression: ExpressionModel) =>
          setFilters((f) => ({ ...f, expression }))
        }
        expressionError={expressionError}
        onValidateExpression={async (expression) => {
          await evaluateCaptureExpression(expression, []);
        }}
      />
      {pagingError ? (
        <div className="absolute bottom-3 right-3 rounded border border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-destructive">
          {pagingError}
        </div>
      ) : null}
    </main>
  );
}

