import { UploadCloud } from "lucide-react";
import { useCallback, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { parseCapture, saveCaptureSession } from "@/lib/parser-client";

export default function UploadPage() {
  const navigate = useNavigate();
  const inputRef = useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const processFile = useCallback(
    async (file: File) => {
      setLoading(true);
      setError(null);

      try {
        const capture = await parseCapture(file);
        saveCaptureSession(capture);
        navigate("/analysis");
      } catch (caught) {
        setError(
          caught instanceof Error ? caught.message : "Unable to parse file",
        );
      } finally {
        setLoading(false);
      }
    },
    [navigate],
  );

  return (
    <main className="grid h-full w-full place-items-center overflow-hidden bg-[radial-gradient(circle_at_top,rgba(148,163,184,0.10),transparent_35%),linear-gradient(180deg,rgba(255,255,255,0.02),transparent_35%)] px-6">
      <Card className="w-full max-w-3xl border-white/10 bg-card/90 backdrop-blur">
        <CardHeader className="space-y-3 border-b px-6 py-5">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[11px] uppercase tracking-[0.24em] text-muted-foreground">
                Capture intake
              </p>
              <CardTitle className="mt-1 text-2xl font-semibold tracking-tight">
                Upload a capture and inspect every message and signal
              </CardTitle>
            </div>
            <div className="rounded-full border border-white/10 px-3 py-1 text-[11px] text-muted-foreground">
              PCAP · PCAPNG · BLF
            </div>
          </div>
          <p className="max-w-2xl text-sm leading-6 text-muted-foreground">
            This page posts directly to the Rust parser API. By default it
            targets{" "}
            <span className="font-mono text-foreground">
              http://127.0.0.1:9002
            </span>
            , or you can override it with{" "}
            <span className="font-mono text-foreground">
              VITE_PARSER_API_URL
            </span>
            . Mock data is only used when{" "}
            <span className="font-mono text-foreground">
              VITE_ENABLE_MOCK_CAPTURE=true
            </span>
            .
          </p>
        </CardHeader>
        <CardContent className="grid gap-5 px-6 py-6 lg:grid-cols-[1.2fr_0.8fr]">
          <button
            type="button"
            onClick={() => inputRef.current?.click()}
            onDrop={(event) => {
              event.preventDefault();
              setDragging(false);
              const file = event.dataTransfer.files[0];
              if (file) {
                void processFile(file);
              }
            }}
            onDragOver={(event) => {
              event.preventDefault();
              setDragging(true);
            }}
            onDragLeave={() => setDragging(false)}
            className={`group flex min-h-[320px] flex-col items-center justify-center rounded-2xl border border-dashed px-8 py-10 text-center transition ${dragging ? "border-primary bg-primary/6" : "border-white/12 bg-background/50 hover:border-white/20 hover:bg-background/70"}`}
          >
            <div className="mb-4 rounded-2xl border border-white/10 bg-white/5 p-4 text-muted-foreground transition group-hover:text-foreground">
              <UploadCloud className="h-10 w-10" />
            </div>
            <h2 className="text-lg font-medium tracking-tight">
              Drop your packet capture here
            </h2>
            <p className="mt-2 max-w-md text-sm leading-6 text-muted-foreground">
              Upload the raw capture once, then pivot between protocol tables,
              signal trees, and charts without leaving the analysis workspace.
            </p>
            <div className="mt-5 flex items-center gap-3">
              <Button size="sm" disabled={loading}>
                {loading ? "Parsing..." : "Choose file"}
              </Button>
              <span className="text-xs text-muted-foreground">
                Max size is controlled by your parser API
              </span>
            </div>
            <input
              ref={inputRef}
              type="file"
              accept=".pcap,.pcapng,.blf,.mf4,.vsb"
              className="hidden"
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) {
                  void processFile(file);
                }
              }}
            />
          </button>

          <div className="grid gap-3">
            <Card className="border-white/10 bg-background/40">
              <CardContent className="p-4">
                <p className="text-[11px] uppercase tracking-[0.2em] text-muted-foreground">
                  View model
                </p>
                <ul className="mt-3 space-y-2 text-sm text-muted-foreground">
                  <li>
                    Dense AG Grid table for messages and flattened signals
                  </li>
                  <li>Expandable full signal tree for the selected message</li>
                  <li>
                    Recharts + Plotly panels for protocol and signal trends
                  </li>
                  <li>Lazy-loaded routes so the dashboard stays fast</li>
                </ul>
              </CardContent>
            </Card>
            <Card className="border-white/10 bg-background/40">
              <CardContent className="p-4">
                <p className="text-[11px] uppercase tracking-[0.2em] text-muted-foreground">
                  OpenAPI contract
                </p>
                <p className="mt-3 text-sm leading-6 text-muted-foreground">
                  The frontend types are generated from the Rust server's
                  OpenAPI schema. Refresh them with{" "}
                  <span className="font-mono text-foreground">
                    npm run generate:api
                  </span>{" "}
                  whenever the server contract changes.
                </p>
              </CardContent>
            </Card>
            {error ? (
              <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-sm text-red-200">
                {error}
              </div>
            ) : null}
          </div>
        </CardContent>
      </Card>
    </main>
  );
}

