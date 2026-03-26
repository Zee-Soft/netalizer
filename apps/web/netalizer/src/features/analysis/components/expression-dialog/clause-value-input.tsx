import type { ExpressionBuilderOperator } from "@/features/analysis/lib/expression-builder";

type TimestampSignalFormat =
  | "unix_timestamp"
  | "unix_timestamp_ms"
  | "unix_timestamp_us"
  | "unix_timestamp_ns"
  | "ntp_timestamp"
  | "unix_timespec";

interface ClauseValueInputProps {
  format?: string;
  value: string;
  onChange: (value: string) => void;
}

function splitFixedSegments(
  value: string,
  delimiter: string,
  count: number,
): string[] {
  const parts = value.split(delimiter, count).map((part) => part.trim());
  while (parts.length < count) {
    parts.push("");
  }
  return parts;
}

function normalizeNumericSegment(
  raw: string,
  max: number,
  digits: number,
): string {
  const trimmed = raw.trim();
  if (!trimmed) return "";
  if (trimmed.includes("*")) return "*";

  const cleaned = trimmed.replace(/\D/g, "").slice(0, digits);
  if (!cleaned) return "";

  const parsed = Number.parseInt(cleaned, 10);
  if (Number.isNaN(parsed)) return "";
  return String(Math.min(parsed, max));
}

function normalizeHexSegment(raw: string, digits: number): string {
  const trimmed = raw.trim().toLowerCase();
  if (!trimmed) return "";
  if (trimmed.includes("*")) return "*";
  return trimmed.replace(/[^0-9a-f]/g, "").slice(0, digits);
}

function updateSegment(
  value: string,
  delimiter: string,
  count: number,
  segmentIndex: number,
  nextSegment: string,
  normalize: (raw: string) => string,
): string {
  const parts = splitFixedSegments(value, delimiter, count);
  parts[segmentIndex] = normalize(nextSegment);
  return parts.join(delimiter);
}

function isTimestampSignalFormat(
  format: string | undefined,
): format is TimestampSignalFormat {
  return (
    format === "unix_timestamp" ||
    format === "unix_timestamp_ms" ||
    format === "unix_timestamp_us" ||
    format === "unix_timestamp_ns" ||
    format === "ntp_timestamp" ||
    format === "unix_timespec"
  );
}

export function isMaskedAddressFormat(format: string | undefined): boolean {
  return (
    format === "ipv4_address" ||
    format === "mac_address" ||
    format === "ipv6_address"
  );
}

export function isRestrictedComparisonFormat(format: string | undefined): boolean {
  return (
    isMaskedAddressFormat(format) ||
    format === "boolean" ||
    format === "tf"
  );
}

export function isMaskedAddressOperator(
  operator: ExpressionBuilderOperator,
): operator is "==" | "!=" {
  return operator === "==" || operator === "!=";
}

function formatTimestampInputValue(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  if (/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/.test(trimmed)) return trimmed;

  const millis = Date.parse(trimmed);
  if (!Number.isFinite(millis)) return "";
  return new Date(millis).toISOString().slice(0, 23);
}

function getValuePlaceholder(format: string | undefined): string {
  switch (format) {
    case "hex":
      return "0x0800";
    case "hex_decimal":
      return "0x0800 or 2048";
    case "mac_address":
      return "aa:bb:cc:*:*:*";
    case "ipv6_address":
      return "2001:db8:*:*:*:*:*:1";
    case "unix_timestamp":
    case "unix_timestamp_ms":
    case "unix_timestamp_us":
    case "unix_timestamp_ns":
    case "ntp_timestamp":
    case "unix_timespec":
      return "2026-03-25T12:34:56.789";
    default:
      return "30490 or 0x0800";
  }
}

export function ClauseValueInput({
  format,
  value,
  onChange,
}: Readonly<ClauseValueInputProps>) {
  if (format === "boolean" || format === "tf") {
    return (
      <select
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="h-7 rounded border border-border bg-background/90 px-2 text-xs text-foreground outline-none focus:border-primary/40"
      >
        <option value="">Select</option>
        <option value="true">true</option>
        <option value="false">false</option>
      </select>
    );
  }

  if (format === "ipv4_address") {
    const segments = splitFixedSegments(value, ".", 4);
    return (
      <div className="flex h-7 items-center gap-1 rounded border border-border bg-background/90 px-2">
        {segments.map((segment, index) => (
          <div key={`ipv4-${index}`} className="contents">
            <input
              value={segment}
              onChange={(event) =>
                onChange(
                  updateSegment(value, ".", 4, index, event.target.value, (raw) =>
                    normalizeNumericSegment(raw, 255, 3),
                  ),
                )
              }
              inputMode="numeric"
              placeholder="*"
              className="h-5 w-full min-w-0 border-0 bg-transparent px-0 text-center font-mono text-xs text-foreground outline-none placeholder:text-muted-foreground/55"
            />
            {index < 3 && <span className="shrink-0 text-muted-foreground">.</span>}
          </div>
        ))}
      </div>
    );
  }

  if (format === "mac_address") {
    const segments = splitFixedSegments(value, ":", 6);
    return (
      <div className="flex h-7 items-center gap-1 rounded border border-border bg-background/90 px-2">
        {segments.map((segment, index) => (
          <div key={`mac-${index}`} className="contents">
            <input
              value={segment}
              onChange={(event) =>
                onChange(
                  updateSegment(value, ":", 6, index, event.target.value, (raw) =>
                    normalizeHexSegment(raw, 2),
                  ),
                )
              }
              inputMode="text"
              placeholder="*"
              className="h-5 w-full min-w-0 border-0 bg-transparent px-0 text-center font-mono text-xs uppercase text-foreground outline-none placeholder:text-muted-foreground/55"
            />
            {index < 5 && <span className="shrink-0 text-muted-foreground">:</span>}
          </div>
        ))}
      </div>
    );
  }

  if (format === "ipv6_address") {
    const segments = splitFixedSegments(value, ":", 8);
    return (
      <div className="flex h-7 items-center gap-1 rounded border border-border bg-background/90 px-2">
        {segments.map((segment, index) => (
          <div key={`ipv6-${index}`} className="contents">
            <input
              value={segment}
              onChange={(event) =>
                onChange(
                  updateSegment(value, ":", 8, index, event.target.value, (raw) =>
                    normalizeHexSegment(raw, 4),
                  ),
                )
              }
              inputMode="text"
              placeholder="*"
              className="h-5 w-full min-w-0 border-0 bg-transparent px-0 text-center font-mono text-xs lowercase text-foreground outline-none placeholder:text-muted-foreground/55"
            />
            {index < 7 && <span className="shrink-0 text-muted-foreground">:</span>}
          </div>
        ))}
      </div>
    );
  }

  if (isTimestampSignalFormat(format)) {
    return (
      <input
        type="datetime-local"
        step="0.001"
        value={formatTimestampInputValue(value)}
        onChange={(event) => onChange(event.target.value)}
        className="h-7 rounded border border-border bg-background/90 px-2 font-mono text-xs text-foreground outline-none focus:border-primary/40"
      />
    );
  }

  return (
    <input
      value={value}
      onChange={(event) => onChange(event.target.value)}
      placeholder={getValuePlaceholder(format)}
      className="h-7 rounded border border-border bg-background/90 px-2 font-mono text-xs text-foreground placeholder:text-muted-foreground/60 outline-none focus:border-primary/40"
    />
  );
}