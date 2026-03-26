import { formatSignalValue, getSignalFormat } from "@/features/analysis/lib/signal-format";
import type { ParsedCapture } from "@/features/analysis/types/analysis";

export interface SignalEntry {
  path: string;
  count: number;
  sample: string;
  format?: string;
  protocol: string;
  lastSeenOrder?: number;
}

export interface SignalGroup {
  protocol: string;
  signals: SignalEntry[];
}

function getProtocolPrefix(path: string) {
  const prefix = path.split(".", 1)[0]?.trim();
  return prefix || "other";
}

export function collectSignals(capture: ParsedCapture): SignalEntry[] {
  const signals = new Map<string, {
    count: number;
    sample: string;
    format?: string;
    lastSeenOrder: number;
  }>();
  let signalOrder = 0;

  for (const [path, format] of Object.entries(capture.signalFormats)) {
    signals.set(path, {
      count: 0,
      sample: "",
      format,
      lastSeenOrder: -1,
    });
  }

  for (const message of capture.messages) {
    for (const [path, value] of Object.entries(message.flattenedSignals)) {
      signalOrder += 1;
      const format = getSignalFormat(
        capture.signalFormats,
        path,
        value,
        message.flattenedSignals,
      );
      const sample = formatSignalValue(
        value,
        format,
        path,
        message.flattenedSignals,
      );
      const existing = signals.get(path);
      if (existing) {
        existing.count += 1;
        existing.lastSeenOrder = signalOrder;
        if (!existing.sample && sample) {
          existing.sample = sample;
        }
        if (!existing.format && format) {
          existing.format = format;
        }
        continue;
      }

      signals.set(path, {
        count: 1,
        sample,
        format,
        lastSeenOrder: signalOrder,
      });
    }
  }

  return [...signals.entries()]
    .map(([path, meta]) => ({
      path,
      count: meta.count,
      sample: meta.sample || meta.format || "",
      format: meta.format ?? capture.signalFormats[path],
      protocol: getProtocolPrefix(path),
      lastSeenOrder: meta.lastSeenOrder,
    }))
    .sort(
      (a, b) =>
        a.protocol.localeCompare(b.protocol) ||
        b.count - a.count ||
        a.path.localeCompare(b.path),
    );
}

export function groupSignalsByProtocol(signals: SignalEntry[]): SignalGroup[] {
  const grouped = new Map<string, SignalEntry[]>();

  for (const signal of signals) {
    const existing = grouped.get(signal.protocol);
    if (existing) {
      existing.push(signal);
      continue;
    }
    grouped.set(signal.protocol, [signal]);
  }

  return [...grouped.entries()].map(([protocol, protocolSignals]) => ({
    protocol,
    signals: protocolSignals,
  }));
}