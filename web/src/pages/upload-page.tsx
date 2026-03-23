import { Network, UploadCloud } from "lucide-react";
import { useCallback, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/ui/button";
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
    <main className="flex h-full w-full flex-col items-center justify-center gap-6 px-6">
      <div className="flex items-center gap-2.5 select-none">
        <div className="rounded-lg bg-primary/15 p-2 text-primary">
          <Network className="h-5 w-5" />
        </div>
        <span className="text-lg font-semibold tracking-tight">Netalizer</span>
      </div>

      <button
        type="button"
        onClick={() => inputRef.current?.click()}
        onDrop={(event) => {
          event.preventDefault();
          setDragging(false);
          const file = event.dataTransfer.files[0];
          if (file) void processFile(file);
        }}
        onDragOver={(event) => {
          event.preventDefault();
          setDragging(true);
        }}
        onDragLeave={() => setDragging(false)}
        className={`group flex w-full max-w-lg flex-col items-center justify-center rounded-xl border-2 border-dashed px-8 py-14 text-center transition-colors ${
          dragging
            ? "border-primary/60 bg-primary/5"
            : "border-border hover:border-primary/30 hover:bg-card/50"
        }`}
      >
        <div className="mb-3 rounded-full border border-border bg-card p-3 text-muted-foreground transition-colors group-hover:text-primary">
          <UploadCloud className="h-7 w-7" />
        </div>
        <p className="text-sm font-medium">
          Drop a capture file or click to browse
        </p>
        <p className="mt-1 text-[11px] text-muted-foreground">
          PCAP &middot; PCAPNG &middot; BLF &middot; VSB
        </p>
        <Button
          size="sm"
          className="mt-5 h-7 px-4 text-xs"
          disabled={loading}
        >
          {loading ? "Parsing…" : "Browse"}
        </Button>
        <input
          ref={inputRef}
          type="file"
          accept=".pcap,.pcapng,.blf,.mf4,.vsb"
          className="hidden"
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) void processFile(file);
          }}
        />
      </button>

      {error ? (
        <div className="w-full max-w-lg rounded-lg border border-destructive/30 bg-destructive/8 px-3 py-2 text-xs text-red-300">
          {error}
        </div>
      ) : null}
    </main>
  );
}

