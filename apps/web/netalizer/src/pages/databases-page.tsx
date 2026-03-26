import { Database, FileArchive } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import {
  listProtocolDatabases,
  loadCaptureSession,
  uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type { ProtocolDatabaseRecord } from "@/features/analysis/types/analysis";

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function DatabasesPage() {
  const navigate = useNavigate();
  const session = loadCaptureSession();
  const databaseInputRef = useRef<HTMLInputElement>(null);
  const [databaseLoading, setDatabaseLoading] = useState(false);
  const [databasesPending, setDatabasesPending] = useState(false);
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
    <AnalysisShell
      active="databases"
      capture={
        session
          ? {
              fileName: session.capture.fileName,
              fileSize: session.capture.fileSize,
              totalMessages: session.page.totalMatchingMessages ?? session.capture.totalMessageCount,
            }
          : null
      }
      onOpenDataSelect={() => navigate("/messages/data-select")}
    >
      <section className="flex h-full min-h-0 flex-col overflow-hidden px-6 py-6">
        <div className="grid gap-6 lg:grid-cols-[0.95fr_1.05fr]">
          <div className="rounded-[24px] border border-border bg-background/30 p-5">
            <div className="mb-4">
              <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                Add DBC Database
              </div>
              <div className="mt-2 text-sm text-foreground">
                Upload a `.dbc` file to extend CAN decoding for future captures while staying inside analysis.
              </div>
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
                <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                  Uploaded Databases
                </div>
                <div className="mt-1 text-[12px] text-muted-foreground">
                  These databases are used automatically for future decode work in analysis.
                </div>
              </div>
              <Button
                size="sm"
                variant="outline"
                className="h-8 px-3 text-xs"
                onClick={() => void refreshDatabases()}
                disabled={databasesPending}
              >
                {databasesPending ? "Refreshing…" : "Refresh"}
              </Button>
            </div>

            {databasesPending ? (
              <div className="text-[12px] text-muted-foreground">Loading databases…</div>
            ) : databases.length > 0 ? (
              <div className="space-y-2">
                {databases.map((database) => (
                  <div
                    key={database.id}
                    className="flex items-center justify-between gap-4 rounded-2xl border border-border bg-card/35 px-4 py-3"
                  >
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
      </section>
    </AnalysisShell>
  );
}