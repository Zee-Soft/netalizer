import { Activity, FileUp, GitBranch, Rows3 } from "lucide-react";
import { useMemo, useState } from "react";
import { Navigate, useNavigate } from "react-router-dom";
import { MessageGrid } from "@/components/analysis/message-grid";
import { SignalView } from "@/components/analysis/overview-charts";
import { SignalTree } from "@/components/analysis/signal-tree";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { clearCaptureSession, loadCaptureSession } from "@/lib/parser-client";
import type { ParsedCapture, ParsedMessage } from "@/types/analysis";

function formatSignalValue(value: unknown): string {
  if (value == null) {
    return "";
  }

  if (typeof value === "string") {
    return value;
  }

  if (
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "bigint"
  ) {
    return `${value}`;
  }

  if (typeof value === "object") {
    return JSON.stringify(value);
  }

  return JSON.stringify(value);
}

export default function AnalysisPage() {
  const navigate = useNavigate();
  const [capture, setCapture] = useState<ParsedCapture | null>(() =>
    loadCaptureSession(),
  );
  const [selectedMessageId, setSelectedMessageId] = useState<string | null>(
    null,
  );
  const [protocolFilter, setProtocolFilter] = useState<string>("ALL");

  const filteredMessages = useMemo(() => {
    if (!capture) {
      return [];
    }

    if (protocolFilter === "ALL") {
      return capture.messages;
    }

    return capture.messages.filter(
      (message) => message.protocol === protocolFilter,
    );
  }, [capture, protocolFilter]);

  const selectedMessage: ParsedMessage | null = useMemo(() => {
    if (!filteredMessages.length) {
      return null;
    }

    if (!selectedMessageId) {
      return filteredMessages[0];
    }

    return (
      filteredMessages.find((message) => message.id === selectedMessageId) ??
      filteredMessages[0]
    );
  }, [filteredMessages, selectedMessageId]);

  if (!capture) {
    return <Navigate to="/upload" replace />;
  }

  return (
    <main className="flex h-full min-h-0 flex-col overflow-hidden bg-background">
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-white/10 px-4">
        <div className="flex items-center gap-3 overflow-hidden">
          <div className="rounded-lg border border-white/10 bg-white/5 px-2 py-1 text-[11px] font-semibold tracking-[0.22em] text-muted-foreground">
            NETALIZER
          </div>
          <div className="min-w-0">
            <div className="truncate text-sm font-medium tracking-tight">
              {capture.fileName}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {capture.messages.length} messages ·{" "}
              {capture.fileSize.toLocaleString()} bytes · imported{" "}
              {new Date(capture.ingestedAt).toLocaleTimeString()}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            className="h-7"
            onClick={() => {
              clearCaptureSession();
              setCapture(null);
              navigate("/upload");
            }}
          >
            <FileUp className="mr-1 h-3.5 w-3.5" />
            New file
          </Button>
        </div>
      </header>

      <div className="grid min-h-0 flex-1 grid-cols-[180px_minmax(0,1fr)_360px] gap-0 overflow-hidden">
        <aside className="border-r border-white/10 bg-white/2">
          <div className="border-b border-white/10 px-3 py-2 text-[11px] uppercase tracking-[0.22em] text-muted-foreground">
            Protocols
          </div>
          <div className="space-y-1 p-2">
            <button
              type="button"
              onClick={() => setProtocolFilter("ALL")}
              className={`flex w-full items-center justify-between rounded px-2 py-1.5 text-[11px] ${protocolFilter === "ALL" ? "bg-accent text-accent-foreground" : "hover:bg-accent"}`}
            >
              <span>ALL</span>
              <span className="font-mono text-muted-foreground">
                {capture.messages.length}
              </span>
            </button>
            {capture.protocols.map((protocol) => (
              <button
                key={protocol.name}
                type="button"
                onClick={() => setProtocolFilter(protocol.name)}
                className={`flex w-full items-center justify-between rounded px-2 py-1.5 text-[11px] ${protocolFilter === protocol.name ? "bg-accent text-accent-foreground" : "hover:bg-accent"}`}
              >
                <span>{protocol.name}</span>
                <span className="font-mono text-muted-foreground">
                  {protocol.count}
                </span>
              </button>
            ))}
          </div>
        </aside>

        <section className="flex min-h-0 flex-col overflow-hidden border-r border-white/10">
          <Tabs
            defaultValue="messages"
            className="flex min-h-0 flex-1 flex-col overflow-hidden"
          >
            <div className="flex items-center justify-between border-b border-white/10 px-3 py-2">
              <TabsList className="h-7 bg-white/5">
                <TabsTrigger value="messages" className="h-5 px-2 text-[11px]">
                  <Rows3 className="mr-1 h-3.5 w-3.5" />
                  Messages
                </TabsTrigger>
                <TabsTrigger value="signals" className="h-5 px-2 text-[11px]">
                  <Activity className="mr-1 h-3.5 w-3.5" />
                  Signal view
                </TabsTrigger>
              </TabsList>
              <div className="text-[11px] text-muted-foreground">
                Selected: {selectedMessage?.summary ?? "none"}
              </div>
            </div>

            <TabsContent value="messages" className="min-h-0 flex-1 p-0">
              <MessageGrid
                messages={filteredMessages}
                selectedMessageId={selectedMessage?.id ?? null}
                onSelectMessage={(message) => setSelectedMessageId(message.id)}
              />
            </TabsContent>

            <TabsContent value="signals" className="min-h-0 flex-1 p-3">
              <SignalView
                messages={filteredMessages}
                selectedMessageId={selectedMessage?.id ?? null}
              />
            </TabsContent>
          </Tabs>
        </section>

        <aside className="grid min-h-0 grid-rows-[0.55fr_0.45fr] overflow-hidden bg-white/1.5">
          <Card className="m-3 mb-1 min-h-0 overflow-hidden border-white/10 bg-transparent">
            <CardContent className="flex h-full min-h-0 flex-col p-0">
              <div className="flex items-center gap-2 border-b border-white/10 px-3 py-2 text-[11px] uppercase tracking-[0.2em] text-muted-foreground">
                <GitBranch className="h-3.5 w-3.5" />
                Full signal tree
              </div>
              {selectedMessage ? (
                <SignalTree nodes={selectedMessage.signalTree} />
              ) : (
                <div className="p-3 text-sm text-muted-foreground">
                  Select a message to inspect its signals.
                </div>
              )}
            </CardContent>
          </Card>

          <Card className="m-3 mt-1 min-h-0 overflow-hidden border-white/10 bg-transparent">
            <CardContent className="flex h-full min-h-0 flex-col gap-2 p-0">
              <div className="border-b border-white/10 px-3 py-2 text-[11px] uppercase tracking-[0.2em] text-muted-foreground">
                Message details
              </div>
              {selectedMessage ? (
                <div className="space-y-3 overflow-auto px-3 pb-3 text-[11px]">
                  <div className="grid grid-cols-[92px_1fr] gap-x-3 gap-y-1">
                    <span className="text-muted-foreground">Protocol</span>
                    <span>{selectedMessage.protocol}</span>
                    <span className="text-muted-foreground">Timestamp</span>
                    <span className="font-mono">
                      {selectedMessage.timestamp}
                    </span>
                    <span className="text-muted-foreground">Summary</span>
                    <span>{selectedMessage.summary}</span>
                    <span className="text-muted-foreground">Bytes</span>
                    <span>{selectedMessage.sizeBytes}</span>
                  </div>
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-[0.18em] text-muted-foreground">
                      Raw
                    </div>
                    <pre className="overflow-x-auto rounded border border-white/10 bg-black/20 p-2 font-mono text-[10px] leading-5 text-slate-300">
                      {selectedMessage.rawHex}
                    </pre>
                  </div>
                  <div>
                    <div className="mb-1 text-[10px] uppercase tracking-[0.18em] text-muted-foreground">
                      Flattened signals
                    </div>
                    <div className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 rounded border border-white/10 bg-black/10 p-2">
                      {Object.entries(selectedMessage.flattenedSignals).map(
                        ([key, value]) => (
                          <div key={key} className="contents">
                            <span className="truncate text-muted-foreground">
                              {key}
                            </span>
                            <span className="font-mono text-right">
                              {formatSignalValue(value)}
                            </span>
                          </div>
                        ),
                      )}
                    </div>
                  </div>
                </div>
              ) : (
                <div className="p-3 text-sm text-muted-foreground">
                  No message selected.
                </div>
              )}
            </CardContent>
          </Card>
        </aside>
      </div>
    </main>
  );
}

