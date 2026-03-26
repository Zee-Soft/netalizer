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
import {
  formatSignalNumber,
  formatSignalTimestampLabel,
  formatSignalTimestampTick,
  type ResolvedSignalSeries,
  type SignalChartRow,
} from "./types";

function withAlpha(color: string, alpha: number) {
  if (color.startsWith("oklch(")) {
    return color.replace(/\)$/, ` / ${alpha})`);
  }

  return color;
}

interface SignalPreviewStats {
  samples: number;
  min: number;
  max: number;
  latest: number;
  delta: number;
}

interface SignalPreviewCardProps {
  chartError: string | null;
  chartRows: SignalChartRow[];
  plottedSavedSignalsCount: number;
  resolvedSignalSeries: ResolvedSignalSeries[];
  selectedChartRow: SignalChartRow | null;
  showSignalEditor: boolean;
  signalPending: boolean;
  stats: SignalPreviewStats | null;
}

export function SignalPreviewCard({
  chartError,
  chartRows,
  plottedSavedSignalsCount,
  resolvedSignalSeries,
  selectedChartRow,
  showSignalEditor,
  signalPending,
  stats,
}: Readonly<SignalPreviewCardProps>) {
  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden bg-card/20">
      <div className="min-h-0 flex-1 px-2 py-2">
        {!showSignalEditor && plottedSavedSignalsCount === 0 ? (
          <div className="flex h-full items-center justify-center rounded-lg px-6 text-center text-[11px] text-muted-foreground">
            Select one or more saved signals to plot, or create a new derived signal.
          </div>
        ) : signalPending ? (
          <div className="flex h-full items-center justify-center rounded-lg text-[11px] text-muted-foreground">
            Resolving signal...
          </div>
        ) : chartError ? (
          <div className="flex h-full items-center justify-center rounded-lg px-6 text-center text-[11px] text-destructive">
            {chartError}
          </div>
        ) : chartRows.length > 0 ? (
          <div className="h-full rounded-lg bg-background/30 p-2">
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart
                data={chartRows}
                margin={{ left: 8, right: 8, top: 6, bottom: 4 }}
              >
                <CartesianGrid stroke="rgba(255,255,255,0.06)" vertical={false} />
                <XAxis
                  dataKey="timestampMs"
                  type="number"
                  scale="time"
                  domain={["dataMin", "dataMax"]}
                  tick={{ fontSize: 9 }}
                  tickLine={false}
                  axisLine={false}
                  tickFormatter={formatSignalTimestampTick}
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
                  formatter={(value, name) => [
                    formatSignalNumber(Number(value ?? 0)),
                    String(name ?? "signal"),
                  ]}
                  labelFormatter={(label) => formatSignalTimestampLabel(Number(label))}
                />
                {selectedChartRow ? (
                  <ReferenceLine
                    x={selectedChartRow.timestampMs}
                    stroke="rgba(248,250,252,0.4)"
                    strokeDasharray="3 3"
                  />
                ) : null}
                {resolvedSignalSeries.map((series, index) => (
                  index === 0 && resolvedSignalSeries.length === 1 ? (
                    <Area
                      key={`${series.signalId}-area`}
                      type="monotone"
                      dataKey={series.signalId}
                      name={series.name}
                      stroke={series.color}
                      fill={withAlpha(series.color, 0.12)}
                      strokeWidth={1.5}
                    />
                  ) : null
                ))}
                {resolvedSignalSeries.map((series) => (
                  <Line
                    key={series.signalId}
                    type="monotone"
                    dataKey={series.signalId}
                    name={series.name}
                    stroke={series.color}
                    strokeWidth={1.5}
                    dot={false}
                    activeDot={{
                      r: 4,
                      fill: "#f8fafc",
                      stroke: series.color,
                      strokeWidth: 2,
                    }}
                  />
                ))}
              </AreaChart>
            </ResponsiveContainer>
          </div>
        ) : (
          <div className="flex h-full items-center justify-center rounded-lg text-[11px] text-muted-foreground">
            No numeric samples for the selected signal set.
          </div>
        )}
      </div>

      <div className="grid h-14 shrink-0 grid-cols-5 border-t border-border bg-card/20 p-0">
        {[
          { label: "Plotted", value: `${resolvedSignalSeries.length}` },
          { label: "Samples", value: stats ? `${stats.samples}` : `${chartRows.length || "-"}` },
          { label: "Latest", value: stats ? formatSignalNumber(stats.latest) : "-" },
          {
            label: resolvedSignalSeries.length > 1 ? "Selected" : "Range",
            value: stats
              ? resolvedSignalSeries.length > 1
                ? (selectedChartRow ? formatSignalTimestampLabel(selectedChartRow.timestampMs) : "-")
                : `${formatSignalNumber(stats.min)} - ${formatSignalNumber(stats.max)}`
              : "-",
          },
          { label: "Delta", value: stats ? formatSignalNumber(stats.delta) : "-" },
        ].map((entry) => (
          <div
            key={entry.label}
            className="flex h-full flex-col justify-center border-r border-border px-2 py-1.5 last:border-r-0"
          >
            <div className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
              {entry.label}
            </div>
            <div className="mt-0.5 truncate font-mono text-[10px] text-foreground">
              {entry.value}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
