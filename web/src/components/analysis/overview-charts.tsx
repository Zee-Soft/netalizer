import { useMemo, useState } from "react";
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
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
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
          summary: message.summary,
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
      <Card className="h-full min-h-0 border-white/10 bg-transparent">
        <CardContent className="flex h-full items-center justify-center p-6 text-sm text-muted-foreground">
          No numeric signals available in the current message set.
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-1 gap-3 xl:grid-cols-[1.2fr_0.8fr]">
      <Card className="min-h-0 border-white/10 bg-transparent">
        <CardHeader className="flex flex-row items-center justify-between gap-4 px-3 py-2">
          <div>
            <CardTitle className="text-xs font-medium">Signal trace</CardTitle>
            <div className="mt-1 text-[11px] text-muted-foreground">
              Follow one numeric signal across the filtered capture stream.
            </div>
          </div>
          <label className="flex min-w-0 max-w-[320px] flex-col gap-1 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
            <span>Signal</span>
            <select
              value={selectedSignal}
              onChange={(event) => setRequestedSignal(event.target.value)}
              className="h-8 rounded-md border border-white/10 bg-black/20 px-2 text-[11px] normal-case tracking-normal text-foreground outline-none transition focus:border-white/20"
            >
              {availableSignals.map((signal) => (
                <option key={signal} value={signal}>
                  {signal}
                </option>
              ))}
            </select>
          </label>
        </CardHeader>
        <CardContent className="h-72 px-2 pb-2">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart
              data={signalSeries}
              margin={{ left: 12, right: 12, top: 8, bottom: 8 }}
            >
              <CartesianGrid stroke="rgba(255,255,255,0.08)" vertical={false} />
              <XAxis
                dataKey="index"
                tick={{ fontSize: 10 }}
                tickLine={false}
                axisLine={false}
              />
              <YAxis
                tick={{ fontSize: 10 }}
                tickLine={false}
                axisLine={false}
                width={44}
              />
              <Tooltip
                contentStyle={{
                  background: "rgba(18,18,18,0.96)",
                  border: "1px solid rgba(255,255,255,0.08)",
                  fontSize: 11,
                }}
                formatter={(value) => [
                  formatSignalNumber(Number(value ?? 0)),
                  selectedSignal,
                ]}
                labelFormatter={(label) => `Message ${label}`}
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
                stroke="rgba(125,211,252,0.9)"
                fill="rgba(56,189,248,0.14)"
                strokeWidth={1.5}
              />
              <Line
                type="monotone"
                dataKey="value"
                stroke="#7dd3fc"
                strokeWidth={1.8}
                dot={false}
                activeDot={{
                  r: 5,
                  fill: "#f8fafc",
                  stroke: "#7dd3fc",
                  strokeWidth: 2,
                }}
              />
            </AreaChart>
          </ResponsiveContainer>
        </CardContent>
      </Card>

      <Card className="min-h-0 border-white/10 bg-transparent">
        <CardHeader className="px-3 py-2">
          <CardTitle className="text-xs font-medium">Signal summary</CardTitle>
        </CardHeader>
        <CardContent className="flex h-full min-h-0 flex-col gap-3 px-3 pb-3">
          {stats ? (
            <>
              <div className="grid grid-cols-2 gap-2 text-[11px]">
                <div className="rounded border border-white/10 bg-black/10 p-2">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                    Samples
                  </div>
                  <div className="mt-1 font-mono text-sm text-foreground">
                    {stats.samples}
                  </div>
                </div>
                <div className="rounded border border-white/10 bg-black/10 p-2">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                    Latest
                  </div>
                  <div className="mt-1 font-mono text-sm text-foreground">
                    {formatSignalNumber(stats.latest)}
                  </div>
                </div>
                <div className="rounded border border-white/10 bg-black/10 p-2">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                    Min / Max
                  </div>
                  <div className="mt-1 font-mono text-sm text-foreground">
                    {formatSignalNumber(stats.min)} /{" "}
                    {formatSignalNumber(stats.max)}
                  </div>
                </div>
                <div className="rounded border border-white/10 bg-black/10 p-2">
                  <div className="text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                    Delta
                  </div>
                  <div className="mt-1 font-mono text-sm text-foreground">
                    {formatSignalNumber(stats.delta)}
                  </div>
                </div>
              </div>

              <div className="rounded border border-white/10 bg-black/10 p-2 text-[11px]">
                <div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                  Selected message
                </div>
                {selectedPoint ? (
                  <div className="grid grid-cols-[72px_1fr] gap-x-3 gap-y-1">
                    <span className="text-muted-foreground">Index</span>
                    <span className="font-mono">{selectedPoint.index}</span>
                    <span className="text-muted-foreground">Value</span>
                    <span className="font-mono">
                      {formatSignalNumber(selectedPoint.value)}
                    </span>
                    <span className="text-muted-foreground">Protocol</span>
                    <span>{selectedPoint.protocol}</span>
                    <span className="text-muted-foreground">Time</span>
                    <span className="truncate font-mono">
                      {selectedPoint.timestamp}
                    </span>
                  </div>
                ) : (
                  <div className="text-muted-foreground">
                    Select a message row to compare its sample against the
                    trace.
                  </div>
                )}
              </div>

              <div className="min-h-0 flex-1 overflow-auto rounded border border-white/10 bg-black/10 p-2">
                <div className="mb-2 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
                  Recent samples
                </div>
                <div className="space-y-1 text-[11px]">
                  {recentPoints.map((point) => (
                    <div
                      key={point.messageId}
                      className={`grid grid-cols-[40px_88px_1fr] gap-2 rounded px-1.5 py-1 ${point.messageId === selectedMessageId ? "bg-white/8" : "bg-transparent"}`}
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
            </>
          ) : (
            <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
              The selected signal has no numeric samples in the current view.
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

