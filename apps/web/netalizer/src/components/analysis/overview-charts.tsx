import { useMemo, useState } from "react";
import { getMessageSummary } from "@/lib/message-summary";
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
}

interface SignalPoint {
  messageId: string;
  index: number;
  timestamp: string;
  protocol: string;
  summary: string;
  value: number;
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

export function SignalView({
  messages,
  selectedMessageId,
}: Readonly<SignalViewProps>) {
  const availableSignals = useMemo(() => {
    const counts = new Map<string, number>();

    for (const message of messages) {
      for (const [key, value] of Object.entries(message.flattenedSignals)) {
        if (!isNumericSignalValue(value)) {
          continue;
        }
        counts.set(key, (counts.get(key) ?? 0) + 1);
      }
    }

    return [...counts.entries()]
      .sort(
        (left, right) => right[1] - left[1] || left[0].localeCompare(right[0]),
      )
      .map(([key]) => key);
  }, [messages]);

  const [requestedSignal, setRequestedSignal] = useState<string>("");
  const selectedSignal = availableSignals.includes(requestedSignal)
    ? requestedSignal
    : (availableSignals[0] ?? "");

  const signalSeries = useMemo<SignalPoint[]>(() => {
    if (!selectedSignal) {
      return [];
    }

    return messages.flatMap((message) => {
      const value = message.flattenedSignals[selectedSignal];
      if (!isNumericSignalValue(value)) {
        return [];
      }

      return [
        {
          messageId: message.id,
          index: message.index,
          timestamp: message.timestamp,
          protocol: message.protocol,
          summary: getMessageSummary(message),
          value,
        },
      ];
    });
  }, [messages, selectedSignal]);

  const selectedPoint = useMemo(
    () =>
      signalSeries.find((point) => point.messageId === selectedMessageId) ??
      null,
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
        (signalSeries.at(-1)?.value ?? signalSeries[0].value) -
        signalSeries[0].value,
    };
  }, [signalSeries]);

  const recentPoints = useMemo(
    () => signalSeries.slice(-10).reverse(),
    [signalSeries],
  );

  if (!availableSignals.length) {
    return (
      <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
        No numeric signals in the current message set.
      </div>
    );
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-1 gap-2 xl:grid-cols-[1.2fr_0.8fr]">
      {/* Chart pane */}
      <div className="flex min-h-0 flex-col rounded border border-border bg-card/30">
        <div className="flex h-7 shrink-0 items-center justify-between gap-2 border-b border-border px-2">
          <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            Trace
          </span>
          <select
            value={selectedSignal}
            onChange={(event) => setRequestedSignal(event.target.value)}
            className="h-5 max-w-[240px] truncate rounded border border-border bg-background/60 px-1.5 text-[11px] text-foreground outline-none"
          >
            {availableSignals.map((signal) => (
              <option key={signal} value={signal}>
                {signal}
              </option>
            ))}
          </select>
        </div>
        <div className="min-h-0 flex-1 p-1">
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
                  selectedSignal,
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
        </div>
      </div>

      {/* Stats pane */}
      <div className="flex min-h-0 flex-col rounded border border-border bg-card/30">
        <div className="flex h-7 shrink-0 items-center border-b border-border px-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
          Summary
        </div>
        <div className="flex-1 overflow-y-auto p-2">
          {stats ? (
            <div className="space-y-2">
              <div className="grid grid-cols-2 gap-1.5 text-[11px]">
                {[
                  { label: "Samples", value: `${stats.samples}` },
                  { label: "Latest", value: formatSignalNumber(stats.latest) },
                  {
                    label: "Min / Max",
                    value: `${formatSignalNumber(stats.min)} / ${formatSignalNumber(stats.max)}`,
                  },
                  { label: "Delta", value: formatSignalNumber(stats.delta) },
                ].map((s) => (
                  <div
                    key={s.label}
                    className="rounded border border-border bg-background/40 px-2 py-1.5"
                  >
                    <div className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                      {s.label}
                    </div>
                    <div className="mt-0.5 font-mono text-[11px] text-foreground">
                      {s.value}
                    </div>
                  </div>
                ))}
              </div>

              {selectedPoint ? (
                <div className="rounded border border-border bg-background/40 p-2 text-[11px]">
                  <div className="mb-1 text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                    Selected
                  </div>
                  <div className="grid grid-cols-[56px_1fr] gap-x-2 gap-y-px">
                    <span className="text-muted-foreground">Index</span>
                    <span className="font-mono">{selectedPoint.index}</span>
                    <span className="text-muted-foreground">Value</span>
                    <span className="font-mono">
                      {formatSignalNumber(selectedPoint.value)}
                    </span>
                    <span className="text-muted-foreground">Protocol</span>
                    <span>{selectedPoint.protocol}</span>
                  </div>
                </div>
              ) : null}

              <div className="rounded border border-border bg-background/40 p-2">
                <div className="mb-1 text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
                  Recent
                </div>
                <div className="space-y-px text-[10px]">
                  {recentPoints.map((point) => (
                    <div
                      key={point.messageId}
                      className={`grid grid-cols-[32px_72px_1fr] gap-1.5 rounded px-1 py-0.5 ${point.messageId === selectedMessageId ? "bg-primary/10" : ""}`}
                    >
                      <span className="font-mono text-muted-foreground">
                        {point.index}
                      </span>
                      <span className="font-mono text-foreground">
                        {formatSignalNumber(point.value)}
                      </span>
                      <span className="truncate text-muted-foreground">
                        {point.summary}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          ) : (
            <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
              No numeric samples for this signal.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

