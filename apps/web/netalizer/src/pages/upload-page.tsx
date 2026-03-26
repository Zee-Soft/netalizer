import { Database, FileArchive, Network, UploadCloud } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  listProtocolDatabases,
  saveCaptureSession,
  uploadCapture,
  uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type { ProtocolDatabaseRecord } from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function UploadPage() {
  const navigate = useNavigate();
  const captureInputRef = useRef<HTMLInputElement>(null);
  const databaseInputRef = useRef<HTMLInputElement>(null);
  const [activeTab, setActiveTab] = useState("capture");
  const [draggingCapture, setDraggingCapture] = useState(false);
  const [captureLoading, setCaptureLoading] = useState(false);
  const [databaseLoading, setDatabaseLoading] = useState(false);
  const [databasesPending, setDatabasesPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);

  const refreshDatabases = useCallback(async () => {
    setDatabasesPending(true);
    setDatabaseError(null);
    try {
      setDatabases(await listProtocolDatabases());
    } catch (caught) {
      setDatabaseError(
        caught instanceof Error ? caught.message : "Unable to load databases",
      );
    } finally {
      setDatabasesPending(false);
    }
  }, []);

  useEffect(() => {
    void refreshDatabases();
  }, [refreshDatabases]);

  const processCaptureFile = useCallback(
    async (file: File) => {
      setCaptureLoading(true);
      setError(null);
      try {
        const capture = await uploadCapture(file);
        saveCaptureSession(capture);
        navigate("/analysis");
      } catch (caught) {
        setError(
          caught instanceof Error ? caught.message : "Unable to upload capture",
        );
      } finally {
        setCaptureLoading(false);
      }
    },
    [navigate],
  );

  const processDatabaseFile = useCallback(async (file: File) => {
    setDatabaseLoading(true);
    setDatabaseError(null);
    try {
      const uploaded = await uploadProtocolDatabase(file);
      setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
    } catch (caught) {
      setDatabaseError(
        caught instanceof Error ? caught.message : "Unable to upload database",
      );
    } finally {
      setDatabaseLoading(false);
    }
  }, []);

  return (
    <main className="flex h-full w-full items-center justify-center px-6 py-8">
      <section className="w-full max-w-5xl rounded-[28px] border border-border bg-card/40 shadow-[0_30px_90px_rgba(0,0,0,0.18)] backdrop-blur-sm">
        <div className="border-b border-border px-6 py-5">
          <div className="flex items-center gap-3 select-none">
            <div className="rounded-2xl bg-primary/15 p-3 text-primary">
              <Network className="h-6 w-6" />
            </div>
            <div>
              <div className="text-xl font-semibold tracking-tight">Netalizer</div>
              <div className="text-[12px] text-muted-foreground">
                Upload captures and manage DBC databases used for CAN decoding.
              </div>
            </div>
          </div>
        </div>

        <Tabs value={activeTab} onValueChange={setActiveTab} className="flex flex-col gap-0">
          <div className="border-b border-border px-6 py-3">
            <TabsList className="h-10 rounded-xl bg-background/60 p-1">
              <TabsTrigger value="capture" className="gap-2 px-4 text-[12px]">
                <UploadCloud className="h-4 w-4" />
                Capture
              </TabsTrigger>
              <TabsTrigger value="databases" className="gap-2 px-4 text-[12px]">
                <Database className="h-4 w-4" />
                Databases
              </TabsTrigger>
            </TabsList>
          </div>

          <TabsContent value="capture" className="p-6 data-[state=inactive]:hidden">
            <div className="grid gap-6 lg:grid-cols-[1.15fr_0.85fr]">
              <button
                type="button"
                onClick={() => captureInputRef.current?.click()}
                onDrop={(event) => {
                  event.preventDefault();
                  setDraggingCapture(false);
                  const file = event.dataTransfer.files[0];
                  if (file) void processCaptureFile(file);
                }}
                onDragOver={(event) => {
                  event.preventDefault();
                  setDraggingCapture(true);
                }}
                onDragLeave={() => setDraggingCapture(false)}
                className={`group flex min-h-80 w-full flex-col items-center justify-center rounded-[24px] border-2 border-dashed px-8 py-14 text-center transition-colors ${
                  draggingCapture
                    ? "border-primary/60 bg-primary/5"
                    : "border-border bg-background/30 hover:border-primary/30 hover:bg-card/50"
                }`}
              >
                <div className="mb-4 rounded-full border border-border bg-card p-4 text-muted-foreground transition-colors group-hover:text-primary">
                  <UploadCloud className="h-8 w-8" />
                </div>
                <p className="text-base font-medium">Drop a capture file or click to browse</p>
                <p className="mt-2 text-[12px] text-muted-foreground">PCAP · PCAPNG · MF4 · VSB</p>
                <Button size="sm" className="mt-6 h-8 px-4 text-xs" disabled={captureLoading}>
                  {captureLoading ? "Parsing…" : "Browse Capture"}
                </Button>
                <input
                  ref={captureInputRef}
                  type="file"
                  accept=".pcap,.pcapng,.blf,.mf4,.vsb"
                  className="hidden"
                  onChange={(event) => {
                    const file = event.target.files?.[0];
                    if (file) void processCaptureFile(file);
                  }}
                />
              </button>

              <div className="space-y-4 rounded-[24px] border border-border bg-background/30 p-5">
                <div>
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                    Active Decode Setup
                  </div>
                  <div className="mt-2 text-sm text-foreground">
                    Uploaded DBC databases are applied automatically to future capture uploads for your account.
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-3">
                  <div className="rounded-2xl border border-border bg-card/40 p-3">
                    <div className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Databases</div>
                    <div className="mt-1 text-2xl font-semibold tabular-nums">{databases.length}</div>
                  </div>
                  <div className="rounded-2xl border border-border bg-card/40 p-3">
                    <div className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Formats</div>
                    <div className="mt-1 text-sm font-medium">DBC + built-in ANDF</div>
                  </div>
                </div>

                <div className="rounded-2xl border border-border bg-card/40 p-4">
                  <div className="mb-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Loaded Databases</div>
                  {databasesPending ? (
                    <div className="text-[12px] text-muted-foreground">Loading databases…</div>
                  ) : databases.length > 0 ? (
                    <div className="space-y-2">
                      {databases.slice(0, 4).map((database) => (
                        <div key={database.id} className="flex items-center justify-between gap-3 rounded-xl border border-border bg-background/45 px-3 py-2">
                          <div className="min-w-0">
                            <div className="truncate text-[12px] font-medium text-foreground">{database.name}</div>
                            <div className="text-[10px] text-muted-foreground">{formatBytes(database.fileSize)}</div>
                          </div>
                          <FileArchive className="h-4 w-4 shrink-0 text-muted-foreground" />
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="text-[12px] text-muted-foreground">No DBC databases uploaded yet.</div>
                  )}
                </div>
              </div>
            </div>

            {error ? (
              <div className="mt-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                {error}
              </div>
            ) : null}
          </TabsContent>

          <TabsContent value="databases" className="p-6 data-[state=inactive]:hidden">
            <div className="grid gap-6 lg:grid-cols-[0.95fr_1.05fr]">
              <div className="rounded-[24px] border border-border bg-background/30 p-5">
                <div className="mb-4">
                  <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">Add DBC Database</div>
                  <div className="mt-2 text-sm text-foreground">Upload a `.dbc` file to extend CAN decoding for future captures.</div>
                </div>

                <button
                  type="button"
                  onClick={() => databaseInputRef.current?.click()}
                  className="flex w-full flex-col items-center justify-center rounded-[20px] border-2 border-dashed border-border bg-card/30 px-6 py-12 text-center transition-colors hover:border-primary/30 hover:bg-card/50"
                >
                  <div className="mb-3 rounded-full border border-border bg-card p-3 text-muted-foreground">
                    <Database className="h-6 w-6" />
                  </div>
                  <div className="text-sm font-medium">Choose DBC file</div>
                  <div className="mt-1 text-[12px] text-muted-foreground">Only `.dbc` is supported right now.</div>
                  <Button size="sm" className="mt-5 h-8 px-4 text-xs" disabled={databaseLoading}>
                    {databaseLoading ? "Uploading…" : "Browse DBC"}
                  </Button>
                  <input
                    ref={databaseInputRef}
                    type="file"
                    accept=".dbc"
                    className="hidden"
                    onChange={(event) => {
                      const file = event.target.files?.[0];
                      if (file) void processDatabaseFile(file);
                    }}
                  />
                </button>

                {databaseError ? (
                  <div className="mt-4 rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
                    {databaseError}
                  </div>
                ) : null}
              </div>

              <div className="rounded-[24px] border border-border bg-background/30 p-5">
                <div className="mb-4 flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">Uploaded Databases</div>
                    <div className="mt-1 text-[12px] text-muted-foreground">These databases are used automatically when decoding future captures.</div>
                  </div>
                  <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refreshDatabases()} disabled={databasesPending}>
                    {databasesPending ? "Refreshing…" : "Refresh"}
                  </Button>
                </div>

                {databasesPending ? (
                  <div className="text-[12px] text-muted-foreground">Loading databases…</div>
                ) : databases.length > 0 ? (
                  <div className="space-y-2">
                    {databases.map((database) => (
                      <div key={database.id} className="flex items-center justify-between gap-4 rounded-2xl border border-border bg-card/35 px-4 py-3">
                        <div className="min-w-0">
                          <div className="truncate text-[13px] font-medium text-foreground">{database.name}</div>
                          <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
                            <span>{formatBytes(database.fileSize)}</span>
                            <span>•</span>
                            <span>{new Date(database.uploadedAt).toLocaleString()}</span>
                          </div>
                        </div>
                        <FileArchive className="h-5 w-5 shrink-0 text-muted-foreground" />
                      </div>
                    ))}
                  </div>
                ) : (
                  <div className="rounded-2xl border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
                    No uploaded DBC databases yet.
                  </div>
                )}
              </div>
            </div>
          </TabsContent>
        </Tabs>
      </section>
    </main>
  );
}