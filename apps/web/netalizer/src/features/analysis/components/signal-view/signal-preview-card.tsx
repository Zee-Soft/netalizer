import { PanelRightOpen } from "lucide-react";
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
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardAction,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Button } from "@/components/ui/button";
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
  isSignalPanelOpen: boolean;
  openDesktopSignalPanel: () => void;
  openMobileSignalPanel: () => void;
  plottedSavedSignalsCount: number;
  previewLabel: string | null;
  resolvedSignalSeries: ResolvedSignalSeries[];
  selectedChartRow: SignalChartRow | null;
  showSignalEditor: boolean;
  signalPending: boolean;
  stats: SignalPreviewStats | null;
}

export function SignalPreviewCard({
  chartError,
  chartRows,
  isSignalPanelOpen,
  openDesktopSignalPanel,
  openMobileSignalPanel,
  plottedSavedSignalsCount,
  previewLabel,
  resolvedSignalSeries,
  selectedChartRow,
  showSignalEditor,
  signalPending,
  stats,
}: Readonly<SignalPreviewCardProps>) {
  return (
    <Card size="sm" className="h-full min-h-0 rounded-xl border border-border/70 bg-card shadow-sm">
      <CardHeader className="gap-2 border-b border-border/70">
        <CardTitle className="flex min-w-0 items-center gap-2 text-sm font-medium text-foreground">
          <span>Preview</span>
          {previewLabel ? (
            <Badge variant="outline" className="max-w-[12rem] truncate text-[10px] font-medium">
              {previewLabel}
            </Badge>
          ) : null}
          {signalPending ? (
            <Badge variant="outline" className="text-[10px] font-medium text-muted-foreground">
              Resolving
            </Badge>
          ) : chartError ? (
            <Badge variant="destructive" className="text-[10px] font-medium">
              Error
            </Badge>
          ) : null}
        </CardTitle>
        <CardAction className="flex items-center gap-2">
          <span className="text-[10px] text-muted-foreground">
            {`${chartRows.length} samples`}
          </span>
          {!isSignalPanelOpen ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={openDesktopSignalPanel}
              className="hidden xl:inline-flex"
            >
              <PanelRightOpen className="h-4 w-4" />
              Signals
            </Button>
          ) : null}
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={openMobileSignalPanel}
            className="xl:hidden"
          >
            <PanelRightOpen className="h-4 w-4" />
            Signals
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="min-h-0 flex-1 px-1 py-1">
        {!showSignalEditor && plottedSavedSignalsCount === 0 ? (
          <div className="flex h-full items-center justify-center px-6 text-center text-[11px] text-muted-foreground">
            Select one or more saved signals to plot, or create a new derived signal.
          </div>
        ) : signalPending ? (
          <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
            Resolving signal...
          </div>
        ) : chartError ? (
          <div className="flex h-full items-center justify-center px-6 text-center text-[11px] text-destructive">
            {chartError}
          </div>
        ) : chartRows.length > 0 ? (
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
        ) : (
          <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
            No numeric samples for the selected signal set.
          </div>
        )}
      </CardContent>
      <CardFooter className="grid shrink-0 grid-cols-5 border-t border-border/60 bg-card/30 p-0">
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
            className="border-r border-border/60 px-2 py-1 last:border-r-0"
          >
            <div className="text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
              {entry.label}
            </div>
            <div className="mt-0.5 truncate font-mono text-[10px] text-foreground">
              {entry.value}
            </div>
          </div>
        ))}
      </CardFooter>
    </Card>
  );
}
