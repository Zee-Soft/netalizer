import type { SignalValue } from "@/features/analysis/types/analysis";

const signalTimeTickFormatter = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
});

const signalTimeLabelFormatter = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  fractionalSecondDigits: 3,
});

export interface SignalPoint {
  messageId: string;
  index: number;
  timestamp: string;
  timestampMs: number;
  value: number;
}

export interface ResolvedSignalSeries {
  signalId: string;
  name: string;
  color: string;
  points: SignalPoint[];
}

export interface SignalCatalogEntry {
  path: string;
  protocol: string;
  count: number;
  sample: string;
  format?: string;
  numericCount: number;
  lastSeenOrder?: number;
}

export type SignalChartRow = {
  timestamp: string;
  timestampMs: number;
  messageId: string;
} & Record<string, number | string>;

export function parseSignalTimestamp(timestamp: string): number | null {
  const parsed = Date.parse(timestamp);
  return Number.isFinite(parsed) ? parsed : null;
}

export function formatSignalTimestampTick(timestampMs: number): string {
  return signalTimeTickFormatter.format(new Date(timestampMs));
}

export function formatSignalTimestampLabel(timestampMs: number): string {
  return signalTimeLabelFormatter.format(new Date(timestampMs));
}

export function isNumericSignalValue(value: SignalValue): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

export function formatSignalNumber(value: number): string {
  if (
    Math.abs(value) >= 1_000_000 ||
    (Math.abs(value) > 0 && Math.abs(value) < 0.001)
  ) {
    return value.toExponential(3);
  }

  return value.toLocaleString(undefined, { maximumFractionDigits: 6 });
}
